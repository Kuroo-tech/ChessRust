use std::{
    collections::{BTreeSet, VecDeque},
    time::Duration,
};

use chess_bot::{AiChoice, AiPlay, AiRequest, AiRoute, ColorChoice, universe::PendingPractice};
use chess_core::{
    Action, BotId, Chess960Start, ChessGame, Color, DrawClaim, GameCommand, GameId, GameResult,
    GameStatus, GameTransition, LiveTimeControl, MonotonicMs, MoveProvenance, Position,
    RealtimePreset, StartGame, StartPosition, Variant,
    universe::{BotProfile, OpponentProfiles, ROSTER},
    worker,
};
use chess_store::{Page, ProfileUpdate, StorageError, records::Data};
use chess_ui::interaction::{BoardInteraction, ContextKey, Mode, MoveRequest};
use leptos::{
    ev,
    leptos_dom::helpers::{set_interval_with_handle, set_timeout, window_event_listener},
    prelude::*,
    task::spawn_local,
};
use wasm_bindgen::{JsCast, JsValue};

use crate::{
    audio::{Audio, Cue},
    board::{self, Frame, Material, Player},
    board_model::record_transition,
    game_lease::GameLease,
    local_game::{GameWrite, LocalGame, game_id},
    settings::Settings,
    worker_client::{Client, Handle, Priority},
};

const PAGE_SIZE: usize = 12;
const CHECKPOINT_MS: u64 = 10_000;

#[derive(Clone, Copy)]
enum StartChoice {
    Find,
    Challenge(BotId),
    Hotseat,
    Rematch,
}

type WorkerDecision = Option<(String, worker::BotResponse)>;

#[derive(Clone, Copy)]
struct Arena {
    worker: StoredValue<Option<Handle>, LocalStorage>,
    active: RwSignal<bool>,
    pending: RwSignal<Option<PendingPractice>>,
    game: RwSignal<Option<LocalGame>>,
    now: RwSignal<MonotonicMs>,
    variant: RwSignal<Variant>,
    time: RwSignal<Option<RealtimePreset>>,
    color: RwSignal<ColorChoice>,
    message: RwSignal<&'static str>,
    route: RwSignal<&'static str>,
    profiles: RwSignal<Option<OpponentProfiles>>,
    favorite_writing: RwSignal<bool>,
    saving: RwSignal<bool>,
    save_error: RwSignal<Option<StorageError>>,
    expected_revision: StoredValue<Option<u64>>,
    session: StoredValue<u64>,
    sequence: StoredValue<u64>,
    temporary: RwSignal<bool>,
    comparison: RwSignal<Option<(chess_store::records::Record, String)>>,
    writes: StoredValue<VecDeque<(u64, GameWrite)>>,
    checkpoint: StoredValue<MonotonicMs>,
    recovery: RwSignal<Option<Page>>,
    lease: StoredValue<Option<GameLease>, LocalStorage>,
    previous: StoredValue<Option<worker::BotPrevious>>,
    search_key: StoredValue<Option<ContextKey>>,
    interaction: RwSignal<BoardInteraction>,
    cursor: RwSignal<Option<usize>>,
    quick_sheet: RwSignal<Option<Color>>,
    profile_focus: StoredValue<Option<web_sys::HtmlElement>, LocalStorage>,
    confirm: RwSignal<Option<Action>>,
    zen: RwSignal<bool>,
    audio: Audio,
    low_time: StoredValue<[bool; 2]>,
}

fn time_now() -> MonotonicMs {
    window().performance().map_or(MonotonicMs(0), |clock| {
        MonotonicMs((clock.time_origin() + clock.now()) as u64)
    })
}

fn opponent_path() -> &'static str {
    let path = window().location().pathname().unwrap_or_default();
    let Some(slug) = path.strip_prefix("/opponents/") else {
        return "";
    };
    BotProfile::by_slug(slug).map_or("missing", |bot| bot.slug)
}

impl Arena {
    fn open(self, slug: &'static str) {
        let path = if slug.is_empty() {
            "/".into()
        } else {
            format!("/opponents/{slug}")
        };
        if window().location().pathname().ok().as_deref() == Some(path.as_str())
            && window().location().hash().is_ok_and(|hash| hash.is_empty())
        {
            return;
        }
        let _ = window()
            .history()
            .and_then(|history| history.push_state_with_url(&JsValue::NULL, "", Some(&path)));
        self.interaction
            .update(|input| input.position_changed(false));
        self.route.set(slug);
    }

    fn open_profile(self, color: Color) {
        self.profile_focus.set_value(
            document()
                .active_element()
                .and_then(|element| element.dyn_into().ok()),
        );
        self.quick_sheet.set(Some(color));
    }

    fn close_profile(self) {
        self.quick_sheet.set(None);
        if let Some(target) = self.profile_focus.try_update_value(Option::take).flatten() {
            let _ = target.focus();
        }
    }

    fn ready_for_game(self) -> bool {
        !self.active.get() && !self.saving.get() && self.save_error.with(Option::is_none)
    }

    fn request(self, choice: StartChoice) {
        if self.temporary.get_untracked()
            && !window()
                .confirm_with_message(
                    crate::settings::display_language()
                        .label("Discard this temporary game?", "Bỏ ván tạm này?"),
                )
                .unwrap_or(false)
        {
            return;
        }
        if !untrack(|| self.ready_for_game()) {
            return;
        }
        let previous = self.game.with_untracked(|game| {
            let game = game.as_ref()?;
            Some((
                game.board.variant(),
                game.preset(),
                game.human(),
                game.practice.as_ref().map(|p| p.opponent.id()),
            ))
        });
        let rematch = matches!(choice, StartChoice::Rematch);
        let variant = previous
            .filter(|_| rematch)
            .map_or_else(|| self.variant.get_untracked(), |p| p.0);
        let time = previous
            .filter(|_| rematch)
            .map_or_else(|| self.time.get_untracked(), |p| p.1);
        let hotseat = matches!(choice, StartChoice::Hotseat)
            || (rematch && previous.is_some_and(|p| p.2.is_none()));
        if !hotseat && self.worker.with_value(Option::is_none) {
            self.message.set(
                crate::settings::display_language()
                    .label("AI worker unavailable", "Luồng máy cờ không khả dụng"),
            );
            return;
        }
        let mut id = [0_u8; 16];
        let mut seed = [0_u8; 32];
        if window()
            .crypto()
            .and_then(|crypto| {
                crypto.get_random_values_with_u8_array(&mut id)?;
                crypto.get_random_values_with_u8_array(&mut seed)
            })
            .is_err()
        {
            self.message.set(
                crate::settings::display_language()
                    .label("Could not create a game ID", "Không thể tạo mã ván cờ"),
            );
            return;
        }
        let id = GameId(u128::from_le_bytes(id));
        let now = time_now();
        self.audio.unlock();
        self.cancel_search();
        if hotseat {
            let position = match variant {
                Variant::Standard => StartPosition::Standard,
                Variant::Chess960 => {
                    let Ok(crypto) = window().crypto() else {
                        return;
                    };
                    let mut failed = false;
                    let position = Chess960Start::random(
                        u64::from_le_bytes(seed[..8].try_into().unwrap_or_default()),
                        || {
                            let mut bytes = [0; 4];
                            if crypto.get_random_values_with_u8_array(&mut bytes).is_err() {
                                failed = true;
                                return u32::MAX;
                            }
                            u32::from_le_bytes(bytes)
                        },
                    );
                    let Ok(position) = position else { return };
                    if failed {
                        return;
                    }
                    StartPosition::Chess960(position)
                }
            };
            if let Ok(game) = ChessGame::start(StartGame::casual(
                id,
                position,
                time.map(LiveTimeControl::Preset),
                now,
            )) {
                self.start(LocalGame::hotseat(game));
            }
            return;
        }
        let challenge = match choice {
            StartChoice::Challenge(bot) => Some(bot),
            StartChoice::Rematch => previous.and_then(|p| p.3),
            _ => None,
        };
        let request = AiRequest {
            variant,
            play: AiPlay::Practice {
                last_confirmed: None,
            },
            choice: challenge.map_or(AiChoice::Matchmake, AiChoice::Challenge),
            color: previous.filter(|_| rematch).and_then(|p| p.2).map_or_else(
                || self.color.get_untracked(),
                |previous_human_color| ColorChoice::Rematch {
                    previous_human_color,
                },
            ),
            previous_bot: previous.and_then(|p| p.3),
        };
        let empty = BTreeSet::new();
        let pending = self.profiles.with_untracked(|profiles| {
            PendingPractice::new(
                request,
                time,
                id,
                seed,
                now,
                profiles
                    .as_ref()
                    .map_or(&empty, OpponentProfiles::favorites),
            )
        });
        let lang = crate::settings::display_language();
        let Ok(pending) = pending else {
            self.message
                .set(lang.label("No eligible AI opponent", "Không có đối thủ AI phù hợp"));
            return;
        };
        self.active.set(true);
        self.pending.set(Some(pending));
        self.message.set(
            match self
                .pending
                .with_untracked(|p| p.as_ref().map(|p| p.match_details().route))
            {
                Some(AiRoute::Challenge) => lang.label(
                    "Preparing direct AI challenge",
                    "Đang chuẩn bị thách đấu AI",
                ),
                _ => lang.label("Finding a practice AI", "Đang tìm AI đấu tập"),
            },
        );
    }

    fn start(self, game: LocalGame) {
        let lang = crate::settings::display_language();
        self.active.set(true);
        spawn_local(async move {
            match GameLease::acquire(&game_id(game.board.id())).await {
                Ok(lease) => {
                    self.lease.set_value(lease);
                    self.message.set(if game.practice.is_some() {
                        lang.label("AI practice started", "Đã bắt đầu đấu tập AI")
                    } else {
                        lang.label(
                            "Local two-player game started",
                            "Đã bắt đầu ván hai người tại chỗ",
                        )
                    });
                    self.install(game, None);
                    self.audio.play(Cue::Start);
                    self.search();
                }
                Err(()) => {
                    self.active.set(false);
                    self.message.set(lang.label(
                        "Could not open this game for play",
                        "Không thể mở ván cờ này để chơi",
                    ));
                }
            }
        });
    }

    fn install(self, game: LocalGame, revision: Option<u64>) {
        self.interaction.set(BoardInteraction::default());
        self.previous.set_value(None);
        self.low_time.set_value([false; 2]);
        self.cursor.set(None);
        self.quick_sheet.set(None);
        self.confirm.set(None);
        self.active.set(true);
        self.now.set(time_now());
        self.session.update_value(|n| *n += 1);
        self.sequence.set_value(0);
        self.temporary.set(false);
        self.expected_revision.set_value(revision);
        self.game.set(Some(game));
        if revision.is_none() {
            self.enqueue_save(time_now());
        }
    }

    fn tick(self) {
        let now = time_now();
        self.now.set(now);
        if self
            .pending
            .with_untracked(|pending| pending.as_ref().is_some_and(|p| p.ready(now)))
        {
            if let Some(Ok(game)) = self
                .pending
                .try_update(Option::take)
                .flatten()
                .map(|p| p.start(now))
            {
                self.start(game.into());
            } else {
                self.active.set(false);
                self.message.set("Could not start practice");
            }
        }
        if self
            .save_error
            .get_untracked()
            .is_some_and(|error| error == StorageError::Conflict)
        {
            return;
        }
        let clock = self.game.with_untracked(|game| {
            game.as_ref()
                .and_then(|game| game.board.clock_view(now).ok().flatten())
        });
        if let Some(clock) = clock
            && let Some(side) = clock.active_side
        {
            if clock.deadline.is_some_and(|deadline| now.0 >= deadline.0) {
                self.apply(now, Action::Flag);
                return;
            }
            let low = clock.remaining_ms[side as usize] <= 10_000;
            let warn = self
                .low_time
                .try_update_value(|prior| {
                    let warn = low && !prior[side as usize];
                    prior[side as usize] = low;
                    warn
                })
                .unwrap_or(false);
            if warn {
                self.audio.play(Cue::LowTime);
            }
            if now.0.saturating_sub(self.checkpoint.get_value().0) >= CHECKPOINT_MS {
                self.checkpoint_now();
            }
        }
    }

    fn cancel_search(self) {
        self.search_key.set_value(None);
        self.worker.with_value(|worker| {
            if let Some(worker) = worker {
                Client::stop(worker);
            }
        });
    }

    fn search(self) {
        if self.search_key.get_value().is_some() || self.save_error.get_untracked().is_some() {
            return;
        }
        self.game.with_untracked(|game| {
            let Some(game) = game else { return };
            let Some(practice) = &game.practice else {
                return;
            };
            let board = &game.board;
            if board.status() != GameStatus::Ongoing
                || Some(board.position().side_to_move()) == game.human()
            {
                return;
            }
            let now = time_now();
            let clock = board.clock_view(now).ok().flatten();
            let deadline = clock.and_then(|view| view.deadline);
            if deadline.is_some_and(|deadline| now.0 >= deadline.0) {
                return;
            }
            let (policy_version, target, style, seed) = practice.opponent.policy();
            let request = worker::Search {
                variant: board.variant().into(),
                initial_fen: board.initial_position().to_string(),
                history: board.moves().map(|mv| mv.uci.clone()).collect(),
                budget: worker::Budget {
                    max_nodes: 80_000,
                    max_depth: 7,
                    deadline_ms: None,
                    multi_pv: 5,
                    memory_cap_bytes: (1 << 20) + (1 << 18),
                    thread_cap: 1,
                },
            };
            let human = !board.position().side_to_move();
            let options = worker::BotOptions {
                policy_version,
                target,
                style,
                seed,
                turn_started_ms: board
                    .clock()
                    .and_then(|clock| clock.anchor())
                    .map_or(now.0, |t| t.0),
                flag_at_ms: deadline.map(|d| d.0),
                opponent_ms: clock.map(|clock| clock.remaining_ms[human as usize]),
                offered_draw: board.draw_offer() == Some(human),
                previous: self.previous.get_value(),
            };
            self.worker.with_value(|worker| {
                if let Some(worker) = worker {
                    self.search_key.set_value(Some(ContextKey::for_game(board)));
                    self.message.set(
                        crate::settings::display_language().label("AI thinking", "AI đang nghĩ"),
                    );
                    Client::enqueue(
                        worker,
                        Priority::Play,
                        game_id(board.id()),
                        board.position().clone(),
                        request,
                        Some(options),
                    );
                }
            });
        });
    }

    fn human_move(self, uci: &str) {
        let request = self.game.with_untracked(|game| {
            let ctx = game.as_ref()?.context();
            let mv = ctx.position.parse_uci(uci).ok()?;
            self.interaction
                .try_update(|input| input.choose_move(ctx, mv))
                .flatten()
        });
        if let Some(request) = request {
            self.play(request, time_now());
        }
    }

    fn play(self, request: MoveRequest, now: MonotonicMs) {
        if self.cursor.get_untracked().is_some() || self.save_error.get_untracked().is_some() {
            return;
        }
        let event = self
            .game
            .try_update(|game| request.apply_local(&mut game.as_mut()?.board, now).ok())
            .flatten();
        if let Some(event) = event {
            self.committed(now, event);
            self.search();
        }
    }

    fn release_premove(self, key: ContextKey) {
        let now = time_now();
        let request = self.game.with_untracked(|game| {
            let game = game.as_ref()?;
            let ctx = game.context();
            if ctx.key != key {
                return None;
            }
            if game.board.clock().and_then(|clock| clock.anchor()) == Some(now) {
                // Wait until the sampled clock advances past the opponent's commit.
                set_timeout(move || self.release_premove(key), Duration::from_millis(1));
                return None;
            }
            let before_deadline = game.board.clock_view(now).is_ok_and(|view| {
                view.and_then(|clock| clock.deadline)
                    .is_none_or(|deadline| now.0 < deadline.0)
            });
            self.interaction
                .try_update(|input| input.release_premove(ctx, before_deadline))
                .flatten()
        });
        if let Some(request) = request {
            self.play(request, time_now());
        }
    }

    fn receive(self, id: &str, decision: worker::BotResponse) {
        let now = time_now();
        let action = self.game.with_untracked(|game| {
            let game = game.as_ref()?;
            let human = game.human()?;
            let board = &game.board;
            if game_id(board.id()) != id
                || self.search_key.get_value() != Some(ContextKey::for_game(board))
                || board.status() != GameStatus::Ongoing
                || board.position().side_to_move() == human
                || now.0 < decision.play_at_ms
                || now.0 >= decision.deadline_ms
            {
                return None;
            }
            let position = board.position();
            match decision.action {
                worker::BotAction::Play { r#move } => {
                    let mv = position.parse_uci(&r#move).ok()?;
                    self.previous.set_value(Some(worker::BotPrevious {
                        ply: board.moves().len(),
                        losing_streak: decision.losing_streak,
                    }));
                    Some(Action::Play {
                        mv,
                        provenance: MoveProvenance::Bot,
                    })
                }
                worker::BotAction::ClaimDraw { claim, proposed } => {
                    let proposed = match proposed {
                        Some(uci) => Some(position.parse_uci(&uci).ok()?),
                        None => None,
                    };
                    Some(Action::ClaimDraw { claim, proposed })
                }
                worker::BotAction::AcceptDraw {} => Some(Action::AcceptDraw { side: !human }),
                worker::BotAction::Resign {} => Some(Action::Resign { side: !human }),
                worker::BotAction::Terminal {} => None,
            }
        });
        if let Some(action) = action {
            self.apply(now, action);
        }
    }

    fn apply(self, now: MonotonicMs, action: Action) {
        if !matches!(action, Action::Flag) && self.save_error.get_untracked().is_some() {
            return;
        }
        let event = self
            .game
            .try_update(|game| {
                let board = &mut game.as_mut()?.board;
                if matches!(action, Action::Abort) && board.moves().len() >= 2 {
                    return None;
                }
                match board.apply(GameCommand {
                    game_id: board.id(),
                    expected_revision: board.revision(),
                    now,
                    action,
                }) {
                    Ok(event) => Some(event),
                    Err(chess_core::GameError::ClaimUnavailable) => {
                        self.message.set(crate::settings::display_language().label(
                            "Draw cannot be claimed in this position",
                            "Không thể đòi hòa ở thế cờ này",
                        ));
                        None
                    }
                    Err(_) => None,
                }
            })
            .flatten();
        if let Some(event) = event {
            if matches!(action, Action::Undo) {
                self.previous.set_value(None);
            }
            self.committed(now, event);
            if !matches!(action, Action::Undo) {
                self.search();
            }
        }
    }

    fn committed(self, now: MonotonicMs, event: GameTransition) {
        self.now.set(now);
        if self.search_key.get_value().is_some() {
            self.cancel_search();
        }
        let premove = self.game.with_untracked(|game| {
            let game = game.as_ref()?;
            let ctx = game.context();
            if let chess_core::GameEvent::MovePlayed(_) = event.event {
                let cue = game.board.moves().last().map_or(Cue::Move, |entry| {
                    if entry.san.contains('=') {
                        Cue::Promote
                    } else if entry.san.starts_with("O-O") {
                        Cue::Castle
                    } else if entry.san.ends_with(['+', '#']) {
                        Cue::Check
                    } else if entry.san.contains('x') {
                        Cue::Capture
                    } else {
                        Cue::Move
                    }
                });
                self.audio.play(cue);
            }
            self.interaction
                .try_update(|input| input.acknowledge(ctx, event))
                .unwrap_or(false)
                .then_some(ctx.key)
        });
        self.enqueue_save(now);
        let lang = crate::settings::display_language();
        if let GameStatus::Finished(outcome) = event.status {
            self.active.set(false);
            self.confirm.set(None);
            self.cursor.set(None);
            self.audio.play(Cue::End);
            self.message
                .set(if outcome.result == GameResult::Unfinished {
                    lang.label(
                        "Game ended without a score",
                        "Ván cờ kết thúc không tính điểm",
                    )
                } else {
                    lang.label("Game finished", "Ván cờ đã kết thúc")
                });
        } else {
            self.message
                .set(if matches!(event.status, GameStatus::Paused(_)) {
                    lang.label("Game paused", "Ván cờ tạm dừng")
                } else {
                    lang.label("Game in progress", "Đang thi đấu")
                });
            if let Some(key) = premove {
                self.release_premove(key);
            }
        }
    }

    fn checkpoint_now(self) {
        if !self.temporary.get_untracked()
            && self.writes.with_value(VecDeque::is_empty)
            && self.game.with_untracked(|game| {
                game.as_ref().is_some_and(|game| {
                    game.board.status() == GameStatus::Ongoing && game.board.clock().is_some()
                })
            })
        {
            let now = time_now();
            if self.game.with_untracked(|game| {
                game.as_ref().is_some_and(|g| {
                    g.board
                        .clock_view(now)
                        .ok()
                        .flatten()
                        .and_then(|clock| clock.deadline)
                        .is_some_and(|deadline| now.0 >= deadline.0)
                })
            }) {
                self.apply(now, Action::Flag);
            } else {
                self.enqueue_save(now);
            }
        }
    }

    fn enqueue_save(self, now: MonotonicMs) {
        if self.temporary.get_untracked() {
            return;
        }
        let expected = self.expected_revision.get_value();
        let write = self
            .game
            .with_untracked(|game| game.as_ref()?.write(now, expected));
        let Some(write) = write else {
            self.save_error.set(Some(StorageError::Invalid));
            return;
        };
        self.checkpoint.set_value(now);
        if !write.is_final() {
            self.expected_revision
                .set_value(Some(write.record.revision));
        }
        self.sequence.update_value(|n| *n += 1);
        let seq = self.sequence.get_value();
        self.writes
            .update_value(|writes| writes.push_back((seq, write)));
        if self.save_error.get_untracked().is_none() {
            self.save();
        }
    }

    fn save(self) {
        if self.saving.get_untracked() || self.writes.with_value(VecDeque::is_empty) {
            return;
        }
        self.saving.set(true);
        let session = self.session.get_value();
        spawn_local(async move {
            while let Some((seq, write)) = self.writes.with_value(|writes| writes.front().cloned())
            {
                let finalized = write.is_final();
                let result = write.commit().await;
                if session != self.session.get_value()
                    || !self
                        .writes
                        .with_value(|q| q.front().is_some_and(|(n, _)| *n == seq))
                {
                    return;
                }
                match result {
                    Ok(()) => {
                        self.writes.update_value(|writes| {
                            writes.pop_front();
                        });
                        self.save_error.set(None);
                        if finalized {
                            self.lease.set_value(None);
                            self.load_recovery(None);
                            if let Ok(profiles) = chess_store::web::profiles(None).await {
                                self.profiles.set(Some(profiles));
                            }
                        }
                    }
                    Err(error) => {
                        self.save_error.set(Some(error));
                        self.cancel_search();
                        break;
                    }
                }
            }
            self.saving.set(false);
            self.search();
        });
    }

    fn compare(self) {
        if self.saving.get_untracked()
            || self.save_error.get_untracked() != Some(StorageError::Conflict)
        {
            return;
        }
        self.saving.set(true);
        spawn_local(async move {
            let lang = crate::settings::display_language();
            let outcome = self.resolve_conflict().await;
            self.saving.set(false);
            if matches!(outcome, Ok(true)) {
                self.save();
                return;
            }
            if outcome.is_err() {
                self.message.set(lang.label(
                    "Saved game unavailable or changed again. Keep your draft and try again.",
                    "Không đọc được ván hoặc ván vừa thay đổi. Hãy giữ bản nháp và thử lại.",
                ));
            }
            self.search();
        });
    }

    async fn resolve_conflict(self) -> Result<bool, StorageError> {
        let lang = crate::settings::display_language();
        let (id, plies, last) = self
            .game
            .with_untracked(|game| {
                let board = &game.as_ref()?.board;
                Some((
                    game_id(board.id()),
                    board.moves().len(),
                    board
                        .moves()
                        .last()
                        .map(|m| m.san.clone())
                        .unwrap_or_default(),
                ))
            })
            .ok_or(StorageError::Missing)?;
        let confirmed = self.comparison.try_update(Option::take).flatten();
        let saved = match saved_game(&id).await {
            Err(StorageError::Missing)
                if confirmed.is_none()
                    && self.writes.with_value(|q| {
                        q.front().is_some_and(|(_, head)| head.expected.is_none())
                    }) =>
            {
                return Ok(true);
            }
            other => other?,
        };
        if confirmed
            .as_ref()
            .is_some_and(|(previous, _)| previous != &saved)
        {
            return Err(StorageError::Conflict);
        }
        // Retrying is safe only with the original expected revision.
        if self.writes.with_value(|queue| {
            queue.front().is_some_and(|(_, head)| {
                saved == head.record
                    || (matches!(saved.data, Data::ActiveGame(_))
                        && Some(saved.revision) == head.expected)
            })
        }) {
            return Ok(true);
        }
        let (moves, restored) = match &saved.data {
            Data::ActiveGame(snapshot) => (
                &snapshot.moves,
                Some(LocalGame::restore(snapshot.clone()).map_err(|_| StorageError::Invalid)?),
            ),
            Data::Game(dto) => {
                chess_core::RecordedGame::from_dto(dto.clone())
                    .map_err(|_| StorageError::Invalid)?;
                (&dto.moves, None)
            }
            _ => return Err(StorageError::Invalid),
        };
        if confirmed.is_none() {
            let summary = self.game.with_untracked(|game| {
                let players = game.as_ref().and_then(|g| g.practice.as_ref()).map_or(
                    lang.label("Local two players", "Hai người tại chỗ"),
                    |p| p.opponent.handle(),
                );
                format!(
                    "{players} · {} {plies} {last} · {} {} {}",
                    lang.label("Draft · plies", "Nháp · số lượt"),
                    lang.label("Saved · plies", "Bản lưu · số lượt"),
                    moves.len(),
                    moves.last().map_or("", |m| m.uci.as_str())
                )
            });
            self.comparison.set(Some((saved, summary)));
            return Ok(false);
        }
        if restored.is_none() {
            window()
                .location()
                .set_hash(&format!("review/{id}"))
                .map_err(|_| StorageError::Unavailable)?;
        }
        self.writes.update_value(VecDeque::clear);
        self.save_error.set(None);
        self.message.set("");
        if let Some(game) = restored {
            self.install(game, Some(saved.revision));
        } else {
            self.active.set(false);
            self.game.set(None);
            self.lease.set_value(None);
            self.load_recovery(None);
        }
        Ok(false)
    }

    fn load_recovery(self, after: Option<String>) {
        spawn_local(async move {
            match chess_store::web::active_games(after).await {
                Ok(page) => self.recovery.set(Some(page)),
                Err(_) => self.message.set(crate::settings::display_language().label(
                    "Local recovery storage is unavailable",
                    "Bộ nhớ khôi phục cục bộ không khả dụng",
                )),
            }
        });
    }

    fn recover(self, id: String) {
        if self.temporary.get_untracked()
            && !window()
                .confirm_with_message(
                    crate::settings::display_language()
                        .label("Discard this temporary game?", "Bỏ ván tạm này?"),
                )
                .unwrap_or(false)
        {
            return;
        }
        if !untrack(|| self.ready_for_game()) {
            return;
        }
        let lang = crate::settings::display_language();
        self.active.set(true);
        self.cancel_search();
        spawn_local(async move {
            let Ok(lease) = GameLease::acquire(&id).await else {
                self.active.set(false);
                self.message.set(lang.label(
                    "This game is open in another window",
                    "Ván cờ này đang mở ở cửa sổ khác",
                ));
                return;
            };
            let latest = chess_store::web::local_game(chess_store::ipc::Request::Read {
                key: chess_store::Key::new(chess_store::records::Kind::ActiveGame, &id),
            })
            .await;
            if let Ok(Some(record)) = latest
                && let Data::ActiveGame(snapshot) = record.data
                && let Ok(game) = LocalGame::restore(snapshot)
            {
                self.lease.set_value(lease);
                self.install(game, Some(record.revision));
                self.message.set(lang.label(
                    "Recovered game paused. Resume when ready.",
                    "Đã khôi phục ván cờ tạm dừng. Tiếp tục khi sẵn sàng.",
                ));
            } else {
                self.active.set(false);
                self.message.set(lang.label(
                    "The recoverable game is no longer available",
                    "Ván cờ cần khôi phục không còn khả dụng",
                ));
                self.load_recovery(None);
            }
        });
    }

    fn worker_failed(self) {
        if self.search_key.get_value().is_none() {
            return;
        }
        self.search_key.set_value(None);
        if self.game.with_untracked(|game| {
            game.as_ref()
                .is_some_and(|g| g.board.status() == GameStatus::Ongoing)
        }) {
            // Live clocks retain continuity through a worker restart.
            self.message.set(crate::settings::display_language().label(
                "AI worker unavailable. Retry AI, resign or return to a local two-player game.",
                "Luồng AI không khả dụng. Hãy thử lại AI, đầu hàng hoặc chuyển sang chơi hai người tại chỗ.",
            ));
        }
    }

    fn mark_opponent(self, id: BotId, rival: bool) {
        if self.favorite_writing.get_untracked() {
            return;
        }
        let selected = self.profiles.with_untracked(|p| {
            p.as_ref().map(|profiles| {
                let selected = if rival {
                    profiles.marked_rivals()
                } else {
                    profiles.favorites()
                };
                !selected.contains(&id)
            })
        });
        if let Some(selected) = selected {
            self.favorite_writing.set(true);
            spawn_local(async move {
                let update = if rival {
                    ProfileUpdate::Rival { bot: id, selected }
                } else {
                    ProfileUpdate::Favorite { bot: id, selected }
                };
                match chess_store::web::profiles(Some(update)).await {
                    Ok(profiles) => self.profiles.set(Some(profiles)),
                    Err(_) => self.message.set(crate::settings::display_language().label(
                        "Could not save opponent preference",
                        "Không thể lưu tùy chọn đối thủ",
                    )),
                }
                self.favorite_writing.set(false);
            });
        }
    }
}
pub fn view(
    worker: Option<Handle>,
    active: RwSignal<bool>,
    decision: RwSignal<WorkerDecision>,
    worker_failure: RwSignal<u64>,
) -> impl IntoView {
    let arena = Arena {
        worker: StoredValue::new_local(worker),
        active,
        pending: RwSignal::new(None),
        game: RwSignal::new(None),
        now: RwSignal::new(time_now()),
        variant: RwSignal::new(Variant::Standard),
        time: RwSignal::new(None),
        color: RwSignal::new(ColorChoice::White),
        message: RwSignal::new(""),
        route: RwSignal::new(opponent_path()),
        profiles: RwSignal::new(None),
        favorite_writing: RwSignal::new(false),
        saving: RwSignal::new(false),
        save_error: RwSignal::new(None),
        expected_revision: StoredValue::new(None),
        session: StoredValue::new(0),
        sequence: StoredValue::new(0),
        temporary: RwSignal::new(false),
        comparison: RwSignal::new(None),
        writes: StoredValue::new(VecDeque::new()),
        checkpoint: StoredValue::new(time_now()),
        recovery: RwSignal::new(None),
        lease: StoredValue::new_local(None),
        previous: StoredValue::new(None),
        search_key: StoredValue::new(None),
        cursor: RwSignal::new(None),
        quick_sheet: RwSignal::new(None),
        profile_focus: StoredValue::new_local(None),
        confirm: RwSignal::new(None),
        zen: RwSignal::new(false),
        audio: Audio::new(),
        low_time: StoredValue::new([false; 2]),
        interaction: RwSignal::new(BoardInteraction::default()),
    };
    let listener = window_event_listener(ev::popstate, move |_| {
        arena
            .interaction
            .update(|input| input.position_changed(false));
        arena.route.set(opponent_path());
    });
    let hidden = window_event_listener(ev::pagehide, move |event| {
        arena.checkpoint_now();
        arena
            .interaction
            .update(|input| input.position_changed(false));
        if js_sys::Reflect::get(event.as_ref(), &"persisted".into())
            .ok()
            .and_then(|value| value.as_bool())
            != Some(true)
        {
            arena.lease.set_value(None);
        }
    });
    let visibility = window_event_listener(ev::visibilitychange, move |_| arena.checkpoint_now());
    let leave = window_event_listener(ev::beforeunload, move |event| {
        if arena.active.get_untracked()
            || arena.temporary.get_untracked()
            || arena.saving.get_untracked()
            || arena.save_error.get_untracked().is_some()
        {
            arena.checkpoint_now();
            event.prevent_default();
            event.set_return_value("A local game is active or unsaved");
        }
    });
    let zen_key = window_event_listener(ev::keydown, move |event| {
        if event.key() != "Escape" {
            return;
        }
        if arena.quick_sheet.get_untracked().is_some() {
            arena.close_profile();
        } else if arena.confirm.get_untracked().is_some() {
            arena.confirm.set(None);
        } else if arena.zen.get_untracked() {
            arena.zen.set(false);
        }
    });
    on_cleanup(move || {
        listener.remove();
        hidden.remove();
        visibility.remove();
        leave.remove();
        zen_key.remove();
    });
    arena.load_recovery(None);
    Effect::new(move |_| {
        if worker_failure.get() > 0 {
            arena.worker_failed();
        }
    });
    if let Ok(timer) = set_interval_with_handle(move || arena.tick(), Duration::from_millis(50)) {
        on_cleanup(move || timer.clear());
    }
    let lang = crate::settings::display_language();
    spawn_local(async move {
        match chess_store::web::profiles(None).await {
            Ok(profiles) => arena.profiles.set(Some(profiles)),
            Err(_) => arena.message.set(lang.label(
                "Local opponent profiles unavailable",
                "Hồ sơ đối thủ cục bộ không khả dụng",
            )),
        }
    });
    Effect::new(move |_| {
        let available = decision.with(Option::is_some);
        if available
            && let Some((id, decision)) = decision.try_update_untracked(Option::take).flatten()
        {
            spawn_local(async move {
                arena.receive(&id, decision);
            });
        }
    });
    let route_change = window_event_listener(ev::hashchange, move |_| {
        arena
            .interaction
            .update(|input| input.position_changed(false));
    });
    on_cleanup(move || route_change.remove());
    let page = RwSignal::new(0);
    let displayed_game = Memo::new(move |_| arena.game.with(|g| g.as_ref().map(|g| g.board.id())));

    view! {
        {move || arena.temporary.get().then(|| view! {
            <p role="status" class="panel"><a href="#opponents">{lang.label("Temporary game · Download before leaving. Import later in Library.", "Ván tạm · Tải bản sao trước khi thoát. Nhập lại trong Thư viện.")}</a></p>
        })}
        <section id="opponents" aria-labelledby="opponents-heading">
            <h2 id="opponents-heading">{lang.label("Offline play", "Chơi ngoại tuyến")}</h2>
            <div class="practice-setup panel">
                <p><strong>{lang.label("Unrated", "Không tính Elo")}</strong>" "{lang.label(
                    "Offline games never change Elo. AI practice target 1200.",
                    "Ván ngoại tuyến không bao giờ đổi Elo. Mức tập AI mục tiêu 1200.",
                )}</p>
                <label for="opponent-variant">{lang.label("Practice variant", "Biến thể")}</label>
                <select id="opponent-variant" on:change=move |event| {
                    arena.variant.set(if event_target_value(&event) == "960" { Variant::Chess960 } else { Variant::Standard });
                }>
                    <option value="standard">{lang.label("Standard", "Tiêu chuẩn")}</option><option value="960">"Chess960"</option>
                </select>
                <label for="opponent-time">{lang.label("Time", "Thời gian")}</label>
                <select id="opponent-time" on:change=move |event| {
                    arena.time.set(event_target_value(&event).parse::<usize>().ok()
                        .and_then(|index| RealtimePreset::ALL.get(index).copied()));
                }>
                    <option value="">{lang.label("Untimed", "Không đồng hồ")}</option>
                    {RealtimePreset::ALL.into_iter().enumerate().map(|(index, preset)| {
                        let t = preset.time_control();
                        view! { <option value=index.to_string()>{format!("{}+{}", t.base_ms / 60_000, t.increment_ms / 1000)}</option> }
                    }).collect_view()}
                </select>
                <label for="opponent-color">{lang.label("Play as", "Cầm quân")}</label>
                <select id="opponent-color" on:change=move |event| {
                    arena.color.set(match event_target_value(&event).as_str() {
                        "black" => ColorChoice::Black,
                        "random" => ColorChoice::Random,
                        _ => ColorChoice::White,
                    });
                }>
                    <option value="white">{lang.label("White", "Trắng")}</option>
                    <option value="black">{lang.label("Black", "Đen")}</option>
                    <option value="random">{lang.label("Random", "Ngẫu nhiên")}</option>
                </select>
                <button id="find-opponent" disabled=move || !arena.ready_for_game() on:click=move |_| arena.request(StartChoice::Find)>{lang.label("Find practice AI", "Tìm AI đấu tập")}</button>
                <button id="start-hotseat" disabled=move || !arena.ready_for_game() on:click=move |_| arena.request(StartChoice::Hotseat)>{lang.label("Local two players", "Hai người tại chỗ")}</button>
                <div class="online-availability">
                    <button disabled aria-describedby="online-reason">{lang.label("Online play", "Chơi trực tuyến")}</button>
                    <span id="online-reason">{lang.label(
                        "Offline preview. Online matches and official Elo are unavailable.",
                        "Bản xem trước ngoại tuyến chưa hỗ trợ đấu trực tuyến và Elo chính thức.")}</span>
                </div>
                <button id="cancel-opponent" disabled=move || arena.pending.with(Option::is_none) on:click=move |_| {
                    if arena.pending.try_update(Option::take).flatten().is_some() {
                        arena.active.set(false);
                        arena.message.set(lang.label("Practice cancelled", "Đã hủy tìm trận tập"));
                    }
                }>{lang.label("Cancel practice", "Hủy đấu tập")}</button>
                {move || arena.pending.with(|pending| {
                    let pending = pending.as_ref()?;
                    let details = pending.match_details();
                    let (variant, preset) = pending.setup();
                    let bot = BotProfile::by_id(details.bot)?;
                    let time = preset.map_or_else(|| lang.label("Untimed", "Không đồng hồ").into(), |preset| {
                        let control = preset.time_control();
                        format!("{}+{}", control.base_ms / 60_000, control.increment_ms / 1_000)
                    });
                    Some(view! {
                        <div id="match-intro" role="status">
                            <span class="initials" aria-hidden="true">{lang.label("Y", "B")}</span>
                            <span>{format!("{} · {} · {} {}",
                                lang.label("You", "Bạn"),
                                lang.color(details.human_color),
                                lang.label("target", "mục tiêu"),
                                details.target.get())}</span>
                            <img src=avatar(bot) alt="" width="40" height="40"/>
                            <span>{format!("{} · AI · {} · {}", bot.handle, bot.difficulty(), lang.color(!details.human_color))}</span>
                            <span>{format!("{} · {time}", lang.variant(variant))}</span>
                            {(details.route == AiRoute::WidenedPractice).then_some(lang.label(
                                "Wider range · no nearby AI available",
                                "Mở rộng khoảng Elo · không có AI gần mức",
                            ))}
                        </div>
                    })
                })}
            </div>
            <p id="arena-status" aria-live="polite">{arena.message}</p>
            <p id="local-save-status" role="status">{move || {
                if arena.temporary.get() { lang.label("Temporary game · Not saved", "Ván tạm · Chưa lưu") }
                else if let Some(error) = arena.save_error.get() {
                    if error == StorageError::Version { lang.label("Unsaved · Storage version unsupported. Update the app.", "Chưa lưu · Phiên bản dữ liệu không tương thích. Hãy cập nhật ứng dụng.") }
                    else if error == StorageError::Permission { lang.label("Unsaved · Storage permission denied", "Chưa lưu · Không có quyền lưu trữ") }
                    else if error == StorageError::Capacity { lang.label("Unsaved · Storage full. Download a copy first.", "Chưa lưu · Hết dung lượng. Hãy tải bản sao trước.") }
                    else if error == StorageError::Conflict { lang.label("Unsaved · Another window changed local storage", "Chưa lưu · Cửa sổ khác đã thay đổi bộ nhớ cục bộ") }
                    else { lang.label("Unsaved · Local storage could not commit", "Chưa lưu · Bộ nhớ cục bộ không ghi được") }
                } else if arena.saving.get() { lang.label("Saving", "Đang lưu") }
                else if displayed_game.get().is_some() { lang.label("Saved on this device", "Đã lưu trên thiết bị này") }
                else { "" }
            }}</p>
            {move || matches!(arena.save_error.get(), Some(StorageError::Permission | StorageError::Unavailable | StorageError::Capacity | StorageError::Aborted)).then(|| view! {
                <button id="retry-save" disabled=move || arena.saving.get() on:click=move |_| arena.save()>{lang.label("Retry save", "Thử lưu lại")}</button>
            })}
            {move || matches!(arena.save_error.get(),Some(StorageError::Permission | StorageError::Unavailable)).then(|| view! {
                <button id="play-temporary" disabled=arena.saving on:click=move |_| {
                    if !arena.saving.get_untracked() && matches!(arena.save_error.get_untracked(), Some(StorageError::Permission | StorageError::Unavailable)) {
                        arena.temporary.set(true);
                        arena.writes.update_value(VecDeque::clear);
                        arena.save_error.set(None);
                        arena.message.set("");
                        arena.search();
                    }
                }>{lang.label("Continue without saving · Closing loses this game", "Chơi tạm · Đóng ứng dụng sẽ mất ván này")}</button>
            })}
            {move || (arena.temporary.get() || arena.save_error.get().is_some()).then(|| view! {
                <button id="export-draft" on:click=move |_| {
                    let result = arena.game.with_untracked(|game| game.as_ref()?.draft(time_now()));
                    if !result.is_some_and(|data| crate::library::download("chessrust-draft.json",&data).is_ok()) {
                        arena.message.set(lang.label("Download failed. Your draft is still here.", "Không tải được. Bản nháp vẫn còn."));
                    }
                }>{lang.label("Download a separate copy", "Tải bản sao riêng")}</button>
            })}
            {move || arena.comparison.with(|state| state.as_ref().map(|(_,summary)| {
                let dialog = NodeRef::<leptos::html::Dialog>::new();
                Effect::new(move |_| {
                    if let Some(d) = dialog.get() && d.show_modal().is_err() {
                        arena.comparison.set(None);
                        arena.message.set(lang.label("Cannot open saved game comparison", "Không mở được phần so sánh ván"));
                    }
                });
                let title = lang.label("Compare games","So sánh ván cờ");
                view! {
                    <dialog class="panel" node_ref=dialog aria-label=title on:close=move |_| arena.comparison.set(None)>
                        <h3>{title}</h3>
                        <p>{summary.clone()}</p>
                        <button id="keep-draft" autofocus on:click=move |_| arena.comparison.set(None)>{lang.label("Keep draft","Giữ bản nháp")}</button>
                        <button id="discard-draft" disabled=arena.saving on:click=move |_| arena.compare()>{lang.label("Discard draft and open saved game","Bỏ bản nháp và mở ván đã lưu")}</button>
                    </dialog>
                }
            }))}
            {move || (arena.save_error.get()==Some(StorageError::Conflict)).then(|| view! {
                <button id="compare-game" disabled=arena.saving on:click=move |_| arena.compare()>{lang.label("Compare with saved game","So sánh với ván đã lưu")}</button>
            })}
            {move || displayed_game.get().and_then(|id| arena.game.with_untracked(|game| {
                let game = game.as_ref()?;
                Some(game_view(arena, id, game.human()))
            }))}
            {recovery_list(arena, displayed_game)}
            {crate::local_review::view(arena.worker, active, arena.saving, arena.save_error)}
            <details id="game-audio"><summary>{lang.label("Game audio and vibration", "Âm thanh và rung")}</summary>{arena.audio.controls()}</details>
            {move || match arena.route.get() {
                "" => view! {
                    <h3>{lang.label("Bot Universe", "Vũ trụ AI")}</h3>
                    <ul id="bot-roster">
                        {ROSTER.iter().skip(page.get() * PAGE_SIZE).take(PAGE_SIZE).map(|bot| view! {
                            <li><button on:click=move |_| arena.open(bot.slug)>
                                <img src=avatar(bot) alt="" width="36" height="36"/>{bot.handle}
                            </button></li>
                        }).collect_view()}
                    </ul>
                    <button disabled=move || page.get() == 0 on:click=move |_| page.update(|p| *p -= 1)>{lang.label("Previous opponents", "Đối thủ trước")}</button>
                    <button disabled={move || (page.get() + 1) * PAGE_SIZE >= ROSTER.len()} on:click=move |_| page.update(|p| *p += 1)>{lang.label("More opponents", "Thêm đối thủ")}</button>
                    {move || arena.profiles.with(|profiles| {
                        let rivals = profiles.as_ref().map(OpponentProfiles::rivals).unwrap_or_default();
                        (!rivals.is_empty()).then(|| view! {
                            <h3>{lang.label("Practice rivals", "Đối thủ hay gặp")}</h3>
                            <ul id="practice-rivals">{rivals.into_iter().filter_map(BotProfile::by_id).map(|bot| view! {
                                <li><button on:click=move |_| arena.open(bot.slug)>{bot.handle}</button></li>
                            }).collect_view()}</ul>
                        })
                    })}
                    {move || arena.profiles.with(|profiles| {
                        let Some(profiles) = profiles else { return ().into_any(); };
                        view! {
                            <div class="universe-saved">
                                {saved_opponents(arena, lang.label("Favorites", "Yêu thích"), profiles.favorites())}
                                {saved_opponents(arena, lang.label("Marked rivals", "Đối thủ đánh dấu"), profiles.marked_rivals())}
                            </div>
                        }.into_any()
                    })}
                }.into_any(),
                slug => view! {
                    <button on:click=move |_| arena.open("")>{lang.label("All opponents", "Tất cả đối thủ")}</button>
                    {BotProfile::by_slug(slug).map_or_else(
                        || view! { <p>{lang.label("Opponent unavailable", "Không tìm thấy đối thủ")}</p> }.into_any(),
                        |bot| profile(arena, bot).into_any(),
                    )}
                }.into_any(),
            }}
            {crate::history::view(arena.route, arena.profiles, move |slug| arena.open(slug))}
        </section>
    }
}

fn saved_opponents(arena: Arena, label: &'static str, ids: &BTreeSet<BotId>) -> impl IntoView {
    (!ids.is_empty()).then(|| {
        view! {
            <h4>{label}</h4>
            <ul>{ids.iter().copied().filter_map(BotProfile::by_id).map(|bot| view! {
                <li><button on:click=move |_| arena.open(bot.slug)>{bot.handle}</button></li>
            }).collect_view()}</ul>
        }
    })
}

pub(crate) fn avatar(bot: &BotProfile) -> String {
    // The browser encodes only immutable ASCII SVG resources embedded at build time.
    let svg = window().btoa(bot.avatar).unwrap_or_default();
    format!("data:image/svg+xml;base64,{svg}")
}

fn profile(arena: Arena, bot: &'static BotProfile) -> impl IntoView {
    let lang = crate::settings::display_language();
    view! {
        <article id="bot-profile">
            <img src=avatar(bot) alt="" width="88" height="88"/>
            <h3>{bot.handle}</h3>
            <p>{lang.label("Fictional AI · Estimated practice difficulty ", "AI hư cấu · Độ khó tập ước tính ")}{bot.difficulty()}</p>
            <p>{if RealtimePreset::ALL.into_iter().any(|time| {
                [Variant::Standard, Variant::Chess960].into_iter().any(|variant| bot.qualified_anchor(variant, time).is_some())
            }) {
                lang.label("Qualified anchor for supported ranked configurations", "Mốc chuẩn đủ điều kiện cho các cấu hình xếp hạng được hỗ trợ")
            } else {
                lang.label("No qualified ranked anchor", "Chưa có mốc chuẩn xếp hạng")
            }}</p>
            <p>{bot.style.label()}" · "{bot.description}</p>
            <p>{lang.label("Configured repertoire: ", "Khai cuộc cấu hình: ")}{bot.repertoire}</p>
            <p>{lang.label("Standard and Chess960 · Untimed, Bullet, Blitz and Rapid", "Cờ tiêu chuẩn và Chess960 · Không đồng hồ, Siêu chớp, Chớp và Nhanh")}</p>
            <p id="profile-corpus-totals">{crate::history::corpus_totals(bot.id)}</p>
            <button id="challenge-bot" disabled=move || !arena.ready_for_game()
                on:click=move |_| {
                    arena.request(StartChoice::Challenge(bot.id));
                    if let Some(heading) = document().get_element_by_id("opponents-heading") {
                        heading.scroll_into_view();
                    }
                }>{lang.label("Challenge AI", "Thách đấu AI")}</button>
            <button id="favorite-bot" disabled=move || arena.favorite_writing.get() || arena.profiles.with(Option::is_none)
                on:click=move |_| arena.mark_opponent(bot.id, false)>
                {move || arena.profiles.with(|profiles| {
                    if profiles.as_ref().is_some_and(|p| p.favorites().contains(&bot.id)) {
                        lang.label("Remove favorite", "Bỏ yêu thích")
                    } else { lang.label("Add favorite", "Thêm yêu thích") }
                })}
            </button>
            <button id="rival-bot" disabled=move || arena.favorite_writing.get() || arena.profiles.with(Option::is_none)
                on:click=move |_| arena.mark_opponent(bot.id, true)>
                {move || arena.profiles.with(|profiles| {
                    if profiles.as_ref().is_some_and(|p| p.marked_rivals().contains(&bot.id)) {
                        lang.label("Unmark rival", "Bỏ đánh dấu đối thủ")
                    } else { lang.label("Mark rival", "Đánh dấu đối thủ") }
                })}
            </button>
            <p id="personal-history">{move || arena.profiles.with(|profiles| {
                let variant = arena.variant.get();
                let Some(profiles) = profiles.as_ref() else {
                    return lang.label("Local history unavailable", "Lịch sử cục bộ không khả dụng").into();
                };
                let totals = profiles.head_to_head(bot.id, variant);
                if totals.games() == 0 {
                    lang.label("No completed personal games for this variant", "Chưa có ván cá nhân hoàn chỉnh cho biến thể này").into()
                } else {
                    format!("{} · {} {} · {} {} · {} {} · {} {}",
                        lang.label("Personal practice", "Đấu tập cá nhân"),
                        totals.games(), lang.label("games", "ván"),
                        totals.wins, lang.label("wins", "thắng"),
                        totals.draws, lang.label("draws", "hòa"),
                        totals.losses, lang.label("losses", "thua"))
                }
            })}</p>
        </article>
    }
}

fn recovery_list(arena: Arena, displayed_game: Memo<Option<GameId>>) -> impl IntoView {
    let lang = crate::settings::display_language();
    view! {
        {move || arena.recovery.with(|page| {
            let page = page.as_ref()?;
            let current = displayed_game.get().map(game_id);
            let records = page.records.iter().filter(|row| Some(&row.id) != current.as_ref())
                .map(|row| {
                    let id = row.id.clone();
                    let Data::ActiveGame(game) = &row.data else { return ().into_any() };
                    let label = format!("{} {} · {} · {} {}",
                        lang.label("Recover", "Khôi phục"),
                        lang.variant(game.variant),
                        game.practice.as_ref().map_or(lang.label("Local two players", "Hai người tại chỗ"), |p| p.opponent.handle()),
                        game.moves.len(),
                        lang.label("plies", "nước"));
                    view! {
                        <li><button data-recover-id=row.id.clone() disabled=move || !arena.ready_for_game()
                            on:click=move |_| arena.recover(id.clone())>{label}</button></li>
                    }.into_any()
                }).collect_view();
            let next = page.next.clone();
            Some(view! {
                <ul class="recovery-games">{records}</ul>
                {next.map(|next| view! { <button on:click=move |_| arena.load_recovery(Some(next.clone()))>{lang.label("More recoverable games", "Thêm ván khôi phục")}</button> })}
            })
        })}
    }
}

fn game_view(arena: Arena, id: GameId, human: Option<Color>) -> impl IntoView + use<> {
    let settings = expect_context::<Settings>();
    let facing = board::facing(human.unwrap_or(Color::White), settings);
    let frame = Signal::derive(move || {
        arena.game.with(|game| {
            let game = game.as_ref()?;
            let board = &game.board;
            if board.id() != id {
                return None;
            }
            let cursor = arena.cursor.get();
            let position = match cursor {
                Some(0) => board.initial_position().clone(),
                Some(ply) => Position::from_variant_fen(
                    board.variant(),
                    &board.moves().nth(ply - 1)?.fen_after,
                )
                .ok()?,
                None => board.position().clone(),
            };
            let recent = match cursor {
                Some(0) => None,
                Some(ply) => board.moves().nth(ply - 1),
                None => board.moves().last(),
            };
            Some(Frame {
                position,
                transition: recent
                    .and_then(|mv| record_transition(board.variant(), &mv.fen_before, mv.mv)),
                inspect_targets: cursor.is_none()
                    && board.status() == GameStatus::Ongoing
                    && human.is_none_or(|human| board.position().side_to_move() == human),
            })
        })
    });
    let controls = board::Controls {
        access: Signal::derive(move || {
            arena.game.with(|game| {
                let ctx = game.as_ref()?.context();
                let live = arena.cursor.get().is_none();
                (ctx.key.game == id).then_some(board::Access {
                    key: ctx.key,
                    mode: if live { ctx.mode } else { Mode::Inspect },
                    available: if live {
                        ctx.available
                            && arena.save_error.get().is_none()
                            && arena.confirm.get().is_none()
                    } else {
                        true
                    },
                })
            })
        }),
        interaction: arena.interaction,
        play: Callback::new(move |request| arena.play(request, time_now())),
        premove: human.is_some(),
        save: None,
        suggestions: None,
    };
    let material = Signal::derive(move || {
        arena.game.with(|game| {
            game.as_ref().map_or_else(Material::default, |game| {
                let board = &game.board;
                let cursor = arena.cursor.get().unwrap_or(board.moves().len());
                Material::new(
                    &frame
                        .get()
                        .map_or_else(|| board.position().clone(), |frame| frame.position),
                    board
                        .moves()
                        .take(cursor)
                        .filter_map(|mv| record_transition(board.variant(), &mv.fen_before, mv.mv)),
                )
            })
        })
    });
    let clock = Memo::new(move |_| {
        let now = arena.now.get();
        arena.game.with(|g| {
            g.as_ref()
                .and_then(|g| g.board.clock_view(now).ok().flatten())
        })
    });
    let player = move |color| {
        let bot = arena.game.with_untracked(|g| {
            let practice = g.as_ref()?.practice.as_ref()?;
            (Some(color) != human)
                .then(|| BotProfile::by_id(practice.opponent.id()))
                .flatten()
        });
        let lang = crate::settings::display_language();
        let player = Player {
            name: match (human, bot) {
                (_, Some(bot)) => format!("{} · AI", bot.handle),
                (Some(_), None) => lang.label("You", "Bạn").into(),
                (None, _) => lang.color(color).into(),
            },
            rating_label: if bot.is_some() {
                lang.label("Practice only", "Chỉ đấu tập")
            } else {
                lang.label("Unrated", "Không tính Elo")
            },
            avatar: bot.map(avatar),
            open: Some(Callback::new(move |()| arena.open_profile(color))),
            clock_id: if color == human.unwrap_or(Color::White) {
                "player-clock"
            } else {
                "opponent-clock"
            },
        };
        board::strip(color, player, material, clock.into())
    };
    let lang = crate::settings::display_language();
    view! {
        <article id="practice-game" class:zen=move || arena.zen.get() data-game-id=game_id(id)>
            <div class="workspace">
                <div class="board-column">
                    {move || player(!facing.get())}
                    {board::interactive_board(frame, facing, controls)}
                    {move || player(facing.get())}
                    <button class="zen-exit" on:click=move |_| arena.zen.set(false)>{lang.label("Exit Zen", "Thoát Zen")}</button>
                    {move || arena.quick_sheet.get().map(|color| quick_sheet(arena, color))}
                    {move || arena.zen.get().then(|| view! { <p role="status">{arena.message}</p> })}
                </div>
                <div class="side-panel panel">
                    {board::flip_button(settings)}
                    <button on:click=move |_| arena.zen.set(true)>{lang.label("Zen mode", "Chế độ Zen")}</button>
                    <details>
                        <summary>{lang.label("Board keyboard help", "Phím tắt bàn cờ")}</summary>
                        <p>{lang.label(
                            "Arrow keys move focus. Enter or Space selects a square. Escape clears selection or exits Zen. F flips the focused board.",
                            "Phím mũi tên để di chuyển ô. Enter hoặc Space để chọn ô. Escape để bỏ chọn hoặc thoát Zen. F để lật bàn cờ đang chọn.",
                        )}</p>
                    </details>
                    {move || arena.game.with(|game| game.as_ref().map(|game| game_actions(arena, game)))}
                </div>
            </div>
        </article>
    }
}

fn quick_sheet(arena: Arena, color: Color) -> impl IntoView + use<> {
    let lang = crate::settings::display_language();
    let bot = arena.game.with_untracked(|game| {
        let game = game.as_ref()?;
        (game.human()? != color)
            .then(|| BotProfile::by_id(game.practice.as_ref()?.opponent.id()))
            .flatten()
    });
    view! {
        <aside class="local-quick-sheet panel" role="dialog" aria-label=lang.label("Player profile", "Hồ sơ người chơi")>
            <button autofocus on:click=move |_| arena.close_profile()>{lang.label("Close profile", "Đóng hồ sơ")}</button>
            {move || arena.game.with(|g| g.as_ref().and_then(|game| {
                (game.board.status() == GameStatus::Ongoing && game.board.clock()?.anchor().is_some())
                    .then(|| view! { <p class="profile-clock" role="status">{lang.label(
                        "Clock running while you view this profile",
                        "Đồng hồ vẫn chạy khi bạn xem hồ sơ này",
                    )}</p> })
            }))}
            {bot.map_or_else(
                || view! { <p>{format!("{} · {}", lang.color(color), lang.label("Local player · Unrated", "Người chơi tại chỗ · Không tính Elo"))}</p> }.into_any(),
                |bot| view! { <img src=avatar(bot) width="44" height="44" alt=""/>
                    <p>{bot.handle}{lang.label(" · Fictional AI · Practice difficulty ", " · AI hư cấu · Độ khó tập ")}{bot.difficulty()}</p>
                    <p>{bot.description}</p>
                }.into_any(),
            )}
        </aside>
    }
}

fn browse(arena: Arena, cursor: Option<usize>) {
    arena
        .interaction
        .update(|input| input.position_changed(false));
    arena.cursor.set(cursor);
}

fn game_actions(arena: Arena, game: &LocalGame) -> impl IntoView + use<> {
    let board = &game.board;
    let human = game.human();
    let side = board.position().side_to_move();
    let ongoing = board.status() == GameStatus::Ongoing;
    let paused = matches!(board.status(), GameStatus::Paused(_));
    let human_turn = ongoing && human.is_none_or(|human| human == side);
    let player = human.unwrap_or(side);
    let offer = board.draw_offer();
    let moves = human_turn.then(|| move_options(board.position()));
    let lang = crate::settings::display_language();
    let verdict = board.finalized_record().map(|record| {
        let outcome = record.outcome();
        let result = match outcome.result {
            GameResult::Unfinished => lang.label("Unscored", "Không tính điểm").into(),
            GameResult::Draw => lang.label("Draw", "Hòa").into(),
            GameResult::Win(winner) => {
                format!("{} {}", lang.color(winner), lang.label("wins", "thắng"))
            }
        };
        format!(
            "{result} · {}",
            match outcome.reason {
                chess_core::TerminationReason::Checkmate => lang.label("Checkmate", "Chiếu hết"),
                chess_core::TerminationReason::Resignation { .. } =>
                    lang.label("Resignation", "Đầu hàng"),
                chess_core::TerminationReason::Timeout { .. } => lang.label("Flag", "Hết giờ"),
                chess_core::TerminationReason::AgreedDraw =>
                    lang.label("Agreed draw", "Hòa thỏa thuận"),
                chess_core::TerminationReason::Aborted => lang.label("Aborted", "Đã hủy"),
                chess_core::TerminationReason::Claimed(DrawClaim::ThreefoldRepetition) =>
                    lang.label("Threefold repetition claimed", "Đòi hòa do lặp thế ba lần"),
                chess_core::TerminationReason::Claimed(DrawClaim::FiftyMove) =>
                    lang.label("Fifty-move rule claimed", "Đòi hòa theo luật 50 nước"),
                chess_core::TerminationReason::FivefoldRepetition => lang.label(
                    "Automatic draw by fivefold repetition",
                    "Tự động hòa do lặp thế năm lần"
                ),
                chess_core::TerminationReason::SeventyFiveMove => lang.label(
                    "Automatic draw by the 75-move rule",
                    "Tự động hòa theo luật 75 nước"
                ),
                chess_core::TerminationReason::Stalemate =>
                    lang.label("Stalemate", "Hết nước đi hợp lệ"),
                chess_core::TerminationReason::DeadPosition =>
                    lang.label("Dead position", "Thế cờ không thể chiếu hết"),
                chess_core::TerminationReason::Imported =>
                    lang.label("Imported result", "Kết quả nhập từ tệp"),
                chess_core::TerminationReason::AdjudicationUncertain { .. } => lang.label(
                    "Time expired · Result not adjudicated",
                    "Hết giờ · Chưa phân xử kết quả"
                ),
            }
        )
    });
    let id = game_id(board.id());
    let review = format!("#review/{id}");
    let history = board
        .moves()
        .map(|mv| (mv.ply.0 as usize, mv.san.clone()))
        .collect::<Vec<_>>();
    let plies = history.len();
    let undo = ongoing && plies > 0 && (human.is_none() || human_turn && plies > 1);
    let mode = match game.route {
        Some(AiRoute::Challenge) => lang.label("Direct AI challenge", "Thách đấu AI trực tiếp"),
        Some(AiRoute::RequestedBand) => lang.label("AI practice", "Đấu tập AI"),
        Some(AiRoute::OtherBand) => {
            lang.label("AI practice · Alternate band", "Đấu tập AI · Nhóm thay thế")
        }
        Some(AiRoute::WidenedPractice) => {
            lang.label("AI practice · Widened range", "Đấu tập AI · Mở rộng khoảng")
        }
        None if human.is_some() => lang.label("AI practice", "Đấu tập AI"),
        None => lang.label("Local two players", "Hai người tại chỗ"),
    };
    view! {
        <h3>{format!("{} · {mode}", lang.variant(board.variant()))}</h3>
        {paused.then(|| view! {
            <button id="resume-game" on:click=move |_| {
                arena.audio.unlock();
                arena.apply(time_now(), Action::Resume);
            }>{lang.label("Resume game", "Tiếp tục ván cờ")}</button>
        })}
        {human_turn.then(|| view! {
            <label class="field">{lang.label("Legal moves", "Nước đi hợp lệ")}
                <select id="practice-move" disabled=move || arena.cursor.get().is_some() || arena.save_error.get().is_some() || arena.confirm.get().is_some()
                    on:change=move |event| arena.human_move(&event_target_value(&event))>
                    <option value="">{lang.label("Choose move", "Chọn nước đi")}</option>
                    {moves}
                </select>
            </label>
        })}
        {ongoing.then(|| view! {
            <div class="button-row">
                <button class="secondary" id="resign-practice" on:click=move |_| arena.confirm.set(Some(Action::Resign { side: player }))>{lang.label("Resign", "Đầu hàng")}</button>
                {human_turn.then_some(view! {
                    <button id="offer-draw" disabled=offer.is_some()
                        on:click=move |_| arena.apply(time_now(), Action::OfferDraw { side: player })>{lang.label("Offer draw", "Đề nghị hòa")}</button>
                })}
                {(human.is_none() && offer.is_some()).then(|| view! {
                    <button id="accept-draw" on:click=move |_| {
                        if let Some(by) = offer { arena.apply(time_now(), Action::AcceptDraw { side: !by }); }
                    }>{lang.label("Accept draw", "Chấp nhận hòa")}</button>
                })}
                {human_turn.then(|| claim_dialog(arena, ContextKey::for_game(board)))}
                {undo.then(|| view! {
                    <button id="undo-move" on:click=move |_| {
                        arena.cursor.set(None);
                        arena.apply(time_now(), Action::Undo);
                        if human.is_some() { arena.apply(time_now(), Action::Undo); }
                        arena.search();
                    }>{lang.label("Undo", "Đi lại")}</button>
                })}
                {(human.is_some() && !human_turn).then(|| view! {
                    <button id="retry-ai" on:click=move |_| arena.search()>{lang.label("Retry AI", "Thử lại AI")}</button>
                })}
            </div>
        })}
        {((ongoing || paused) && plies < 2).then(|| view! {
            <button id="abort-game" on:click=move |_| arena.confirm.set(Some(Action::Abort))>{lang.label("Abort game", "Hủy ván")}</button>
        })}
        {move || arena.confirm.get().map(|action| view! {
            <div class="panel" role="alertdialog" aria-label=lang.label("Confirm end of game", "Xác nhận kết thúc ván")>
                <p>{if matches!(action, Action::Abort) { lang.label("Abort this game?", "Hủy ván cờ này?") } else { lang.label("Resign this game?", "Đầu hàng ván cờ này?") }}</p>
                <button id="confirm-end-game" on:click=move |_| {
                    arena.confirm.set(None);
                    arena.apply(time_now(), action);
                }>{lang.label("Confirm", "Xác nhận")}</button>
                <button autofocus on:click=move |_| arena.confirm.set(None)>{lang.label("Keep playing", "Chơi tiếp")}</button>
            </div>
        })}
        {verdict.map(|verdict| view! {
            <p id="local-verdict" role="status">{verdict}" · "{lang.label("Unrated", "Không tính Elo")}</p>
            <button id="rematch-bot" disabled=move || !arena.ready_for_game()
                on:click=move |_| arena.request(StartChoice::Rematch)>
                {if human.is_some() { lang.label("Rematch AI", "Đấu lại AI") } else { lang.label("Rematch", "Đấu lại") }}
            </button>
            {move || (!arena.temporary.get() && arena.ready_for_game()).then(|| view! { <a id="review-game" href=review.clone()>{lang.label("Review game", "Xem lại ván")}</a> })}
        })}
        <h4>{lang.label("Move history", "Biên bản nước đi")}</h4>
        {move || arena.cursor.get().map(|_| view! {
            <button id="return-live" on:click=move |_| browse(arena, None)>{lang.label("Return to live", "Về nước hiện tại")}</button>
        })}
        <div class="local-moves">
            <button on:click=move |_| browse(arena, Some(0))>{lang.label("Start position", "Thế cờ đầu")}</button>
            <ol class="moves">{history.into_iter().map(|(ply, san)| view! {
                <li><button aria-pressed=move || (arena.cursor.get() == Some(ply)).to_string()
                    on:click=move |_| browse(arena, Some(ply))>{san}</button></li>
            }).collect_view()}</ol>
        </div>
    }
}

fn move_options(position: &Position) -> impl IntoView + use<> {
    position
        .legal_moves()
        .into_iter()
        .filter_map(|mv| {
            let uci = position.uci(mv).ok()?;
            let san = position.san(mv).ok()?;
            Some(view! { <option value=uci>{san}</option> })
        })
        .collect_view()
}

fn claim_dialog(arena: Arena, key: ContextKey) -> impl IntoView {
    let lang = crate::settings::display_language();
    let dialog = NodeRef::<leptos::html::Dialog>::new();
    let selected = RwSignal::new(String::new());
    let opened = RwSignal::new(false);
    let blocked = move || {
        arena.cursor.get().is_some()
            || arena.confirm.get().is_some()
            || arena.save_error.get().is_some()
    };
    let preview = move || {
        if !opened.get() {
            return None;
        }
        arena.game.with_untracked(|game| {
            let board = &game.as_ref()?.board;
            if ContextKey::for_game(board) != key {
                return None;
            }
            let uci = selected.get();
            let proposed = if uci.is_empty() {
                None
            } else {
                Some(board.position().parse_uci(&uci).ok()?)
            };
            let claim = [DrawClaim::FiftyMove, DrawClaim::ThreefoldRepetition]
                .into_iter()
                .find(|claim| board.can_claim(*claim, proposed))?;
            let san = proposed
                .and_then(|mv| board.position().san(mv).ok())
                .unwrap_or_default();
            let rule = match claim {
                DrawClaim::ThreefoldRepetition => {
                    lang.label("Claim repetition draw", "Đòi hòa lặp thế cờ")
                }
                DrawClaim::FiftyMove => lang.label("Claim fifty-move draw", "Đòi hòa 50 nước"),
            };
            Some((
                Action::ClaimDraw { claim, proposed },
                format!("{rule} {san}"),
            ))
        })
    };
    let remaining = move || {
        if !opened.get() {
            return None;
        }
        let now = arena.now.get();
        arena.game.with_untracked(|game| {
            let clock = game.as_ref()?.board.clock_view(now).ok()??;
            Some(board::clock_text(
                clock.remaining_ms[clock.active_side? as usize],
            ))
        })
    };
    let title = lang.label("Claim a draw", "Đòi hòa theo luật");
    view! {
        <button id="claim-draw" disabled=blocked on:click=move |_| {
            opened.set(true);
            if let Some(d) = dialog.get_untracked() && d.show_modal().is_err() {
                opened.set(false);
                arena.message.set(lang.label("Cannot open draw options", "Không mở được tùy chọn hòa"));
            }
        }>{title}</button>
        <dialog class="panel" node_ref=dialog aria-label=title on:close=move |_| { opened.set(false); selected.set(String::new()); }>
            <label>{title}
                <select id="claim-move" prop:value=selected autofocus on:change=move |ev| selected.set(event_target_value(&ev))>
                    <option value="">{lang.label("Current position", "Thế cờ hiện tại")}</option>
                    {move || opened.get().then(|| arena.game.with_untracked(|game| {
                        let board = &game.as_ref()?.board;
                        Some(move_options(board.position()))
                    }))}
                </select>
            </label>
            <p>{lang.label("The move will not be played.", "Nước dự định sẽ không được đi.")}</p>
            <span role="timer">{move || remaining().map(|time|format!("{} {time}",lang.label("Clock running","Đồng hồ đang chạy")))}</span>
            <div class="button-row"><button id="submit-claim" disabled=move || blocked() || preview().is_none() on:click=move |_| {
                if let Some(d) = dialog.get_untracked() && d.open() && !untrack(blocked)
                    && let Some((action,_)) = untrack(preview) {
                    d.close();
                    arena.apply(time_now(), action);
                }
            }>{move || preview().map_or_else(||lang.label("Claim unavailable","Chưa đủ điều kiện").to_owned(), |(_,label)| label)}</button>
            <button on:click=move |_| if let Some(d) = dialog.get_untracked() { d.close(); }>{lang.label("Cancel","Hủy")}</button></div>
        </dialog>
    }
}

async fn saved_game(id: &str) -> Result<chess_store::records::Record, StorageError> {
    use chess_store::{
        Key,
        ipc::Request,
        records::Kind,
        web::{library_generation, local_game},
    };
    let generation = library_generation().await?;
    let active = local_game(Request::Read {
        key: Key::new(Kind::ActiveGame, id),
    })
    .await?;
    let finished = local_game(Request::Read {
        key: Key::new(Kind::Game, id),
    })
    .await?;
    if library_generation().await? != generation {
        return Err(StorageError::Conflict);
    }
    match (active, finished) {
        (None, None) => Err(StorageError::Missing),
        (Some(row), None) | (None, Some(row)) if row.id == id => Ok(row),
        _ => Err(StorageError::Invalid),
    }
}
