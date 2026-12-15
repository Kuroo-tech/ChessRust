use chess_core::{
    Color, GameRecordDto, RecordedGame,
    review_data::{
        Assessment, Checkpoint, Eval, LineEvidence, MateEvidence, MoveClass, Profile, ScoreBound,
        Uncertainty, browser_job,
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
        let lang = crate::settings::display_language();
        self.busy.set(true);
        self.progress.set(None);
        self.revision.set_value(None);
        self.status.set(lang.label(
            "Loading review checkpoint",
            "Đang tải điểm kiểm tra phân tích",
        ));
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
                        self.status.set(lang.label(
                            "Review checkpoint is incompatible",
                            "Điểm kiểm tra phân tích không tương thích",
                        ));
                        return;
                    }
                    self.status.set(
                        if saved.checkpoint.reports.len() == saved.checkpoint.total {
                            lang.label("Review complete", "Phân tích hoàn tất")
                        } else {
                            lang.label("Partial review saved", "Đã lưu phân tích một phần")
                        },
                    );
                    self.progress.set(Some(saved.checkpoint));
                }
                Ok(None) => self
                    .status
                    .set(lang.label("Ready to review", "Sẵn sàng phân tích")),
                _ => self.status.set(lang.label(
                    "Could not read checkpoint. Retry loading.",
                    "Không thể đọc điểm kiểm tra. Hãy tải lại.",
                )),
            }
        });
    }

    fn step(self) {
        self.dispatch(20);
    }

    fn dispatch(self, retries: u8) {
        if self.running.is_disposed()
            || !self.running.get_untracked()
            || self.active.get_untracked()
        {
            return;
        }
        let lang = crate::settings::display_language();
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
                            self.status.set(lang.label(
                                "Review worker failed. Retry from the saved checkpoint.",
                                "Luồng phân tích gặp lỗi. Hãy thử lại từ điểm đã lưu.",
                            ));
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
                            self.status.set(lang.label(
                                "Checkpoint could not be saved. Reload the saved checkpoint.",
                                "Không thể lưu điểm kiểm tra. Hãy tải lại điểm đã lưu.",
                            ));
                            return;
                        }
                        self.revision.set_value(Some(revision));
                        self.progress.set(Some(checkpoint));
                        if length == total {
                            self.running.set(false);
                            self.status
                                .set(lang.label("Review complete", "Phân tích hoàn tất"));
                        } else if self.running.get_untracked() && !self.active.get_untracked() {
                            self.step();
                        } else {
                            self.status.set(
                                lang.label("Partial review saved", "Đã lưu phân tích một phần"),
                            );
                        }
                    });
                })
            })
        });
        if !dispatched {
            // A just-finished computer game can still own the worker while its
            // last search drains. Retry only jobs the worker never accepted.
            if retries > 0 && self.worker.with_value(Option::is_some) {
                self.status
                    .set(lang.label("Preparing review…", "Đang chuẩn bị phân tích…"));
                leptos::leptos_dom::helpers::set_timeout(
                    move || {
                        if self.running.is_disposed() {
                            return;
                        }
                        if !self.running.get_untracked() || self.active.get_untracked() {
                            self.running.set(false);
                            self.busy.set(false);
                            self.status
                                .set(lang.label("Review paused", "Đã tạm dừng phân tích"));
                            return;
                        }
                        self.dispatch(retries - 1);
                    },
                    std::time::Duration::from_millis(100),
                );
                return;
            }
            self.busy.set(false);
            self.running.set(false);
            self.status.set(lang.label(
                "Engine is busy or starting. Retry Review.",
                "Máy cờ đang bận hoặc khởi động. Hãy thử phân tích lại.",
            ));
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
    let lang = crate::settings::display_language();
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
                    lang.label("Finish the active game before opening Review.", "Hãy hoàn tất ván đang chơi trước khi mở Phân tích.")
                } else if saving.get() || save_error.get().is_some() {
                    lang.label("Review opens after the finished game is saved.", "Phân tích mở sau khi ván kết thúc được lưu.")
                } else if game.with(Option::is_some) {
                    lang.label("Saved game unavailable", "Không tìm thấy ván đã lưu")
                } else {
                    lang.label("Opening saved game", "Đang mở ván đã lưu")
                };
                let study = current.as_ref().map(|_| format!("#study/from/{id}"));
                view! {
                    <section id="local-review" class="panel" data-game-id=id>
                        <h3>{lang.label("Game Review", "Xem lại ván cờ")}</h3>
                        {current.map_or_else(
                            || view! { <p role="status">{label}</p> }.into_any(),
                            |game| review(game, worker, active).into_any(),
                        )}
                        <div class="actions">
                            {study.map(|href| view! { <a href=href>{lang.label("Study this game", "Học ván này")}</a> })}
                            <a href="#opponents">{lang.label("Return to Play", "Quay lại Chơi")}</a>
                        </div>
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
    let lang = crate::settings::display_language();
    let size = game.dto().moves.len();
    let finished = game.dto().outcome.result != chess_core::GameResult::Unfinished;
    let outcome = match game.dto().outcome.result {
        chess_core::GameResult::Win(Color::White) => lang.label("White won", "Trắng thắng"),
        chess_core::GameResult::Win(Color::Black) => lang.label("Black won", "Đen thắng"),
        chess_core::GameResult::Draw => lang.label("Draw", "Hòa"),
        chess_core::GameResult::Unfinished => lang.label("Unfinished", "Chưa kết thúc"),
    };
    let summary = format!("{} · {outcome}", lang.variant(game.dto().variant));
    let run = Run {
        worker,
        active,
        game: StoredValue::new(game),
        profile: RwSignal::new(Profile::Quick),
        progress: RwSignal::new(None),
        revision: StoredValue::new(None),
        running: RwSignal::new(false),
        busy: RwSignal::new(false),
        status: RwSignal::new(lang.label(
            "Loading review checkpoint",
            "Đang tải điểm kiểm tra phân tích",
        )),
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
        {(!finished).then_some(lang.label(
            "Engine review is available for completed games. You can explore this position in Study.",
            "Phân tích máy chỉ áp dụng cho ván đã hoàn tất. Bạn có thể khám phá thế cờ trong mục Học.",
        ))}

        <div class="actions">
            <label for="review-profile">{lang.label("Review profile", "Mức phân tích")}</label>
            <select id="review-profile" disabled=move || run.running.get() || run.busy.get()
                on:change=move |event| {
                    run.profile.set(match event_target_value(&event).as_str() {
                        "standard" => Profile::Standard,
                        "deep" => Profile::Deep,
                        _ => Profile::Quick,
                    });
                    run.load();
                }>
                <option value="quick">{lang.label("Quick", "Nhanh")}</option>
                <option value="standard">{lang.label("Standard", "Chuẩn")}</option>
                <option value="deep">{lang.label("Deep", "Sâu")}</option>
            </select>
            <button disabled=move || !finished || size == 0 || run.busy.get() || run.running.get()
                || run.progress.with(|state| state.as_ref().is_some_and(|state| state.reports.len() == size))
                on:click=move |_| { run.running.set(true); run.status.set(lang.label("Review in progress", "Đang phân tích")); run.step(); }>
                {move || if run.progress.with(Option::is_some) { lang.label("Resume review", "Tiếp tục phân tích") } else { lang.label("Run review", "Chạy phân tích") }}
            </button>
            <button hidden=move || run.revision.with_value(Option::is_none) && run.progress.with(Option::is_none) disabled=move || !finished || size == 0 || run.running.get() || run.busy.get()
                || run.revision.with_value(Option::is_none) on:click=move |_| {
                    run.progress.set(None);
                    run.running.set(true);
                    run.status.set(lang.label("Review in progress", "Đang phân tích"));
                    run.step();
                }>{lang.label("Start fresh review", "Phân tích lại từ đầu")}</button>
            <button hidden=move || !run.running.get() disabled=move || !run.running.get() on:click=move |_| {
                run.running.set(false);
                run.status.set(lang.label("Cancelling after current ply", "Đang hủy sau nước hiện tại"));
            }>{lang.label("Cancel review", "Hủy phân tích")}</button>
            <details class="review-technical"><summary>{lang.label("Review details", "Chi tiết phân tích")}</summary>
            <button disabled=move || run.running.get() || run.busy.get() on:click=move |_| run.load()>
                {lang.label("Reload checkpoint", "Tải lại điểm kiểm tra")}
            </button>
        <p>{move || run.progress.with(|state| state.as_ref().map(|state| {
            let key = &state.key;
            format!("{} · {} · WinModel v{} · ≤ {} {}, {} {}, {} ms {}",
                key.versions.engine, key.versions.evaluator, key.model_version,
                key.limits.nodes, lang.label("nodes", "nút"),
                lang.label("depth", "độ sâu"), key.limits.depth,
                key.limits.wall_ms, lang.label("per ply", "mỗi nước"))
        }))}</p>
            </details>
        </div>
        <p id="review-status" role="status">{run.status}</p>
        <progress aria-label=lang.label("Reviewed plies", "Số nước đã phân tích") max=size.max(1) value=move || run.progress.with(|state|
            state.as_ref().map_or(0, |state| state.reports.len())) />
        <p id="review-coverage">{move || run.progress.with(|state| {
            let count = state.as_ref().map_or(0, |state| state.reports.len());
            format!("{count} / {size} {}", lang.label("plies processed", "nước đã xử lý"))
        })}</p>
        <p id="review-accuracy" hidden=move || run.progress.with(Option::is_none)>{move || run.progress.with(|state| {
            state
                .as_ref()
                .filter(|state| state.reports.len() <= state.total && state.total <= chess_core::MAX_GAME_NODES)
                .map_or_else(|| lang.label("ChessRust Accuracy unavailable", "Chưa có Độ chính xác ChessRust").into(), |state| {
                    let side = |color| {
                        let coverage = chess_bot::review::portable_coverage(state, color);
                        let accuracy = coverage.accuracy.map_or_else(|| lang.label("unavailable", "không có").into(), |score| format!("{score:.1}%"));
                        format!("{} {accuracy} ({}/{} {})", lang.color(color), coverage.classified, coverage.eligible, lang.label("classified", "đã phân loại"))
                    };
                    format!("{} · {} · {}", lang.label("ChessRust Accuracy", "Độ chính xác ChessRust"), side(Color::White), side(Color::Black))
                })
        })}</p>
        {move || run.progress.with(|state| {
            let state=state.as_ref()?;
            if state.reports.len()!=size {return None;}
            let mut moments=state.reports.iter().filter_map(|report| match report.assessment {
                Assessment::Confident{class:MoveClass::Mistake | MoveClass::Blunder,loss}=>Some((report,loss)),
                _=>None,
            }).collect::<Vec<_>>();
            if moments.is_empty(){return None;}
            moments.sort_by(|a,b|b.1.total_cmp(&a.1));
            Some(view! {
                <div class="review-moments">
                    <h4>{lang.label("Key moments","Bước ngoặt")}</h4>
                    {moments.into_iter().take(3).map(|(report,_)|{
                        let index=report.ply;
                        let (class,_)=describe(report.assessment);
                        let text=format!("{} · {} {} · {class}",lang.color(report.mover),lang.label("Ply","Nước"),index);
                        view!{<button on:click=move |_|ply.set(index) aria-pressed=move ||(ply.get()==index).to_string()>{text}</button>}
                    }).collect_view()}
                </div>
            })
        })}
        <div class="workspace task20-workspace">
            {crate::study::view(run.game, ply, arrows, principal_variation)}
            <div class="side-panel panel">
                <h4>{lang.label("How the game changed", "Diễn biến ván cờ")}</h4>
                <p>{lang.label(
                    "White above the center line. Outlined points mark engine-reported mate. Gaps indicate unavailable evidence.",
                    "Trắng nằm trên đường giữa. Điểm viền rỗng là chiếu hết. Khoảng trống là chưa đủ dữ liệu.",
                )}</p>
                {move || run.progress.with(|state| state.as_ref().map(|state| graph(state, ply)))}
                {move || report.get().map(|report| {
                    let evaluation = report.played.as_ref().filter(|line| line.bound == ScoreBound::Exact);
                    let value = evaluation.map_or(50.0, |line| 50.0 + 45.0 * height(line.white_score));
                    let comparison = |line: Option<&LineEvidence>| line.map_or_else(|| lang.label("Unavailable", "Không có").into(),
                        |line| format!("{} {} · {} {} · {}{}",
                            lang.label("Mover", "Bên đi"), score(line.mover_score, lang),
                            lang.label("White", "Trắng"), score(line.white_score, lang),
                            match line.bound {
                                ScoreBound::Exact => lang.label("Exact score","Điểm chính xác"),
                                ScoreBound::Lower => lang.label("Lower bound for mover","Cận dưới cho bên đi"),
                                ScoreBound::Upper => lang.label("Upper bound for mover","Cận trên cho bên đi"),
                            }, match line.mate {
                                MateEvidence::None => "",
                                MateEvidence::EngineReported => lang.label(" · Engine reports mate"," · Máy báo chiếu hết"),
                                MateEvidence::Verified => lang.label(" · Verified mate"," · Đã xác minh chiếu hết"),
                            }));
                    let best = comparison(report.best.as_ref());
                    let played = comparison(report.played.as_ref());
                    let (class, explanation) = describe(report.assessment);
                    let variation = report.best.as_ref().map(|best| best.pv.clone());
                    let save = Callback::new(move |()| save_puzzles(run, report.ply));
                    view! {
                        <article id="review-evidence">
                            <h4>{format!("{} {} · {} · {class}", lang.label("Ply", "Nước thứ"), report.ply, lang.color(report.mover))}</h4>
                            <p class="move-note">{explanation}</p>
                            {evaluation.is_some().then(|| view! {
                                <meter aria-label=lang.label("White evaluation indication", "Chỉ báo đánh giá phía Trắng") min=0 max=100 value=value />
                            })}
                            <details><summary>{lang.label("Compare scores and search depth", "So sánh điểm và độ sâu tìm kiếm")}</summary>
                            <p>{format!("{} {best}", lang.label("Best (blue)", "Tốt nhất (xanh dương)"))}</p>
                            <p>{format!("{} {played}", lang.label("Played (gold)", "Đã đi (vàng)"))}</p>
                            <p>{format!("{} {} · {} {} · {} ms", lang.label("Depth", "Độ sâu"), report.evidence_depth, report.total_nodes, lang.label("nodes", "nút"), report.total_wall_ms)}</p>
                            </details>
                            {variation.map(|moves| crate::study::preview(run.game, report.ply, moves))}
                            <button on:click=move |_| save.run(()) disabled=move || run.busy.get()>
                                {lang.label("Save puzzle from this ply", "Lưu bài tập từ nước này")}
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
                    "{} · {}",
                    lang.label(
                        "Insufficient evidence for a comparison",
                        "Chưa đủ dữ liệu để so sánh"
                    ),
                    match reason {
                        Uncertainty::Budget =>
                            lang.label("Search limit reached", "Đã hết hạn mức tìm kiếm"),
                        Uncertainty::IncompleteSearch =>
                            lang.label("Search incomplete", "Tìm kiếm chưa hoàn tất"),
                        Uncertainty::UnverifiedMate =>
                            lang.label("Mate unverified", "Chưa xác minh chiếu hết"),
                        Uncertainty::ConflictingEvidence =>
                            lang.label("Conflicting scores", "Điểm đánh giá mâu thuẫn"),
                        Uncertainty::Boundary =>
                            lang.label("Near a classification threshold", "Gần ngưỡng phân loại"),
                        Uncertainty::DrawClaim =>
                            lang.label("Draw claim possible", "Có thể đòi hòa"),
                    }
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

fn score(value: Eval, lang: crate::settings::DisplayLanguage) -> String {
    match value {
        Eval::Cp(cp) => format!("Cp {cp:+}"),
        Eval::Mate { side, plies } => format!(
            "{} · {} · {plies} {}",
            lang.label("Mate", "Chiếu hết"),
            lang.color(side),
            lang.label("plies", "nước")
        ),
    }
}

fn graph(state: &Checkpoint, ply: RwSignal<usize>) -> impl IntoView + use<> {
    let lang = crate::settings::display_language();
    let total = state.total.max(1);
    let stride = total.div_ceil(512);
    let dots = state.reports.chunks(stride).filter_map(|reports| reports.last()).filter_map(|report| {
        let line = report.played.as_ref().filter(|line| line.bound == ScoreBound::Exact)?;
        let x = 5.0 + 310.0 * report.ply as f64 / total as f64;
        let y = 40.0 - 33.0 * height(line.white_score);
        let index = report.ply;
        Some(view! {
            <circle cx=x cy=y r=move || if ply.get() == index { 5 } else { 3 } class:current=move || ply.get() == index class:mate=matches!(line.white_score, Eval::Mate { .. })
                on:click=move |_| ply.set(index)><title>{format!("{} {index}: {}", lang.label("Ply", "Nước thứ"), score(line.white_score, lang))}</title></circle>
        })
    }).collect_view();
    view! {
        <svg class="review-graph" viewBox="0 0 320 80" role="img" aria-label=lang.label("Played evaluations from White’s perspective", "Đánh giá nước đã đi theo góc nhìn Trắng")>
            <line x1="0" y1="40" x2="320" y2="40" />
            {dots}
        </svg>
    }
}

fn save_puzzles(run: Run, ply: usize) {
    let lang = crate::settings::display_language();
    let Some(puzzle) = run.progress.with(|state| {
        state
            .as_ref()?
            .puzzles
            .iter()
            .find(|puzzle| puzzle.provenance.iter().any(|source| source.ply == ply))
            .cloned()
    }) else {
        run.status.set(lang.label(
            "No verified puzzle was found at this ply",
            "Không tìm thấy bài tập đã xác minh tại nước này",
        ));
        return;
    };
    run.busy.set(true);
    spawn_local(async move {
        let result = crate::trainer::save_puzzle(puzzle).await;
        run.busy.try_set(false);
        run.status.try_set(if result.is_ok() {
            lang.label("Puzzle saved in Library", "Đã lưu bài tập vào Thư viện")
        } else {
            lang.label("Puzzle could not be saved", "Không thể lưu bài tập")
        });
    });
}
