mod auth;
mod db;
mod game_wire;
mod match_game;
mod match_rating;
mod match_service;
mod protocol;
mod site;

use std::{
    env,
    io::{self, Read},
    net::{IpAddr, SocketAddr, TcpListener},
    sync::Arc,
    time::Duration,
};

use axum::{
    Router,
    extract::{DefaultBodyLimit, Request, State},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{delete, get, post},
};
use serde::Serialize;
use sqlx::PgPool;
use tokio::sync::Semaphore;
use uuid::Uuid;

#[derive(Clone)]
struct App {
    db: PgPool,
    origin: Arc<str>,
    passwords: Arc<Semaphore>,
    sockets: Arc<Semaphore>,
    limiter: Arc<auth::Limiter>,
    dummy_hash: Arc<str>,
    games: Option<Arc<match_service::Service>>,
}

#[derive(Clone, Copy, Debug)]
enum Error {
    Invalid,
    Denied,
    Unauthorized,
    Missing,
    Conflict,
    Limited,
    Unavailable,
}
type Api<T> = Result<T, Error>;

#[derive(Serialize)]
struct ErrorBody {
    error: &'static str,
}

impl IntoResponse for Error {
    fn into_response(self) -> Response {
        let (status, code) = match self {
            Self::Invalid => (StatusCode::BAD_REQUEST, "invalid_request"),
            Self::Denied => (StatusCode::FORBIDDEN, "forbidden"),
            Self::Unauthorized => (StatusCode::UNAUTHORIZED, "unauthorized"),
            Self::Missing => (StatusCode::NOT_FOUND, "not_found"),
            Self::Conflict => (StatusCode::CONFLICT, "conflict"),
            Self::Limited => (StatusCode::TOO_MANY_REQUESTS, "rate_limited"),
            Self::Unavailable => (StatusCode::SERVICE_UNAVAILABLE, "unavailable"),
        };
        (status, axum::Json(ErrorBody { error: code })).into_response()
    }
}

pub(crate) fn random<const N: usize>() -> Api<[u8; N]> {
    let mut bytes = [0; N];
    getrandom::fill(&mut bytes).map_err(|_| Error::Unavailable)?;
    Ok(bytes)
}

pub(crate) fn new_id() -> Api<Uuid> {
    Ok(uuid::Builder::from_random_bytes(random()?).into_uuid())
}

impl From<sqlx::Error> for Error {
    fn from(error: sqlx::Error) -> Self {
        if error
            .as_database_error()
            .is_some_and(|error| error.is_unique_violation())
        {
            Self::Conflict
        } else {
            Self::Unavailable
        }
    }
}

fn single_header(headers: &HeaderMap, name: impl axum::http::header::AsHeaderName) -> Option<&str> {
    let mut values = headers.get_all(name).iter();
    let value = values.next()?.to_str().ok()?;
    values.next().is_none().then_some(value)
}

impl App {
    fn check_origin(&self, headers: &HeaderMap) -> Api<()> {
        if single_header(headers, header::ORIGIN) == Some(&self.origin) {
            Ok(())
        } else {
            Err(Error::Denied)
        }
    }
}

fn router(app: App) -> Router {
    Router::new()
        .route("/health", get(|| async { StatusCode::NO_CONTENT }))
        .route("/ready", get(readiness))
        .route("/v1/session", post(auth::current))
        .route("/v1/lobby", post(match_service::lobby::handle))
        .route("/v1/signup", post(auth::signup))
        .route("/v1/login", post(auth::login))
        .route("/v1/recover", post(auth::recover))
        .route("/v1/guest", post(auth::guest))
        .route("/v1/logout", post(auth::logout))
        .route("/v1/sessions/revoke", post(auth::revoke))
        .route(
            "/v1/account",
            get(auth::account).merge(delete(auth::delete_account)),
        )
        .route("/v2/account", get(auth::account))
        .route("/v2/account/ratings/{pool}", get(auth::rating_history))
        .route("/v1/games/{game}/snapshot", get(protocol::snapshot))
        .route("/v1/games/{game}/receipt", get(protocol::receipt))
        .route("/v1/receipt-key", get(protocol::receipt_key))
        .route("/v1/ws", get(protocol::upgrade))
        .layer(DefaultBodyLimit::max(4096))
        .layer(middleware::from_fn(
            |request: Request, next: Next| async move {
                tokio::time::timeout(Duration::from_secs(12), next.run(request))
                    .await
                    .unwrap_or_else(|_| Error::Unavailable.into_response())
            },
        ))
        .layer(middleware::map_response(
            |mut response: Response| async move {
                let headers = response.headers_mut();
                headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
                headers.insert(
                    header::X_CONTENT_TYPE_OPTIONS,
                    HeaderValue::from_static("nosniff"),
                );
                headers.insert(
                    header::REFERRER_POLICY,
                    HeaderValue::from_static("no-referrer"),
                );
                headers.insert(
                    header::CONTENT_SECURITY_POLICY,
                    HeaderValue::from_static("default-src 'none'; frame-ancestors 'none'"),
                );
                response
            },
        ))
        .with_state(app)
}

async fn readiness(State(app): State<App>) -> Api<StatusCode> {
    db::ready(&app.db).await?;
    if let Some(games) = &app.games {
        games.ready().await?;
    }
    Ok(StatusCode::NO_CONTENT)
}

fn origin(value: String) -> Option<Arc<str>> {
    let parsed = url::Url::parse(&value).ok()?;
    (parsed.scheme() == "https" && parsed.origin().ascii_serialization() == value)
        .then(|| value.into())
}

#[tokio::main]
async fn main() -> std::process::ExitCode {
    match run().await {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            std::process::ExitCode::FAILURE
        }
    }
}

const USAGE: &str = "expected serve, migrate, revert, reserve or correct";

async fn run() -> Result<(), &'static str> {
    let mut args = env::args().skip(1);
    let mode = args.next();
    if args.next().is_some() {
        return Err(USAGE);
    }
    let mode = mode.as_deref().unwrap_or("serve");
    if matches!(mode, "reserve" | "correct") {
        let variable = if mode == "reserve" {
            "CHESSRUST_MATCH_DATABASE_URL"
        } else {
            "DATABASE_URL"
        };
        let url = env::var(variable).map_err(|_| "operator database URL is required")?;
        let pool = db::connect(&url).await?;
        let mut input = String::new();
        io::stdin()
            .take(4097)
            .read_to_string(&mut input)
            .map_err(|_| "invalid operation")?;
        if input.len() > 4096 {
            return Err("invalid operation");
        }
        if mode == "reserve" {
            let pair = serde_json::from_str(&input).map_err(|_| "invalid reservation")?;
            let id = match_service::reserve(&pool, pair)
                .await
                .map_err(|_| "reservation denied")?;
            println!("{id}");
        } else {
            let correction = serde_json::from_str(&input).map_err(|_| "invalid correction")?;
            match_rating::correct(&pool, correction)
                .await
                .map_err(|_| "correction denied")?;
        }
        return Ok(());
    }
    if !matches!(mode, "serve" | "migrate" | "revert") {
        return Err(USAGE);
    }
    let database_url = env::var("DATABASE_URL").map_err(|_| "DATABASE_URL is required")?;
    let pool = db::connect(&database_url).await?;
    if mode != "serve" {
        return db::migrate(&pool, mode == "revert").await;
    }
    db::ready(&pool)
        .await
        .map_err(|_| "database schema not ready")?;
    let listen: SocketAddr = env::var("CHESSRUST_LISTEN")
        .unwrap_or_else(|_| "127.0.0.1:8443".into())
        .parse()
        .map_err(|_| "invalid listen address")?;
    // Task 22 is a local service qualification. Non-loopback binding requires a later deployment decision.
    if !listen.ip().is_loopback() {
        return Err("listen address must be loopback");
    }
    let origin = env::var("CHESSRUST_ORIGIN")
        .ok()
        .and_then(origin)
        .ok_or("expected an exact HTTPS origin")?;
    let cert = env::var_os("CHESSRUST_TLS_CERT").ok_or("TLS certificate is required")?;
    let key = env::var_os("CHESSRUST_TLS_KEY").ok_or("TLS key is required")?;
    let tls = axum_server::tls_rustls::RustlsConfig::from_pem_file(cert, key)
        .await
        .map_err(|_| "TLS identity could not be loaded")?;
    // The v1 WebSocket endpoint uses the HTTP/1.1 Upgrade handshake.
    let mut transport = (*tls.get_inner()).clone();
    transport.alpn_protocols = vec![b"http/1.1".to_vec()];
    tls.reload_from_config(Arc::new(transport));
    let dummy_hash =
        auth::password_hash(b"dummy login verifier").map_err(|_| "password hashing unavailable")?;
    let games = match (
        env::var("CHESSRUST_MATCH_DATABASE_URL"),
        env::var("CHESSRUST_RECEIPT_SEED"),
    ) {
        (Ok(url), Ok(seed)) => {
            let signer =
                match_rating::ReceiptSigner::new(&seed).map_err(|_| "invalid receipt identity")?;
            let match_db = db::connect(&url).await?;
            db::same_database(&pool, &match_db)
                .await
                .map_err(|_| "account and match databases differ")?;
            let games = match_service::Service::open(match_db, signer)
                .await
                .map_err(|_| "match authority not ready")?;
            tokio::spawn(games.clone().watch());
            Some(games)
        }
        (Err(env::VarError::NotPresent), Err(env::VarError::NotPresent)) => None,
        _ => return Err("match database URL and receipt identity must be configured together"),
    };
    let app = router(App {
        db: pool.clone(),
        origin: origin.clone(),
        passwords: Arc::new(Semaphore::new(4)),
        sockets: Arc::new(Semaphore::new(100)),
        limiter: Arc::default(),
        dummy_hash: dummy_hash.into(),
        games,
    });
    let app = match env::var_os("CHESSRUST_SITE") {
        Some(root) => site::mount(app, std::path::Path::new(&root), &origin)
            .ok_or("invalid staging package or origin")?,
        None => app,
    };
    let listener = TcpListener::bind(listen).map_err(|_| "listen failed")?;
    let address = listener
        .local_addr()
        .map_err(|_| "listen address unavailable")?;
    let handle = axum_server::Handle::new();
    let shutdown = handle.clone();
    tokio::spawn(async move {
        let _ = tokio::signal::ctrl_c().await;
        shutdown.graceful_shutdown(Some(Duration::from_secs(3)));
    });
    tokio::spawn(db::expire_sessions(pool));
    println!("ready:{address}");
    let mut server = axum_server::from_tcp_rustls(listener, tls)
        .map_err(|_| "TLS listener failed")?
        .handle(handle)
        .first_request_timeout(Duration::from_secs(8));
    server
        .http_builder()
        .http1()
        .header_read_timeout(Duration::from_secs(8));
    server
        .serve(app.into_make_service_with_connect_info::<SocketAddr>())
        .await
        .map_err(|_| "server stopped with an error")
}

fn ip(peer: SocketAddr) -> IpAddr {
    peer.ip().to_canonical()
}
