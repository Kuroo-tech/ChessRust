use std::{collections::BTreeSet, time::Duration};

use chess_bot::{AiChoice, AiPlay, AiRequest, AiRoute, ColorChoice, universe::PendingPractice};
use chess_core::{
    Action, Chess960Start, ChessGame, GameCommand, GameId, GameResult, GameStatus, GameTransition,
    LiveTimeControl, MonotonicMs, MoveProvenance, StartGame, StartPosition, Variant,
    universe::OpponentProfiles, worker,
};
use chess_store::StorageError;
use chess_ui::interaction::{BoardInteraction, ContextKey, MoveRequest};
use leptos::{leptos_dom::helpers::set_timeout, prelude::*};

use super::{Arena, CHECKPOINT_MS, StartChoice, time_now};
use crate::{
    audio::Cue,
    game_lease::GameLease,
    local_game::{LocalGame, game_id},
    worker_client::{Client, Priority},
};

impl Arena {
    pub(crate) fn request(self, choice: StartChoice) {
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

    pub(super) fn start(self, game: LocalGame) {
        let lang = crate::settings::display_language();
        self.active.set(true);
        leptos::task::spawn_local(async move {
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

    pub(super) fn install(self, game: LocalGame, revision: Option<u64>) {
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
        self.router.go("game");
    }

    pub(super) fn tick(self) {
        let now = time_now();
        let has_pending = self.pending.with_untracked(Option::is_some);
        let clock = self.game.with_untracked(|game| {
            game.as_ref().and_then(|game| {
                (game.board.status() == GameStatus::Ongoing)
                    .then(|| game.board.clock_view(now).ok().flatten())
                    .flatten()
            })
        });
        if has_pending || clock.as_ref().is_some_and(|c| c.active_side.is_some()) {
            self.now.set(now);
        }
        if has_pending
            && self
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

    pub(super) fn cancel_search(self) {
        self.search_key.set_value(None);
        self.worker.with_value(|worker| {
            if let Some(worker) = worker {
                Client::stop(worker);
            }
        });
    }

    pub(super) fn search(self) {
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

    pub(super) fn human_move(self, uci: &str) {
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

    pub(super) fn play(self, request: MoveRequest, now: MonotonicMs) {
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

    pub(super) fn receive(self, id: &str, decision: worker::BotResponse) {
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

    pub(super) fn apply(self, now: MonotonicMs, action: Action) {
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

    pub(super) fn worker_failed(self) {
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
}
