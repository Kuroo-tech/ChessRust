use std::{
    collections::HashMap,
    net::SocketAddr,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use argon2::{Argon2, PasswordHash, PasswordHasher, PasswordVerifier, password_hash::SaltString};
use axum::{
    Json,
    extract::{ConnectInfo, State, rejection::JsonRejection},
    http::{HeaderMap, StatusCode, header},
    response::{IntoResponse, Response},
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::{PgConnection, PgPool};
use subtle::ConstantTimeEq;
use uuid::Uuid;

use crate::{Api, App, Error, ip, new_id, random, single_header};

const COOKIE: &str = "__Host-chessrust";
const SESSION_SECONDS: i64 = 3600;
const GUEST_SECONDS: i64 = 900;
const RATE_WINDOW: Duration = Duration::from_secs(60);

pub struct Window {
    started: Instant,
    count: u16,
}

impl Default for Window {
    fn default() -> Self {
        Self {
            started: Instant::now(),
            count: 0,
        }
    }
}

impl Window {
    pub fn take(&mut self, limit: u16) -> bool {
        let now = Instant::now();
        if now.duration_since(self.started) >= RATE_WINDOW {
            self.started = now;
            self.count = 0;
        }
        if self.count >= limit {
            return false;
        }
        self.count += 1;
        true
    }
}

#[derive(Default)]
pub struct Limiter(Mutex<HashMap<String, Window>>);

impl Limiter {
    pub fn take(&self, key: String, limit: u16) -> Api<()> {
        let mut entries = self.0.lock().map_err(|_| Error::Unavailable)?;
        let now = Instant::now();
        if entries.len() >= 4096 {
            entries.retain(|_, window| now.duration_since(window.started) < RATE_WINDOW);
            if entries.len() >= 4096 && !entries.contains_key(&key) {
                return Err(Error::Limited);
            }
        }
        entries
            .entry(key)
            .or_default()
            .take(limit)
            .then_some(())
            .ok_or(Error::Limited)
    }
}

pub(crate) fn new_secret_with_hash() -> Api<(String, [u8; 32])> {
    let raw = random::<32>()?;
    let secret = URL_SAFE_NO_PAD.encode(raw);
    let digest = Sha256::digest(raw).into();
    Ok((secret, digest))
}

pub(crate) fn hash(secret: &str) -> Option<[u8; 32]> {
    if secret.len() != 43 {
        return None;
    }
    let mut decoded = [0u8; 32];
    let size = URL_SAFE_NO_PAD.decode_slice(secret, &mut decoded).ok()?;
    (size == decoded.len()).then(|| Sha256::digest(decoded).into())
}

pub fn password_hash(password: &[u8]) -> Api<String> {
    let salt = SaltString::encode_b64(&random::<16>()?).map_err(|_| Error::Unavailable)?;
    Argon2::default()
        .hash_password(password, &salt)
        .map(|hash| hash.to_string())
        .map_err(|_| Error::Unavailable)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Credentials {
    handle: String,
    password: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Recovery {
    handle: String,
    recovery_code: String,
    new_password: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeleteAccount {
    password: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Empty {}

fn handle(raw: &str) -> Api<String> {
    if !(3..=24).contains(&raw.len())
        || !raw.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
    {
        return Err(Error::Invalid);
    }
    Ok(raw.to_ascii_lowercase())
}

fn password_valid(password: &str) -> Api<()> {
    if password.len() > 256 || password.chars().count() < 12 {
        return Err(Error::Invalid);
    }
    Ok(())
}

async fn password_job<T: Send + 'static>(
    app: &App,
    job: impl FnOnce() -> Api<T> + Send + 'static,
) -> Api<T> {
    let slot = Arc::clone(&app.passwords)
        .try_acquire_owned()
        .map_err(|_| Error::Limited)?;
    tokio::task::spawn_blocking(move || {
        let _slot = slot;
        job()
    })
    .await
    .map_err(|_| Error::Unavailable)?
}

async fn verify(app: &App, password: String, encoded: String) -> Api<bool> {
    password_job(app, move || {
        let hash = PasswordHash::new(&encoded).map_err(|_| Error::Unavailable)?;
        Ok(Argon2::default()
            .verify_password(password.as_bytes(), &hash)
            .is_ok())
    })
    .await
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Transport {
    Cookie,
    Bearer,
}

fn raw_credential(headers: &HeaderMap) -> Option<(Transport, &str)> {
    let mut cookies = headers
        .get_all(header::COOKIE)
        .iter()
        .flat_map(|value| value.to_str().into_iter().flat_map(|line| line.split(';')))
        .filter_map(|piece| piece.trim().strip_prefix("__Host-chessrust="));
    let cookie = cookies.next();
    if cookies.next().is_some() {
        return None;
    }
    if headers.contains_key(header::AUTHORIZATION) {
        if cookie.is_some() {
            return None;
        }
        let token = single_header(headers, header::AUTHORIZATION)?.strip_prefix("Bearer ")?;
        return Some((Transport::Bearer, token));
    }
    Some((Transport::Cookie, cookie?))
}

fn credential(headers: &HeaderMap) -> Option<(Transport, [u8; 32])> {
    let (transport, token) = raw_credential(headers)?;
    Some((transport, hash(token)?))
}

// A domain-separated digest of a random 256-bit cookie allows multiple tabs to
// resume without persisting a readable CSRF secret or rotating other tabs' proofs.
fn browser_csrf(token: &str) -> String {
    URL_SAFE_NO_PAD.encode(
        Sha256::new()
            .chain_update(b"chessrust/browser/csrf/v1\0")
            .chain_update(token.as_bytes())
            .finalize(),
    )
}

#[derive(Serialize)]
pub struct Current {
    handle: Option<String>,
    csrf_token: String,
    expires_in: i64,
}

pub async fn current(
    State(app): State<App>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    input: Result<Json<Empty>, JsonRejection>,
) -> Api<Json<Current>> {
    app.check_origin(&headers)?;
    app.limiter.take(format!("session:{}", ip(peer)), 60)?;
    json(input)?;
    let Some((Transport::Cookie, token)) = raw_credential(&headers) else {
        return Err(Error::Unauthorized);
    };
    let csrf_token = browser_csrf(token);
    let (handle, expires_in, stored): (Option<String>, i64, Vec<u8>) = sqlx::query_as(
        "SELECT a.handle, ceil(extract(epoch FROM s.expires_at-now()))::bigint, s.csrf_hash
         FROM chess.sessions s LEFT JOIN chess.accounts a ON a.id=s.account_id
         WHERE s.token_hash=$1 AND s.csrf_hash IS NOT NULL AND s.expires_at>now()
         AND (s.guest_id IS NOT NULL OR (a.id IS NOT NULL AND a.deleted_at IS NULL))",
    )
    .bind(hash(token).ok_or(Error::Unauthorized)?.as_slice())
    .fetch_optional(&app.db)
    .await?
    .ok_or(Error::Unauthorized)?;
    let expected = hash(&csrf_token).ok_or(Error::Unavailable)?;
    if !bool::from(stored.ct_eq(&expected)) {
        return Err(Error::Unauthorized);
    }
    Ok(Json(Current {
        handle,
        expires_in,
        csrf_token,
    }))
}

pub struct Session {
    transport: Transport,
    pub token_hash: [u8; 32],
    account: Option<Uuid>,
    pub principal: Uuid,
    csrf: Option<Vec<u8>>,
}

impl Session {
    pub fn account_id(&self) -> Api<Uuid> {
        self.account.ok_or(Error::Denied)
    }
}

pub async fn authenticate(app: &App, headers: &HeaderMap) -> Api<Session> {
    let (transport, token) = credential(headers).ok_or(Error::Unauthorized)?;
    let (account, guest, csrf): (Option<Uuid>, Option<Uuid>, Option<Vec<u8>>) = sqlx::query_as(
        "SELECT s.account_id, s.guest_id, s.csrf_hash FROM chess.sessions s
            LEFT JOIN chess.accounts a ON a.id=s.account_id
            WHERE s.token_hash=$1 AND s.expires_at>now()
                AND (s.guest_id IS NOT NULL OR (a.id IS NOT NULL AND a.deleted_at IS NULL))",
    )
    .bind(token.as_slice())
    .fetch_optional(&app.db)
    .await?
    .ok_or(Error::Unauthorized)?;
    if csrf.is_some() != (transport == Transport::Cookie) {
        return Err(Error::Unauthorized);
    }
    Ok(Session {
        transport,
        token_hash: token,
        account,
        principal: account.or(guest).ok_or(Error::Unauthorized)?,
        csrf,
    })
}

pub async fn live(db: &PgPool, token: &[u8; 32]) -> Api<bool> {
    Ok(sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM chess.sessions WHERE token_hash=$1 AND expires_at>now())",
    )
    .bind(token.as_slice())
    .fetch_one(db)
    .await?)
}

pub(crate) async fn mutate(app: &App, headers: &HeaderMap) -> Api<Session> {
    app.check_origin(headers)?;
    let session = authenticate(app, headers).await?;
    if session.transport == Transport::Cookie {
        let supplied = single_header(headers, "x-csrf-token")
            .and_then(hash)
            .ok_or(Error::Denied)?;
        let stored = session.csrf.as_deref().ok_or(Error::Denied)?;
        if !bool::from(stored.ct_eq(supplied.as_slice())) {
            return Err(Error::Denied);
        }
    }
    Ok(session)
}

fn start(
    app: &App,
    headers: &HeaderMap,
    peer: SocketAddr,
    operation: &'static str,
) -> Api<Transport> {
    app.check_origin(headers)?;
    app.limiter.take(format!("auth:{}", ip(peer)), 60)?;
    app.limiter.take(format!("{operation}:{}", ip(peer)), 20)?;
    match single_header(headers, "x-chessrust-session") {
        Some("native") if !headers.contains_key(header::COOKIE) => Ok(Transport::Bearer),
        None if !headers.contains_key("x-chessrust-session") => Ok(Transport::Cookie),
        _ => Err(Error::Invalid),
    }
}

struct Issued {
    transport: Transport,
    token: String,
    csrf_token: Option<String>,
    expires_in: i64,
}

#[derive(Serialize)]
struct SessionReply {
    #[serde(skip_serializing_if = "Option::is_none")]
    token: Option<String>,
    csrf_token: Option<String>,
    recovery_code: Option<String>,
    expires_in: i64,
}

impl Issued {
    fn response(self, status: StatusCode, recovery_code: Option<String>) -> Response {
        let cookie = (self.transport == Transport::Cookie).then(|| {
            format!(
                "{COOKIE}={}; Max-Age={}; Path=/; Secure; HttpOnly; SameSite=Strict",
                self.token, self.expires_in
            )
        });
        let response = (
            status,
            Json(SessionReply {
                token: (self.transport == Transport::Bearer).then_some(self.token),
                csrf_token: self.csrf_token,
                recovery_code,
                expires_in: self.expires_in,
            }),
        );
        match cookie {
            Some(cookie) => ([(header::SET_COOKIE, cookie)], response).into_response(),
            None => response.into_response(),
        }
    }
}

async fn issue(
    connection: &mut PgConnection,
    transport: Transport,
    account: Option<Uuid>,
    guest: Option<Uuid>,
) -> Api<Issued> {
    let (token, token_hash) = new_secret_with_hash()?;
    let (csrf_token, csrf_hash) = if transport == Transport::Cookie {
        let csrf = browser_csrf(&token);
        let digest = hash(&csrf).ok_or(Error::Unavailable)?;
        (Some(csrf), Some(digest))
    } else {
        (None, None)
    };
    let expires_in = if account.is_some() {
        SESSION_SECONDS
    } else {
        GUEST_SECONDS
    };
    sqlx::query(
        "INSERT INTO chess.sessions (token_hash,csrf_hash,account_id,guest_id,expires_at)
        VALUES ($1,$2,$3,$4,now()+$5*interval '1 second')",
    )
    .bind(token_hash.as_slice())
    .bind(csrf_hash.as_ref().map(<[u8; 32]>::as_slice))
    .bind(account)
    .bind(guest)
    .bind(expires_in)
    .execute(connection)
    .await?;
    Ok(Issued {
        transport,
        token,
        csrf_token,
        expires_in,
    })
}

fn json<T>(input: Result<Json<T>, JsonRejection>) -> Api<T> {
    input.map(|Json(value)| value).map_err(|_| Error::Invalid)
}

async fn discard_previous(connection: &mut PgConnection, headers: &HeaderMap) -> Api<()> {
    if let Some((_, previous)) = credential(headers) {
        sqlx::query("DELETE FROM chess.sessions WHERE token_hash=$1")
            .bind(previous.as_slice())
            .execute(connection)
            .await?;
    }
    Ok(())
}

pub async fn signup(
    State(app): State<App>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    input: Result<Json<Credentials>, JsonRejection>,
) -> Api<Response> {
    let transport = start(&app, &headers, peer, "signup")?;
    let input = json(input)?;
    let handle = handle(&input.handle)?;
    password_valid(&input.password)?;
    let encoded = password_job(&app, move || password_hash(input.password.as_bytes())).await?;
    let id = new_id()?;
    let (code, digest) = new_secret_with_hash()?;
    let mut tx = app.db.begin().await?;
    sqlx::query(
        "INSERT INTO chess.accounts (id,handle,password_hash,recovery_hash) VALUES ($1,$2,$3,$4)",
    )
    .bind(id)
    .bind(handle)
    .bind(encoded)
    .bind(digest.as_slice())
    .execute(&mut *tx)
    .await?;
    discard_previous(&mut tx, &headers).await?;
    let session = issue(&mut tx, transport, Some(id), None).await?;
    tx.commit().await?;
    Ok(session.response(StatusCode::CREATED, Some(code)))
}

pub async fn login(
    State(app): State<App>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    input: Result<Json<Credentials>, JsonRejection>,
) -> Api<Response> {
    let transport = start(&app, &headers, peer, "login")?;
    let input = json(input)?;
    let handle = handle(&input.handle)?;
    app.limiter.take(format!("login:{handle}"), 10)?;
    password_valid(&input.password)?;
    let found: Option<(Uuid, String)> =
        sqlx::query_as("SELECT id,password_hash FROM chess.accounts WHERE handle=$1")
            .bind(handle)
            .fetch_optional(&app.db)
            .await?;
    let encoded = found
        .as_ref()
        .map_or_else(|| app.dummy_hash.to_string(), |(_, hash)| hash.clone());
    if !verify(&app, input.password, encoded).await? {
        return Err(Error::Unauthorized);
    }
    let (account, expected) = found.ok_or(Error::Unauthorized)?;
    let mut tx = app.db.begin().await?;
    let still_valid: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM chess.accounts
        WHERE id=$1 AND password_hash=$2 FOR UPDATE",
    )
    .bind(account)
    .bind(expected)
    .fetch_optional(&mut *tx)
    .await?;
    if still_valid.is_none() {
        return Err(Error::Unauthorized);
    }
    discard_previous(&mut tx, &headers).await?;
    let session = issue(&mut tx, transport, Some(account), None).await?;
    tx.commit().await?;
    Ok(session.response(StatusCode::OK, None))
}

pub async fn recover(
    State(app): State<App>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    input: Result<Json<Recovery>, JsonRejection>,
) -> Api<Response> {
    let transport = start(&app, &headers, peer, "recovery")?;
    let input = json(input)?;
    let handle = handle(&input.handle)?;
    app.limiter.take(format!("recovery:{handle}"), 8)?;
    password_valid(&input.new_password)?;
    let old = hash(&input.recovery_code).ok_or(Error::Unauthorized)?;
    let (code, next) = new_secret_with_hash()?;
    let encoded = password_job(&app, move || password_hash(input.new_password.as_bytes())).await?;
    let mut tx = app.db.begin().await?;
    let id: Uuid = sqlx::query_scalar(
        "UPDATE chess.accounts SET recovery_hash=$1,password_hash=$2
        WHERE handle=$3 AND recovery_hash=$4 RETURNING id",
    )
    .bind(next.as_slice())
    .bind(encoded)
    .bind(handle)
    .bind(old.as_slice())
    .fetch_optional(&mut *tx)
    .await?
    .ok_or(Error::Unauthorized)?;
    revoke_all(&mut tx, id).await?;
    discard_previous(&mut tx, &headers).await?;
    let session = issue(&mut tx, transport, Some(id), None).await?;
    tx.commit().await?;
    Ok(session.response(StatusCode::OK, Some(code)))
}

pub async fn guest(
    State(app): State<App>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    input: Result<Json<Empty>, JsonRejection>,
) -> Api<Response> {
    let transport = start(&app, &headers, peer, "guest")?;
    json(input)?;
    let mut tx = app.db.begin().await?;
    discard_previous(&mut tx, &headers).await?;
    let session = issue(&mut tx, transport, None, Some(new_id()?)).await?;
    tx.commit().await?;
    Ok(session.response(StatusCode::CREATED, None))
}

#[derive(Serialize)]
pub struct Profile {
    id: Uuid,
    handle: String,
    ratings: Vec<PoolStats>,
}

#[derive(Serialize)]
struct PoolStats {
    pool: String,
    initial: i32,
    rating: i32,
    peak: i32,
    rated_games: i64,
    rating_revision: i64,
    wins: i64,
    draws: i64,
    losses: i64,
    provisional: bool,
}

pub async fn account(State(app): State<App>, headers: HeaderMap) -> Api<Json<Profile>> {
    let id = authenticate(&app, &headers).await?.account_id()?;
    let handle =
        sqlx::query_scalar("SELECT handle FROM chess.accounts WHERE id=$1 AND deleted_at IS NULL")
            .bind(id)
            .fetch_optional(&app.db)
            .await?
            .ok_or(Error::Unauthorized)?;
    let ratings = sqlx::query_as("SELECT c.pool,coalesce(initial,1200),coalesce(rating,1200),coalesce(peak,1200),
        coalesce(rated_games,0),coalesce(rating_revision,0),coalesce(wins,0),coalesce(draws,0),coalesce(losses,0)
        FROM (VALUES ('bullet'),('blitz'),('rapid'),('daily'),('chess960')) c(pool)
        LEFT JOIN chess.pool_ratings p ON p.pool=c.pool AND account_id=$1 ORDER BY c.pool")
        .bind(id).fetch_all(&app.db).await?.into_iter()
        .map(|(pool,initial,rating,peak,rated_games,rating_revision,wins,draws,losses)|PoolStats{
            pool,initial,rating,peak,rated_games,rating_revision,wins,draws,losses,provisional:rated_games<30
        }).collect();
    Ok(Json(Profile {
        id,
        handle,
        ratings,
    }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HistoryPage {
    before: Option<i64>,
}

#[derive(Serialize)]
pub struct RatingPoint {
    game: Uuid,
    revision: i64,
    rating: i32,
    correction: bool,
}

pub async fn rating_history(
    State(app): State<App>,
    headers: HeaderMap,
    axum::extract::Path(pool): axum::extract::Path<String>,
    axum::extract::Query(page): axum::extract::Query<HistoryPage>,
) -> Api<Json<Vec<RatingPoint>>> {
    let account = authenticate(&app, &headers).await?.account_id()?;
    let pool = if pool == "legacy" {
        None
    } else {
        let category: chess_core::RatingPool =
            serde_json::from_value(serde_json::Value::String(pool)).map_err(|_| Error::Invalid)?;
        Some(category.key())
    };
    let rows = sqlx::query_as(
        "SELECT game_id, rating_revision, (event->>'after')::integer AS rating,false
         FROM chess.rating_events WHERE account_id=$1 AND pool IS NOT DISTINCT FROM $2 AND rating_revision<$3
         UNION ALL
         SELECT game_id, rating_revision, rating_after,true FROM chess.rating_corrections
         WHERE account_id=$1 AND pool IS NOT DISTINCT FROM $2 AND rating_revision<$3
         ORDER BY rating_revision DESC LIMIT 50")
        .bind(account).bind(pool).bind(page.before.unwrap_or(i64::MAX))
        .fetch_all(&app.db).await?;
    Ok(Json(
        rows.into_iter()
            .map(|(game, revision, rating, correction)| RatingPoint {
                game,
                revision,
                rating,
                correction,
            })
            .collect(),
    ))
}

fn cleared() -> impl IntoResponse {
    (
        [(
            header::SET_COOKIE,
            "__Host-chessrust=; Max-Age=0; Path=/; Secure; HttpOnly; SameSite=Strict",
        )],
        StatusCode::NO_CONTENT,
    )
}

pub async fn logout(State(app): State<App>, headers: HeaderMap) -> Api<impl IntoResponse> {
    let session = mutate(&app, &headers).await?;
    sqlx::query("DELETE FROM chess.sessions WHERE token_hash=$1")
        .bind(session.token_hash.as_slice())
        .execute(&app.db)
        .await?;
    Ok(cleared())
}

async fn revoke_all(connection: &mut PgConnection, id: Uuid) -> Api<()> {
    sqlx::query("DELETE FROM chess.sessions WHERE account_id=$1")
        .bind(id)
        .execute(connection)
        .await?;
    Ok(())
}

async fn consume_current(connection: &mut PgConnection, session: &Session) -> Api<()> {
    let deleted =
        sqlx::query("DELETE FROM chess.sessions WHERE token_hash=$1 AND expires_at>now()")
            .bind(session.token_hash.as_slice())
            .execute(connection)
            .await?;
    if deleted.rows_affected() != 1 {
        return Err(Error::Unauthorized);
    }
    Ok(())
}

pub async fn revoke(State(app): State<App>, headers: HeaderMap) -> Api<impl IntoResponse> {
    let session = mutate(&app, &headers).await?;
    let id = session.account_id()?;
    let mut tx = app.db.begin().await?;
    sqlx::query("SELECT id FROM chess.accounts WHERE id=$1 FOR UPDATE")
        .bind(id)
        .execute(&mut *tx)
        .await?;
    consume_current(&mut tx, &session).await?;
    revoke_all(&mut tx, id).await?;
    tx.commit().await?;
    Ok(cleared())
}

pub async fn delete_account(
    State(app): State<App>,
    headers: HeaderMap,
    input: Result<Json<DeleteAccount>, JsonRejection>,
) -> Api<impl IntoResponse> {
    let session = mutate(&app, &headers).await?;
    let id = session.account_id()?;
    app.limiter.take(format!("delete:{id}"), 5)?;
    let input = json(input)?;
    password_valid(&input.password)?;
    let encoded: String = sqlx::query_scalar(
        "SELECT password_hash FROM chess.accounts WHERE id=$1 AND deleted_at IS NULL",
    )
    .bind(id)
    .fetch_optional(&app.db)
    .await?
    .ok_or(Error::Unauthorized)?;
    if !verify(&app, input.password, encoded.clone()).await? {
        return Err(Error::Unauthorized);
    }
    let mut tx = app.db.begin().await?;
    let account: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM chess.accounts WHERE id=$1 AND password_hash=$2 FOR UPDATE",
    )
    .bind(id)
    .bind(encoded)
    .fetch_optional(&mut *tx)
    .await?;
    if account.is_none() {
        return Err(Error::Unauthorized);
    }
    consume_current(&mut tx, &session).await?;
    let locked: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM chess.active_ranked_locks WHERE account_id=$1)",
    )
    .bind(id)
    .fetch_one(&mut *tx)
    .await?;
    if locked {
        return Err(Error::Conflict);
    }
    sqlx::query("UPDATE chess.accounts SET handle=NULL,password_hash=NULL,recovery_hash=NULL,deleted_at=now() WHERE id=$1")
        .bind(id).execute(&mut *tx).await?;
    revoke_all(&mut tx, id).await?;
    tx.commit().await?;
    Ok(cleared())
}
