use chess_core::{
    Position, Revision, review_data,
    trainer::{
        AttemptId, AttemptResult, Grade, PuzzleAttempt, PuzzleChallenge, PuzzleId, QueueLimits,
        ReviewClock, ReviewEntry, ReviewEventId, ReviewLog, ReviewProposal, ReviewSource,
        Scheduler, SchedulerParameters, UtcSeconds,
    },
};
use chess_store::{
    Key, StorageError,
    ipc::Request,
    records::{Data, FsrsState, Kind, Puzzle, Record},
    web::{local_game, local_page},
};
use chess_ui::interaction::{BoardInteraction, ContextKey, Mode, MoveRequest};
use leptos::{either::Either, prelude::*, task::spawn_local};
use std::collections::{BTreeMap, BTreeSet};

use crate::{
    board::{self, Access, Controls, Frame},
    settings::Settings,
    ui,
};

pub(crate) fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write;
    let mut text = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        let _ = write!(text, "{byte:02x}");
    }
    text
}

pub(crate) async fn save_puzzle(puzzle: review_data::Puzzle) -> Result<(), StorageError> {
    let source = puzzle.provenance.first().ok_or(StorageError::Invalid)?;
    let position = Position::from_variant_fen(puzzle.variant, &source.root_fen)
        .map_err(|_| StorageError::Invalid)?;
    let solutions = source
        .solutions
        .iter()
        .map(|&mv| position.uci(mv))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| StorageError::Invalid)?;
    let id = hex(&puzzle.id);
    let key = Key::new(Kind::Puzzle, &id);
    let saved = local_game(Request::Read { key }).await?;
    let mut incoming = Puzzle {
        puzzle_id: puzzle.id,
        game_id: crate::local_game::game_id(source.game),
        ply: source
            .ply
            .checked_sub(1)
            .and_then(|ply| u32::try_from(ply).ok())
            .ok_or(StorageError::Invalid)?,
        variant: puzzle.variant,
        initial_fen: source.root_fen.clone(),
        solutions,
    };
    let expected = if let Some(Record {
        revision,
        data: Data::Puzzle(mut old),
        ..
    }) = saved
    {
        let mut changed = false;
        for solution in incoming.solutions {
            if !old.solutions.contains(&solution) && old.solutions.len() < 256 {
                old.solutions.push(solution);
                changed = true;
            }
        }
        if !changed {
            return Ok(());
        }
        incoming = old;
        Some(revision)
    } else {
        None
    };
    local_game(Request::Persist {
        expected_revision: expected,
        record: Box::new(Record {
            id,
            revision: expected.map_or(0, |revision| revision + 1),
            data: Data::Puzzle(incoming),
        }),
    })
    .await?;
    Ok(())
}

#[derive(Default)]
struct Catalog {
    puzzles: BTreeMap<PuzzleId, Puzzle>,
    schedules: BTreeMap<PuzzleId, (u64, FsrsState)>,
    log: ReviewLog,
    high_water: Option<UtcSeconds>,
}

impl Catalog {
    async fn load() -> Result<Self, StorageError> {
        let mut data = Self::default();
        let mut events = Vec::new();
        for kind in [Kind::Puzzle, Kind::FsrsSchedule, Kind::FsrsEvent] {
            let mut after = None;
            loop {
                let page = local_page(Request::Records {
                    kind,
                    after,
                    limit: 50,
                })
                .await?;
                for record in page.records {
                    match record.data {
                        Data::Puzzle(puzzle) => {
                            data.puzzles.insert(puzzle.puzzle_id, puzzle);
                        }
                        Data::FsrsEvent(event) => events.push(event),
                        Data::FsrsSchedule(state) => {
                            data.high_water = data.high_water.max(Some(state.as_of));
                            data.schedules
                                .insert(state.puzzle_id, (record.revision, state));
                        }
                        _ => return Err(StorageError::Invalid),
                    }
                }
                if data.puzzles.len() + data.schedules.len() + events.len() > 100_000 {
                    return Err(StorageError::Capacity);
                }
                after = page.next;
                if after.is_none() {
                    break;
                }
            }
        }
        data.log = ReviewLog::from_entries(events).map_err(|_| StorageError::Invalid)?;
        Ok(data)
    }

    fn clock(&self) -> Option<ReviewClock> {
        Some(ReviewClock {
            observed: UtcSeconds::try_from((js_sys::Date::now() / 1000.0) as i64).ok()?,
            high_water: self.high_water,
        })
    }

    fn scheduler(&self, id: PuzzleId) -> Option<Scheduler> {
        Scheduler::new(
            self.schedules
                .get(&id)
                .map_or_else(SchedulerParameters::default, |(_, state)| {
                    state.parameters.clone()
                }),
        )
        .ok()
    }

    fn latest(&self, id: PuzzleId) -> Option<ReviewEventId> {
        let corrections = self
            .log
            .entries()
            .filter_map(|entry| match entry {
                ReviewEntry::Correction(entry) => Some(entry.target()),
                _ => None,
            })
            .collect::<BTreeSet<_>>();
        self.log
            .entries()
            .filter(|entry| {
                entry.puzzle_id() == id
                    && matches!(entry, ReviewEntry::Review(_))
                    && !corrections.contains(&entry.id())
            })
            .max_by_key(|entry| (entry.timestamp(), entry.id()))
            .map(ReviewEntry::id)
    }
}

#[derive(Clone, Copy)]
struct Trainer {
    pending: crate::update::browser::Pending,
    catalog: RwSignal<Option<Catalog>>,
    card: RwSignal<Option<(PuzzleId, ReviewSource)>>,
    loading: RwSignal<bool>,
    attempt_version: RwSignal<u64>,
    status: RwSignal<&'static str>,
}

impl Trainer {
    fn refresh(self, message: &'static str) {
        self.loading.set(true);
        spawn_local(async move {
            let data = Catalog::load().await;
            if self.loading.is_disposed() {
                return;
            }
            self.loading.set(false);
            match data {
                Ok(catalog) => {
                    self.catalog.set(Some(catalog));
                    self.status.set(message);
                }
                Err(_) => {
                    self.catalog.set(None);
                    self.status.set(crate::settings::display_language().label(
                        "Could not load trainer history. Retry loading.",
                        "Không thể tải lịch sử luyện tập. Hãy tải lại.",
                    ));
                }
            }
        });
    }

    fn commit(self, id: PuzzleId, action: Action) {
        if self.loading.get_untracked() {
            return;
        }
        let proposed = self.catalog.with_untracked(|data| {
            let data = data.as_ref()?;
            let scheduler = data.scheduler(id)?;
            let clock = data.clock()?;
            let event = ReviewEventId::generate().ok()?;
            let ReviewProposal::Append(update) = (match action {
                Action::Grade(attempt, grade) => {
                    data.log.grade(attempt, event, grade, &scheduler, clock)
                }
                Action::Undo(target) => data.log.undo(target, event, &scheduler, clock),
            })
            .ok()?
            else {
                return None;
            };
            let expected = data.schedules.get(&id).map(|(revision, _)| *revision);
            Some(Request::AppendFsrs {
                expected_revision: expected,
                event: Box::new(Record {
                    id: hex(&event.bytes()),
                    revision: 0,
                    data: Data::FsrsEvent(update.entry),
                }),
                schedule: Box::new(Record {
                    id: hex(&id),
                    revision: expected.map_or(0, |revision| revision + 1),
                    data: Data::FsrsSchedule(FsrsState {
                        puzzle_id: id,
                        parameters: scheduler.parameters().clone(),
                        as_of: clock.now(),
                        schedule: update.schedule,
                    }),
                }),
            })
        });
        let lang = crate::settings::display_language();
        let Some(request) = proposed else {
            self.status.set(lang.label(
                "The requested grade or correction is unavailable",
                "Mức đánh giá hoặc chỉnh sửa này không khả dụng",
            ));
            return;
        };
        self.loading.set(true);
        let write = crate::update::browser::begin(self.pending);
        let undo = matches!(action, Action::Undo(_));
        self.status.set(if undo {
            lang.label("Saving correction", "Đang lưu chỉnh sửa")
        } else {
            lang.label("Saving grade", "Đang lưu đánh giá")
        });
        spawn_local(async move {
            let _write = write;
            let result = local_game(request).await;
            if self.loading.is_disposed() {
                return;
            }
            self.refresh(match (result, undo) {
                (Ok(_), false) => lang.label("Grade saved", "Đã lưu đánh giá"),
                (Ok(_), true) => lang.label(
                    "Grade undone. Correction saved.",
                    "Đã hoàn tác đánh giá. Đã lưu chỉnh sửa.",
                ),
                (Err(_), _) => lang.label(
                    "Save failed or history changed. Latest history reloaded.",
                    "Lưu thất bại hoặc lịch sử đã thay đổi. Đã tải lại lịch sử mới nhất.",
                ),
            });
        });
    }
}

#[derive(Clone, Copy)]
enum Action {
    Grade(AttemptResult, Grade),
    Undo(ReviewEventId),
}

pub(crate) fn view(initial: Option<String>) -> impl IntoView {
    let lang = crate::settings::display_language();
    let trainer = Trainer {
        pending: expect_context(),
        catalog: RwSignal::new(None),
        card: RwSignal::new(None),
        loading: RwSignal::new(false),
        attempt_version: RwSignal::new(0),
        status: RwSignal::new(lang.label("Loading trainer", "Đang tải trình luyện tập")),
    };
    let ahead = RwSignal::new(false);
    trainer.refresh(lang.label("Trainer ready", "Trình luyện tập sẵn sàng"));
    let initial = StoredValue::new(initial);
    Effect::new(move |previous| {
        if previous == Some(true) {
            return true;
        }
        trainer.catalog.with(|catalog| {
            let Some(catalog) = catalog else { return false };
            if let Some(id) = initial.with_value(|slug| {
                catalog
                    .puzzles
                    .keys()
                    .find(|id| slug.as_ref().is_some_and(|slug| *slug == hex(*id)))
                    .copied()
            }) {
                trainer.card.set(Some((id, ReviewSource::Manual)));
            }
            true
        })
    });
    let queue = move || {
        trainer.catalog.with(|catalog| {
            let catalog = catalog.as_ref()?;
            let scheduler = Scheduler::new(SchedulerParameters::default()).ok()?;
            let keys = catalog.puzzles.keys().copied().collect();
            catalog
                .log
                .queue(
                    &keys,
                    &scheduler,
                    catalog.clock()?,
                    QueueLimits {
                        ahead_days: if ahead.get() { 3650 } else { 0 },
                        ..QueueLimits::default()
                    },
                )
                .ok()
        })
    };
    let card = Memo::new(move |_| {
        trainer.card.get().and_then(|(id, source)| {
            trainer
                .catalog
                .with(|catalog| Some((catalog.as_ref()?.puzzles.get(&id)?.clone(), source)))
        })
    });
    view! {
        <section class="workspace-page" id="trainer">
            {ui::page_header_plain(
                "trainer-title",
                lang.label("Puzzles", "Bài tập cờ"),
                lang.label(
                    "Unrated tactical training from your reviewed games and FSRS spaced repetition.",
                    "Luyện chiến thuật không tính Elo từ các ván đã xem và lịch ôn tập FSRS.",
                ),
            )}
            <div class="segmented" role="group" aria-label=lang.label("Puzzle modes", "Chế độ bài tập")>
                <button type="button" class="seg-btn active" aria-pressed="true">
                    {lang.label("Personal queue", "Hàng đợi cá nhân")}
                </button>
                <button type="button" class="seg-btn" on:click=move |_| { let _ = window().location().set_hash("train/mate"); }>
                    {lang.label("Mate in one", "Chiếu hết trong một nước")}
                </button>
            </div>
            <div class="card trainer-header-card">
                <div class="trainer-toolbar">
                    <button type="button" class="btn-secondary btn-sm" disabled=trainer.loading
                        on:click=move |_| trainer.refresh(lang.label("Trainer reloaded", "Đã tải lại trình luyện tập"))>
                        {lang.label("Reload trainer", "Tải lại")}
                    </button>
                    <label class="setting-check">
                        <input type="checkbox" on:change=move |event| ahead.set(event_target_checked(&event)) />
                        {lang.label("Review ahead", "Ôn trước hạn")}
                    </label>
                    <span class="badge" aria-live="polite" id="trainer-status">{trainer.status}</span>
                </div>
                <p class="helper-note">{lang.label(
                    "Practice is unrated. Grade a puzzle to schedule your next review.",
                    "Luyện tập không tính Elo. Chỉ khi bạn chọn đánh giá mới cập nhật lịch FSRS.",
                )}</p>
                {move || (!trainer.loading.get() && trainer.catalog.with(|c| c.as_ref().is_some_and(|c| c.puzzles.is_empty()))).then(|| view! {
                    <p class="empty-library"><a href="#library">{lang.label("Open Library","Mở Thư viện")}</a>{lang.label(" and review a finished game. Choose a move and save a puzzle to create your first card.", " và xem lại một ván đã kết thúc. Chọn nước đi rồi lưu bài tập để tạo thẻ đầu tiên.")}</p>
                })}
            </div>
            {move || queue().map(|queue| {
                let sections = [
                    (lang.label("Due", "Đến hạn"), queue.due, ReviewSource::Scheduled),
                    (lang.label("New", "Thẻ mới"), queue.new, ReviewSource::Scheduled),
                    (lang.label("Ahead", "Ôn trước"), queue.ahead, ReviewSource::Manual),
                ];
                view! {
                    <p class="helper-note" id="trainer-queue-counts">{format!("{} {} · {} {}",
                        lang.label("Due today", "Đến hạn hôm nay"), queue.counts.due_today,
                        lang.label("New available", "Thẻ mới sẵn có"), queue.counts.new_available)}</p>
                    <div class="trainer-queues">
                        {sections.into_iter().map(|(label, ids, source)| {
                            let empty = ids.is_empty();
                            view! {
                                <section class="card">
                                    <h4>{label}</h4>
                                    {empty.then(|| view! { <p class="helper-note">{lang.label("No cards in this queue", "Không có thẻ trong hàng đợi này")}</p> })}
                                    <ul class="trainer-card-list">{ids.into_iter().map(|id| {
                                        let puzzle = trainer.catalog.with(|catalog| catalog.as_ref()?.puzzles.get(&id).cloned());
                                        let name = puzzle.map_or_else(
                                            || lang.label("Practice puzzle", "Bài tập luyện").into(),
                                            |puzzle| format!("{} · {} {}", lang.variant(puzzle.variant), lang.label("Ply", "Nước thứ"), puzzle.ply + 1),
                                        );
                                        view! { <li><button type="button" class="btn-ghost btn-sm" on:click=move |_| trainer.card.set(Some((id, source)))>{name}</button></li> }
                                    }).collect_view()}</ul>
                                </section>
                            }
                        }).collect_view()}
                    </div>
                }
            })}
            {move || {
                trainer.attempt_version.get();
                card.get().map(|(puzzle, source)| puzzle_view(trainer, puzzle, source))
            }}
        </section>
    }
}

fn puzzle_view(trainer: Trainer, puzzle: Puzzle, source: ReviewSource) -> impl IntoView {
    let lang = crate::settings::display_language();
    let id = puzzle.puzzle_id;
    let setup = (|| {
        let position = Position::from_variant_fen(puzzle.variant, &puzzle.initial_fen).ok()?;
        let solutions = puzzle
            .solutions
            .iter()
            .map(|solution| position.parse_uci(solution))
            .collect::<Result<Vec<_>, _>>()
            .ok()?;
        let challenge = PuzzleChallenge::new(id, position.clone(), solutions.clone()).ok()?;
        Some((
            position,
            solutions,
            challenge.begin(AttemptId::generate().ok()?, source),
        ))
    })();
    let Some((position, solutions, attempt)) = setup else {
        return Either::Left(
            view! { <p role="status">{lang.label("Puzzle data is unavailable", "Dữ liệu bài tập không khả dụng")}</p> },
        );
    };
    let first = solutions[0];
    let side = position.side_to_move();
    let answer = position
        .san(first)
        .unwrap_or_else(|_| puzzle.solutions[0].clone());
    let hint = chess_ui::interaction::move_squares(&position, first).map_or_else(
        || {
            lang.label("Inspect forcing moves", "Kiểm tra các nước bắt buộc")
                .into()
        },
        |(from, _)| format!("{} {from}", lang.label("Try the piece on", "Thử quân ở ô")),
    );
    let attempt = StoredValue::new(Some(attempt));
    let result = RwSignal::new(None::<AttemptResult>);
    let wrong = RwSignal::new(false);
    let message = RwSignal::new(format!(
        "{} {}",
        lang.color(side),
        lang.label("to move", "đi")
    ));
    let placed = RwSignal::new(position.clone());
    let settings = expect_context::<Settings>();
    let frame = Signal::derive(move || {
        Some(Frame {
            position: placed.get(),
            transition: None,
            inspect_targets: true,
        })
    });
    let access = Signal::derive(move || {
        Some(Access {
            key: ContextKey {
                game: chess_core::GameId(0),
                revision: Revision(0),
                variant: puzzle.variant,
            },
            mode: Mode::Analysis,
            available: !trainer.loading.get() && result.get().is_none(),
        })
    });
    let finish = move || {
        let completed = attempt
            .try_update_value(Option::take)
            .flatten()
            .map(PuzzleAttempt::finish);
        result.set(completed);
    };
    let play = Callback::new(move |request: MoveRequest| {
        if !access
            .get_untracked()
            .is_some_and(|access| access.available && access.key == request.key)
        {
            return;
        }
        let solved = attempt
            .try_update_value(|attempt| {
                attempt
                    .as_mut()
                    .and_then(|attempt| attempt.submit(request.mv).ok())
            })
            .flatten();
        match solved {
            Some(true) => {
                if let Ok(position) = placed.get_untracked().after(request.mv) {
                    placed.set(position);
                }
                message.set(
                    lang.label(
                        "Correct. This move is a verified solution.",
                        "Chính xác. Đây là lời giải đã xác minh.",
                    )
                    .into(),
                );
                finish();
            }
            Some(false) => {
                wrong.set(true);
                message.set(
                    lang.label(
                        "That legal move misses the goal. Try again or reveal the answer.",
                        "Nước đi hợp lệ nhưng chưa đúng mục tiêu. Hãy thử lại hoặc xem đáp án.",
                    )
                    .into(),
                );
            }
            None => {}
        }
    });
    let last = move || trainer.catalog.with(|data| data.as_ref()?.latest(id));
    Either::Right(view! {
        <article class="workspace task20-workspace">
            <div class="board-column">
                {board::interactive_board(frame, board::facing(side, settings), Controls {
                    access, interaction: RwSignal::new(BoardInteraction::default()), play, premove: false,
                    save: None, suggestions: None,
                })}
            </div>
            <div class="side-panel card">
                <div class="review-coach-head">
                    <h4>{lang.label("Find a verified best move", "Tìm nước đi tốt nhất đã xác minh")}</h4>
                    <span class="badge">{lang.label("Unrated", "Không tính Elo")}</span>
                </div>
                <a class="btn-ghost btn-sm" href=format!("#review/{}", puzzle.game_id)>{format!("{} · {} {}", lang.label("Source game", "Ván gốc"), lang.label("Ply", "Nước thứ"), puzzle.ply + 1)}</a>
                <p class="grade-help helper-note">{move || result.get().map(|_| lang.label(
                    "Choose one available grade. Due times are previews until saved.",
                    "Chọn một mức đánh giá khả dụng. Thời hạn là dự kiến cho đến khi lưu.",
                ))}</p>
                <div class="review-coach-card"><p id="trainer-feedback" role="status">{message}</p></div>
                <div class="actions">
                    <button type="button" class="btn-secondary btn-sm" disabled=move || result.get().is_some() on:click=move |_| {
                        attempt.update_value(|attempt| { if let Some(attempt) = attempt { attempt.use_hint(); } });
                        message.set(hint.clone());
                    }>{lang.label("Hint", "Gợi ý")}</button>
                    <button type="button" class="btn-secondary btn-sm" disabled=move || result.get().is_some() on:click=move |_| {
                        attempt.update_value(|attempt| { if let Some(attempt) = attempt { attempt.use_hint(); } });
                        message.set(format!("{} {answer}", lang.label("One verified answer is", "Một đáp án đã xác minh là")));
                        if let Ok(position) = placed.get_untracked().after(first) { placed.set(position); }
                        finish();
                    }>{lang.label("Reveal answer", "Xem đáp án")}</button>
                    <button type="button" class="btn-secondary btn-sm" disabled=move || !wrong.get() || result.get().is_some()
                        on:click=move |_| finish()>{lang.label("End attempt", "Kết thúc lượt")}</button>
                    <button type="button" class="btn-primary btn-sm" disabled=trainer.loading on:click=move |_| {
                        trainer.attempt_version.update(|version| *version += 1);
                    }>{lang.label("Practice again", "Luyện lại")}</button>
                </div>
                {move || result.get().map(|result| {
                    [Grade::Again, Grade::Hard, Grade::Good, Grade::Easy].into_iter().map(|grade| {
                        let grade_label = match grade {
                            Grade::Again => lang.label("Again", "Lại"),
                            Grade::Hard => lang.label("Hard", "Khó"),
                            Grade::Good => lang.label("Good", "Tốt"),
                            Grade::Easy => lang.label("Easy", "Dễ"),
                        };
                        let preview = trainer.catalog.with(|data| {
                            let data = data.as_ref()?;
                            let clock = data.clock()?;
                            let scheduler = data.scheduler(id)?;
                            let ReviewProposal::Append(update) = data.log.grade(result, ReviewEventId::generate().ok()?,
                                grade, &scheduler, clock).ok()? else { return None };
                            let due = i64::from(update.schedule?.due_at);
                            Some(js_sys::Date::new(&wasm_bindgen::JsValue::from_f64(due as f64 * 1000.0)).to_iso_string()
                                .as_string()?.replace('T', " ").replace(".000Z", " UTC"))
                        });
                        let allow = preview.is_some();
                        view! {
                            <div class="grade">
                                <button type="button" class="btn-secondary btn-sm" disabled=move || !allow || trainer.loading.get()
                                    on:click=move |_| trainer.commit(id, Action::Grade(result, grade))>{grade_label}</button>
                                <span>{preview.map_or_else(
                                    || lang.label("Unavailable for this attempt", "Không khả dụng cho lượt này").into(),
                                    |due| format!("{} {due}", lang.label("Due", "Đến hạn")),
                                )}</span>
                            </div>
                        }
                    }).collect_view()
                })}
                <button type="button" class="btn-ghost btn-sm" disabled=move || trainer.loading.get() || last().is_none() on:click=move |_| {
                    if let Some(target) = last() { trainer.commit(id, Action::Undo(target)); }
                }>{lang.label("Undo latest grade", "Hoàn tác đánh giá gần nhất")}</button>
            </div>
        </article>
    })
}

/// Original, unrated exercises. Accept every legal mate, including alternate solutions.
pub(crate) fn mates() -> impl IntoView {
    let lang = crate::settings::display_language();
    let problems = [
        (
            "6k1/5ppp/8/8/8/8/5PPP/R5K1 w - - 0 1",
            lang.label(
                "The pawns block every escape. Bring the rook to the back rank.",
                "Các tốt chặn đường thoát. Đưa xe lên hàng cuối.",
            ),
        ),
        (
            "7k/8/5K2/8/8/8/8/6Q1 w - - 0 1",
            lang.label(
                "Use the king to protect the queen beside the corner.",
                "Dùng vua bảo vệ hậu cạnh góc bàn.",
            ),
        ),
        (
            "6rk/6pp/8/6N1/8/8/8/6K1 w - - 0 1",
            lang.label(
                "Black is boxed in. Jump over the defenders with your knight.",
                "Vua đen bị vây kín. Dùng mã nhảy qua hàng phòng thủ.",
            ),
        ),
    ];
    let index = RwSignal::new(0usize);
    let settings = expect_context::<Settings>();
    view! {
        <section class="workspace-page" id="trainer">
            {ui::page_header_plain(
                "mate-title",
                lang.label("Mate in one", "Chiếu hết trong một nước"),
                lang.label(
                    "Original unrated exercises. Play any legal checkmate, including alternate solutions.",
                    "Bài tập gốc không tính Elo. Mọi nước chiếu hết hợp lệ đều được chấp nhận.",
                ),
            )}
            <div class="segmented" role="group" aria-label=lang.label("Puzzle modes", "Chế độ bài tập")>
                <a class="seg-btn" href="#train">{lang.label("Personal training", "Luyện tập cá nhân")}</a>
                <button type="button" class="seg-btn active" aria-pressed="true">
                    {lang.label("Mate in one", "Chiếu hết trong một nước")}
                </button>
            </div>
            {move || {
                let n=index.get();
                let (fen,tip)=problems[n];
                let start=Position::from_fen(fen).ok()?;
                let placed=RwSignal::new(start.clone());
                let solved=RwSignal::new(false);
                let feedback=RwSignal::new("");
                let key=ContextKey{game:chess_core::GameId(1),revision:Revision(n as u64),variant:chess_core::Variant::Standard};
                let access=Signal::derive(move || Some(Access{key,mode:Mode::Analysis,available:!solved.get()}));
                let frame=Signal::derive(move ||Some(Frame{position:placed.get(),transition:None,inspect_targets:true}));
                let play=Callback::new(move |request:MoveRequest|{
                    if request.key!=key || solved.get_untracked(){return;}
                    if let Ok(next)=start.after(request.mv){
                        if next.in_check() && next.legal_moves().is_empty(){
                            placed.set(next);
                            solved.set(true);
                            feedback.set(lang.label("Checkmate!","Chiếu hết!"));
                        }else{
                            feedback.set(lang.label("Black can escape. Try another move.","Đen vẫn có đường thoát. Thử lại nhé."));
                        }
                    }
                });
                Some(view!{
                    <article class="workspace task20-workspace">
                        <div class="board-column">{board::interactive_board(frame,board::facing(chess_core::Color::White,settings),Controls{
                            access,interaction:RwSignal::new(BoardInteraction::default()),play,premove:false,save:None,suggestions:None,
                        })}</div>
                        <div class="side-panel card">
                            <div class="review-coach-head">
                                <h4>{format!("{} / {} · {}",n+1,problems.len(),lang.label("White to move","Trắng đi"))}</h4>
                                <span class="badge">{lang.label("Unrated", "Không tính Elo")}</span>
                            </div>
                            <div class="review-coach-card">
                                <p class="helper-note">{lang.label("Find the checkmating move on the board.", "Tìm nước chiếu hết trên bàn cờ.")}</p>
                                <p id="mate-feedback" role="status">{feedback}</p>
                                {move || solved.get().then(|| view! { <p class="helper-note">{tip}</p> })}
                            </div>
                            <div class="actions">
                                <button type="button" class="btn-secondary" disabled=solved on:click=move |_|feedback.set(tip)>{lang.label("Hint","Gợi ý")}</button>
                                <button type="button" class="btn-primary" id="next-mate" disabled=move ||!solved.get() on:click=move |_|index.set((n+1)%problems.len())>
                                    {if n+1==problems.len(){lang.label("Play again","Chơi lại")}else{lang.label("Next puzzle","Bài tiếp theo")}}
                                </button>
                            </div>
                        </div>
                    </article>
                })
            }}
        </section>
    }
}
