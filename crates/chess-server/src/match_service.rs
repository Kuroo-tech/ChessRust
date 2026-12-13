use std::{
    collections::HashMap,
    sync::{Arc, Mutex, Weak},
    time::{Duration, Instant},
};

use chess_core::{Color, RealtimePreset, Variant};
use chess_store::receipt::{CommittedMove, Match, Mode, Participant, ParticipantKind};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use sha2::{Digest, Sha256};
use sqlx::{PgConnection, PgPool, Postgres, pool::PoolConnection};
use tokio::sync::{broadcast, mpsc, oneshot};
use uuid::Uuid;

use crate::{
    Api, Error,
    bot_pool::{Turn, metric},
    game_wire::{Ack, Disposition, Event, Fault, Payload},
    match_game::{self, Active, Applied, Input, Projection, RandomStart, Reservation},
    match_rating::{self, ReceiptSigner},
    protocol::{Action, GameCommand},
};

const MAX_ACTORS: usize = 256;
const MAX_REPLAY: i64 = 24;
const MAX_JOURNAL: i64 = 60_000;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pair {
    white: Uuid,
    black: Uuid,
    mode: Mode,
    preset: RealtimePreset,
    variant: Variant,
    chess960_index: Option<u16>,
}

type Events = broadcast::Sender<Arc<str>>;

struct Actor {
    ingress: Mutex<mpsc::Sender<Work>>,
    cancel: Mutex<Option<Arc<std::sync::atomic::AtomicBool>>>,
}

enum Work {
    Bot {
        _owner: Arc<Actor>,
        revision: i64,
        at: u64,
        decision: Option<chess_bot::BotGameDecision>,
    },
    Command {
        queued: Instant,
        account: Uuid,
        command: GameCommand,
        at: u64,
        reply: oneshot::Sender<Api<Reply>>,
    },
    Snapshot {
        account: Uuid,
        from: u32,
        reply: oneshot::Sender<Api<String>>,
    },
    Expire {
        recover: bool,
        at: u64,
        reply: oneshot::Sender<Api<()>>,
    },
}

struct Reply {
    frames: Vec<Arc<str>>,
    binding: Option<broadcast::Receiver<Arc<str>>>,
}

pub struct Service {
    pub(crate) pool: PgPool,
    origin: Instant,
    epoch: Uuid,
    signer: ReceiptSigner,
    actors: Mutex<HashMap<Uuid, Weak<Actor>>>,
    bots: crate::bot_pool::Pool,
    previous: Mutex<HashMap<Uuid, chess_bot::BotGameDecision>>,
    _guard: PoolConnection<Postgres>,
}

pub struct Outgoing {
    pub frames: Vec<Arc<str>>,
    pub game: Uuid,
    pub binding: Option<Subscription>,
}

pub struct Subscription {
    _actor: Arc<Actor>,
    pub receiver: broadcast::Receiver<Arc<str>>,
}

struct Checkpoint {
    active: Active,
    ready_expired: bool,
    revision: i64,
    seq: i64,
}

fn encode(value: &impl Serialize) -> Api<String> {
    serde_json::to_string(value).map_err(|_| Error::Unavailable)
}

fn decode<T: DeserializeOwned>(value: &str) -> Api<T> {
    serde_json::from_str(value).map_err(|_| Error::Unavailable)
}

pub(crate) fn random<const N: usize>() -> Api<[u8; N]> {
    let mut bytes = [0; N];
    getrandom::fill(&mut bytes).map_err(|_| Error::Unavailable)?;
    Ok(bytes)
}

pub(crate) fn new_id() -> Api<Uuid> {
    Ok(uuid::Builder::from_random_bytes(random()?).into_uuid())
}

fn control_id(value: RealtimePreset) -> &'static str {
    match value {
        RealtimePreset::Bullet1_0 => "bullet_1_0",
        RealtimePreset::Blitz3_0 => "blitz_3_0",
        RealtimePreset::Blitz3_2 => "blitz_3_2",
        RealtimePreset::Blitz5_0 => "blitz_5_0",
        RealtimePreset::Blitz5_3 => "blitz_5_3",
        RealtimePreset::Rapid10_0 => "rapid_10_0",
        RealtimePreset::Rapid10_5 => "rapid_10_5",
        RealtimePreset::Rapid15_10 => "rapid_15_10",
        RealtimePreset::Rapid30_0 => "rapid_30_0",
    }
}

#[derive(Clone, Copy)]
pub struct Seat {
    pub id: Uuid,
    pub guest: bool,
}

pub async fn reserve(pool: &PgPool, pair: Pair) -> Api<Uuid> {
    let mut tx = pool.begin().await?;
    crate::admission::lock(&mut tx).await?;
    for account in [pair.white, pair.black] {
        crate::admission::ensure_idle(
            &mut tx,
            Seat {
                id: account,
                guest: false,
            },
            true,
        )
        .await?;
    }
    let game = reserve_pair(&mut tx, pair, [false; 2], false).await?;
    tx.commit().await?;
    Ok(game)
}

impl Pair {
    pub fn admission(
        white: Seat,
        black: Seat,
        mode: Mode,
        preset: RealtimePreset,
        variant: Variant,
        chess960_index: Option<u16>,
    ) -> Self {
        Self {
            white: white.id,
            black: black.id,
            mode,
            preset,
            variant,
            chess960_index,
        }
    }
}

fn choose_start(variant: Variant, index: Option<u16>) -> Api<(Option<u16>, Option<RandomStart>)> {
    Ok(match (variant, index) {
        (Variant::Standard, None) => (None, None),
        (Variant::Standard, Some(_)) => return Err(Error::Invalid),
        (Variant::Chess960, Some(index)) => (Some(index), None),
        (Variant::Chess960, None) => {
            // Rejection sampling records the selected word along with the
            // independent start identity and reconstructs the typed start pin.
            let seed = u64::from_le_bytes(random()?);
            let mut word = 0;
            let start = chess_core::Chess960Start::random(seed, || {
                word = random().map(u32::from_le_bytes).unwrap_or(0);
                word
            })
            .map_err(|_| Error::Unavailable)?;
            (
                Some(start.index().get()),
                Some(RandomStart {
                    seed,
                    accepted_word: word,
                }),
            )
        }
    })
}

pub async fn reserve_pair(
    tx: &mut PgConnection,
    pair: Pair,
    guests: [bool; 2],
    bounded_ready: bool,
) -> Api<Uuid> {
    let ranked = matches!(pair.mode, Mode::PublicRanked | Mode::FriendRanked);
    if pair.white == pair.black
        || !(ranked || bounded_ready && pair.mode == Mode::Casual)
        || ranked && guests.contains(&true)
    {
        return Err(Error::Invalid);
    }
    let game = new_id()?;
    let (index, random_start) = choose_start(pair.variant, pair.chess960_index)?;
    let ids = [pair.white, pair.black];

    let account_ids: Vec<_> = ids
        .into_iter()
        .zip(guests)
        .filter_map(|(id, guest)| (!guest).then_some(id))
        .collect();
    let ratings = match_rating::lock_accounts(tx, &account_ids).await?;
    let restricted: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM chess.play_restrictions WHERE account_id=ANY($1)
            AND ends_at>clock_timestamp())",
    )
    .bind(&account_ids)
    .fetch_one(&mut *tx)
    .await?;
    if restricted {
        return Err(Error::Denied);
    }
    let participants = [0, 1].map(|index| Participant {
        id: ids[index].to_string(),
        kind: if guests[index] {
            ParticipantKind::Guest
        } else {
            ParticipantKind::Human
        },
        handle: ratings
            .get(&ids[index])
            .map_or_else(|| "Guest".into(), |row| row.0.clone()),
    });
    let [white, black] = participants;
    let accounts = if ranked {
        ids.map(|id| ratings.get(&id).map(|row| row.1))
    } else {
        [None; 2]
    };
    let (initial, mode, policy_version) = if ranked {
        let terms = match_game::terms(game, pair.mode, pair.preset, index, random_start.as_ref())?;
        let previous: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM chess.matches m
             JOIN chess.match_accounts w ON w.game_id=m.id AND w.account_id=$1
             JOIN chess.match_accounts b ON b.game_id=m.id AND b.account_id=$2
             WHERE m.mode IN ('public_ranked', 'friend_ranked', 'friend_correspondence_ranked')
               AND m.created_at > now() - interval '24 hours'
               AND (m.closed_at IS NULL OR EXISTS (
                   SELECT 1 FROM chess.final_receipts r WHERE r.game_id=m.id))",
        )
        .bind(pair.white)
        .bind(pair.black)
        .fetch_one(&mut *tx)
        .await?;
        let limits: (i32, i32) = sqlx::query_as(
            "SELECT human_pair_limit, bot_anchor_limit FROM chess.match_admission_policy WHERE singleton"
        ).fetch_one(&mut *tx).await?;
        let snapshot = match_game::admit(
            terms,
            accounts,
            None,
            u16::try_from(previous).unwrap_or(u16::MAX),
            chess_core::OpponentLimits {
                human_pair: u16::try_from(limits.0).map_err(|_| Error::Unavailable)?,
                bot_anchor: u16::try_from(limits.1).map_err(|_| Error::Unavailable)?,
            },
        )?;
        let mut locks = chess_core::RankedLocks::default();
        locks.reserve(snapshot).map_err(|_| Error::Invalid)?;
        let initial = locks
            .start_game(terms.game_id(), chess_core::MonotonicMs(0))
            .map_err(|_| Error::Unavailable)?;
        let mode = if pair.mode == Mode::PublicRanked {
            "public_ranked"
        } else {
            "friend_ranked"
        };
        (initial, mode, format!("rating-v{}", terms.policy_version()))
    } else {
        (
            match_game::casual_game(game, pair.preset, index, random_start.as_ref(), 0)?,
            "casual",
            "casual-v1".into(),
        )
    };
    let reservation = Reservation {
        settings: Match {
            variant: pair.variant,
            start_fen: initial.position().to_string(),
            chess960_index: index,
            mode: pair.mode,
            time_control_id: control_id(pair.preset).into(),
            policy_version,
            white,
            black,
        },
        preset: pair.preset,
        random_start,
        accounts,
        anchor: None,
    };
    persist(
        tx,
        game,
        mode,
        &reservation,
        &account_ids,
        &ids.into_iter()
            .zip(guests)
            .filter_map(|(id, g)| g.then_some(id))
            .collect::<Vec<_>>(),
        bounded_ready,
    )
    .await
}

async fn persist(
    tx: &mut PgConnection,
    game: Uuid,
    mode: &str,
    reservation: &Reservation,
    account_ids: &[Uuid],
    guest_ids: &[Uuid],
    bounded_ready: bool,
) -> Api<Uuid> {
    let mut projection = Projection::waiting();
    projection.ready = [
        reservation.settings.white.kind == ParticipantKind::Bot,
        reservation.settings.black.kind == ParticipantKind::Bot,
    ];
    sqlx::query("INSERT INTO chess.matches (id, mode) VALUES ($1, $2)")
        .bind(game)
        .bind(mode)
        .execute(&mut *tx)
        .await?;
    sqlx::query(
        "INSERT INTO chess.match_accounts SELECT $1, id FROM unnest($2::uuid[]) AS id ORDER BY id",
    )
    .bind(game)
    .bind(account_ids)
    .execute(&mut *tx)
    .await?;
    if mode != "casual" {
        sqlx::query("INSERT INTO chess.active_ranked_locks (game_id, account_id)
                     SELECT game_id, account_id FROM chess.match_accounts WHERE game_id=$1 ORDER BY account_id")
            .bind(game).execute(&mut *tx).await?;
    }
    if !guest_ids.is_empty() {
        sqlx::query("INSERT INTO chess.match_guests SELECT $1, id FROM unnest($2::uuid[]) AS id")
            .bind(game)
            .bind(guest_ids)
            .execute(&mut *tx)
            .await?;
    }
    sqlx::query("INSERT INTO chess.live_matches (game_id, reservation, projection, ready_until)
        VALUES ($1, $2::jsonb, $3::jsonb, CASE WHEN $4 THEN clock_timestamp()+interval '30 seconds' END)")
        .bind(game).bind(encode(reservation)?).bind(encode(&projection)?).bind(bounded_ready)
        .execute(&mut *tx).await?;
    Ok(game)
}

impl Service {
    pub async fn reserve_bot(
        &self,
        tx: &mut PgConnection,
        selected: chess_bot::AiMatch,
        variant: Variant,
        preset: RealtimePreset,
        handle: &str,
        account: chess_core::AccountRating,
    ) -> Api<Uuid> {
        let anchor = selected.anchor.ok_or(Error::Denied)?;
        let pin = match_game::AnchorPin::pin(anchor, variant, preset)?;
        let human = Uuid::from_bytes(account.id().0);
        let bot = Uuid::from_bytes(anchor.id().0);
        let profile = chess_core::universe::BotProfile::by_id(anchor.id()).ok_or(Error::Denied)?;
        let active: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM chess.matches WHERE mode='ai_ranked' AND closed_at IS NULL",
        )
        .fetch_one(&mut *tx)
        .await?;
        if active >= self.bots.capacity() || !self.bots.available() {
            return Err(Error::Limited);
        }
        let limit: i32 = sqlx::query_scalar(
            "SELECT bot_anchor_limit FROM chess.match_admission_policy WHERE singleton",
        )
        .fetch_one(&mut *tx)
        .await?;
        let previous:i64=sqlx::query_scalar("SELECT count(*) FROM chess.matches m JOIN chess.match_accounts a ON m.id=a.game_id
            JOIN chess.live_matches l ON l.game_id=m.id JOIN chess.final_receipts r ON r.game_id=m.id
            WHERE a.account_id=$1 AND m.mode='ai_ranked' AND m.created_at>now()-interval '24 hours'
            AND l.reservation->'anchor'->'id'=$2::jsonb->'id' AND l.reservation->'anchor'->'qualification'=$2::jsonb->'qualification'
            AND r.receipt::jsonb->>'rating_status'='rated'")
            .bind(human).bind(encode(&pin)?).fetch_one(&mut *tx).await?;
        let game = new_id()?;
        let (index, random_start) = choose_start(variant, None)?;
        let terms = match_game::terms(game, Mode::AiRanked, preset, index, random_start.as_ref())?;
        let mut seats = [
            Participant {
                id: human.to_string(),
                kind: ParticipantKind::Human,
                handle: handle.into(),
            },
            Participant {
                id: bot.to_string(),
                kind: ParticipantKind::Bot,
                handle: profile.handle.into(),
            },
        ];
        let mut accounts = [Some(account), None];
        if selected.human_color == Color::Black {
            seats.swap(0, 1);
            accounts.swap(0, 1);
        }
        let snapshot = match_game::admit(
            terms,
            accounts,
            Some(anchor),
            u16::try_from(previous).unwrap_or(u16::MAX),
            chess_core::OpponentLimits {
                bot_anchor: u16::try_from(limit).map_err(|_| Error::Unavailable)?,
                ..Default::default()
            },
        )?;
        let mut locks = chess_core::RankedLocks::default();
        locks.reserve(snapshot).map_err(|_| Error::Invalid)?;
        let initial = locks
            .start_game(terms.game_id(), chess_core::MonotonicMs(0))
            .map_err(|_| Error::Unavailable)?;
        let [white, black] = seats;
        let reservation = Reservation {
            settings: Match {
                variant,
                start_fen: initial.position().to_string(),
                chess960_index: index,
                mode: Mode::AiRanked,
                time_control_id: control_id(preset).into(),
                policy_version: format!("rating-v{}", terms.policy_version()),
                white,
                black,
            },
            preset,
            random_start,
            accounts,
            anchor: Some(pin),
        };
        persist(tx, game, "ai_ranked", &reservation, &[human], &[], true).await
    }

    pub async fn open(pool: PgPool, signer: ReceiptSigner) -> Api<Arc<Self>> {
        #[cfg(feature="fixture-anchors")]
        if !sqlx::query_scalar::<_,bool>("SELECT current_user='task24_writer' AND current_database()='task22' AND inet_server_addr()=inet '127.0.0.1'").fetch_one(&pool).await?{
            return Err(Error::Denied);
        }
        let mut guard = pool.acquire().await?;
        guard.close_on_drop();
        let exclusive: bool = sqlx::query_scalar("SELECT pg_try_advisory_lock(137814, 23)")
            .fetch_one(&mut *guard)
            .await?;
        if !exclusive {
            return Err(Error::Conflict);
        }
        let epoch = new_id()?;
        sqlx::query("UPDATE chess.service_epoch SET epoch=$1 WHERE singleton")
            .bind(epoch)
            .execute(&mut *guard)
            .await?;
        let service = Arc::new(Self {
            pool,
            origin: Instant::now(),
            epoch,
            signer,
            actors: Mutex::default(),
            bots: crate::bot_pool::Pool::new(),
            previous: Mutex::default(),
            _guard: guard,
        });
        loop {
            let active: Vec<Uuid> = sqlx::query_scalar(
                "SELECT game_id FROM chess.live_matches WHERE due_ms IS NOT NULL ORDER BY game_id LIMIT 32",
            ).fetch_all(&service.pool).await?;
            if active.is_empty() {
                break;
            }
            for game in active {
                service.expire(game, true).await?;
            }
        }
        Ok(service)
    }

    pub fn key_id(&self) -> &str {
        self.signer.key_id()
    }

    pub async fn ready(&self) -> Api<()> {
        let mut transaction = self.pool.begin().await?;
        self.fenced(&mut transaction).await
    }

    pub fn now(&self) -> u64 {
        u64::try_from(self.origin.elapsed().as_millis()).unwrap_or(u64::MAX)
    }

    fn actor(self: &Arc<Self>, game: Uuid) -> Api<Arc<Actor>> {
        let mut actors = self.actors.lock().map_err(|_| Error::Unavailable)?;
        if let Some(actor) = actors.get(&game).and_then(Weak::upgrade) {
            return Ok(actor);
        }
        actors.retain(|_, handle| handle.strong_count() > 0);
        if actors.len() >= MAX_ACTORS {
            return Err(Error::Limited);
        }
        let (ingress, mut work) = mpsc::channel(24);
        let actor = Arc::new(Actor {
            ingress: Mutex::new(ingress),
            cancel: Mutex::default(),
        });
        let handle = Arc::downgrade(&actor);
        let service = Arc::downgrade(self);
        tokio::spawn(async move {
            let events = broadcast::channel(32).0;
            while let Some(message) = work.recv().await {
                let Some(service) = service.upgrade() else {
                    break;
                };
                match message {
                    Work::Bot {
                        revision,
                        at,
                        decision,
                        ..
                    } => {
                        if service
                            .commit_bot(game, revision, at, decision, &events)
                            .await
                            .is_err()
                        {
                            for _ in 0..3 {
                                tokio::time::sleep(Duration::from_millis(100)).await;
                                if service
                                    .commit_bot(game, revision, at, None, &events)
                                    .await
                                    .is_ok()
                                {
                                    break;
                                }
                            }
                        }
                    }
                    Work::Command {
                        queued,
                        account,
                        command,
                        at,
                        reply,
                    } => {
                        if matches!(command.action, Action::Move(_)) {
                            metric("queue_us", queued.elapsed().as_micros());
                        }
                        let Some(actor) = handle.upgrade() else {
                            continue;
                        };
                        let _ = reply.send(
                            service
                                .apply_command(account, command, at, &events, actor)
                                .await,
                        );
                    }
                    Work::Snapshot {
                        account,
                        from,
                        reply,
                    } => {
                        let _ = reply.send(service.snapshot_at(account, game, from).await);
                    }
                    Work::Expire { recover, at, reply } => {
                        let _ = reply.send(service.expire_at(game, recover, at, &events).await);
                    }
                }
            }
        });
        actors.insert(game, Arc::downgrade(&actor));
        Ok(actor)
    }

    fn admit(&self, actor: &Actor, message: impl FnOnce(u64) -> Work) -> Api<()> {
        // Timestamp at authenticated admission, under the same short lock
        // that inserts the command or timer into the bounded FIFO mailbox.
        let ingress = actor.ingress.lock().map_err(|_| Error::Unavailable)?;
        ingress
            .try_send(message(self.now()))
            .map_err(|_| Error::Limited)
    }

    pub async fn dispatch(self: &Arc<Self>, account: Uuid, command: GameCommand) -> Api<Outgoing> {
        let began = Instant::now();
        let is_move = matches!(command.action, Action::Move(_));
        let game = command.game;
        let actor = self.actor(game)?;
        let (reply, receive) = oneshot::channel();
        self.admit(&actor, |at| Work::Command {
            queued: Instant::now(),
            account,
            command,
            at,
            reply,
        })?;
        let output = receive.await.map_err(|_| Error::Unavailable)??;
        if is_move {
            metric("ingress_ack_us", began.elapsed().as_micros());
        }
        let binding = output.binding.map(|receiver| Subscription {
            _actor: actor,
            receiver,
        });
        Ok(Outgoing {
            frames: output.frames,
            game,
            binding,
        })
    }

    pub async fn snapshot(self: &Arc<Self>, account: Uuid, game: Uuid, from: u32) -> Api<String> {
        let actor = self.actor(game)?;
        let (reply, receive) = oneshot::channel();
        self.admit(&actor, |_| Work::Snapshot {
            account,
            from,
            reply,
        })?;
        receive.await.map_err(|_| Error::Unavailable)?
    }

    async fn expire(self: &Arc<Self>, game: Uuid, recover: bool) -> Api<()> {
        let actor = self.actor(game)?;
        let (reply, receive) = oneshot::channel();
        self.admit(&actor, |at| Work::Expire { recover, at, reply })?;
        receive.await.map_err(|_| Error::Unavailable)?
    }

    pub(crate) async fn fenced(&self, tx: &mut PgConnection) -> Api<()> {
        let epoch: Option<Uuid> =
            sqlx::query_scalar("SELECT epoch FROM chess.service_epoch WHERE singleton FOR SHARE")
                .fetch_one(tx)
                .await?;
        if epoch != Some(self.epoch) {
            return Err(Error::Unavailable);
        }
        Ok(())
    }

    pub async fn watch(self: Arc<Self>) {
        let mut timer = tokio::time::interval(Duration::from_millis(100));
        timer.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        loop {
            let scheduled = timer.tick().await;
            metric("loop_lag_us", scheduled.elapsed().as_micros());
            let due: Result<Vec<Uuid>, _> = sqlx::query_scalar(
                "SELECT game_id FROM chess.live_matches WHERE due_ms <= $1 OR ready_until <= clock_timestamp() ORDER BY due_ms NULLS FIRST LIMIT 32",
            ).bind(self.now() as i64).fetch_all(&self.pool).await;
            if let Ok(due) = due {
                for id in due {
                    let _ = self.expire(id, false).await;
                }
            }
        }
    }

    async fn expire_at(&self, game: Uuid, recover: bool, now: u64, events_tx: &Events) -> Api<()> {
        let mut tx = self.pool.begin().await?;
        self.fenced(&mut tx).await?;
        let mut state = Checkpoint::load(&mut tx, game).await?;
        if state.ready_expired && !recover {
            let frames = self.expire_reservation(&mut tx, game, &mut state).await?;
            tx.commit().await?;
            for frame in frames {
                let _ = events_tx.send(frame);
            }
            return Ok(());
        }
        let Some(due) = state.active.due() else {
            return Ok(());
        };
        if !recover && now < due {
            return Ok(());
        }
        let (input, events) = if recover {
            sqlx::query("INSERT INTO chess.match_incidents (game_id, reason) VALUES ($1, 'clock_continuity_lost')")
                .bind(game).execute(&mut *tx).await?;
            state.active.recover(state.revision + 1)?
        } else {
            metric("overshoot_ms", u128::from(now - due));
            state.flag(now)?
        };
        let frames = state
            .save(&mut tx, game, Some(&input), events, &self.signer)
            .await?;
        tx.commit().await?;
        if let Ok(mut history) = self.previous.lock() {
            history.remove(&game);
        }
        for frame in frames {
            let _ = events_tx.send(frame);
        }
        Ok(())
    }

    async fn expire_reservation(
        &self,
        tx: &mut PgConnection,
        game: Uuid,
        state: &mut Checkpoint,
    ) -> Api<Vec<Arc<str>>> {
        let ready = state.active.projection.ready;
        let events = state.active.abort_waiting()?;
        sqlx::query("INSERT INTO chess.match_incidents (game_id, reason) VALUES ($1, 'reservation_expired')")
            .bind(game).execute(&mut *tx).await?;
        let requeue: Option<Uuid> = if ready == [true, false] {
            state.active.reservation.settings.white.id.parse().ok()
        } else if ready == [false, true] {
            state.active.reservation.settings.black.id.parse().ok()
        } else {
            None
        };
        sqlx::query(
            "DELETE FROM chess.queue_tickets WHERE game_id=$1
                     AND ($2::uuid IS NULL OR principal<>$2 OR expires_at <= clock_timestamp())",
        )
        .bind(game)
        .bind(requeue)
        .execute(&mut *tx)
        .await?;
        sqlx::query("UPDATE chess.queue_tickets SET game_id=NULL, generation=$2 WHERE game_id=$1")
            .bind(game)
            .bind(new_id()?)
            .execute(&mut *tx)
            .await?;
        state.save(tx, game, None, events, &self.signer).await
    }

    async fn snapshot_at(&self, account: Uuid, game: Uuid, from: u32) -> Api<String> {
        let mut tx = self.pool.begin().await?;
        self.fenced(&mut tx).await?;
        check_member(&mut tx, account, game).await?;
        let state = Checkpoint::load(&mut tx, game).await?;
        state.active.member(account)?;
        let moves = read_moves(&mut tx, game, i64::from(from), Active::PAGE).await?;
        let payload = state.active.snapshot(from, moves, self.now())?;
        encode(&Event::new(game, state.revision, state.seq, payload))
    }

    fn schedule_bot(self: &Arc<Self>, actor: Arc<Actor>, state: Checkpoint) {
        let active = state.active;
        let Ok(mut running) = actor.cancel.lock() else {
            return;
        };
        if let Some(old) = running.take() {
            old.store(true, std::sync::atomic::Ordering::Release);
        }
        if active.projection.terminal.is_some()
            && let Ok(mut history) = self.previous.lock()
        {
            history.remove(&Uuid::from_u128(active.game.id().0));
        }
        if active.projection.terminal.is_some()
            || active.projection.started_ms.is_none()
            || active.bot != Some(active.game.position().side_to_move())
        {
            return;
        }
        let Some(pin) = active.reservation.anchor else {
            return;
        };
        let cancel = Arc::new(std::sync::atomic::AtomicBool::new(false));
        *running = Some(cancel.clone());
        drop(running);
        let service = self.clone();
        let turn = Turn {
            previous: self
                .previous
                .lock()
                .ok()
                .and_then(|mut history| history.remove(&Uuid::from_u128(active.game.id().0))),
            game: active.game,
            anchor: pin.domain(),
            preset: active.reservation.preset,
        };
        tokio::spawn(async move {
            let decision = service.bots.run(turn, service.origin, cancel.clone()).await;
            if cancel.load(std::sync::atomic::Ordering::Acquire) && decision.is_some() {
                return;
            }
            let sender = actor.ingress.lock().ok().map(|sender| sender.clone());
            if let Some(sender) = sender
                && let Ok(slot) = sender.reserve().await
                && let Ok(_guard) = actor.ingress.lock()
            {
                slot.send(Work::Bot {
                    _owner: actor.clone(),
                    revision: state.revision,
                    at: service.now(),
                    decision,
                });
                // Retain the actor until the FIFO has consumed this result.
                drop(_guard);
            }
        });
    }

    async fn commit_bot(
        &self,
        game: Uuid,
        revision: i64,
        at: u64,
        decision: Option<chess_bot::BotGameDecision>,
        events: &Events,
    ) -> Api<()> {
        let mut tx = self.pool.begin().await?;
        self.fenced(&mut tx).await?;
        let mut state = Checkpoint::load(&mut tx, game).await?;
        if state.revision != revision || state.active.projection.terminal.is_some() {
            return Ok(());
        }
        let active = &mut state.active;
        let side = active.game.position().side_to_move();
        if active.bot != Some(side) {
            return Err(Error::Denied);
        }
        let (input, payloads) = if let Some(due) = active.due()
            && at >= due
        {
            metric("overshoot_ms", (at - due).into());
            state.flag(at)?
        } else if let Some(command) =
            decision.and_then(|d| d.command(&active.game, chess_core::MonotonicMs(at)))
        {
            let position = active.game.position();
            let action = match command.action {
                chess_core::Action::Play { mv, .. } => Applied::Move {
                    uci: position.uci(mv).map_err(|_| Error::Invalid)?,
                },
                chess_core::Action::Resign { .. } => Applied::Resign,
                chess_core::Action::AcceptDraw { .. } => Applied::Accept,
                chess_core::Action::ClaimDraw { claim, proposed } => Applied::Claim {
                    claim,
                    proposed: proposed
                        .map(|mv| position.uci(mv))
                        .transpose()
                        .map_err(|_| Error::Invalid)?,
                },
                _ => return Err(Error::Invalid),
            };
            let input = Input {
                side: side.into(),
                at,
                action,
            };
            let payloads = active.apply(&input, revision + 1)?;
            (input, payloads)
        } else {
            active.recover(revision + 1)?
        };
        let frames = state
            .save(&mut tx, game, Some(&input), payloads, &self.signer)
            .await?;
        tx.commit().await?;
        if state.active.projection.terminal.is_none()
            && let Some(decision) = decision
            && let Ok(mut history) = self.previous.lock()
        {
            history.insert(game, decision);
        }
        for frame in frames {
            let _ = events.send(frame);
        }
        Ok(())
    }

    async fn apply_command(
        self: &Arc<Self>,
        account: Uuid,
        command: GameCommand,
        received: u64,
        events_tx: &Events,
        actor: Arc<Actor>,
    ) -> Api<Reply> {
        let began = Instant::now();
        let is_move = matches!(command.action, Action::Move(_));
        let game = command.game;
        let mut tx = self.pool.begin().await?;
        self.fenced(&mut tx).await?;
        check_member(&mut tx, account, game).await?;
        let mut state = Checkpoint::load(&mut tx, game).await?;
        let side = state.active.member(account)?;
        if state.ready_expired {
            let frames = self.expire_reservation(&mut tx, game, &mut state).await?;
            tx.commit().await?;
            for frame in frames {
                let _ = events_tx.send(frame);
            }
            return Err(Error::Conflict);
        }
        let mut frames = Vec::new();
        let mut binding = None;
        if let Action::Sync(last_seq) = command.action {
            let last_seq = last_seq as i64;
            if !matches!(state.seq.checked_sub(last_seq), Some(gap) if (1..=MAX_REPLAY).contains(&gap))
                || last_seq == 0
            {
                let moves = read_moves(&mut tx, game, 0, Active::PAGE).await?;
                frames.push(state.frame(game, state.active.snapshot(0, moves, self.now())?)?);
            } else {
                let replay: Vec<String> = sqlx::query_scalar(
                    "SELECT event::text FROM chess.game_events WHERE game_id=$1 AND seq>$2 ORDER BY seq LIMIT $3",
                ).bind(game).bind(last_seq).bind(MAX_REPLAY).fetch_all(&mut *tx).await?;
                frames.extend(replay.into_iter().map(Arc::from));
            }
            frames.push(state.ack(game, command.id, Disposition::Applied)?);
            binding = Some(events_tx.subscribe());
            return Ok(Reply { frames, binding });
        }
        let encoded = encode(&(account, command.revision, &command.action))?;
        let hash = Sha256::digest(encoded.as_bytes());
        let receipt: Option<(i64, i64, Vec<u8>)> = sqlx::query_as(
            "SELECT c.seq, e.revision, c.request_hash FROM chess.command_receipts c
             JOIN chess.game_events e USING (game_id, seq) WHERE c.game_id=$1 AND c.command_id=$2",
        )
        .bind(game)
        .bind(&command.id)
        .fetch_optional(&mut *tx)
        .await?;
        if let Some((seq, revision, original_hash)) = receipt {
            if original_hash.as_slice() != &hash[..] {
                return Err(Error::Conflict);
            }
            frames.push(
                encode(&Event::new(
                    game,
                    revision,
                    seq,
                    Payload::Ack(Ack {
                        command_id: command.id,
                        disposition: Disposition::Duplicate,
                        committed_seq: seq,
                    }),
                ))?
                .into(),
            );
        } else if state.revision != command.revision {
            frames.push(state.ack(game, command.id, Disposition::ResyncRequired)?);
        } else {
            let (input, events) = if state.active.due().is_some_and(|due| received >= due) {
                let (input, events) = state.flag(received)?;
                (Some(input), events)
            } else {
                match command.action {
                    Action::Ready => (None, state.active.ready(side, received)?),
                    Action::Abort => (None, state.active.abort_waiting()?),
                    other => {
                        let input = state.active.input(side, received, &other)?;
                        let events = state.active.apply(&input, state.revision + 1)?;
                        (Some(input), events)
                    }
                }
            };
            let committed = state
                .save(&mut tx, game, input.as_ref(), events, &self.signer)
                .await?;
            sqlx::query(
                "INSERT INTO chess.command_receipts (game_id, command_id, seq, request_hash)
                         VALUES ($1, $2, $3, $4)",
            )
            .bind(game)
            .bind(&command.id)
            .bind(state.seq)
            .bind(&hash[..])
            .execute(&mut *tx)
            .await?;
            let commit = Instant::now();
            tx.commit().await?;
            if is_move {
                metric("db_commit_us", commit.elapsed().as_micros());
                metric("actor_commit_us", began.elapsed().as_micros());
            }
            if is_move {
                metric("actor_ack_us", began.elapsed().as_micros());
            }
            if state.active.bot.is_some() {
                let ack = state.ack(game, command.id, Disposition::Applied)?;
                self.schedule_bot(actor, state);
                for frame in committed {
                    let _ = events_tx.send(frame.clone());
                    frames.push(frame);
                }
                frames.push(ack);
                return Ok(Reply { frames, binding });
            }
            for frame in committed {
                let _ = events_tx.send(frame.clone());
                frames.push(frame);
            }
            frames.push(state.ack(game, command.id, Disposition::Applied)?);
        }
        Ok(Reply { frames, binding })
    }
}

async fn check_member(tx: &mut PgConnection, account: Uuid, game: Uuid) -> Api<()> {
    let member: bool = sqlx::query_scalar(
        "SELECT EXISTS (
            SELECT 1 FROM chess.match_accounts m JOIN chess.accounts a ON a.id=m.account_id
            WHERE m.game_id=$1 AND m.account_id=$2 AND a.deleted_at IS NULL
            UNION ALL SELECT 1 FROM chess.match_guests WHERE game_id=$1 AND guest_id=$2
        )",
    )
    .bind(game)
    .bind(account)
    .fetch_one(tx)
    .await?;
    member.then_some(()).ok_or(Error::Missing)
}

impl Checkpoint {
    async fn load(tx: &mut PgConnection, game: Uuid) -> Api<Self> {
        let (revision, seq, reservation, projection, ready_expired): (i64, i64, String, String, bool) = sqlx::query_as(
            "WITH locked AS MATERIALIZED (
                SELECT m.revision, l.last_seq, l.reservation::text, l.projection::text, l.ready_until
                FROM chess.matches m JOIN chess.live_matches l ON m.id=l.game_id WHERE m.id=$1 FOR UPDATE OF m
             )
             SELECT revision, last_seq, reservation, projection, COALESCE(ready_until<=clock_timestamp(),false)
             FROM locked",
        ).bind(game).fetch_optional(&mut *tx).await?.ok_or(Error::Missing)?;
        let inputs: Vec<String> = sqlx::query_scalar(
            "SELECT input::text FROM chess.move_inputs WHERE game_id=$1 ORDER BY seq LIMIT $2",
        )
        .bind(game)
        .bind(MAX_JOURNAL + 1)
        .fetch_all(tx)
        .await?;
        if inputs.len() > MAX_JOURNAL as usize {
            return Err(Error::Unavailable);
        }
        let inputs = inputs
            .iter()
            .map(|input| decode(input))
            .collect::<Api<_>>()?;
        let active = Active::load(game, decode(&reservation)?, decode(&projection)?, inputs)?;
        Ok(Self {
            active,
            revision,
            ready_expired,
            seq,
        })
    }

    fn frame(&self, game: Uuid, payload: Payload) -> Api<Arc<str>> {
        Ok(encode(&Event::new(game, self.revision, self.seq, payload))?.into())
    }

    fn ack(&self, game: Uuid, id: String, disposition: Disposition) -> Api<Arc<str>> {
        self.frame(
            game,
            Payload::Ack(Ack {
                command_id: id,
                disposition,
                committed_seq: self.seq,
            }),
        )
    }

    fn flag(&mut self, now: u64) -> Api<(Input, Vec<Payload>)> {
        let input = Input {
            at: now,
            side: Color::White.into(),
            action: Applied::Flag,
        };
        let frames = self.active.apply(&input, self.revision + 1)?;
        Ok((input, frames))
    }

    async fn save(
        &mut self,
        tx: &mut PgConnection,
        game: Uuid,
        input: Option<&Input>,
        events: Vec<Payload>,
        signer: &ReceiptSigner,
    ) -> Api<Vec<Arc<str>>> {
        let previous = self.revision;
        self.revision += 1;
        let terminal = self.active.projection.terminal.is_some();
        let updated = sqlx::query(
            "UPDATE chess.matches SET revision=$3, closed_at=CASE WHEN $4 THEN now() ELSE NULL END
             WHERE id=$1 AND revision=$2 AND closed_at IS NULL",
        )
        .bind(game)
        .bind(previous)
        .bind(self.revision)
        .bind(terminal)
        .execute(&mut *tx)
        .await?;
        if updated.rows_affected() != 1 {
            return Err(Error::Conflict);
        }
        let mut frames = Vec::with_capacity(events.len());
        for event in events {
            self.seq += 1;
            let frame = self.frame(game, event)?;
            sqlx::query("INSERT INTO chess.game_events (game_id, seq, revision, event) VALUES ($1, $2, $3, $4::jsonb)")
                .bind(game).bind(self.seq).bind(self.revision).bind(&*frame).execute(&mut *tx).await?;
            frames.push(frame);
        }
        if let Some(input) = input {
            sqlx::query(
                "INSERT INTO chess.move_inputs (game_id, seq, input) VALUES ($1, $2, $3::jsonb)",
            )
            .bind(game)
            .bind(self.seq)
            .bind(encode(input)?)
            .execute(&mut *tx)
            .await?;
        }
        sqlx::query(
            "UPDATE chess.live_matches SET projection=$2::jsonb, last_seq=$3, due_ms=$4,
            ready_until=CASE WHEN $5 THEN NULL ELSE ready_until END WHERE game_id=$1",
        )
        .bind(game)
        .bind(encode(&self.active.projection)?)
        .bind(self.seq)
        .bind(self.active.due().map(|value| value as i64))
        .bind(terminal || self.active.projection.started_ms.is_some())
        .execute(&mut *tx)
        .await?;
        if terminal {
            let moves = read_moves(tx, game, 0, MAX_JOURNAL).await?;
            self.active.finalize(tx, signer, moves).await?;
            if let Some(account) =
                input.and_then(|input| self.active.early_resigning_account(input))
            {
                sqlx::query(
                    "INSERT INTO chess.match_fairness_flags (game_id, account_id, reason)
                    VALUES ($1, $2, 'early_resign')",
                )
                .bind(game)
                .bind(account)
                .execute(&mut *tx)
                .await?;
            }
            sqlx::query("DELETE FROM chess.active_ranked_locks WHERE game_id=$1")
                .bind(game)
                .execute(tx)
                .await?;
        }
        Ok(frames)
    }
}

async fn read_moves(
    tx: &mut PgConnection,
    id: Uuid,
    from: i64,
    limit: i64,
) -> Api<Vec<CommittedMove>> {
    let events: Vec<String> = sqlx::query_scalar(
        "SELECT (event->'payload')::text FROM chess.game_events WHERE game_id=$1
         AND event->>'kind'='move' AND (event->'payload'->>'ply')::bigint > $2 ORDER BY seq LIMIT $3",
    ).bind(id).bind(from).bind(limit).fetch_all(tx).await?;
    events.iter().map(|event| decode(event)).collect()
}

pub fn fault(game: Uuid, id: String, error: Error) -> Api<String> {
    let (code, message, retryable) = match error {
        Error::Invalid => (
            "invalid_command",
            "The action is invalid in this position.",
            false,
        ),
        Error::Denied | Error::Missing | Error::Unauthorized => {
            ("unavailable_game", "The game is unavailable.", false)
        }
        Error::Conflict => (
            "command_conflict",
            "The action conflicts with committed game state.",
            false,
        ),
        Error::Limited | Error::Unavailable => (
            "service_unavailable",
            "Retry the same command after resynchronizing.",
            true,
        ),
    };
    encode(&Event::new(
        game,
        0,
        0,
        Payload::Error(Fault {
            command_id: Some(id),
            code: code.into(),
            retryable,
            message: message.into(),
        }),
    ))
}
