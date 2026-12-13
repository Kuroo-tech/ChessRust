use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use chess_bot::{AiChoice, AiPlay, AiRequest, AiSelection, ColorChoice};
use chess_core::{
    AccountEligibility, BotId, HumanTicket, LiveTimeControl, QueuePeer, QueueSettings,
    RealtimePreset, TicketId, TicketRef, Variant, find_human,
};
use chess_store::receipt::Mode;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::PgConnection;
use uuid::Uuid;

use crate::{
    Api, Error, auth,
    match_rating::lock_accounts,
    match_service::{Pair, Seat, Service, new_id, random, reserve_pair},
};

const CAPACITY: i64 = 128;
const MAX_CONTROL_BYTES: usize = 2048;

#[derive(Clone, Copy, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
struct Settings {
    variant: Variant,
    preset: RealtimePreset,
    ranked: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    protocol_version: u8,
    request_id: Uuid,
    command: Command,
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum Command {
    QueueJoin {
        settings: Settings,
        max_gap: Option<u16>,
    },
    QueueStatus {
        generation: Option<Uuid>,
    },
    QueueCancel {
        generation: Uuid,
    },
    FriendCreate {
        settings: Settings,
        chess960_index: Option<u16>,
    },
    FriendPreview {
        invite: String,
    },
    FriendJoin {
        invite: String,
        settings: Settings,
        chess960_index: Option<u16>,
    },
    FriendRevoke,
    AiRanked {
        settings: Settings,
        challenge_bot: Option<Uuid>,
        #[serde(default)]
        color: RequestedColor,
    },
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "snake_case")]
enum RequestedColor {
    White,
    Black,
    #[default]
    Random,
}

#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum Status {
    Waiting {
        generation: Uuid,
    },
    Reserved {
        game_id: Uuid,
    },
    Idle,
    PracticeOnly,
    FriendInvite {
        invite: String,
    },
    FriendTerms {
        settings: Settings,
        chess960_index: Option<u16>,
    },
    Error {
        code: &'static str,
    },
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct TicketSettings {
    game: Settings,
    max_gap: Option<u16>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct FriendTerms {
    game: Settings,
    chess960_index: Option<u16>,
}

type TicketRow = (Uuid, bool, Uuid, String, i64, i64);

fn encode(value: &impl Serialize) -> Api<String> {
    serde_json::to_string(value).map_err(|_| Error::Unavailable)
}

fn seat(session: &auth::Session) -> Seat {
    Seat {
        id: session.principal,
        guest: session.account.is_none(),
    }
}

impl Settings {
    fn check(self, player: Seat) -> Api<()> {
        if self.ranked && player.guest {
            Err(Error::Denied)
        } else {
            Ok(())
        }
    }
}

impl FriendTerms {
    fn check(&self) -> Api<()> {
        if self
            .chess960_index
            .is_some_and(|index| self.game.variant != Variant::Chess960 || index >= 960)
        {
            return Err(Error::Invalid);
        }
        Ok(())
    }
}

fn invite_digest(invite: &str) -> Api<[u8; 32]> {
    if invite.len() != 43 {
        return Err(Error::Missing);
    }
    let mut bytes = [0; 32];
    match URL_SAFE_NO_PAD.decode_slice(invite, &mut bytes) {
        Ok(32) => Ok(Sha256::digest(bytes).into()),
        _ => Err(Error::Missing),
    }
}

pub async fn reply(app: &crate::App, session: &auth::Session, text: &str) -> Api<String> {
    if text.len() > MAX_CONTROL_BYTES {
        return Err(Error::Invalid);
    }
    let request = serde_json::from_str::<Request>(text).map_err(|_| Error::Invalid)?;
    if request.protocol_version != 1 || request.request_id.is_nil() {
        return Err(Error::Invalid);
    }
    let result = match app
        .limiter
        .take(format!("control:{}", session.principal), 100)
    {
        Ok(()) => match &app.games {
            Some(service) => execute(service, session, request.command).await,
            None => Err(Error::Unavailable),
        },
        Err(error) => Err(error),
    };
    let status = result.unwrap_or_else(|error| Status::Error {
        code: match error {
            Error::Invalid => "invalid_request",
            Error::Denied | Error::Unauthorized => "forbidden",
            Error::Conflict => "unavailable_use_casual_or_retry",
            Error::Missing => "not_found",
            Error::Limited => "rate_limited",
            Error::Unavailable => "service_unavailable",
        },
    });
    #[derive(Serialize)]
    struct Response {
        protocol_version: u8,
        request_id: Uuid,
        status: Status,
    }
    encode(&Response {
        protocol_version: 1,
        request_id: request.request_id,
        status,
    })
}

async fn execute(service: &Service, session: &auth::Session, command: Command) -> Api<Status> {
    let mut tx = service.pool.begin().await?;
    service.fenced(&mut tx).await?;
    lock(&mut tx).await?;
    let player = seat(session);
    prune(&mut tx).await?;
    let result = match command {
        Command::AiRanked {
            settings,
            challenge_bot,
            color,
        } => {
            if !settings.ranked {
                return Err(Error::Invalid);
            }
            settings.check(player)?;
            ensure_idle(&mut tx, player, true).await?;
            let accounts = lock_accounts(&mut tx, &[player.id]).await?;
            let confirmed = accounts.get(&player.id).ok_or(Error::Denied)?.1.rating();
            let request = AiRequest {
                variant: settings.variant,
                play: AiPlay::Ranked {
                    confirmed,
                    preset: settings.preset,
                },
                choice: challenge_bot.map_or(AiChoice::Matchmake, |id| {
                    AiChoice::Challenge(BotId(*id.as_bytes()))
                }),
                color: match color {
                    RequestedColor::White => ColorChoice::White,
                    RequestedColor::Black => ColorChoice::Black,
                    RequestedColor::Random => ColorChoice::Random,
                },
                previous_bot: None,
            };
            let previous:Option<Uuid>=sqlx::query_scalar("SELECT (CASE WHEN l.reservation->'settings'->'white'->>'kind'='bot' THEN l.reservation->'settings'->'white' ELSE l.reservation->'settings'->'black' END ->> 'id')::uuid FROM chess.matches m JOIN chess.match_accounts a ON m.id=a.game_id JOIN chess.live_matches l ON m.id=l.game_id WHERE a.account_id=$1 AND m.mode='ai_ranked' ORDER BY m.created_at DESC LIMIT 1")
                .bind(player.id).fetch_optional(&mut *tx).await?;
            let request = AiRequest {
                previous_bot: previous.map(|id| BotId(*id.as_bytes())),
                ..request
            };
            match crate::bot_pool::select(request, settings.preset, random()?)? {
                AiSelection::OfferPractice | AiSelection::Unavailable => Status::PracticeOnly,
                AiSelection::Selected(selected) => {
                    let (handle, account) = accounts.get(&player.id).ok_or(Error::Denied)?;
                    let game_id = service
                        .reserve_bot(
                            &mut tx,
                            selected,
                            settings.variant,
                            settings.preset,
                            handle,
                            *account,
                        )
                        .await?;
                    Status::Reserved { game_id }
                }
            }
        }
        Command::QueueJoin { settings, max_gap } => {
            settings.check(player)?;
            if max_gap.is_some_and(|gap| !(401..=3900).contains(&gap)) {
                return Err(Error::Invalid);
            }
            ensure_idle(&mut tx, player, true).await?;
            let generation = new_id()?;
            sqlx::query("INSERT INTO chess.queue_tickets (principal, guest, generation, settings, expires_at)
                         SELECT $1,$2,$3,$4,clock_timestamp()+interval '2 minutes'
                         WHERE (SELECT count(*) FROM chess.queue_tickets)<$5")
                .bind(player.id).bind(player.guest).bind(generation)
                .bind(encode(&TicketSettings { game: settings, max_gap })?).bind(CAPACITY)
                .execute(&mut *tx).await?
                .rows_affected().eq(&1).then_some(()).ok_or(Error::Limited)?;
            queue_status(&mut tx, player, Some(generation)).await?
        }
        Command::QueueStatus { generation } => queue_status(&mut tx, player, generation).await?,
        Command::QueueCancel { generation } => {
            let deleted = sqlx::query(
                "DELETE FROM chess.queue_tickets
                WHERE principal=$1 AND generation=$2 AND game_id IS NULL",
            )
            .bind(player.id)
            .bind(generation)
            .execute(&mut *tx)
            .await?;
            if deleted.rows_affected() == 0 {
                return Err(Error::Conflict);
            }
            Status::Idle
        }
        Command::FriendCreate {
            settings,
            chess960_index,
        } => {
            settings.check(player)?;
            let terms = FriendTerms {
                game: settings,
                chess960_index,
            };
            terms.check()?;
            ensure_idle(&mut tx, player, true).await?;
            let invite = URL_SAFE_NO_PAD.encode(random::<32>()?);
            let inserted = sqlx::query(
                "INSERT INTO chess.friend_invites
                (token_hash, host, guest, settings, expires_at)
                SELECT $1,$2,$3,$4,clock_timestamp()+interval '5 minutes'
                WHERE (SELECT count(*) FROM chess.friend_invites)<$5",
            )
            .bind(invite_digest(&invite)?.as_slice())
            .bind(player.id)
            .bind(player.guest)
            .bind(encode(&terms)?)
            .bind(CAPACITY)
            .execute(&mut *tx)
            .await?;
            if inserted.rows_affected() == 0 {
                return Err(Error::Limited);
            }
            Status::FriendInvite { invite }
        }
        Command::FriendPreview { invite } => {
            let (_, _, terms) = room(&mut tx, &invite).await?;
            terms.game.check(player)?;
            Status::FriendTerms {
                settings: terms.game,
                chess960_index: terms.chess960_index,
            }
        }
        Command::FriendJoin {
            invite,
            settings,
            chess960_index,
        } => {
            settings.check(player)?;
            let (host, hash, terms) = room(&mut tx, &invite).await?;
            if host.id == player.id
                || terms.game != settings
                || terms.chess960_index != chess960_index
            {
                return Err(Error::Invalid);
            }
            ensure_idle(&mut tx, player, true).await?;
            ensure_idle(&mut tx, host, false).await?;
            let game_id = reserve(&mut tx, [host, player], settings, chess960_index, false).await?;
            sqlx::query("DELETE FROM chess.friend_invites WHERE token_hash=$1")
                .bind(hash.as_slice())
                .execute(&mut *tx)
                .await?;
            Status::Reserved { game_id }
        }
        Command::FriendRevoke => {
            sqlx::query("DELETE FROM chess.friend_invites WHERE host=$1")
                .bind(player.id)
                .execute(&mut *tx)
                .await?;
            Status::Idle
        }
    };
    tx.commit().await?;
    Ok(result)
}

pub(crate) async fn lock(tx: &mut PgConnection) -> Api<()> {
    // Serialize the bounded lobby read/choose/reserve transaction. Game actors
    // never take this lock, so live moves are independent of queue scans.
    sqlx::query("SELECT pg_advisory_xact_lock(137814, 24)")
        .execute(tx)
        .await?;
    Ok(())
}

async fn prune(tx: &mut PgConnection) -> Api<()> {
    sqlx::query("DELETE FROM chess.queue_tickets q WHERE
                 (game_id IS NULL AND expires_at <= clock_timestamp())
                 OR EXISTS (SELECT 1 FROM chess.matches m WHERE m.id=q.game_id AND m.closed_at IS NOT NULL)")
        .execute(&mut *tx).await?;
    sqlx::query("DELETE FROM chess.friend_invites WHERE expires_at<=clock_timestamp()")
        .execute(tx)
        .await?;
    Ok(())
}

async fn ongoing(tx: &mut PgConnection, player: Seat) -> Api<Option<Uuid>> {
    Ok(sqlx::query_scalar(
        "SELECT m.id FROM chess.matches m
        WHERE m.closed_at IS NULL AND (
            EXISTS (SELECT 1 FROM chess.match_accounts a WHERE a.game_id=m.id AND a.account_id=$1)
            OR EXISTS (SELECT 1 FROM chess.match_guests g WHERE g.game_id=m.id AND g.guest_id=$1))
        ORDER BY m.created_at LIMIT 1",
    )
    .bind(player.id)
    .fetch_optional(tx)
    .await?)
}

pub(crate) async fn ensure_idle(tx: &mut PgConnection, player: Seat, lobby: bool) -> Api<()> {
    if ongoing(tx, player).await?.is_some() {
        return Err(Error::Conflict);
    }
    let restricted: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM chess.play_restrictions
          WHERE account_id=$1 AND ends_at>clock_timestamp())",
    )
    .bind(player.id)
    .fetch_one(&mut *tx)
    .await?;
    if restricted {
        return Err(Error::Denied);
    }
    if lobby {
        let waiting: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM chess.queue_tickets WHERE principal=$1)
            OR EXISTS (SELECT 1 FROM chess.friend_invites WHERE host=$1)",
        )
        .bind(player.id)
        .fetch_one(tx)
        .await?;
        if waiting {
            return Err(Error::Conflict);
        }
    }
    Ok(())
}

async fn room(tx: &mut PgConnection, invite: &str) -> Api<(Seat, [u8; 32], FriendTerms)> {
    let hash = invite_digest(invite)?;
    let (id, guest, settings): (Uuid, bool, String) = sqlx::query_as(
        "SELECT r.host, r.guest, r.settings FROM chess.friend_invites r
         WHERE r.token_hash=$1 AND r.expires_at>clock_timestamp() AND EXISTS (
            SELECT 1 FROM chess.sessions s WHERE s.expires_at>clock_timestamp()
              AND (s.account_id=r.host OR s.guest_id=r.host))",
    )
    .bind(hash.as_slice())
    .fetch_optional(tx)
    .await?
    .ok_or(Error::Missing)?;
    let terms = serde_json::from_str::<FriendTerms>(&settings).map_err(|_| Error::Unavailable)?;
    Ok((Seat { id, guest }, hash, terms))
}

async fn queue_status(
    tx: &mut PgConnection,
    player: Seat,
    generation: Option<Uuid>,
) -> Api<Status> {
    if let Some(game_id) = ongoing(tx, player).await? {
        return Ok(Status::Reserved { game_id });
    }
    let rows = sqlx::query_as::<_, TicketRow>(
        "SELECT q.principal, q.guest, q.generation, q.settings,
            (extract(epoch from joined_at)*1000)::bigint,
            (extract(epoch from expires_at)*1000)::bigint
         FROM chess.queue_tickets q WHERE q.game_id IS NULL AND q.expires_at > clock_timestamp()
         AND NOT EXISTS (SELECT 1 FROM chess.play_restrictions r
               WHERE r.account_id=q.principal AND r.ends_at>clock_timestamp())
         AND EXISTS (SELECT 1 FROM chess.sessions s WHERE s.expires_at>clock_timestamp()
               AND (s.account_id=q.principal OR s.guest_id=q.principal))
         ORDER BY joined_at, generation LIMIT $1",
    )
    .bind(CAPACITY)
    .fetch_all(&mut *tx)
    .await?;
    let Some(own) = rows.iter().find(|row| row.0 == player.id) else {
        return Ok(Status::Idle);
    };
    if generation.is_some_and(|generation| generation != own.2) {
        return Err(Error::Conflict);
    }
    let generation = own.2;
    let now =
        sqlx::query_scalar::<_, i64>("SELECT (extract(epoch from clock_timestamp())*1000)::bigint")
            .fetch_one(&mut *tx)
            .await? as u64;
    let ids: Vec<_> = rows.iter().filter(|row| !row.1).map(|row| row.0).collect();
    let accounts = lock_accounts(tx, &ids).await?;
    let mut settings = Vec::with_capacity(rows.len());
    let mut tickets = Vec::with_capacity(rows.len());
    for (id, guest, token, text, joined, expiry) in rows {
        let config: TicketSettings = serde_json::from_str(&text).map_err(|_| Error::Unavailable)?;
        let peer = if guest {
            QueuePeer::Guest(*id.as_bytes())
        } else {
            QueuePeer::Account {
                rating: accounts.get(&id).ok_or(Error::Denied)?.1,
                eligibility: AccountEligibility {
                    authenticated: true,
                    verified: true,
                    agreed: true,
                    blocked: false,
                },
            }
        };
        let ticket = HumanTicket::new(
            TicketRef {
                id: TicketId(*token.as_bytes()),
                generation: 1,
            },
            peer,
            QueueSettings {
                variant: config.game.variant,
                time: LiveTimeControl::Preset(config.game.preset),
                ranked: config.game.ranked,
                connection_group: 0,
                wider_after_30s: config.max_gap,
            },
            joined as u64,
            expiry as u64,
        )
        .map_err(|_| Error::Unavailable)?;
        let seat = Seat { id, guest };
        settings.push((seat, config.game));
        tickets.push(ticket);
    }
    for (index, ticket) in tickets.iter().enumerate() {
        let Ok(Some(pair)) = find_human(&tickets, ticket.reference(), now) else {
            continue;
        };
        let opponent = tickets
            .iter()
            .position(|ticket| ticket.reference() == pair.opponent)
            .ok_or(Error::Unavailable)?;
        let [first, second] = [settings[index].0, settings[opponent].0];
        if ongoing(tx, first).await?.is_some() || ongoing(tx, second).await?.is_some() {
            continue;
        }
        // A limited pair must not hold up other eligible tickets.
        let mut attempt = sqlx::Acquire::begin(&mut *tx).await?;
        let game_id =
            match reserve(&mut attempt, [first, second], settings[index].1, None, true).await {
                Ok(game_id) => game_id,
                Err(Error::Conflict | Error::Denied) => {
                    attempt.rollback().await?;
                    continue;
                }
                Err(error) => return Err(error),
            };
        let changed = sqlx::query(
            "UPDATE chess.queue_tickets SET game_id=$1
            WHERE generation=ANY($2) AND game_id IS NULL AND expires_at>clock_timestamp()",
        )
        .bind(game_id)
        .bind(
            &[
                Uuid::from_bytes(pair.requester.id.0),
                Uuid::from_bytes(pair.opponent.id.0),
            ][..],
        )
        .execute(&mut *attempt)
        .await?;
        if changed.rows_affected() != 2 {
            attempt.rollback().await?;
            continue;
        }
        attempt.commit().await?;
        if first.id == player.id || second.id == player.id {
            return Ok(Status::Reserved { game_id });
        }
        // Commit one pair per tick to keep ingress and DB work bounded.
        break;
    }
    Ok(Status::Waiting { generation })
}

async fn reserve(
    tx: &mut PgConnection,
    mut seats: [Seat; 2],
    settings: Settings,
    index: Option<u16>,
    public: bool,
) -> Api<Uuid> {
    if random::<1>()?[0] % 2 == 1 {
        seats.swap(0, 1);
    }
    let mode = match (settings.ranked, public) {
        (false, _) => Mode::Casual,
        (true, true) => Mode::PublicRanked,
        (true, false) => Mode::FriendRanked,
    };
    let pair = Pair::admission(
        seats[0],
        seats[1],
        mode,
        settings.preset,
        settings.variant,
        index,
    );
    reserve_pair(tx, pair, seats.map(|seat| seat.guest), true).await
}
