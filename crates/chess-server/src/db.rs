use std::{borrow::Cow, net::IpAddr, time::Duration};

use sqlx::{
    PgPool,
    migrate::{Migration, MigrationType, Migrator},
    postgres::{PgConnectOptions, PgPoolOptions, PgSslMode},
};
use uuid::Uuid;

use crate::{Api, Error};

pub async fn connect(url: &str) -> Result<PgPool, &'static str> {
    let mut options: PgConnectOptions =
        url.parse().map_err(|_| "invalid database configuration")?;
    let loopback = options
        .get_host()
        .parse::<IpAddr>()
        .is_ok_and(|ip| ip.is_loopback());
    if !loopback {
        options = options.ssl_mode(PgSslMode::VerifyFull);
    }
    PgPoolOptions::new()
        .max_connections(12)
        .acquire_timeout(Duration::from_secs(3))
        .after_connect(|connection, _| {
            Box::pin(async move {
                sqlx::query("SET statement_timeout = '3s'")
                    .execute(&mut *connection)
                    .await?;
                sqlx::query("SET idle_in_transaction_session_timeout = '5s'")
                    .execute(connection)
                    .await?;
                Ok(())
            })
        })
        .connect_with(options)
        .await
        .map_err(|_| "database connection failed")
}

fn migrator() -> Migrator {
    let migration = |version, description, kind, sql| {
        Migration::new(
            version,
            Cow::Borrowed(description),
            kind,
            Cow::Borrowed(sql),
            false,
        )
    };
    Migrator {
        migrations: Cow::Owned(vec![
            migration(
                1,
                "foundation",
                MigrationType::ReversibleUp,
                include_str!("../migrations/0001_foundation.up.sql"),
            ),
            migration(
                1,
                "foundation",
                MigrationType::ReversibleDown,
                include_str!("../migrations/0001_foundation.down.sql"),
            ),
            migration(
                2,
                "live authority",
                MigrationType::ReversibleUp,
                include_str!("../migrations/0002_live_authority.up.sql"),
            ),
            migration(
                2,
                "live authority",
                MigrationType::ReversibleDown,
                include_str!("../migrations/0002_live_authority.down.sql"),
            ),
            migration(
                3,
                "competitive pools",
                MigrationType::ReversibleUp,
                include_str!("../migrations/0003_pools.up.sql"),
            ),
            migration(
                3,
                "competitive pools",
                MigrationType::ReversibleDown,
                include_str!("../migrations/0003_pools.down.sql"),
            ),
            migration(
                4,
                "human lobby",
                MigrationType::ReversibleUp,
                include_str!("../migrations/0004_lobby.up.sql"),
            ),
            migration(
                4,
                "human lobby",
                MigrationType::ReversibleDown,
                include_str!("../migrations/0004_lobby.down.sql"),
            ),
        ]),
        ..Migrator::DEFAULT
    }
}

pub async fn migrate(pool: &PgPool, revert: bool) -> Result<(), &'static str> {
    let migrator = migrator();
    let result = if revert {
        migrator.undo(pool, 0).await
    } else {
        migrator.run(pool).await
    };
    result.map_err(|_| "database migration failed")
}

pub async fn ready(pool: &PgPool) -> Api<()> {
    let version: Option<i64> =
        sqlx::query_scalar("SELECT max(version) FROM public._sqlx_migrations WHERE success")
            .fetch_one(pool)
            .await?;
    if version != Some(4) {
        return Err(Error::Unavailable);
    }
    let restricted: bool = sqlx::query_scalar(
        "SELECT
        NOT has_schema_privilege(current_user, 'chess', 'CREATE')
        AND NOT has_schema_privilege(current_user, 'public', 'CREATE')
        AND NOT has_column_privilege(current_user, 'chess.accounts', 'rating', 'INSERT')
        AND NOT has_column_privilege(current_user, 'chess.accounts', 'rated_games', 'INSERT')
        AND NOT has_column_privilege(current_user, 'chess.accounts', 'rating_revision', 'INSERT')
        AND NOT has_column_privilege(current_user, 'chess.accounts', 'rating', 'UPDATE')
        AND NOT has_column_privilege(current_user, 'chess.accounts', 'rated_games', 'UPDATE')
        AND NOT has_column_privilege(current_user, 'chess.accounts', 'rating_revision', 'UPDATE')
        AND NOT has_table_privilege(current_user, 'chess.accounts', 'DELETE')
        AND NOT has_table_privilege(current_user, 'chess.pool_ratings', 'INSERT,UPDATE,DELETE')
        AND NOT has_table_privilege(current_user, 'chess.rating_events', 'INSERT,UPDATE,DELETE')
        AND NOT has_table_privilege(current_user, 'chess.final_receipts', 'INSERT,UPDATE,DELETE')",
    )
    .fetch_one(pool)
    .await?;
    if !restricted {
        return Err(Error::Unavailable);
    }
    sqlx::query("SELECT rating, rated_games, rating_revision FROM chess.accounts LIMIT 0")
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn same_database(auth: &PgPool, writer: &PgPool) -> Api<()> {
    const IDENTITY: &str = "SELECT current_database() || ':' || inet_server_addr()::text ||
        ':' || inet_server_port()::text || ':' || extract(epoch FROM pg_postmaster_start_time())::text";
    let account: String = sqlx::query_scalar(IDENTITY).fetch_one(auth).await?;
    let game: String = sqlx::query_scalar(IDENTITY).fetch_one(writer).await?;
    (account == game).then_some(()).ok_or(Error::Unavailable)
}

pub async fn expire_sessions(db: PgPool) {
    let mut timer = tokio::time::interval(Duration::from_secs(60));
    loop {
        timer.tick().await;
        let _ = sqlx::query("DELETE FROM chess.sessions WHERE token_hash IN
            (SELECT token_hash FROM chess.sessions WHERE expires_at <= now() ORDER BY expires_at LIMIT 1000)")
            .execute(&db).await;
    }
}

pub async fn game_resource(
    db: &PgPool,
    account: Uuid,
    game: Uuid,
    from_ply: Option<i64>,
) -> Api<String> {
    let content = match from_ply {
        Some(ply) => {
            sqlx::query_scalar(
                "SELECT s.snapshot FROM chess.snapshot_pages s
            JOIN chess.match_accounts m USING (game_id)
            JOIN chess.accounts a ON a.id=m.account_id
            WHERE s.game_id=$1 AND m.account_id=$2 AND s.from_ply=$3 AND a.deleted_at IS NULL",
            )
            .bind(game)
            .bind(account)
            .bind(ply)
            .fetch_optional(db)
            .await?
        }
        None => {
            sqlx::query_scalar(
                "SELECT r.receipt FROM chess.final_receipts r
            JOIN chess.match_accounts m USING (game_id)
            JOIN chess.accounts a ON a.id=m.account_id
            WHERE r.game_id=$1 AND m.account_id=$2 AND a.deleted_at IS NULL",
            )
            .bind(game)
            .bind(account)
            .fetch_optional(db)
            .await?
        }
    };
    content.ok_or(Error::Missing)
}
