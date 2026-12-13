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
use leptos::{prelude::*, task::spawn_local};
use std::collections::{BTreeMap, BTreeSet};

use crate::{
    board::{self, Access, Controls, Frame},
    settings::Settings,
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
        game_id: format!("{:032x}", source.game.0),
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
                Err(_) => self
                    .status
                    .set("Could not load trainer history. Retry loading."),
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
        let Some(request) = proposed else {
            self.status
                .set("The requested grade or correction is unavailable");
            return;
        };
        self.loading.set(true);
        let write = crate::update::browser::begin(self.pending);
        let undo = matches!(action, Action::Undo(_));
        self.status.set(if undo {
            "Saving correction"
        } else {
            "Saving grade"
        });
        spawn_local(async move {
            let _write = write;
            let result = local_game(request).await;
            if self.loading.is_disposed() {
                return;
            }
            self.refresh(match (result, undo) {
                (Ok(_), false) => "Grade saved",
                (Ok(_), true) => "Grade undone. Correction saved.",
                (Err(_), _) => "Save failed or history changed. Latest history reloaded.",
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
    let trainer = Trainer {
        pending: expect_context(),
        catalog: RwSignal::new(None),
        card: RwSignal::new(None),
        loading: RwSignal::new(false),
        attempt_version: RwSignal::new(0),
        status: RwSignal::new("Loading trainer"),
    };
    let ahead = RwSignal::new(false);
    trainer.refresh("Trainer ready");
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
        <section class="panel" id="trainer">
            <h3>"Personal trainer"</h3>
            <p aria-live="polite" id="trainer-status">{trainer.status}</p>
            <p>"Practice is unrated. Only an explicit grade updates your FSRS schedule."</p>
            <button disabled=trainer.loading on:click=move |_| trainer.refresh("Trainer reloaded")>"Reload trainer"</button>
            <label><input type="checkbox" on:change=move |event| ahead.set(event_target_checked(&event)) />" Review ahead"</label>
            {move || queue().map(|queue| {
                let sections = [("Due", queue.due, ReviewSource::Scheduled), ("New", queue.new, ReviewSource::Scheduled),
                    ("Ahead", queue.ahead, ReviewSource::Manual)];
                view! {
                    <p id="trainer-queue-counts">{format!("Due today {} · New available {}", queue.counts.due_today, queue.counts.new_available)}</p>
                    <div class="trainer-queues">
                        {sections.into_iter().map(|(label, ids, source)| {
                            let empty = ids.is_empty();
                            view! {
                                <section><h4>{label}</h4>
                                {empty.then_some("No cards in this queue")}
                                <ul>{ids.into_iter().map(|id| {
                                    let puzzle = trainer.catalog.with(|catalog| catalog.as_ref()?.puzzles.get(&id).cloned());
                                    let name = puzzle.map_or("Practice puzzle".into(), |puzzle| format!("{:?} · Ply {}", puzzle.variant, puzzle.ply + 1));
                                    view! { <li><button on:click=move |_| trainer.card.set(Some((id, source)))>{name}</button></li> }
                                }).collect_view()}</ul></section>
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
        return view! { <p role="status">"Puzzle data is unavailable"</p> }.into_any();
    };
    let first = solutions[0];
    let side = position.side_to_move();
    let answer = position
        .san(first)
        .unwrap_or_else(|_| puzzle.solutions[0].clone());
    let hint = chess_ui::interaction::move_squares(&position, first)
        .map_or("Inspect forcing moves".into(), |(from, _)| {
            format!("Try the piece on {from}")
        });
    let attempt = StoredValue::new(Some(attempt));
    let result = RwSignal::new(None::<AttemptResult>);
    let wrong = RwSignal::new(false);
    let message = RwSignal::new(format!("{side:?} to move"));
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
                message.set("Correct. This move is a verified solution.".into());
                finish();
            }
            Some(false) => {
                wrong.set(true);
                message
                    .set("That legal move misses the goal. Try again or reveal the answer.".into());
            }
            None => {}
        }
    });
    let last = move || trainer.catalog.with(|data| data.as_ref()?.latest(id));
    view! {
        <article class="workspace task20-workspace">
            <div class="board-column">
                {board::interactive_board(frame, board::facing(side, settings), Controls {
                    access, interaction: RwSignal::new(BoardInteraction::default()), play, premove: false,
                    save: None, suggestions: None,
                })}
            </div>
            <div class="panel">
                <h4>"Find a verified best move"</h4>
                <a href=format!("#review/{}", puzzle.game_id)>{format!("Source game · Ply {}", puzzle.ply + 1)}</a>
                <p class="grade-help">{move || result.get().map(|_| "Choose one available grade. Due times are previews until saved.")}</p>
                <p id="trainer-feedback" role="status">{message}</p>
                <div class="actions">
                    <button disabled=move || result.get().is_some() on:click=move |_| {
                        attempt.update_value(|attempt| { if let Some(attempt) = attempt { attempt.use_hint(); } });
                        message.set(hint.clone());
                    }>"Hint"</button>
                    <button disabled=move || result.get().is_some() on:click=move |_| {
                        attempt.update_value(|attempt| { if let Some(attempt) = attempt { attempt.use_hint(); } });
                        message.set(format!("One verified answer is {answer}"));
                        if let Ok(position) = placed.get_untracked().after(first) { placed.set(position); }
                        finish();
                    }>"Reveal answer"</button>
                    <button disabled=move || !wrong.get() || result.get().is_some()
                        on:click=move |_| finish()>"End attempt"</button>
                    <button disabled=trainer.loading on:click=move |_| {
                        trainer.attempt_version.update(|version| *version += 1);
                    }>"Practice again"</button>
                </div>
                {move || result.get().map(|result| {
                    [Grade::Again, Grade::Hard, Grade::Good, Grade::Easy].into_iter().map(|grade| {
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
                                <button disabled=move || !allow || trainer.loading.get()
                                    on:click=move |_| trainer.commit(id, Action::Grade(result, grade))>{format!("{grade:?}")}</button>
                                <span>{preview.map_or_else(|| "Unavailable for this attempt".into(), |due| format!("Due {due}"))}</span>
                            </div>
                        }
                    }).collect_view()
                })}
                <button disabled=move || trainer.loading.get() || last().is_none() on:click=move |_| {
                    if let Some(target) = last() { trainer.commit(id, Action::Undo(target)); }
                }>"Undo latest grade"</button>
            </div>
        </article>
    }.into_any()
}
