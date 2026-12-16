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
    game_wire::{Ack, Disposition, Event, Fault, Payload},
    match_game::{self, Active, Applied, Input, Projection, RandomStart, Reservation},
    match_rating::{self, ReceiptSigner},
    new_id,
    protocol::{Action, GameCommand},
    random,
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
}

enum Work {
    Command {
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
    pool: PgPool,
    origin: Instant,
    epoch: Uuid,
    signer: ReceiptSigner,
    #[cfg(feature = "lobby-timing")]
    wake_lag_us: std::sync::atomic::AtomicU64,
    admission: tokio::sync::Semaphore,
    actors: Mutex<HashMap<Uuid, Weak<Actor>>>,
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
    revision: i64,
    seq: i64,
}

fn encode(value: &impl Serialize) -> Api<String> {
    serde_json::to_string(value).map_err(|_| Error::Unavailable)
}

fn decode<T: DeserializeOwned>(value: &str) -> Api<T> {
    serde_json::from_str(value).map_err(|_| Error::Unavailable)
}

pub mod lobby;

pub async fn reserve(pool: &PgPool, pair: Pair) -> Api<Uuid> {
    if pair.mode == Mode::Casual {
        return Err(Error::Invalid);
    }
    let mut tx = pool.begin().await?;
    lobby::serialize(&mut tx).await?;
    let queued: bool =
        sqlx::query_scalar("SELECT EXISTS(SELECT FROM chess.tickets WHERE principal IN ($1,$2))")
            .bind(pair.white)
            .bind(pair.black)
            .fetch_one(&mut *tx)
            .await?;
    if queued {
        return Err(Error::Conflict);
    }
    let id = reserve_in(&mut tx, pair, None).await?;
    tx.commit().await?;
    Ok(id)
}

async fn reserve_in(tx: &mut PgConnection, pair: Pair, ready_by: Option<u64>) -> Api<Uuid> {
    let mode = match pair.mode {
        Mode::PublicRanked => "public_ranked",
        Mode::FriendRanked => "friend_ranked",
        Mode::Casual => "casual",
        _ => return Err(Error::Invalid),
    };
    if pair.white == pair.black {
        return Err(Error::Invalid);
    }
    let game = new_id()?;
    let (index, random_start) = match (pair.variant, pair.chess960_index) {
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
    };

    let ids = [pair.white, pair.black];
    let pool_id = chess_core::RatingPool::classify(
        pair.variant,
        chess_core::RankedTime::Realtime(pair.preset),
    );
    let (initial, accounts, white, black) = if pair.mode == Mode::Casual {
        let player = |id: Uuid, handle: Option<String>| Participant {
            id: id.to_string(),
            kind: if handle.is_some() {
                ParticipantKind::Human
            } else {
                ParticipantKind::Guest
            },
            handle: handle.unwrap_or_else(|| "Guest".to_string()),
        };
        let mut handles:std::collections::HashMap<Uuid,String>=sqlx::query_as::<_,(Uuid,String)>("SELECT id,handle FROM chess.accounts WHERE id=ANY($1) AND deleted_at IS NULL ORDER BY id FOR UPDATE")
            .bind(&ids[..]).fetch_all(&mut *tx).await?.into_iter().collect();
        (
            match_game::casual(game, index, pair.preset, 0)?,
            [None, None],
            player(pair.white, handles.remove(&pair.white)),
            player(pair.black, handles.remove(&pair.black)),
        )
    } else {
        let terms = match_game::terms(game, pair.mode, pair.preset, index, random_start.as_ref())?;
        let accounts = match_rating::lock_accounts(tx, &ids, pool_id.key()).await?;
        let previous: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM chess.matches m
         JOIN chess.match_accounts w ON w.game_id=m.id AND w.account_id=$1
         JOIN chess.match_accounts b ON b.game_id=m.id AND b.account_id=$2
         WHERE m.mode IN ('public_ranked', 'friend_ranked', 'friend_correspondence_ranked')
           AND m.created_at > now() - interval '24 hours'",
        )
        .bind(pair.white)
        .bind(pair.black)
        .fetch_one(&mut *tx)
        .await?;
        let (white_name, white) = accounts.get(&pair.white).ok_or(Error::Denied)?;
        let (black_name, black) = accounts.get(&pair.black).ok_or(Error::Denied)?;
        let accounts = [Some(*white), Some(*black)];
        let snapshot = match_game::admit(
            terms,
            accounts,
            None,
            u16::try_from(previous).unwrap_or(u16::MAX),
        )?;
        let mut locks = chess_core::RankedLocks::default();
        locks.reserve(snapshot).map_err(|_| Error::Invalid)?;
        let initial = locks
            .start_game(terms.game_id(), chess_core::MonotonicMs(0))
            .map_err(|_| Error::Unavailable)?;
        let human = |id: Uuid, handle: &String| Participant {
            id: id.to_string(),
            kind: ParticipantKind::Human,
            handle: handle.clone(),
        };
        (
            initial,
            accounts,
            human(pair.white, white_name),
            human(pair.black, black_name),
        )
    };
    let reservation = Reservation {
        settings: Match {
            variant: pair.variant,
            start_fen: initial.position().to_string(),
            chess960_index: index,
            mode: pair.mode,
            time_control_id: pair.preset.control_id().into(),
            policy_version: pool_id.policy(),
            white,
            black,
        },
        preset: pair.preset,
        random_start,
        accounts,
        anchor: None,
    };
    sqlx::query("INSERT INTO chess.matches (id, mode) VALUES ($1, $2)")
        .bind(game)
        .bind(mode)
        .execute(&mut *tx)
        .await?;
    sqlx::query(
        "INSERT INTO chess.seats(game_id,principal,white) VALUES ($1,$2,true),($1,$3,false)",
    )
    .bind(game)
    .bind(pair.white)
    .bind(pair.black)
    .execute(&mut *tx)
    .await?;
    if pair.mode != Mode::Casual {
        sqlx::query(
        "INSERT INTO chess.match_accounts SELECT $1, id FROM unnest($2::uuid[]) AS id ORDER BY id",
    )
    .bind(game)
    .bind(&ids[..])
    .execute(&mut *tx)
    .await?;
        sqlx::query("INSERT INTO chess.active_ranked_locks (game_id, account_id)
                 SELECT game_id, account_id FROM chess.match_accounts WHERE game_id=$1 ORDER BY account_id")
        .bind(game).execute(&mut *tx).await?;
    }
    let projection = Projection {
        ready_by,
        ..Projection::waiting()
    };
    sqlx::query("INSERT INTO chess.live_matches (game_id, reservation, projection,due_ms) VALUES ($1, $2::jsonb, $3::jsonb,$4)")
        .bind(game).bind(encode(&reservation)?).bind(encode(&projection)?).bind(ready_by.map(|n|n as i64))
        .execute(tx).await?;
    Ok(game)
}

impl Service {
    pub async fn open(pool: PgPool, signer: ReceiptSigner) -> Api<Arc<Self>> {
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
            #[cfg(feature = "lobby-timing")]
            wake_lag_us: std::sync::atomic::AtomicU64::new(0),
            admission: tokio::sync::Semaphore::new(4),
            actors: Mutex::default(),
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

    fn now(&self) -> u64 {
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
        });
        let service = Arc::downgrade(self);
        tokio::spawn(async move {
            let events = broadcast::channel(32).0;
            while let Some(message) = work.recv().await {
                let Some(service) = service.upgrade() else {
                    break;
                };
                match message {
                    Work::Command {
                        account,
                        command,
                        at,
                        reply,
                    } => {
                        let _ =
                            reply.send(service.apply_command(account, command, at, &events).await);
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

    async fn call<R>(
        self: &Arc<Self>,
        game: Uuid,
        build: impl FnOnce(u64, oneshot::Sender<Api<R>>) -> Work,
    ) -> Api<(Arc<Actor>, R)> {
        let actor = self.actor(game)?;
        let (reply, receive) = oneshot::channel();
        // Timestamp at authenticated admission, under the same short lock
        // that inserts the command or timer into the bounded FIFO mailbox.
        {
            let ingress = actor.ingress.lock().map_err(|_| Error::Unavailable)?;
            ingress
                .try_send(build(self.now(), reply))
                .map_err(|_| Error::Limited)?;
        }
        let result = receive.await.map_err(|_| Error::Unavailable)??;
        Ok((actor, result))
    }

    pub async fn dispatch(self: &Arc<Self>, account: Uuid, command: GameCommand) -> Api<Outgoing> {
        let game = command.game;
        let (actor, output) = self
            .call(game, |at, reply| Work::Command {
                account,
                command,
                at,
                reply,
            })
            .await?;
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
        Ok(self
            .call(game, |_, reply| Work::Snapshot {
                account,
                from,
                reply,
            })
            .await?
            .1)
    }

    async fn expire(self: &Arc<Self>, game: Uuid, recover: bool) -> Api<()> {
        self.call(game, |at, reply| Work::Expire { recover, at, reply })
            .await?;
        Ok(())
    }

    async fn fenced(&self, tx: &mut PgConnection) -> Api<()> {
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
        // Sweep a fixed horizon so neither persistent failures nor new arrivals
        // can monopolize the first page. The actor rechecks each deadline.
        let mut cursor = None;
        loop {
            #[cfg(not(feature = "lobby-timing"))]
            timer.tick().await;
            // Isolated qualification only. Sample the last completed deadline-loop wake.
            #[cfg(feature = "lobby-timing")]
            self.wake_lag_us.store(
                timer.tick().await.elapsed().as_micros() as u64,
                std::sync::atomic::Ordering::Relaxed,
            );
            let (until, after, last) =
                cursor.unwrap_or_else(|| (self.now() as i64, -1, Uuid::nil()));
            let due: Result<Vec<(i64, Uuid)>, _> = sqlx::query_as(
                "SELECT l.due_ms, l.game_id FROM chess.live_matches l
                 JOIN chess.matches m ON m.id = l.game_id
                 WHERE l.due_ms <= $1 AND (l.due_ms, l.game_id) > ($2, $3)
                 ORDER BY l.due_ms, l.game_id LIMIT 32 FOR UPDATE OF m SKIP LOCKED",
            )
            .bind(until)
            .bind(after)
            .bind(last)
            .fetch_all(&self.pool)
            .await;
            if let Ok(due) = due {
                cursor = due.get(31).map(|&(at, id)| (until, at, id));
                // Keep connections available for live commands. Each game's actor
                // still serializes its own expiry against moves and recovery.
                let mut pending = tokio::task::JoinSet::new();
                for (_, id) in due {
                    if pending.len() == 4 {
                        pending.join_next().await;
                    }
                    let service = Arc::clone(&self);
                    pending.spawn(async move { service.expire(id, false).await });
                }
                while pending.join_next().await.is_some() {}
            }
        }
    }

    async fn expire_at(&self, game: Uuid, recover: bool, now: u64, events_tx: &Events) -> Api<()> {
        let mut tx = self.pool.begin().await?;
        self.fenced(&mut tx).await?;
        let mut state = Checkpoint::load(&mut tx, game).await?;
        let Some(due) = state.active.due() else {
            return Ok(());
        };
        if !recover && now < due {
            return Ok(());
        }
        if state.active.projection.started_ms.is_none() {
            let events = state.active.abort_waiting()?;
            let frames = state
                .save(&mut tx, game, None, events, &self.signer)
                .await?;
            tx.commit().await?;
            for frame in frames {
                let _ = events_tx.send(frame);
            }
            return Ok(());
        }
        let (input, events) = if recover {
            sqlx::query("INSERT INTO chess.match_incidents (game_id, reason) VALUES ($1, 'clock_continuity_lost')")
                .bind(game).execute(&mut *tx).await?;
            state.active.recover(state.revision + 1)?
        } else {
            state.flag(now)?
        };
        #[cfg(test)]
        let adjudicated = self.now();
        let frames = state
            .save(&mut tx, game, Some(&input), events, &self.signer)
            .await?;
        tx.commit().await?;
        #[cfg(test)]
        let committed = self.now();
        for frame in frames {
            let _ = events_tx.send(frame);
        }
        #[cfg(test)]
        deadlines::observe(game, due, now, adjudicated, committed, self.now());
        Ok(())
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

    async fn apply_command(
        &self,
        account: Uuid,
        command: GameCommand,
        received: u64,
        events_tx: &Events,
    ) -> Api<Reply> {
        #[cfg(feature = "lobby-timing")]
        let (start, queue_ms, moving) = (
            Instant::now(),
            self.now().saturating_sub(received),
            matches!(command.action, Action::Move(_)),
        );
        let game = command.game;
        let mut tx = self.pool.begin().await?;
        self.fenced(&mut tx).await?;
        check_member(&mut tx, account, game).await?;
        let mut state = Checkpoint::load(&mut tx, game).await?;
        let side = state.active.member(account)?;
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
                if state.active.projection.started_ms.is_none() {
                    (None, state.active.abort_waiting()?)
                } else {
                    let (input, events) = state.flag(received)?;
                    (Some(input), events)
                }
            } else {
                match command.action {
                    Action::Ready => (None, state.active.ready(side, received)?),
                    Action::Abort => (None, state.active.abort_waiting()?),
                    other => {
                        let input = state.active.input(side, received, other)?;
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
            #[cfg(feature = "lobby-timing")]
            let commit = Instant::now();
            tx.commit().await?;
            #[cfg(feature = "lobby-timing")]
            let (durable, db) = (start.elapsed().as_micros(), commit.elapsed().as_micros());
            for frame in committed {
                let _ = events_tx.send(frame.clone());
                frames.push(frame);
            }
            frames.push(state.ack(game, command.id, Disposition::Applied)?);
            #[cfg(feature = "lobby-timing")]
            if moving {
                eprintln!(
                    "timing {queue_ms} {durable} {db} {} {}",
                    start.elapsed().as_micros(),
                    self.wake_lag_us.load(std::sync::atomic::Ordering::Relaxed)
                );
            }
        }
        Ok(Reply { frames, binding })
    }
}

async fn check_member(tx: &mut PgConnection, account: Uuid, game: Uuid) -> Api<()> {
    let member: bool = sqlx::query_scalar(
        "SELECT EXISTS (
            SELECT 1 FROM chess.match_accounts m JOIN chess.accounts a ON a.id=m.account_id
            WHERE m.game_id=$1 AND m.account_id=$2 AND a.deleted_at IS NULL
            UNION ALL SELECT 1 FROM chess.seats s JOIN chess.matches m ON m.id=s.game_id
            WHERE s.game_id=$1 AND s.principal=$2 AND m.mode='casual'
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
        let (revision, seq, reservation, projection): (i64, i64, String, String) = sqlx::query_as(
            "SELECT m.revision, l.last_seq, l.reservation::text, l.projection::text
             FROM chess.matches m JOIN chess.live_matches l ON m.id=l.game_id WHERE m.id=$1 FOR UPDATE OF m",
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
        sqlx::query("UPDATE chess.live_matches SET projection=$2::jsonb, last_seq=$3, due_ms=$4 WHERE game_id=$1")
            .bind(game).bind(encode(&self.active.projection)?).bind(self.seq)
            .bind(self.active.due().map(|value| value as i64)).execute(&mut *tx).await?;
        if terminal {
            let moves = read_moves(tx, game, 0, MAX_JOURNAL).await?;
            self.active.finalize(tx, signer, moves).await?;
            sqlx::query("UPDATE chess.seats SET active=false WHERE game_id=$1")
                .bind(game)
                .execute(&mut *tx)
                .await?;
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
            code,
            retryable,
            message,
        }),
    ))
}

#[cfg(test)]
mod deadlines;
