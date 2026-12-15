use std::collections::VecDeque;

use chess_core::{Action, GameId, GameStatus, MonotonicMs};
use chess_store::{
    Key, StorageError,
    ipc::Request,
    records::{Data, Kind, Record},
    web::{library_generation, local_game},
};
use leptos::{prelude::*, task::spawn_local};

use super::{Arena, time_now};
use crate::{
    game_lease::GameLease,
    local_game::{LocalGame, game_id},
};

impl Arena {
    pub(super) fn checkpoint_now(self) {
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

    pub(super) fn enqueue_save(self, now: MonotonicMs) {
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

    pub(super) fn save(self) {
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

    pub(super) fn compare(self) {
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
            self.router.go(&format!("review/{id}"));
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

    pub(super) fn load_recovery(self, after: Option<String>) {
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

    pub(crate) fn recover(self, id: String) {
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
            let latest = local_game(Request::Read {
                key: Key::new(Kind::ActiveGame, &id),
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
}

pub(super) fn recovery_list(arena: Arena, displayed_game: Memo<Option<GameId>>) -> impl IntoView {
    let lang = crate::settings::display_language();
    view! {
        {move || arena.recovery.with(|page| {
            let page = page.as_ref()?;
            let current = displayed_game.get().map(game_id);
            let rows: Vec<_> = page.records.iter().filter(|row| Some(&row.id) != current.as_ref())
                .filter_map(|row| {
                    let id = row.id.clone();
                    let Data::ActiveGame(game) = &row.data else { return None; };
                    let opponent = game.practice.as_ref().map_or(
                        lang.label("Local two players", "Hai người tại chỗ"),
                        |p| p.opponent.handle(),
                    );
                    let meta = format!(
                        "{} · {} · {}",
                        lang.variant(game.variant),
                        crate::ui::format_time_control(game.time_control, lang),
                        crate::ui::format_move_count(game.moves.len(), lang),
                    );
                    Some(view! {
                        <li class="recovery-row">
                            <div class="recovery-meta">
                                <strong>{opponent.to_owned()}</strong>
                                <small class="muted">{meta}</small>
                            </div>
                            <button type="button" class="btn-secondary btn-sm" data-recover-id=row.id.clone()
                                disabled=move || !arena.ready_for_game()
                                on:click=move |_| arena.recover(id.clone())>
                                {lang.label("Resume", "Tiếp tục")}
                            </button>
                        </li>
                    })
                }).collect();
            if rows.is_empty() && page.next.is_none() {
                return None;
            }
            let next = page.next.clone();
            Some(view! {
                <div class="card recovery-card">
                    <h4>{lang.label("Paused games on this device", "Ván tạm dừng trên thiết bị")}</h4>
                    <ul class="recovery-games">{rows}</ul>
                    {next.map(|next| view! {
                        <button type="button" class="btn-ghost btn-sm"
                            on:click=move |_| arena.load_recovery(Some(next.clone()))>
                            {lang.label("More recoverable games", "Thêm ván khôi phục")}
                        </button>
                    })}
                </div>
            })
        })}
    }
}

async fn saved_game(id: &str) -> Result<Record, StorageError> {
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
