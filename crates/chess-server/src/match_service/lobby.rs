//! The transaction lock covers admission only. Clocks and play never wait for a queue scan.
use super::*;
use crate::{App, auth};
use axum::{
    Json,
    extract::{State, rejection::JsonRejection},
    http::HeaderMap,
};
use chess_core::{RankedTime, RatingPool};
use sqlx::Row;

#[derive(Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub enum Request {
    Status {},
    Cancel {
        generation: Uuid,
    },
    Queue {
        variant: Variant,
        preset: RealtimePreset,
        ranked: bool,
    },
    Create {
        variant: Variant,
        preset: RealtimePreset,
        ranked: bool,
    },
    Join {
        code: String,
        variant: Variant,
        preset: RealtimePreset,
        ranked: bool,
    },
}

#[derive(Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum Reply {
    Idle,
    Waiting {
        generation: Uuid,
        private: bool,
        code: Option<String>,
        variant: Variant,
        preset: RealtimePreset,
        ranked: bool,
    },
    Game {
        game_id: Uuid,
        white: bool,
    },
}

pub(super) async fn serialize(tx: &mut PgConnection) -> Api<()> {
    sqlx::query("SELECT pg_advisory_xact_lock(146023,24)")
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM chess.tickets WHERE expires_at<=clock_timestamp() OR principal NOT IN (SELECT principal FROM chess.valid_tickets)").execute(tx).await?;
    Ok(())
}

pub async fn handle(
    State(app): State<App>,
    headers: HeaderMap,
    request: Result<Json<Request>, JsonRejection>,
) -> Api<Json<Reply>> {
    let Json(request) = request.map_err(|_| Error::Invalid)?;
    let session = auth::mutate(&app, &headers).await?;
    app.limiter
        .take(format!("lobby:{}", session.principal), 90)?;
    if !matches!(request, Request::Status {}) {
        app.limiter
            .take(format!("enter:{}", session.principal), 24)?;
    }
    let games = app.games.as_ref().ok_or(Error::Unavailable)?;
    // Leave match database capacity for clocks and play even if admission stalls.
    let _slot = games.admission.try_acquire().map_err(|_| Error::Limited)?;
    let mut tx = games.pool.begin().await?;
    games.fenced(&mut tx).await?;
    serialize(&mut tx).await?;
    let result = admit(&mut tx, request, &session, games).await?;
    tx.commit().await?;
    Ok(Json(result))
}

async fn admit(
    tx: &mut PgConnection,
    request: Request,
    session: &auth::Session,
    games: &Service,
) -> Api<Reply> {
    let id = session.principal;
    if let Some((game_id, white)) =
        sqlx::query_as("SELECT game_id,white FROM chess.seats WHERE principal=$1 AND active")
            .bind(id)
            .fetch_optional(&mut *tx)
            .await?
    {
        return Ok(Reply::Game { game_id, white });
    }
    if let Request::Cancel { generation } = request {
        let deleted = sqlx::query("DELETE FROM chess.tickets WHERE principal=$1 AND generation=$2")
            .bind(id)
            .bind(generation)
            .execute(tx)
            .await?;
        return if deleted.rows_affected() == 1 {
            Ok(Reply::Idle)
        } else {
            Err(Error::Conflict)
        };
    }
    let mut code = None;
    let mut join = None;
    let mut private = false;
    let (variant, preset, ranked) = match request {
        Request::Status {} => {
            let Some(row)=sqlx::query("SELECT variant,preset,ranked,invite IS NOT NULL AS private FROM chess.valid_tickets WHERE principal=$1").bind(id).fetch_optional(&mut *tx).await? else {
                return Ok(sqlx::query_as("SELECT game_id,white FROM chess.seats JOIN chess.matches ON game_id=id WHERE principal=$1 ORDER BY created_at DESC LIMIT 1").bind(id).fetch_optional(tx).await?
                    .map_or(Reply::Idle,|(game_id,white)|Reply::Game{game_id,white}));
            };
            private = row.try_get("private")?;
            let variant = match row.try_get("variant")? {
                "Standard" => Variant::Standard,
                "Chess960" => Variant::Chess960,
                _ => return Err(Error::Unavailable),
            };
            let name: &str = row.try_get("preset")?;
            let preset = RealtimePreset::ALL
                .into_iter()
                .find(|p| p.control_id() == name)
                .ok_or(Error::Unavailable)?;
            (variant, preset, row.try_get("ranked")?)
        }
        Request::Join {
            ref code,
            variant,
            preset,
            ranked,
        } => {
            join = Some(auth::hash(code).ok_or(Error::Missing)?);
            (variant, preset, ranked)
        }
        Request::Queue {
            variant,
            preset,
            ranked,
        }
        | Request::Create {
            variant,
            preset,
            ranked,
        } => {
            private = matches!(request, Request::Create { .. });
            (variant, preset, ranked)
        }
        Request::Cancel { .. } => return Err(Error::Invalid),
    };
    if ranked {
        session.account_id()?;
    }
    let variant_name = match variant {
        Variant::Standard => "Standard",
        Variant::Chess960 => "Chess960",
    };
    let pool = RatingPool::classify(variant, RankedTime::Realtime(preset));
    if !matches!(request, Request::Status {}) {
        let busy:bool=sqlx::query_scalar("SELECT EXISTS(SELECT FROM chess.tickets WHERE principal=$1 UNION ALL SELECT FROM chess.active_ranked_locks WHERE account_id=$1)").bind(id).fetch_one(&mut *tx).await?;
        if busy {
            return Err(Error::Conflict);
        }
        let count: i64 = sqlx::query_scalar("SELECT count(*) FROM chess.tickets")
            .fetch_one(&mut *tx)
            .await?;
        if count >= 1024 && join.is_none() {
            return Err(Error::Limited);
        }
        let invite = if private {
            let (secret, hash) = auth::new_secret_with_hash()?;
            code = Some(secret);
            Some(hash)
        } else {
            None
        };
        sqlx::query("INSERT INTO chess.tickets(principal,generation,owner_hash,invite,variant,preset,ranked,rating,expires_at)
            VALUES ($1,$2,$3,$4,$5,$6,$7,CASE WHEN $7 THEN COALESCE((SELECT rating FROM chess.pool_ratings WHERE account_id=$1 AND pool=$8),1200) END,clock_timestamp()+interval '5 minutes')")
            .bind(id).bind(new_id()?).bind(session.token_hash.as_slice()).bind(invite.as_ref().map(|v|v.as_slice())).bind(variant_name).bind(preset.control_id()).bind(ranked).bind(pool.key()).execute(&mut *tx).await?;
    }
    // The older ticket owns the expanding search window. Private rooms bypass it.
    let other: Option<Uuid> = if private {
        None
    } else {
        sqlx::query_scalar(
        "SELECT b.principal FROM chess.valid_tickets a JOIN chess.valid_tickets b USING(variant,preset,ranked)
        WHERE a.principal=$1 AND b.principal<>a.principal AND b.invite IS NOT DISTINCT FROM $2::bytea
        AND ($2 IS NOT NULL OR NOT a.ranked OR abs(a.rating-b.rating)<=
           CASE WHEN LEAST(a.created_at,b.created_at)<now()-interval '30 seconds' THEN 400
                WHEN LEAST(a.created_at,b.created_at)<now()-interval '10 seconds' THEN 200 ELSE 100 END)
        AND ($2 IS NOT NULL OR NOT a.ranked OR (SELECT count(*) FROM chess.match_accounts x
            JOIN chess.match_accounts y USING(game_id) JOIN chess.matches m ON m.id=x.game_id
            WHERE x.account_id=a.principal AND y.account_id=b.principal AND m.created_at>now()-interval '24 hours'
            AND m.mode IN ('public_ranked','friend_ranked','friend_correspondence_ranked'))<5)
        ORDER BY b.created_at,abs(a.rating-b.rating),b.principal LIMIT 1")
        .bind(id).bind(join.as_ref().map(|v|v.as_slice())).fetch_optional(&mut *tx).await?
    };
    if let Some(other) = other {
        let white = random::<1>()?[0] & 1 == 0;
        let mode = if !ranked {
            Mode::Casual
        } else if join.is_some() {
            Mode::FriendRanked
        } else {
            Mode::PublicRanked
        };
        let pair = Pair {
            white: if white { id } else { other },
            black: if white { other } else { id },
            mode,
            variant,
            preset,
            chess960_index: None,
        };
        let claimed = sqlx::query(
            "DELETE FROM chess.tickets WHERE principal IN ($1,$2) AND expires_at>clock_timestamp()",
        )
        .bind(id)
        .bind(other)
        .execute(&mut *tx)
        .await?;
        if claimed.rows_affected() != 2 {
            return Err(Error::Conflict);
        }
        let active: i64 =
            sqlx::query_scalar("SELECT count(*) FROM chess.seats WHERE active AND white")
                .fetch_one(&mut *tx)
                .await?;
        if active >= MAX_ACTORS as i64 {
            return Err(Error::Limited);
        }
        let game_id = reserve_in(tx, pair, Some(games.now() + 60_000)).await?;
        return Ok(Reply::Game { game_id, white });
    }
    if join.is_some() {
        return Err(Error::Missing);
    }
    let generation =
        sqlx::query_scalar("SELECT generation FROM chess.valid_tickets WHERE principal=$1")
            .bind(id)
            .fetch_optional(tx)
            .await?
            .ok_or(Error::Conflict)?;
    Ok(Reply::Waiting {
        generation,
        private,
        code,
        variant,
        preset,
        ranked,
    })
}
