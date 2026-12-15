use std::collections::BTreeMap;

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use chess_core::{AccountId, AccountRating, AccountRatingDto, RatedScore, Rating, RatingChange};
use chess_store::receipt::{Event, Receipt, ReceiptTrust};
use ed25519_dalek::{Signer, SigningKey};
use serde::Deserialize;
use sqlx::PgConnection;
use time::{OffsetDateTime, format_description::well_known::Rfc3339};
use uuid::Uuid;

use crate::{Api, Error};

pub struct ReceiptSigner {
    key: SigningKey,
    id: String,
    trust: ReceiptTrust,
}

impl ReceiptSigner {
    pub fn new(seed: &str) -> Api<Self> {
        let raw = URL_SAFE_NO_PAD.decode(seed).map_err(|_| Error::Invalid)?;
        let key = SigningKey::from_bytes(&raw.try_into().map_err(|_| Error::Invalid)?);
        let public = key.verifying_key().to_bytes();
        let id = URL_SAFE_NO_PAD.encode(public);
        let trust = ReceiptTrust::from_pins([(id.clone(), public)]).map_err(|_| Error::Invalid)?;
        Ok(Self { key, id, trust })
    }

    pub fn sign(&self, mut receipt: Receipt) -> Api<String> {
        receipt.key_id = self.id.clone();
        let bytes = receipt.signing_bytes().map_err(|_| Error::Unavailable)?;
        receipt.signature = URL_SAFE_NO_PAD.encode(self.key.sign(&bytes).to_bytes());
        self.trust
            .verify(&receipt)
            .map_err(|_| Error::Unavailable)?;
        serde_json::to_string(&receipt).map_err(|_| Error::Unavailable)
    }

    pub fn key_id(&self) -> &str {
        &self.id
    }
}

pub fn timestamp() -> Api<String> {
    OffsetDateTime::now_utc()
        .format(&Rfc3339)
        .map_err(|_| Error::Unavailable)
}

pub async fn lock_accounts(
    tx: &mut PgConnection,
    ids: &[Uuid],
    pool: &str,
) -> Api<BTreeMap<Uuid, (String, AccountRating)>> {
    let locked: Vec<Uuid> = sqlx::query_scalar("SELECT id FROM chess.accounts WHERE id=ANY($1) AND deleted_at IS NULL ORDER BY id FOR UPDATE")
        .bind(ids).fetch_all(&mut *tx).await?;
    if locked.len() != ids.len() {
        return Err(Error::Denied);
    }
    sqlx::query("INSERT INTO chess.pool_ratings (account_id,pool) SELECT unnest($1::uuid[]),$2 ON CONFLICT DO NOTHING")
        .bind(&locked).bind(pool).execute(&mut *tx).await?;
    let rows: Vec<(Uuid, String, i32, i64, i64)> = sqlx::query_as(
        "SELECT a.id, a.handle, p.rating, p.rated_games, p.rating_revision FROM chess.accounts a
         JOIN chess.pool_ratings p ON p.account_id=a.id WHERE a.id=ANY($1) AND p.pool=$2 ORDER BY a.id FOR UPDATE OF p",
    ).bind(ids).bind(pool).fetch_all(tx).await?;
    if rows.len() != ids.len() {
        return Err(Error::Denied);
    }
    rows.into_iter()
        .map(|(id, handle, rating, rated_games, rating_revision)| {
            let rating = u16::try_from(rating).map_err(|_| Error::Unavailable)?;
            let account = AccountRating::try_from(AccountRatingDto {
                id: AccountId(*id.as_bytes()),
                rating: Rating::new(rating).map_err(|_| Error::Unavailable)?,
                rated_games: u32::try_from(rated_games).map_err(|_| Error::Unavailable)?,
                revision: u64::try_from(rating_revision).map_err(|_| Error::Unavailable)?,
            })
            .map_err(|_| Error::Unavailable)?;
            Ok((id, (handle, account)))
        })
        .collect()
}

pub async fn apply_changes(
    tx: &mut PgConnection,
    game: Uuid,
    pool: chess_core::RatingPool,
    changes: [Option<RatingChange>; 2],
) -> Api<Vec<Event>> {
    let mut changes: Vec<_> = changes.into_iter().flatten().collect();
    changes.sort_unstable_by_key(|change| change.before.id());
    let ids: Vec<_> = changes
        .iter()
        .map(|c| Uuid::from_bytes(c.before.id().0))
        .collect();
    if ids.len() != 2 {
        return Err(Error::Invalid);
    }
    let accounts = lock_accounts(tx, &ids, pool.key()).await?;
    let mut events = Vec::with_capacity(changes.len());
    for (account, change) in ids.into_iter().zip(changes) {
        if accounts.get(&account).map(|(_, current)| *current) != Some(change.before) {
            return Err(Error::Conflict);
        }
        let event = Event {
            account_id: account.to_string(),
            before: change.before.rating(),
            after: change.after.rating(),
            delta: change.delta,
            rated_games_before: u64::from(change.before.rated_games()),
            rated_games_after: u64::from(change.after.rated_games()),
            rating_revision_before: change.before.revision(),
            rating_revision_after: change.after.revision(),
            k: change.before.k(),
            score: match change.score {
                RatedScore::Loss => 0.0,
                RatedScore::Draw => 0.5,
                RatedScore::Win => 1.0,
            },
        };
        let revision =
            i64::try_from(event.rating_revision_after).map_err(|_| Error::Unavailable)?;
        sqlx::query(
            "INSERT INTO chess.rating_events (game_id, account_id, rating_revision, event, pool)
             VALUES ($1, $2, $3, $4::jsonb,$5)",
        )
        .bind(game)
        .bind(account)
        .bind(revision)
        .bind(serde_json::to_string(&event).map_err(|_| Error::Unavailable)?)
        .bind(pool.key())
        .execute(&mut *tx)
        .await?;
        sqlx::query(
            "UPDATE chess.pool_ratings SET rating=$2, rated_games=$3, rating_revision=$4,
             peak=greatest(peak,$2), wins=wins+($6::float8=1)::int, draws=draws+($6::float8=0.5)::int,
             losses=losses+($6::float8=0)::int WHERE account_id=$1 AND pool=$5",
        )
        .bind(account)
        .bind(i32::from(event.after.get()))
        .bind(i64::from(change.after.rated_games()))
        .bind(revision).bind(pool.key()).bind(event.score)
        .execute(&mut *tx)
        .await?;
        events.push(event);
    }
    Ok(events)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Correction {
    id: Uuid,
    game: Uuid,
    account: Uuid,
    expected_revision: u64,
    rating: Rating,
    reason: String,
}

pub async fn correct(pool: &sqlx::PgPool, correction: Correction) -> Api<()> {
    let reason = correction.reason.trim();
    if reason.is_empty() || reason.chars().count() > 512 || reason.chars().any(char::is_control) {
        return Err(Error::Invalid);
    }
    let mut tx = pool.begin().await?;
    let category:String=sqlx::query_scalar("SELECT pool FROM chess.rating_events WHERE game_id=$1 AND account_id=$2 AND pool IS NOT NULL")
        .bind(correction.game).bind(correction.account).fetch_optional(&mut *tx).await?.ok_or(Error::Invalid)?;
    let accounts = lock_accounts(&mut tx, &[correction.account], &category).await?;
    let (_, current) = accounts.get(&correction.account).ok_or(Error::Missing)?;
    let target = i32::from(correction.rating.get());
    let next = correction
        .expected_revision
        .checked_add(1)
        .and_then(|value| i64::try_from(value).ok())
        .ok_or(Error::Invalid)?;
    let original: Option<bool> = sqlx::query_scalar(
        "SELECT account_id=$2 AND game_id=$3 AND rating_revision=$4 AND rating_after=$5 AND reason=$6
         FROM chess.rating_corrections WHERE id=$1",
    ).bind(correction.id).bind(correction.account).bind(correction.game).bind(next)
        .bind(target).bind(reason).fetch_optional(&mut *tx).await?;
    if let Some(same) = original {
        return if same { Ok(()) } else { Err(Error::Conflict) };
    }
    let locked: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM chess.active_ranked_locks WHERE account_id=$1)",
    )
    .bind(correction.account)
    .fetch_one(&mut *tx)
    .await?;
    if locked
        || current.revision() != correction.expected_revision
        || current.rating() == correction.rating
    {
        return Err(Error::Conflict);
    }
    sqlx::query(
        "INSERT INTO chess.rating_corrections
         (id, account_id, game_id, rating_revision, rating_before, rating_after, reason,pool)
         VALUES ($1,$2,$3,$4,$5,$6,$7,$8)",
    )
    .bind(correction.id)
    .bind(correction.account)
    .bind(correction.game)
    .bind(next)
    .bind(i32::from(current.rating().get()))
    .bind(target)
    .bind(reason)
    .bind(&category)
    .execute(&mut *tx)
    .await?;
    sqlx::query("UPDATE chess.pool_ratings SET rating=$2, peak=greatest(peak,$2), rating_revision=$3 WHERE account_id=$1 AND pool=$4")
        .bind(correction.account)
        .bind(target)
        .bind(next).bind(category)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(())
}
