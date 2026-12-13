use chess_core::{
    Color, GameRecordDto, RecordedGame,
    review_data::{
        Assessment, Checkpoint, Eval, LineEvidence, MoveClass, Profile, ScoreBound, browser_job,
    },
};
use chess_store::{
    Key,
    ipc::Request,
    records::{Data, Kind, Record, StoredCheckpoint},
    web::local_game,
};
use leptos::{ev, leptos_dom::helpers::window_event_listener, prelude::*, task::spawn_local};

use crate::worker_client::{Client, Handle};

fn fragment() -> String {
    window().location().hash().unwrap_or_default()
}

#[derive(Clone, Copy)]
struct Run {
    worker: StoredValue<Option<Handle>, LocalStorage>,
    game: StoredValue<RecordedGame>,
    profile: RwSignal<Profile>,
    progress: RwSignal<Option<Checkpoint>>,
    revision: StoredValue<Option<u64>>,
    running: RwSignal<bool>,
    busy: RwSignal<bool>,
    status: RwSignal<&'static str>,
    active: RwSignal<bool>,
}

impl Run {
    fn id(self) -> String {
        self.game
            .with_value(|game| format!("{}-{:?}", game.dto().id, self.profile.get_untracked()))
    }

    fn load(self) {
        self.busy.set(true);
        self.progress.set(None);
        self.revision.set_value(None);
        self.status.set("Loading review checkpoint");
        let id = self.id();
        spawn_local(async move {
            let row = local_game(Request::Read {
                key: Key::new(Kind::ReviewCheckpoint, id),
            })
            .await;
            if self.busy.is_disposed() {
                return;
            }
            self.busy.set(false);
            match row {
                Ok(Some(Record {
                    data: Data::ReviewCheckpoint(saved),
                    revision,
                    ..
                })) => {
                    let valid = self.game.with_value(|game| {
                        saved.checkpoint.key.profile == self.profile.get_untracked()
                            && saved.checkpoint.validates(
                                game,
                                &game
                                    .dto()
                                    .moves
                                    .iter()
                                    .map(|mv| (mv.uci.as_str(), None))
                                    .collect::<Vec<_>>(),
                            )
                    });
                    self.revision.set_value(Some(revision));
                    if !valid {
                        self.status.set("Review checkpoint is incompatible");
                        return;
                    }
                    self.status.set(
                        if saved.checkpoint.reports.len() == saved.checkpoint.total {
                            "Review complete"
                        } else {
                            "Partial review saved"
                        },
                    );
                    self.progress.set(Some(saved.checkpoint));
                }
                Ok(None) => self.status.set("Ready to review"),
                _ => self.status.set("Could not read checkpoint. Retry loading."),
            }
        });
    }

    fn step(self) {
        if self.running.is_disposed()
            || !self.running.get_untracked()
            || self.active.get_untracked()
        {
            return;
        }
        self.busy.set(true);
        let game = self.game.with_value(|game| game.dto().clone());
        let key = self.id();
        let saved_revision = self.revision.get_value();
        let request = browser_job::Request {
            sequence: 0,
            game,
            profile: self.profile.get_untracked(),
            checkpoint: self.progress.get_untracked(),
        };
        let dispatched = self.worker.with_value(|worker| {
            worker.as_ref().is_some_and(|worker| {
                Client::review_ply(worker, request, move |reply| {
                    spawn_local(async move {
                        if self.running.is_disposed() {
                            return;
                        }
                        let Some(checkpoint) = reply else {
                            self.running.set(false);
                            self.busy.set(false);
                            self.status
                                .set("Review worker failed. Retry from the saved checkpoint.");
                            return;
                        };
                        let length = checkpoint.reports.len();
                        let total = checkpoint.total;
                        let revision = saved_revision.map_or(0, |revision| revision + 1);
                        let game_id = self.game.with_value(|game| game.dto().id.clone());
                        let result = local_game(Request::Persist {
                            expected_revision: saved_revision,
                            record: Box::new(Record {
                                id: key,
                                revision,
                                data: Data::ReviewCheckpoint(StoredCheckpoint {
                                    game_id,
                                    analysis_tree_id: None,
                                    path: Vec::new(),
                                    checkpoint: checkpoint.clone(),
                                }),
                            }),
                        })
                        .await;
                        if self.running.is_disposed() {
                            return;
                        }
                        self.busy.set(false);
                        if result.is_err() {
                            self.running.set(false);
                            self.status
                                .set("Checkpoint could not be saved. Reload the saved checkpoint.");
                            return;
                        }
                        self.revision.set_value(Some(revision));
                        self.progress.set(Some(checkpoint));
                        if length == total {
                            self.running.set(false);
                            self.status.set("Review complete");
                        } else if self.running.get_untracked() && !self.active.get_untracked() {
                            self.step();
                        } else {
                            self.status.set("Partial review saved");
                        }
                    });
                })
            })
        });
        if !dispatched {
            self.busy.set(false);
            self.running.set(false);
            self.status.set("Engine is busy or starting. Retry Review.");
        }
    }
}

pub(super) fn view(
    worker: StoredValue<Option<Handle>, LocalStorage>,
    active: RwSignal<bool>,
    saving: RwSignal<bool>,
    save_error: RwSignal<Option<chess_store::StorageError>>,
) -> impl IntoView {
    let route = RwSignal::new(fragment());
    let change = window_event_listener(ev::hashchange, move |_| route.set(fragment()));
    on_cleanup(move || change.remove());
    let game = RwSignal::new(None::<Option<GameRecordDto>>);
    let generation = StoredValue::new(0_u64);
    Effect::new(move |_| {
        let path = route.get();
        let ready = !active.get() && !saving.get() && save_error.get().is_none();
        generation.update_value(|value| *value += 1);
        let token = generation.get_value();
        game.set(None);
        let Some(id) = path
            .strip_prefix("#review/")
            .filter(|id| {
                ready
                    && id.len() == 32
                    && id
                        .bytes()
                        .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
            })
            .map(str::to_owned)
        else {
            return;
        };
        spawn_local(async move {
            let record = local_game(Request::Read {
                key: Key::new(Kind::Game, &id),
            })
            .await;
            if generation.try_get_value() != Some(token)
                || fragment() != path
                || active.get_untracked()
            {
                return;
            }
            game.set(Some(match record {
                Ok(Some(Record {
                    data: Data::Game(dto),
                    ..
                })) if dto.id == id => Some(dto),
                _ => None,
            }));
        });
    });
    move || {
        route
            .with(|route| route.strip_prefix("#review/").map(str::to_owned))
            .map(|id| {
                let current = game
                    .get()
                    .flatten()
                    .filter(|dto| dto.id == id)
                    .and_then(|dto| RecordedGame::from_dto(dto).ok());
                let label = if active.get() {
                    "Finish the active game before opening Review."
                } else if saving.get() || save_error.get().is_some() {
                    "Review opens after the finished game is saved."
                } else if game.with(Option::is_some) {
                    "Saved game unavailable"
                } else {
                    "Opening saved game"
                };
                let study = current.as_ref().map(|_| format!("#study/from/{id}"));
                view! {
                    <section id="local-review" class="panel" data-game-id=id>
                        <h3>"Review selected game"</h3>
                        {current.map_or_else(
                            || view! { <p role="status">{label}</p> }.into_any(),
                            |game| review(game, worker, active).into_any(),
                        )}
                        {study.map(|href| view! { <a href=href>"Study this game"</a> })}
                        <a href="#opponents">"Return to Play"</a>
                    </section>
                }
            })
    }
}

fn review(
    game: RecordedGame,
    worker: StoredValue<Option<Handle>, LocalStorage>,
    active: RwSignal<bool>,
) -> impl IntoView {
    let size = game.dto().moves.len();
    let finished = game.dto().outcome.result != chess_core::GameResult::Unfinished;
    let summary = format!(
        "{:?} · {:?} · {} plies",
        game.dto().variant,
        game.dto().outcome.result,
        size
    );
    let run = Run {
        worker,
        active,
        game: StoredValue::new(game),
        profile: RwSignal::new(Profile::Quick),
        progress: RwSignal::new(None),
        revision: StoredValue::new(None),
        running: RwSignal::new(false),
        busy: RwSignal::new(false),
        status: RwSignal::new("Loading review checkpoint"),
    };
    let ply = RwSignal::new(0_usize);
    run.load();
    let report = Memo::new(move |_| {
        run.progress.with(|state| {
            state
                .as_ref()?
                .reports
                .get(ply.get().checked_sub(1)?)
                .cloned()
        })
    });
    let principal_variation = Signal::derive(move || {
        report.with(|report| Some(report.as_ref()?.best.as_ref()?.pv.clone()))
    });
    let arrows = Signal::derive(move || {
        report.with(|report| {
            let Some(report) = report else {
                return Vec::new();
            };
            report
                .best
                .iter()
                .filter_map(|line| line.pv.first().copied())
                .map(|mv| (mv, chess_ui::interaction::Ink::Blue))
                .chain(std::iter::once((
                    report.played_move,
                    chess_ui::interaction::Ink::Gold,
                )))
                .collect()
        })
    });
    view! {
        <p>{summary}</p>
        {(!finished).then_some("Engine review is available for completed games. You can explore this position in Study.")}

        <div class="actions">
            <label for="review-profile">"Review profile"</label>
            <select id="review-profile" disabled=move || run.running.get() || run.busy.get()
                on:change=move |event| {
                    run.profile.set(match event_target_value(&event).as_str() {
                        "standard" => Profile::Standard,
                        "deep" => Profile::Deep,
                        _ => Profile::Quick,
                    });
                    run.load();
                }>
                <option value="quick">"Quick"</option>
                <option value="standard">"Standard"</option>
                <option value="deep">"Deep"</option>
            </select>
            <button disabled=move || !finished || size == 0 || run.busy.get() || run.running.get()
                || run.progress.with(|state| state.as_ref().is_some_and(|state| state.reports.len() == size))
                on:click=move |_| { run.running.set(true); run.status.set("Review in progress"); run.step(); }>
                {move || if run.progress.with(Option::is_some) { "Resume review" } else { "Run review" }}
            </button>
            <button disabled=move || !finished || size == 0 || run.running.get() || run.busy.get()
                || run.revision.with_value(Option::is_none) on:click=move |_| {
                    run.progress.set(None);
                    run.running.set(true);
                    run.status.set("Review in progress");
                    run.step();
                }>"Start fresh review"</button>
            <button disabled=move || !run.running.get() on:click=move |_| {
                run.running.set(false);
                run.status.set("Cancelling after current ply");
            }>"Cancel review"</button>
            <button disabled=move || run.running.get() || run.busy.get() on:click=move |_| run.load()>
                "Reload checkpoint"
            </button>
        </div>
        <p id="review-status" role="status">{run.status}</p>
        <progress aria-label="Reviewed plies" max=size.max(1) value=move || run.progress.with(|state|
            state.as_ref().map_or(0, |state| state.reports.len())) />
        <p id="review-coverage">{move || run.progress.with(|state| {
            let count = state.as_ref().map_or(0, |state| state.reports.len());
            format!("{count} / {size} plies processed")
        })}</p>
        <p>{move || run.progress.with(|state| state.as_ref().map(|state| {
            let key = &state.key;
            format!("{} · {} · WinModel v{} · ≤ {} nodes, depth {}, {} ms per ply",
                key.versions.engine, key.versions.evaluator, key.model_version,
                key.limits.nodes, key.limits.depth, key.limits.wall_ms)
        }))}</p>
        <p id="review-accuracy">{move || run.progress.with(|state| {
            state.as_ref().and_then(|state| chess_bot::review::Checkpoint::from_portable(state.clone()).ok())
                .map_or("ChessRust Accuracy unavailable".into(), |state| {
                    let side = |color| {
                        let coverage = state.coverage(color);
                        let accuracy = coverage.accuracy.map_or("unavailable".into(), |score| format!("{score:.1}%"));
                        format!("{color:?} {accuracy} ({}/{} classified)", coverage.classified, coverage.eligible)
                    };
                    format!("ChessRust Accuracy · {} · {}", side(Color::White), side(Color::Black))
                })
        })}</p>
        <div class="workspace task20-workspace">
            {crate::study::view(run.game, ply, arrows, principal_variation)}
            <div class="side-panel panel">
                <h4>"Evaluation by ply"</h4>
                <p>"White above the center line. Outlined points mark engine-reported mate. Gaps indicate unavailable evidence."</p>
                {move || run.progress.with(|state| state.as_ref().map(|state| graph(state, ply)))}
                {move || report.get().map(|report| {
                    let evaluation = report.played.as_ref().filter(|line| line.bound == ScoreBound::Exact);
                    let value = evaluation.map_or(50.0, |line| 50.0 + 45.0 * height(line.white_score));
                    let comparison = |line: Option<&LineEvidence>| line.map_or("Unavailable".into(),
                        |line| format!("Mover {} · White {} · {:?} · {:?}", score(line.mover_score), score(line.white_score), line.bound, line.mate));
                    let best = comparison(report.best.as_ref());
                    let played = comparison(report.played.as_ref());
                    let (class, explanation) = describe(report.assessment);
                    let variation = report.best.as_ref().map(|best| best.pv.clone());
                    let save = Callback::new(move |()| save_puzzles(run, report.ply));
                    view! {
                        <article id="review-evidence">
                            <h4>{format!("Ply {} · {:?} · {class}", report.ply, report.mover)}</h4>
                            <p class="move-note">{explanation}</p>
                            {evaluation.is_some().then(|| view! {
                                <meter aria-label="White evaluation indication" min=0 max=100 value=value />
                            })}
                            <details><summary>"Compare scores and search depth"</summary>
                            <p>{format!("Best (blue) {best} · Played (gold) {played}")}</p>
                            <p>{format!("Depth {} · {} nodes · {} ms", report.evidence_depth, report.total_nodes, report.total_wall_ms)}</p>
                            </details>
                            {variation.map(|moves| crate::study::preview(run.game, report.ply, moves))}
                            <button on:click=move |_| save.run(()) disabled=move || run.busy.get()>
                                "Save puzzle from this ply"
                            </button>
                        </article>
                    }
                })}
            </div>
        </div>
    }
}

fn describe(assessment: Assessment) -> (&'static str, String) {
    let lang = crate::settings::display_language();
    let (class, loss) = match assessment {
        Assessment::Unknown(reason) => {
            return (
                lang.label("Unknown", "Chưa phân loại"),
                format!(
                    "{} · {reason:?}",
                    lang.label(
                        "Insufficient evidence for a comparison",
                        "Chưa đủ dữ liệu để so sánh"
                    )
                ),
            );
        }
        Assessment::Confident { class, loss } => (class, loss),
    };
    let name = match class {
        MoveClass::Best => lang.label("Best", "Tốt nhất"),
        MoveClass::Accurate => lang.label("Accurate", "Chính xác"),
        MoveClass::Inaccuracy => lang.label("Inaccuracy", "Thiếu chính xác"),
        MoveClass::Mistake => lang.label("Mistake", "Sai lầm"),
        MoveClass::Blunder => lang.label("Blunder", "Sai lầm nghiêm trọng"),
    };
    let text = lang.label(
        "Model score loss against the best line from this position",
        "Mức giảm điểm mô hình so với phương án tốt nhất từ thế cờ này",
    );
    (name, format!("{text} · {loss:.3}"))
}

fn height(score: Eval) -> f64 {
    match score {
        Eval::Cp(cp) => (f64::from(cp) / 400.0).tanh(),
        Eval::Mate {
            side: Color::White, ..
        } => 1.0,
        Eval::Mate { .. } => -1.0,
    }
}

fn score(value: Eval) -> String {
    match value {
        Eval::Cp(cp) => format!("Cp {cp:+}"),
        Eval::Mate { side, plies } => format!("Mate · {side:?} · {plies} plies"),
    }
}

fn graph(state: &Checkpoint, ply: RwSignal<usize>) -> impl IntoView + use<> {
    let total = state.total.max(1);
    let stride = total.div_ceil(512);
    let dots = state.reports.chunks(stride).filter_map(|reports| reports.last()).filter_map(|report| {
        let line = report.played.as_ref().filter(|line| line.bound == ScoreBound::Exact)?;
        let x = 5.0 + 310.0 * report.ply as f64 / total as f64;
        let y = 40.0 - 33.0 * height(line.white_score);
        let index = report.ply;
        Some(view! {
            <circle cx=x cy=y r=move || if ply.get() == index { 5 } else { 3 } class:current=move || ply.get() == index class:mate=matches!(line.white_score, Eval::Mate { .. })
                on:click=move |_| ply.set(index)><title>{format!("Ply {index}: {}", score(line.white_score))}</title></circle>
        })
    }).collect_view();
    view! {
        <svg class="review-graph" viewBox="0 0 320 80" role="img" aria-label="Played evaluations from White’s perspective">
            <line x1="0" y1="40" x2="320" y2="40" />
            {dots}
        </svg>
    }
}

fn save_puzzles(run: Run, ply: usize) {
    let Some(puzzle) = run.progress.with(|state| {
        state
            .as_ref()?
            .puzzles
            .iter()
            .find(|puzzle| puzzle.provenance.iter().any(|source| source.ply == ply))
            .cloned()
    }) else {
        run.status.set("No verified puzzle was found at this ply");
        return;
    };
    run.busy.set(true);
    spawn_local(async move {
        let result = crate::trainer::save_puzzle(puzzle).await;
        run.busy.try_set(false);
        run.status.try_set(if result.is_ok() {
            "Puzzle saved in Library"
        } else {
            "Puzzle could not be saved"
        });
    });
}
