use chess_core::{
    Color, GameRecordDto, GameResult, Move, RecordedGame,
    review_data::{
        Assessment, Checkpoint, Eval, LineEvidence, MateEvidence, MoveClass, PlyReport, Profile,
        ScoreBound, Uncertainty, browser_job,
    },
};
use chess_store::{
    Key,
    ipc::Request,
    records::{Data, Kind, Record, StoredCheckpoint},
    web::local_game,
};
use leptos::{
    either::Either, ev, leptos_dom::helpers::window_event_listener, prelude::*, task::spawn_local,
};

use crate::{
    study::{RetryPrompt, RetryResult},
    ui::{
        ICON_ARROW_RIGHT, ICON_PLAY, ICON_STAR, NotationMove, format_move_count, format_result,
        icon, notation_grid, page_header, player_names,
    },
    worker_client::{Client, Handle},
};

fn fragment() -> String {
    window().location().hash().unwrap_or_default()
}

#[derive(Clone)]
struct PlyInfo {
    ply: usize,
    move_no: u64,
    is_white: bool,
    san: String,
    before_fen: String,
}

fn collect_ply_infos(game: &RecordedGame) -> Vec<PlyInfo> {
    let mut pos = game.initial_position().clone();
    let mut out = Vec::with_capacity(game.dto().moves.len());
    for (idx, entry) in game.dto().moves.iter().enumerate() {
        let Ok(mv) = pos.parse_uci(&entry.uci) else {
            break;
        };
        let is_white = pos.side_to_move() == Color::White;
        let move_no = pos.fullmove_number();
        let before_fen = pos.to_string();
        let Ok(san) = pos.san(mv) else {
            break;
        };
        let Ok(next) = pos.after(mv) else {
            break;
        };
        out.push(PlyInfo {
            ply: idx + 1,
            move_no,
            is_white,
            san,
            before_fen,
        });
        pos = next;
    }
    out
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

pub(crate) fn view(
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
                    lang.label(
                        "Finish the active game before opening Review.",
                        "Hãy hoàn tất ván đang chơi trước khi mở Phân tích.",
                    )
                } else if saving.get() || save_error.get().is_some() {
                    lang.label(
                        "Review opens after the finished game is saved.",
                        "Phân tích mở sau khi ván kết thúc được lưu.",
                    )
                } else if game.with(Option::is_some) {
                    lang.label("Saved game unavailable", "Không tìm thấy ván đã lưu")
                } else {
                    lang.label("Opening saved game", "Đang mở ván đã lưu")
                };
                let study_href = current.as_ref().map(|_| format!("#study/from/{id}"));
                view! {
                    <section id="local-review" class="workspace-page" data-game-id=id>
                        {current.map_or_else(
                            || Either::Left(view! {
                                <header class="page-header">
                                    <h2>{lang.label("Game Review", "Xem lại ván cờ")}</h2>
                                </header>
                                <div class="card empty-state"><p role="status">{label}</p></div>
                            }),
                            |game| Either::Right(review(game, worker, active, study_href.clone())),
                        )}
                    </section>
                }
            })
    }
}

fn review(
    game: RecordedGame,
    worker: StoredValue<Option<Handle>, LocalStorage>,
    active: RwSignal<bool>,
    study_href: Option<String>,
) -> impl IntoView {
    let lang = crate::settings::display_language();
    let dto = game.dto();
    let size = dto.moves.len();
    let finished = dto.outcome.result != GameResult::Unfinished;
    let (white_name, black_name) = player_names(dto, lang);
    let (_, result_headline, result_detail) =
        format_result(dto.outcome.result, dto.outcome.reason, None, lang);
    let result_text = if result_detail.is_empty() {
        result_headline.to_owned()
    } else {
        format!("{result_headline} · {result_detail}")
    };
    let variant_name = lang.variant(dto.variant);
    let move_count_text = format_move_count(size, lang);
    let ply_infos = StoredValue::new(collect_ply_infos(&game));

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
    let retry = RwSignal::new(None::<RetryPrompt>);
    let retry_result = RwSignal::new(None::<RetryResult>);
    run.load();

    // Auto-jump to first move once a live review run completes all moves.
    Effect::new(move |was_running: Option<bool>| {
        let now_running = run.running.get();
        let done = run
            .progress
            .with(|state| state.as_ref().map_or(0, |c| c.reports.len()));
        if was_running == Some(true)
            && !now_running
            && size > 0
            && done == size
            && ply.get_untracked() == 0
        {
            ply.set(1);
        }
        now_running
    });

    let report = Memo::new(move |_| {
        run.progress.with(|state| {
            state
                .as_ref()?
                .reports
                .get(ply.get().checked_sub(1)?)
                .cloned()
        })
    });
    let current_eval = Signal::derive(move || {
        report.with(|report| report.as_ref()?.played.as_ref().map(|l| l.white_score))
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

    let key_moment_list = Memo::new(move |_| {
        run.progress.with(|state| {
            let Some(state) = state.as_ref() else {
                return Vec::new();
            };
            let mut moments = state
                .reports
                .iter()
                .filter_map(|r| match r.assessment {
                    Assessment::Confident {
                        class: MoveClass::Mistake | MoveClass::Blunder,
                        loss,
                    } => Some((r.ply, r.mover, r.assessment, loss)),
                    Assessment::Confident {
                        class: MoveClass::Inaccuracy,
                        loss,
                    } if loss >= 0.08 => Some((r.ply, r.mover, r.assessment, loss)),
                    _ => None,
                })
                .collect::<Vec<_>>();
            for i in 1..moments.len() {
                let mut j = i;
                while j > 0 && moments[j - 1].3.total_cmp(&moments[j].3).is_lt() {
                    moments.swap(j - 1, j);
                    j -= 1;
                }
            }
            moments.truncate(6);
            moments
        })
    });

    let guided = RwSignal::new(false);
    let panel = NodeRef::<leptos::html::Div>::new();
    let select_moment = move |index| {
        guided.set(true);
        ply.set(index);
        if let Some(panel) = panel.get_untracked() {
            panel.set_scroll_top(0);
        }
        if let Some(board) = document().get_element_by_id("study-tree")
            && board.get_bounding_client_rect().top() < 0.0
        {
            board.scroll_into_view_with_bool(true);
        }
    };
    let step_moment = move |forward: bool| {
        let cur = ply.get_untracked();
        let moments = key_moment_list.get_untracked();
        let positions = moments.iter().map(|m| m.0);
        let target = if forward {
            positions
                .clone()
                .filter(|&p| p > cur)
                .min()
                .or_else(|| positions.min())
        } else {
            positions
                .clone()
                .filter(|&p| p < cur)
                .max()
                .or_else(|| positions.max())
        };
        if let Some(target) = target {
            select_moment(target);
        }
    };

    view! {
        {page_header(
            "review-title",
            format!("{white_name} vs {black_name}"),
            format!("{variant_name} · {result_text} · {move_count_text}"),
            view! {
                <div class="button-row">
                    {study_href.map(|href| view! {
                        <a class="btn-secondary btn-sm" href=href>{lang.label("Open in Study", "Mở trong Bài học")}</a>
                    })}
                    <a class="btn-ghost btn-sm" href="#games">{lang.label("Games", "Kho ván")}</a>
                </div>
            }.into_any(),
        )}

        {(!finished).then(|| view! {
            <div class="card" role="status">
                <p class="muted">{lang.label(
                    "Engine review is available for completed games. You can still inspect moves and open Study.",
                    "Phân tích máy chỉ áp dụng cho ván đã hoàn tất. Bạn vẫn có thể xem các nước đi hoặc mở Bài học.",
                )}</p>
            </div>
        })}

        <div class="workspace task20-workspace">
            {crate::study::view(run.game, ply, arrows, principal_variation, current_eval, retry, retry_result)}

            <div class="side-panel card review-panel" node_ref=panel class:guided=move || guided.get() && ply.get() != 0>
                <div class="review-header">
                    <div>
                        <span class="badge badge-neutral" id="review-status" role="status">{run.status}</span>
                        <p id="review-coverage" class="muted">{move || run.progress.with(|state| {
                            let done = state.as_ref().map_or(0, |s| s.reports.len());
                            if done == 0 {
                                format!("0 / {size} {}", lang.label("plies processed", "nước đã xử lý"))
                            } else if done < size {
                                format!("{done} / {size} {}", lang.label("plies processed", "nước đã xử lý"))
                            } else {
                                format!("{} ({size})", lang.label("All moves reviewed", "Đã phân tích đủ"))
                            }
                        })}</p>
                    </div>
                    <div class="button-row">
                        <button type="button" class="btn-primary btn-sm"
                            hidden=move || !finished || size == 0
                                || run.progress.with(|state| state.as_ref().is_some_and(|s| s.reports.len() == size))
                            disabled=move || !finished || size == 0 || run.busy.get() || run.running.get()
                            on:click=move |_| {
                                run.running.set(true);
                                run.status.set(lang.label("Review in progress", "Đang phân tích"));
                                run.step();
                            }>
                            {icon(ICON_PLAY, 14)}
                            {move || if run.progress.with(Option::is_some) {
                                lang.label("Resume Review", "Tiếp tục phân tích")
                            } else {
                                lang.label("Start Review", "Bắt đầu xem lại")
                            }}
                        </button>
                        <button type="button" class="btn-ghost btn-sm"
                            hidden=move || !finished || run.progress.with(Option::is_none)
                            on:click=move |_| {
                                if guided.get_untracked() && ply.get_untracked() > 0 {
                                    guided.set(false);
                                } else {
                                    select_moment(ply.get_untracked().max(1));
                                }
                            }>
                            {move || if guided.get() && ply.get() > 0 {
                                lang.label("Summary", "Tổng kết")
                            } else { lang.label("Guided review", "Xem từng nước") }}
                        </button>
                        <button type="button" class="btn-secondary btn-sm"
                            aria-label=lang.label("Previous key moment", "Bước ngoặt trước")
                            title=lang.label("Previous key moment", "Bước ngoặt trước")
                            hidden=move || key_moment_list.with(Vec::is_empty)
                            on:click=move |_| step_moment(false)>
                            {icon(ICON_ARROW_RIGHT, 14)}
                        </button>
                        <button type="button" class="btn-primary btn-sm"
                            hidden=move || key_moment_list.with(Vec::is_empty)
                            on:click=move |_| step_moment(true)>
                            {icon(ICON_ARROW_RIGHT, 14)}
                            {lang.label("Next key moment", "Bước ngoặt tiếp")}
                        </button>
                        <button type="button" class="btn-ghost btn-sm"
                            hidden=move || !run.running.get()
                            disabled=move || !run.running.get()
                            on:click=move |_| {
                                run.running.set(false);
                                run.status.set(lang.label("Cancelling after current ply", "Đang hủy sau nước hiện tại"));
                            }>
                            {lang.label("Pause", "Tạm dừng")}
                        </button>
                    </div>
                </div>

                <progress aria-label=lang.label("Reviewed plies", "Số nước đã phân tích") max=size.max(1)
                    value=move || run.progress.with(|state| state.as_ref().map_or(0, |s| s.reports.len())) />

                {coach_card(run, report, ply_infos, retry, retry_result)}

                {accuracy_and_distribution(run, &white_name, &black_name)}

                {move || run.progress.with(|state| state.as_ref().map(|state| graph(state, ply, Callback::new(select_moment))))}

                {move || {
                    let moments = key_moment_list.get();
                    (!moments.is_empty()).then(|| view! {
                        <div class="review-moments">
                            <span class="muted">{lang.label("Key moments:", "Bước ngoặt:")}</span>
                            {moments.into_iter().map(|(index, mover, assessment, _)| {
                                let (class_name, _) = describe(assessment);
                                let info = ply_infos.with_value(|list| list.get(index.saturating_sub(1)).cloned());
                                let move_label = info.map_or_else(
                                    || format!("Ply {index}"),
                                    |i| if i.is_white { format!("{}. {}", i.move_no, i.san) } else { format!("{}... {}", i.move_no, i.san) },
                                );
                                let text = format!("{move_label} · {class_name}");
                                let aria = format!("{} {index}: {text}", lang.color(mover));
                                let dot_cls = format!("review-class-dot {}", class_dot_suffix(assessment));
                                view! {
                                    <button type="button" class="chip-btn"
                                        aria-label=aria
                                        aria-pressed=move || if ply.get() == index { "true" } else { "false" }
                                        on:click=move |_| select_moment(index)>
                                        <span class=dot_cls aria-hidden="true"></span>
                                        {text}
                                    </button>
                                }
                            }).collect_view()}
                        </div>
                    })
                }}

                <div class="notation-panel">
                    {notation_grid(
                        Signal::derive(move || {
                            let active_ply = ply.get();
                            ply_infos.with_value(|infos| {
                                run.progress.with(|state| {
                                    let reports = state.as_ref().map(|s| &s.reports);
                                    infos
                                        .iter()
                                        .map(|info| {
                                            let dot = reports
                                                .and_then(|r| r.get(info.ply.saturating_sub(1)))
                                                .map(|r| class_dot_suffix(r.assessment))
                                                .filter(|s| *s != "good");
                                            NotationMove {
                                                id: info.ply,
                                                move_no: info.move_no,
                                                is_white: info.is_white,
                                                san: info.san.clone(),
                                                active: active_ply == info.ply,
                                                dot,
                                            }
                                        })
                                        .collect()
                                })
                            })
                        }),
                        lang.label("No moves recorded.", "Chưa có nước đi."),
                        Callback::new(select_moment),
                    )}
                </div>

                <details class="review-technical">
                    <summary>{lang.label("Engine profile & technical details", "Cấu hình máy cờ & chi tiết kỹ thuật")}</summary>
                    <div class="analysis-tools-body">
                        <label class="field" for="review-profile">{lang.label("Review profile", "Mức phân tích")}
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
                        </label>
                        <div class="button-row">
                            <button type="button" class="btn-ghost btn-sm"
                                hidden=move || run.revision.with_value(Option::is_none) && run.progress.with(Option::is_none)
                                disabled=move || !finished || size == 0 || run.running.get() || run.busy.get()
                                    || run.revision.with_value(Option::is_none)
                                on:click=move |_| {
                                    run.progress.set(None);
                                    run.running.set(true);
                                    run.status.set(lang.label("Review in progress", "Đang phân tích"));
                                    run.step();
                                }>{lang.label("Restart full review", "Phân tích lại từ đầu")}</button>
                            <button type="button" class="btn-ghost btn-sm"
                                disabled=move || run.running.get() || run.busy.get()
                                on:click=move |_| run.load()>
                                {lang.label("Reload checkpoint", "Tải lại điểm kiểm tra")}
                            </button>
                        </div>
                        <p>{move || run.progress.with(|state| state.as_ref().map(|state| {
                            let key = &state.key;
                            format!("{} · {} · WinModel v{} · ≤ {} {}, {} {}, {} ms {}",
                                key.versions.engine, key.versions.evaluator, key.model_version,
                                key.limits.nodes, lang.label("nodes", "nút"),
                                lang.label("depth", "độ sâu"), key.limits.depth,
                                key.limits.wall_ms, lang.label("per ply", "mỗi nước"))
                        }))}</p>
                        <p>{lang.label(
                            "Brilliant, Great Move, Miss and WDL classifications remain disabled until qualified independently.",
                            "Phân loại Thiên tài, Tuyệt vời, Bỏ lỡ và WDL vẫn tắt cho đến khi được kiểm định độc lập.",
                        )}</p>
                    </div>
                </details>
            </div>
        </div>
    }
}

fn accuracy_and_distribution(
    run: Run,
    white_name: &str,
    black_name: &str,
) -> impl IntoView + use<> {
    let lang = crate::settings::display_language();
    let white_label = white_name.to_owned();
    let black_label = black_name.to_owned();
    view! {
        <div id="review-accuracy" hidden=move || run.progress.with(Option::is_none)>
            {move || run.progress.with(|state| {
                let state = state.as_ref()
                    .filter(|s| s.reports.len() <= s.total && s.total <= chess_core::MAX_GAME_NODES)?;
                let sides = [(Color::White, white_label.clone()), (Color::Black, black_label.clone())];
                let (mut best, mut accurate, mut inaccuracy, mut mistake, mut blunder, mut unknown) = (0_u32, 0_u32, 0_u32, 0_u32, 0_u32, 0_u32);
                for r in &state.reports {
                    match r.assessment {
                        Assessment::Confident { class: MoveClass::Best, .. } => best += 1,
                        Assessment::Confident { class: MoveClass::Accurate, .. } => accurate += 1,
                        Assessment::Confident { class: MoveClass::Inaccuracy, .. } => inaccuracy += 1,
                        Assessment::Confident { class: MoveClass::Mistake, .. } => mistake += 1,
                        Assessment::Confident { class: MoveClass::Blunder, .. } => blunder += 1,
                        Assessment::Unknown(_) => unknown += 1,
                    }
                }
                let mut pills = vec![
                    ("good", lang.label("Best", "Tốt nhất"), best),
                    ("good", lang.label("Accurate", "Chính xác"), accurate),
                    ("inaccuracy", lang.label("Inaccuracy", "Chưa chuẩn"), inaccuracy),
                    ("mistake", lang.label("Mistake", "Sai lầm"), mistake),
                    ("blunder", lang.label("Blunder", "Thảm họa"), blunder),
                ];
                if unknown > 0 {
                    pills.push(("forced", lang.label("Unclassified", "Chưa rõ"), unknown));
                }
                Some(view! {
                    <div class="review-accuracy-grid">
                        {sides.into_iter().map(|(color, label)| {
                            let cov = chess_bot::review::portable_coverage(state, color);
                            let score = cov.accuracy.map_or_else(|| "—".into(), |s| format!("{s:.1}%"));
                            let sub = format!("{}/{} {}", cov.classified, cov.eligible, lang.label("moves rated", "nước đã chấm"));
                            view! {
                                <div class="review-acc-card">
                                    <span class="muted">{format!("{} · {}", lang.color(color), label)}</span>
                                    <strong>{score}</strong>
                                    <span class="muted">{sub}</span>
                                </div>
                            }
                        }).collect_view()}
                    </div>
                    <div class="review-dist-grid">
                        {pills.into_iter().map(|(cls, name, count)| view! {
                            <div class="review-dist-pill">
                                <span><span class=format!("review-class-dot {cls}") aria-hidden="true"></span>{" "}{name}</span>
                                <strong>{count}</strong>
                            </div>
                        }).collect_view()}
                    </div>
                })
            })}
        </div>
    }
}

#[derive(Clone, PartialEq)]
struct CoachSummary {
    ply: usize,
    move_heading: String,
    badge_cls: String,
    class_name: &'static str,
    coach_text: String,
    best_san: String,
    retry_candidate: Option<RetryPrompt>,
    variation: Option<Vec<Move>>,
    meter_val: Option<f64>,
    best_cmp: String,
    played_cmp: String,
    depth_info: String,
}

fn coach_card(
    run: Run,
    report: Memo<Option<PlyReport>>,
    ply_infos: StoredValue<Vec<PlyInfo>>,
    retry: RwSignal<Option<RetryPrompt>>,
    retry_result: RwSignal<Option<RetryResult>>,
) -> impl IntoView {
    let lang = crate::settings::display_language();
    let coach = Memo::new(move |_| {
        let report = report.get()?;
        let info = ply_infos.with_value(|list| list.get(report.ply.saturating_sub(1)).cloned());
        let pos_before = info.as_ref().and_then(|i| {
            chess_core::Position::from_variant_fen(
                run.game.with_value(|g| g.dto().variant),
                &i.before_fen,
            )
            .ok()
        });
        let san_for = |mv: Move| pos_before.as_ref().and_then(|p| p.san(mv).ok());
        let played_san = info
            .as_ref()
            .map(|i| i.san.clone())
            .or_else(|| san_for(report.played_move))
            .unwrap_or_else(|| "?".into());
        let best_mv = report.best.as_ref().and_then(|b| b.pv.first().copied());
        let best_san = best_mv.and_then(san_for);
        let (class_name, coach_text) =
            coach_explanation(&report, &played_san, best_san.as_deref(), lang);
        let comparison = |line: Option<&LineEvidence>| {
            line.map_or_else(
                || lang.label("Unavailable", "Không có").into(),
                |line| {
                    format!(
                        "{} {} · {} {} · {}{}",
                        lang.label("Mover", "Bên đi"),
                        score(line.mover_score, lang),
                        lang.label("White", "Trắng"),
                        score(line.white_score, lang),
                        match line.bound {
                            ScoreBound::Exact => lang.label("Exact score", "Điểm chính xác"),
                            ScoreBound::Lower => {
                                lang.label("Lower bound for mover", "Cận dưới cho bên đi")
                            }
                            ScoreBound::Upper => {
                                lang.label("Upper bound for mover", "Cận trên cho bên đi")
                            }
                        },
                        match line.mate {
                            MateEvidence::None => "",
                            MateEvidence::EngineReported => {
                                lang.label(" · Engine reports mate", " · Máy báo chiếu hết")
                            }
                            MateEvidence::Verified => {
                                lang.label(" · Verified mate", " · Đã xác minh chiếu hết")
                            }
                        }
                    )
                },
            )
        };
        let retry_candidate = best_mv
            .filter(|&mv| {
                mv != report.played_move
                    && matches!(
                        report.assessment,
                        Assessment::Confident {
                            class: MoveClass::Inaccuracy | MoveClass::Mistake | MoveClass::Blunder,
                            ..
                        }
                    )
            })
            .map(|mv| RetryPrompt {
                ply: report.ply,
                expected: mv,
                expected_san: best_san.clone().unwrap_or_else(|| "...".into()),
            });
        let move_heading = info.map_or_else(
            || {
                format!(
                    "{} {} · {}",
                    lang.label("Ply", "Nước thứ"),
                    report.ply,
                    lang.color(report.mover)
                )
            },
            |i| {
                let sep = if i.is_white { "." } else { "..." };
                format!(
                    "{} {} · {} · {}{} {}",
                    lang.label("Ply", "Nước thứ"),
                    report.ply,
                    lang.color(report.mover),
                    i.move_no,
                    sep,
                    played_san
                )
            },
        );
        Some(CoachSummary {
            ply: report.ply,
            move_heading,
            badge_cls: format!("badge {}", class_badge_variant(report.assessment)),
            class_name,
            coach_text,
            best_san: best_san.unwrap_or_default(),
            retry_candidate,
            variation: report.best.as_ref().map(|b| b.pv.clone()),
            meter_val: report
                .played
                .as_ref()
                .filter(|line| line.bound == ScoreBound::Exact)
                .map(|line| 50.0 + 45.0 * height(line.white_score)),
            best_cmp: format!(
                "{} {}",
                lang.label("Best (blue)", "Tốt nhất (xanh dương)"),
                comparison(report.best.as_ref())
            ),
            played_cmp: format!(
                "{} {}",
                lang.label("Played (gold)", "Đã đi (vàng)"),
                comparison(report.played.as_ref())
            ),
            depth_info: format!(
                "{} {} · {} {} · {} ms",
                lang.label("Depth", "Độ sâu"),
                report.evidence_depth,
                report.total_nodes,
                lang.label("nodes", "nút"),
                report.total_wall_ms
            ),
        })
    });

    view! {
        <article id="review-evidence" class="review-coach-card" hidden=move || coach.with(Option::is_none)>
            <div class="review-coach-head" aria-live="polite">
                <strong>{move || coach.with(|c| c.as_ref().map_or_else(String::new, |c| c.move_heading.clone()))}</strong>
                <span class=move || coach.with(|c| c.as_ref().map_or_else(|| "badge".into(), |c| c.badge_cls.clone()))>
                    {move || coach.with(|c| c.as_ref().map_or("", |c| c.class_name))}
                </span>
            </div>
            <p class="move-note">{move || coach.with(|c| c.as_ref().map_or_else(String::new, |c| c.coach_text.clone()))}</p>

            {move || {
                if retry.get().is_some() {
                    let try_again = retry_result.get() == Some(RetryResult::TryAgain);
                    Some(Either::Left(view! {
                        <div class="review-retry-banner" role="status">
                            <span>{if try_again {
                                lang.label("Not quite — try another move on the board.", "Chưa đúng — thử một nước khác trên bàn cờ.")
                            } else {
                                lang.label("Play the best move on the board.", "Hãy đi nước tốt nhất trên bàn cờ.")
                            }}</span>
                            <button type="button" class="btn-ghost btn-sm" on:click=move |_| {
                                retry.set(None);
                                retry_result.set(None);
                            }>{lang.label("Cancel", "Hủy")}</button>
                        </div>
                    }))
                } else if retry_result.get() == Some(RetryResult::Correct) {
                    let answer = coach.with(|c| c.as_ref().map_or_else(String::new, |c| c.best_san.clone()));
                    Some(Either::Right(view! {
                        <div class="review-retry-banner" role="status">
                            <span>{format!("{} {answer}", lang.label("Great find! Best move:", "Chuẩn xác! Nước tốt nhất:"))}</span>
                        </div>
                    }))
                } else {
                    None
                }
            }}

            <div class="button-row">
                <button type="button" class="btn-primary btn-sm"
                    hidden=move || coach.with(|c| c.as_ref().is_none_or(|c| c.retry_candidate.is_none()))
                    disabled=move || retry.get().is_some()
                    on:click=move |_| {
                        if let Some(prompt) = coach.with_untracked(|c| c.as_ref().and_then(|c| c.retry_candidate.clone())) {
                            retry_result.set(None);
                            retry.set(Some(prompt));
                        }
                    }>
                    {lang.label("Retry this move", "Thử lại nước này")}
                </button>
                <button type="button" class="btn-secondary btn-sm"
                    on:click=move |_| {
                        if let Some(ply) = coach.with_untracked(|c| c.as_ref().map(|c| c.ply)) {
                            save_puzzles(run, ply);
                        }
                    }
                    hidden=move || coach.with(|c| c.as_ref().is_none_or(|c| {
                        run.progress.with(|state| !state.as_ref().is_some_and(|s|
                            s.puzzles.iter().any(|p| p.provenance.iter().any(|source| source.ply == c.ply))))
                    }))
                    disabled=move || run.busy.get()>
                    {icon(ICON_STAR, 14)}
                    {lang.label("Save puzzle", "Lưu bài tập")}
                </button>
            </div>

            {move || coach.with(|c| c.as_ref().and_then(|c| c.variation.clone().map(|moves| crate::study::preview(run.game, c.ply, moves))))}

            <details class="review-technical">
                <summary>{lang.label("Compare scores and search depth", "So sánh điểm và độ sâu tìm kiếm")}</summary>
                <div class="analysis-tools-body">
                    {move || coach.with(|c| c.as_ref().and_then(|c| c.meter_val)).map(|val| view! {
                        <meter aria-label=lang.label("White evaluation indication", "Chỉ báo đánh giá phía Trắng") min=0 max=100 value=val />
                    })}
                    <p>{move || coach.with(|c| c.as_ref().map_or_else(String::new, |c| c.best_cmp.clone()))}</p>
                    <p>{move || coach.with(|c| c.as_ref().map_or_else(String::new, |c| c.played_cmp.clone()))}</p>
                    <p>{move || coach.with(|c| c.as_ref().map_or_else(String::new, |c| c.depth_info.clone()))}</p>
                </div>
            </details>
        </article>
    }
}

fn class_dot_suffix(assessment: Assessment) -> &'static str {
    match assessment {
        Assessment::Confident {
            class: MoveClass::Best | MoveClass::Accurate,
            ..
        } => "good",
        Assessment::Confident {
            class: MoveClass::Inaccuracy,
            ..
        } => "inaccuracy",
        Assessment::Confident {
            class: MoveClass::Mistake,
            ..
        } => "mistake",
        Assessment::Confident {
            class: MoveClass::Blunder,
            ..
        } => "blunder",
        Assessment::Unknown(_) => "forced",
    }
}

fn class_badge_variant(assessment: Assessment) -> &'static str {
    match assessment {
        Assessment::Confident {
            class: MoveClass::Best | MoveClass::Accurate,
            ..
        } => "badge-success",
        Assessment::Confident {
            class: MoveClass::Inaccuracy,
            ..
        } => "badge-accent",
        Assessment::Confident {
            class: MoveClass::Mistake | MoveClass::Blunder,
            ..
        } => "badge-danger",
        Assessment::Unknown(_) => "badge-neutral",
    }
}

fn describe(assessment: Assessment) -> (&'static str, &'static str) {
    let lang = crate::settings::display_language();
    match assessment {
        Assessment::Unknown(reason) => (
            lang.label("Uncertain", "Chưa phân loại"),
            match reason {
                Uncertainty::Budget => {
                    lang.label("Search limit reached", "Đã hết hạn mức tìm kiếm")
                }
                Uncertainty::IncompleteSearch => {
                    lang.label("Search incomplete", "Tìm kiếm chưa hoàn tất")
                }
                Uncertainty::UnverifiedMate => {
                    lang.label("Mate unverified", "Chưa xác minh chiếu hết")
                }
                Uncertainty::ConflictingEvidence => {
                    lang.label("Conflicting scores", "Điểm đánh giá mâu thuẫn")
                }
                Uncertainty::Boundary => {
                    lang.label("Near a classification threshold", "Gần ngưỡng phân loại")
                }
                Uncertainty::DrawClaim => lang.label("Draw claim possible", "Có thể đòi hòa"),
            },
        ),
        Assessment::Confident { class, .. } => match class {
            MoveClass::Best => (
                lang.label("Best", "Tốt nhất"),
                lang.label(
                    "Top engine choice in this position.",
                    "Nước tối ưu của máy cờ.",
                ),
            ),
            MoveClass::Accurate => (
                lang.label("Accurate", "Chính xác"),
                lang.label(
                    "Solid continuation that maintains evaluation.",
                    "Nước đi vững chắc.",
                ),
            ),
            MoveClass::Inaccuracy => (
                lang.label("Inaccuracy", "Thiếu chính xác"),
                lang.label("Slightly lets advantage slip.", "Làm giảm nhẹ ưu thế."),
            ),
            MoveClass::Mistake => (
                lang.label("Mistake", "Sai lầm"),
                lang.label(
                    "Misses a stronger continuation.",
                    "Bỏ lỡ phương án mạnh hơn rõ rệt.",
                ),
            ),
            MoveClass::Blunder => (
                lang.label("Blunder", "Sai lầm nghiêm trọng"),
                lang.label(
                    "A large drop in the evaluation.",
                    "Điểm đánh giá giảm mạnh.",
                ),
            ),
        },
    }
}

fn coach_explanation(
    report: &PlyReport,
    played_san: &str,
    best_san: Option<&str>,
    lang: crate::settings::DisplayLanguage,
) -> (&'static str, String) {
    let (name, fallback) = describe(report.assessment);
    let text = match (report.assessment, best_san) {
        (
            Assessment::Confident {
                class: MoveClass::Best,
                ..
            },
            _,
        ) => {
            format!(
                "{played_san} {}",
                lang.label(
                    "matches the strongest line found here.",
                    "là phương án mạnh nhất tìm được tại đây."
                )
            )
        }
        (Assessment::Confident { .. }, Some(best)) if best != played_san => {
            let comparison =
                report
                    .played
                    .as_ref()
                    .zip(report.best.as_ref())
                    .filter(|(played, best)| {
                        played.bound == ScoreBound::Exact
                            && best.bound == ScoreBound::Exact
                            && matches!(
                                (played.white_score, best.white_score),
                                (Eval::Cp(_), Eval::Cp(_))
                            )
                    });
            if let Some((played, alternative)) = comparison {
                let played_score = crate::ui::eval_short_label(Some(played.white_score));
                let alternative_score = crate::ui::eval_short_label(Some(alternative.white_score));
                format!(
                    "{} · {played_san} {played_score} / {best} {alternative_score}",
                    lang.label("Evaluation for White", "Đánh giá cho Trắng")
                )
            } else {
                format!(
                    "{} {best} {} {played_san}.",
                    lang.label("The engine prefers", "Máy ưu tiên"),
                    lang.label("over", "hơn")
                )
            }
        }
        (Assessment::Unknown(_), _) => {
            format!(
                "{} · {fallback}.",
                lang.label("Insufficient evidence", "Chưa đủ dữ liệu")
            )
        }
        _ => fallback.to_owned(),
    };
    (name, text)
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

fn graph(
    state: &Checkpoint,
    ply: RwSignal<usize>,
    select: Callback<usize>,
) -> impl IntoView + use<> {
    let lang = crate::settings::display_language();
    let total = state.total.max(1);
    let stride = total.div_ceil(512);
    let points_data: Vec<(usize, f64, f64, Eval)> = state
        .reports
        .chunks(stride)
        .filter_map(|reports| reports.last())
        .filter_map(|report| {
            let line = report
                .played
                .as_ref()
                .filter(|line| line.bound == ScoreBound::Exact)?;
            let x = 5.0 + 310.0 * report.ply as f64 / total as f64;
            let y = 40.0 - 33.0 * height(line.white_score);
            Some((report.ply, x, y, line.white_score))
        })
        .collect();

    let line_pts = points_data
        .iter()
        .map(|(_, x, y, _)| format!("{x:.1},{y:.1}"))
        .collect::<Vec<_>>()
        .join(" ");
    let area_pts = if points_data.len() >= 2 {
        let first_x = points_data[0].1;
        let last_x = points_data[points_data.len() - 1].1;
        format!("{first_x:.1},76.0 {line_pts} {last_x:.1},76.0")
    } else {
        String::new()
    };

    let dots = points_data
        .into_iter()
        .map(|(index, x, y, white_score)| {
            view! {
                <circle cx=x cy=y r="3"
                    class:current=move || ply.get() == index
                    class:mate=matches!(white_score, Eval::Mate { .. })
                    on:click=move |_| select.run(index)>
                    <title>{format!("{} {index}: {}", lang.label("Ply", "Nước thứ"), score(white_score, lang))}</title>
                </circle>
            }
        })
        .collect_view();

    view! {
        <svg class="review-graph" viewBox="0 0 320 80" role="img"
            aria-label=lang.label("Played evaluations from White’s perspective", "Đánh giá nước đã đi theo góc nhìn Trắng")>
            {(!area_pts.is_empty()).then(|| view! {
                <polygon class="review-graph-area" points=area_pts />
            })}
            <line class="review-graph-zero" x1="0" y1="40" x2="320" y2="40" />
            {(!line_pts.is_empty()).then(|| view! {
                <polyline class="review-graph-line" points=line_pts />
            })}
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
