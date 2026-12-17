use std::collections::BTreeSet;

use chess_core::{
    AnalysisTree, Color, GameId, Move, NodeId, Position, ROOT_NODE, RecordedGame, Revision,
    Variant, review_data::Eval, worker,
};
use chess_ui::interaction::{BoardInteraction, ContextKey, Ink, Mark, Mode, MoveRequest};
use leptos::{ev, leptos_dom::helpers::window_event_listener, prelude::*};

use crate::{
    board::{self, Frame},
    settings::{DisplayLanguage, Settings, display_language},
    ui::{
        ICON_ANALYSIS, ICON_PLAY, ICON_UNDO, NotationMove, Step, eval_bar, eval_short_label,
        eval_white_pct, icon, notation_grid, page_header, transport_bar,
    },
    worker_client::{Client, Handle, Priority},
};

#[derive(Clone, Copy)]
pub(crate) struct State {
    worker: StoredValue<Option<Handle>, LocalStorage>,
    tree: RwSignal<Option<AnalysisTree>>,
    fen: RwSignal<String>,
    variant: RwSignal<Variant>,
    status: RwSignal<String>,
    result: RwSignal<String>,
    best_uci: RwSignal<Option<String>>,
    eval_white: RwSignal<Option<Eval>>,
    pv_lines: RwSignal<Vec<(String, String)>>,
    telemetry: RwSignal<String>,
    interaction: RwSignal<BoardInteraction>,
    revision: RwSignal<Revision>,
    transition: RwSignal<Option<crate::board_model::Transition>>,
}

#[derive(Clone)]
struct DisplayNode {
    id: NodeId,
    ply: u64,
    san: String,
    is_black_to_move_before: bool,
    active: bool,
}

#[derive(Clone)]
struct BranchGroup {
    ply_label: String,
    choices: Vec<(NodeId, String, bool)>,
}

fn build_tree(pos: &Position) -> Option<AnalysisTree> {
    let record = RecordedGame::study_position(GameId(0), pos).ok()?;
    AnalysisTree::from_record(&record).ok()
}

fn priority_label(priority: Priority, lang: DisplayLanguage) -> &'static str {
    match priority {
        Priority::Play => lang.label("Analysis", "Phân tích"),
        Priority::Review => lang.label("Deep analysis", "Phân tích sâu"),
    }
}

fn score_to_white_eval(score: &worker::Score, side_to_move: Color) -> Eval {
    match score {
        worker::Score::Cp { value } => Eval::Cp(if side_to_move == Color::White {
            *value
        } else {
            -*value
        }),
        worker::Score::Mate { side, plies } => Eval::Mate {
            side: if *side == worker::Side::White {
                Color::White
            } else {
                Color::Black
            },
            plies: *plies,
        },
    }
}

fn format_pv_san(root: &Position, pv: &[String]) -> String {
    let mut cursor = root.clone();
    let mut out = Vec::new();
    let limit = pv.len().min(8);
    for (idx, uci) in pv.iter().take(limit).enumerate() {
        let Ok(mv) = cursor.parse_uci(uci) else {
            break;
        };
        let Ok(san) = cursor.san(mv) else {
            break;
        };
        let fullmove = cursor.fullmove_number();
        let prefix = if cursor.side_to_move() == Color::White {
            format!("{fullmove}.")
        } else if idx == 0 {
            format!("{fullmove}...")
        } else {
            String::new()
        };
        if prefix.is_empty() {
            out.push(san);
        } else {
            out.push(format!("{prefix} {san}"));
        }
        let Ok(next) = cursor.after(mv) else {
            break;
        };
        cursor = next;
    }
    if pv.len() > limit {
        out.push("…".into());
    }
    out.join(" ")
}

fn collect_line(tree: &AnalysisTree) -> (Vec<DisplayNode>, Vec<BranchGroup>) {
    let cursor = tree.cursor();
    let path = tree.path_to(cursor).unwrap_or_else(|_| vec![tree.root()]);
    let mut nodes = path.clone();
    let mut seen: BTreeSet<NodeId> = path.iter().copied().collect();
    let mut tip = *nodes.last().unwrap_or(&tree.root());
    while let Ok(node) = tree.node(tip) {
        let Some(&child) = node.dto().children.first() else {
            break;
        };
        if !seen.insert(child) {
            break;
        }
        nodes.push(child);
        tip = child;
    }

    let mut display = Vec::new();
    let mut branches = Vec::new();
    let mut branch_seen = BTreeSet::new();

    for (idx, &id) in nodes.iter().enumerate() {
        let Ok(node) = tree.node(id) else {
            continue;
        };
        if node.dto().children.len() > 1 && branch_seen.insert(id) {
            let next_on_line = nodes.get(idx + 1).copied();
            let mut choices = Vec::new();
            for &child_id in &node.dto().children {
                if let Ok(child) = tree.node(child_id)
                    && let Some(san) = child.dto().san.clone()
                {
                    choices.push((
                        child_id,
                        san,
                        Some(child_id) == next_on_line || child_id == cursor,
                    ));
                }
            }
            if !choices.is_empty() {
                let next_ply = node.ply() + 1;
                let move_no = next_ply.div_ceil(2);
                let dots = if node.position().side_to_move() == Color::White {
                    "."
                } else {
                    "..."
                };
                branches.push(BranchGroup {
                    ply_label: format!("{move_no}{dots}"),
                    choices,
                });
            }
        }
        if let Some(san) = node.dto().san.clone() {
            let ply = node.ply();
            let is_white_move = node.position().side_to_move() == Color::Black;
            display.push(DisplayNode {
                id,
                ply: if is_white_move {
                    node.position().fullmove_number()
                } else {
                    u64::from(ply.div_ceil(2))
                },
                san,
                is_black_to_move_before: !is_white_move,
                active: id == cursor,
            });
        }
    }

    (display, branches)
}

impl State {
    pub(crate) fn new(lang: DisplayLanguage) -> Self {
        let initial = Position::default();
        Self {
            worker: StoredValue::new_local(None),
            tree: RwSignal::new(build_tree(&initial)),
            fen: RwSignal::new(initial.to_string()),
            variant: RwSignal::new(Variant::Standard),
            status: RwSignal::new(lang.label("Ready", "Sẵn sàng").to_owned()),
            result: RwSignal::new(String::new()),
            best_uci: RwSignal::new(None),
            eval_white: RwSignal::new(None),
            pv_lines: RwSignal::new(Vec::new()),
            telemetry: RwSignal::new(String::new()),
            interaction: RwSignal::new(BoardInteraction::default()),
            revision: RwSignal::new(Revision(0)),
            transition: RwSignal::new(None),
        }
    }

    pub(crate) fn attach_worker(self, handle: Option<Handle>) {
        self.worker.set_value(handle);
    }

    pub(crate) fn on_started(
        self,
        priority: Priority,
        progress: worker::Progress,
        lang: DisplayLanguage,
    ) {
        self.status.set(format!(
            "{} · {} {}",
            priority_label(priority, lang),
            lang.label("Depth", "Độ sâu"),
            progress.completed_depth,
        ));
        self.telemetry.set(format!(
            "{} {} · {} {}",
            lang.label("Depth", "Độ sâu"),
            progress.completed_depth,
            progress.nodes,
            lang.label("nodes", "nút"),
        ));
    }

    pub(crate) fn on_finished(
        self,
        priority: Priority,
        search: worker::SearchResult,
        lang: DisplayLanguage,
    ) {
        let current_pos =
            Position::from_variant_fen(self.variant.get_untracked(), &self.fen.get_untracked())
                .ok();
        let side = current_pos
            .as_ref()
            .map_or(Color::White, Position::side_to_move);

        let top_eval = search
            .lines
            .first()
            .map(|line| score_to_white_eval(&line.eval, side));
        self.eval_white.set(top_eval);

        let lines = search
            .lines
            .iter()
            .map(|line| {
                let eval = score_to_white_eval(&line.eval, side);
                let score_str = eval_short_label(Some(eval));
                let san = current_pos
                    .as_ref()
                    .map(|pos| format_pv_san(pos, &line.pv))
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| line.pv.join(" "));
                (score_str, san)
            })
            .collect();
        self.pv_lines.set(lines);

        self.telemetry.set(format!(
            "{} {} · {} {} · {} ms",
            lang.label("Depth", "Độ sâu"),
            search.completed_depth,
            search.nodes,
            lang.label("nodes", "nút"),
            search.elapsed_ms,
        ));
        self.status.set(format!(
            "{} {}",
            priority_label(priority, lang),
            lang.label("complete", "hoàn tất"),
        ));
        let best = search.best_move.clone();
        self.best_uci.set(best.clone());
        self.result
            .set(best.unwrap_or_else(|| lang.label("Terminal position", "Thế cờ kết thúc").into()));
    }

    pub(crate) fn on_practice(self, decision: worker::BotResponse, lang: DisplayLanguage) {
        self.status.set(
            lang.label("Suggested move ready", "Đã có nước gợi ý")
                .into(),
        );
        match decision.action {
            worker::BotAction::Play { r#move } => {
                self.best_uci.set(Some(r#move.clone()));
                self.result.set(r#move);
            }
            worker::BotAction::ClaimDraw { .. } => {
                self.best_uci.set(None);
                self.result.set(lang.label("Claim draw", "Đòi hòa").into());
            }
            worker::BotAction::AcceptDraw {} => {
                self.best_uci.set(None);
                self.result
                    .set(lang.label("Accept draw", "Chấp nhận hòa").into());
            }
            worker::BotAction::Resign {} => {
                self.best_uci.set(None);
                self.result.set(lang.label("Resign", "Đầu hàng").into());
            }
            worker::BotAction::Terminal {} => {
                self.best_uci.set(None);
                self.result
                    .set(lang.label("Terminal position", "Thế cờ kết thúc").into());
            }
        }
    }

    pub(crate) fn on_cancelled(self, lang: DisplayLanguage) {
        self.status.set(lang.label("Stopped", "Đã dừng").into());
        self.result.set(String::new());
    }

    pub(crate) fn on_failed(self, reason: &'static str) {
        self.status.set(reason.into());
        self.result.set(String::new());
    }

    pub(crate) fn on_hash_change(self) {
        self.interaction
            .update(|input| input.position_changed(false));
    }

    pub(crate) fn position_pair(self) -> Signal<(Variant, String)> {
        Signal::derive(move || (self.variant.get(), self.fen.get()))
    }
}

pub(crate) fn view(
    state: State,
    arena_active: RwSignal<bool>,
    settings: Settings,
) -> impl IntoView {
    let lang = display_language();

    let clear_search = move || {
        if arena_active.get_untracked() {
            return;
        }
        state.worker.with_value(|worker| {
            if let Some(handle) = worker {
                Client::stop(handle);
            }
        });
        state.best_uci.set(None);
        state.eval_white.set(None);
        state.pv_lines.set(Vec::new());
        state.result.set(String::new());
    };

    let stop_only = move || {
        if arena_active.get_untracked() {
            return;
        }
        state.worker.with_value(|worker| {
            if let Some(handle) = worker {
                Client::stop(handle);
            }
        });
    };

    let start = move |priority, practice: bool| {
        if arena_active.get_untracked() {
            return;
        }
        let Ok(root) =
            Position::from_variant_fen(state.variant.get_untracked(), &state.fen.get_untracked())
        else {
            state
                .status
                .set(lang.label("Invalid position", "Thế cờ không hợp lệ").into());
            return;
        };
        let request = worker::Search {
            variant: root.variant().into(),
            initial_fen: root.to_string(),
            history: Vec::new(),
            budget: worker::Budget {
                max_nodes: if practice {
                    20_000
                } else if priority == Priority::Play {
                    4000
                } else {
                    1_500_000
                },
                max_depth: if practice {
                    5
                } else if priority == Priority::Play {
                    4
                } else {
                    12
                },
                deadline_ms: None,
                multi_pv: if practice { 3 } else { 1 },
                memory_cap_bytes: (1 << 20) + (1 << 18),
                thread_cap: 1,
            },
        };
        state.result.set(String::new());
        state
            .status
            .set(lang.label("Analyzing…", "Đang phân tích…").into());
        let bot = practice.then_some(worker::BotOptions {
            policy_version: worker::BOT_POLICY_VERSION,
            target: chess_core::Rating::INITIAL,
            style: worker::PlayStyle::Balanced,
            seed: 1,
            turn_started_ms: 0,
            flag_at_ms: None,
            opponent_ms: None,
            offered_draw: false,
            previous: None,
        });
        state.worker.with_value(|handle| {
            if let Some(handle) = handle.as_ref() {
                Client::enqueue(
                    handle,
                    priority,
                    "local-position".into(),
                    root,
                    request,
                    bot,
                );
            }
        });
    };

    let key = move || ContextKey {
        game: GameId(0),
        revision: state.revision.get(),
        variant: state.variant.get(),
    };

    let bump_board = move |animated: bool| {
        state
            .revision
            .update(|value| value.0 = value.0.saturating_add(1));
        state
            .interaction
            .update(|input| input.position_changed(animated));
    };

    let play_move = move |mv: Move| {
        let current_pos = state.tree.with_untracked(|tree| {
            tree.as_ref()
                .and_then(|t| t.node(t.cursor()).ok().map(|n| n.position().clone()))
        });
        let Some(before) = current_pos else {
            return;
        };
        let mut applied = false;
        let mut next_fen = String::new();
        state.tree.update(|slot| {
            if let Some(tree) = slot.as_mut()
                && tree.add_move(mv).is_ok()
                && let Ok(node) = tree.node(tree.cursor())
            {
                next_fen = node.position().to_string();
                applied = true;
            }
        });
        if applied {
            clear_search();
            state
                .transition
                .set(crate::board_model::Transition::legal(&before, mv));
            state.fen.set(next_fen);
            bump_board(true);
        }
    };

    let select_node = move |target: NodeId| {
        let mut next_fen = None;
        state.tree.update(|slot| {
            if let Some(tree) = slot.as_mut()
                && tree.select(target).is_ok()
                && let Ok(node) = tree.node(target)
            {
                next_fen = Some(node.position().to_string());
            }
        });
        if let Some(fen) = next_fen {
            clear_search();
            state.transition.set(None);
            state.fen.set(fen);
            bump_board(false);
        }
    };

    let step_prev = move || {
        let parent = state.tree.with_untracked(|slot| {
            slot.as_ref()
                .and_then(|t| t.node(t.cursor()).ok()?.dto().parent)
        });
        if let Some(id) = parent {
            select_node(id);
        }
    };

    let step_next = move || {
        let child = state.tree.with_untracked(|slot| {
            slot.as_ref()
                .and_then(|t| t.node(t.cursor()).ok()?.dto().children.first().copied())
        });
        if let Some(id) = child {
            select_node(id);
        }
    };

    let step_first = move || {
        select_node(ROOT_NODE);
    };

    let step_last = move || {
        let leaf = state.tree.with_untracked(|slot| {
            let tree = slot.as_ref()?;
            let mut cur = tree.cursor();
            let mut seen = BTreeSet::from([cur]);
            while let Ok(node) = tree.node(cur) {
                let Some(&child) = node.dto().children.first() else {
                    break;
                };
                if !seen.insert(child) {
                    break;
                }
                cur = child;
            }
            (cur != tree.cursor()).then_some(cur)
        });
        if let Some(id) = leaf {
            select_node(id);
        }
    };

    let keyboard_nav = window_event_listener(ev::keydown, move |event| {
        if event.alt_key() || event.ctrl_key() || event.meta_key() {
            return;
        }
        let target_in_board_or_input = event
            .target()
            .and_then(|t| wasm_bindgen::JsCast::dyn_into::<web_sys::Element>(t).ok())
            .is_some_and(|el| {
                el.closest(".board, input, select, textarea")
                    .ok()
                    .flatten()
                    .is_some()
            });
        if target_in_board_or_input {
            return;
        }
        match event.key().as_str() {
            "ArrowLeft" => {
                event.prevent_default();
                step_prev();
            }
            "ArrowRight" => {
                event.prevent_default();
                step_next();
            }
            _ => {}
        }
    });
    on_cleanup(move || keyboard_nav.remove());

    let play = Callback::new(move |request: MoveRequest| {
        if arena_active.get_untracked() || request.key != untrack(key) {
            return;
        }
        play_move(request.mv);
    });

    let frame = Signal::derive(move || {
        Position::from_variant_fen(state.variant.get(), &state.fen.get())
            .ok()
            .map(|position| Frame {
                position,
                transition: state.transition.get(),
                inspect_targets: !arena_active.get(),
            })
    });

    let suggestions = Signal::derive(move || {
        let Some(uci) = state.best_uci.get() else {
            return Vec::new();
        };
        let Ok(pos) = Position::from_variant_fen(state.variant.get(), &state.fen.get()) else {
            return Vec::new();
        };
        let Ok(mv) = pos.parse_uci(&uci) else {
            return Vec::new();
        };
        let Some((from, to)) = chess_ui::interaction::move_squares(&pos, mv) else {
            return Vec::new();
        };
        vec![Mark {
            from,
            to,
            ink: Ink::Green,
        }]
    });

    let controls = board::Controls {
        access: Signal::derive(move || {
            Some(board::Access {
                key: key(),
                mode: Mode::Analysis,
                available: !arena_active.get(),
            })
        }),
        interaction: state.interaction,
        play,
        premove: false,
        save: None,
        suggestions: Some(suggestions),
    };

    let white_pct = Signal::derive(move || eval_white_pct(state.eval_white.get()));
    let eval_label = Signal::derive(move || eval_short_label(state.eval_white.get()));
    let line_data = Signal::derive(move || {
        state
            .tree
            .with(|slot| slot.as_ref().map(collect_line).unwrap_or_default())
    });

    let facing = board::facing(Color::White, settings);

    let reset_board = move |_| {
        let initial = match state.variant.get_untracked() {
            Variant::Standard => Position::default(),
            Variant::Chess960 => Position::chess960(chess_core::ScharnaglIndex::ORTHODOX_LAYOUT),
        };
        clear_search();
        state.transition.set(None);
        state.fen.set(initial.to_string());
        state.tree.set(build_tree(&initial));
        state.status.set(lang.label("Ready", "Sẵn sàng").into());
        bump_board(false);
    };

    let play_suggested = move |_| {
        let Some(uci) = state.best_uci.get_untracked() else {
            return;
        };
        let Ok(pos) =
            Position::from_variant_fen(state.variant.get_untracked(), &state.fen.get_untracked())
        else {
            return;
        };
        if let Ok(mv) = pos.parse_uci(&uci) {
            play_move(mv);
        }
    };

    let can_prev = Signal::derive(move || {
        state
            .tree
            .with(|slot| slot.as_ref().is_some_and(|t| t.cursor() != ROOT_NODE))
    });
    let can_next = Signal::derive(move || {
        state.tree.with(|slot| {
            slot.as_ref().is_some_and(|t| {
                t.node(t.cursor())
                    .is_ok_and(|n| !n.dto().children.is_empty())
            })
        })
    });
    let engine_actions = [
        (
            "play",
            "btn-primary btn-sm",
            Some(ICON_ANALYSIS),
            lang.label("Analyze", "Phân tích"),
            Some((Priority::Play, false)),
        ),
        (
            "review",
            "btn-secondary btn-sm",
            None,
            lang.label("Deep analysis", "Phân tích sâu"),
            Some((Priority::Review, false)),
        ),
        (
            "practice",
            "btn-ghost btn-sm",
            None,
            lang.label("Suggest move", "Gợi ý nước"),
            Some((Priority::Play, true)),
        ),
        (
            "stop",
            "btn-ghost btn-sm",
            None,
            lang.label("Stop", "Dừng"),
            None,
        ),
    ];
    let notation_moves = Signal::derive(move || {
        line_data.with(|(moves, _)| {
            moves
                .iter()
                .map(|node| NotationMove {
                    id: node.id.0 as usize,
                    move_no: node.ply,
                    is_white: !node.is_black_to_move_before,
                    san: node.san.clone(),
                    active: node.active,
                    dot: None,
                })
                .collect()
        })
    });

    view! {
        <section id="analysis" class="workspace-page" tabindex="-1" aria-labelledby="analysis-title">
            {page_header(
                "analysis-title",
                lang.label("Analysis Board", "Bàn cờ phân tích").into(),
                lang.label(
                    "Explore variations freely and evaluate positions with the local engine.",
                    "Thử biến cờ tự do và đánh giá thế cờ bằng máy cờ cục bộ.",
                ).into(),
                view! {
                    <div class="button-row">
                        {board::flip_button(settings)}
                        <button type="button" class="btn-ghost btn-sm" on:click=reset_board>
                            {icon(ICON_UNDO, 16)}
                            {lang.label("Reset board", "Đặt lại bàn cờ")}
                        </button>
                        <a class="btn-secondary btn-sm" href="#study/position">{lang.label("Save as Study", "Lưu thành bài học")}</a>
                        <a class="btn-ghost btn-sm" href="#explorer">{lang.label("Opening Explorer", "Khai cuộc")}</a>
                    </div>
                }.into_any(),
            )}

            <div class="workspace">
                <div class="board-column">
                    <div class="board-with-eval">
                        {eval_bar(white_pct, eval_label)}
                        {board::interactive_board(frame, facing, controls)}
                    </div>
                    <p role="status">{move || frame.with(|f| f.is_none().then_some(lang.label(
                        "Enter a valid FEN for this variant.",
                        "Nhập FEN hợp lệ cho biến thể này.",
                    )))}</p>
                </div>

                <div class="side-panel card analysis-controls">
                    <div class="analysis-eval-card">
                        <div class="analysis-eval-head">
                            <div>
                                <span class="analysis-eval-score">{eval_label}</span>
                                <span class="muted">
                                    {" · "}
                                    <span id="search-status" aria-live="polite">{state.status}</span>
                                </span>
                            </div>
                            <output id="search-result" class="analysis-output" class:sr-only=move || state.best_uci.get().is_some() aria-label=lang.label("Engine move", "Nước máy đề xuất")>{state.result}</output>
                        </div>

                        <div class="button-row">
                            {engine_actions.into_iter().map(|(id, cls, ic, label, mode)| view! {
                                <button type="button" class=cls id=id on:click=move |_| {
                                    match mode {
                                        Some((prio, practice)) => start(prio, practice),
                                        None => stop_only(),
                                    }
                                }>
                                    {ic.map(|p| icon(p, 16))}
                                    {label}
                                </button>
                            }).collect_view()}
                        </div>

                        {move || state.best_uci.get().map(|uci| {
                            let san = Position::from_variant_fen(state.variant.get_untracked(), &state.fen.get_untracked())
                                .ok()
                                .and_then(|pos| pos.parse_uci(&uci).ok().and_then(|mv| pos.san(mv).ok()))
                                .unwrap_or(uci);
                            view! {
                                <div class="button-row">
                                    <button type="button" class="btn-secondary btn-sm" on:click=play_suggested>
                                        {icon(ICON_PLAY, 14)}
                                        {format!("{} {san}", lang.label("Play", "Đi"))}
                                    </button>
                                </div>
                            }
                        })}

                        {move || {
                            let lines = state.pv_lines.get();
                            (!lines.is_empty()).then(|| view! {
                                <div class="analysis-pv-list" role="group" aria-label=lang.label("Engine line", "Biến máy đề xuất")>
                                    <strong class="muted">{lang.label("Engine line", "Biến máy đề xuất")}</strong>
                                    {lines.into_iter().map(|(score, moves)| view! {
                                        <div class="analysis-pv-row">
                                            <span class="analysis-pv-score">{score}</span>
                                            <span class="analysis-pv-moves">{moves}</span>
                                        </div>
                                    }).collect_view()}
                                </div>
                            })
                        }}
                    </div>

                    <div class="notation-panel">
                        {transport_bar(
                            [
                                lang.label("First move", "Nước đầu"),
                                lang.label("Previous move", "Nước trước"),
                                lang.label("Next move", "Nước sau"),
                                lang.label("Last move", "Nước cuối"),
                            ],
                            can_prev,
                            can_next,
                            Callback::new(move |step| match step {
                                Step::First => step_first(),
                                Step::Prev => step_prev(),
                                Step::Next => step_next(),
                                Step::Last => step_last(),
                            }),
                            None,
                        )}

                        {notation_grid(
                            notation_moves,
                            lang.label(
                                "Make a move on the board to build a line or explore variations.",
                                "Đi quân trên bàn cờ để tạo tuyến nước đi hoặc thử biến mới.",
                            ),
                            Callback::new(move |id| select_node(NodeId(id as u32))),
                        )}

                        {move || {
                            let (_, branches) = line_data.get();
                            (!branches.is_empty()).then(|| view! {
                                <div class="analysis-tools-body">
                                    <strong class="muted">{lang.label("Variations", "Nhánh biến")}</strong>
                                    {branches.into_iter().map(|group| view! {
                                        <div class="chip-row variation-row" role="group" aria-label=lang.label("Variation choices", "Chọn nhánh biến")>
                                            <span class="muted">{group.ply_label}</span>
                                            {group.choices.into_iter().map(|(id, san, selected)| view! {
                                                <button type="button" class="chip-btn"
                                                    aria-pressed=if selected { "true" } else { "false" }
                                                    on:click=move |_| select_node(id)>
                                                    {san}
                                                </button>
                                            }).collect_view()}
                                        </div>
                                    }).collect_view()}
                                </div>
                            })
                        }}
                    </div>

                    <details class="analysis-tools-details" open>
                        <summary>{lang.label("Position & FEN", "Thế cờ & FEN")}</summary>
                        <div class="analysis-tools-body">
                            <label class="field" for="variant">{lang.label("Variant", "Biến thể")}
                                <select id="variant" on:change=move |event| {
                                    let variant = if event_target_value(&event) == "chess960" {
                                        Variant::Chess960
                                    } else {
                                        Variant::Standard
                                    };
                                    state.variant.set(variant);
                                    clear_search();
                                    state.transition.set(None);
                                    let pos = Position::from_variant_fen(variant, &state.fen.get_untracked()).ok();
                                    state.tree.set(pos.as_ref().and_then(build_tree));
                                    bump_board(false);
                                }>
                                    <option value="standard">{lang.label("Standard", "Tiêu chuẩn")}</option>
                                    <option value="chess960">"Chess960"</option>
                                </select>
                            </label>
                            <label class="field" for="position">{lang.label("Position (FEN)", "Thế cờ (FEN)")}
                                <input id="position" maxlength="256" prop:value=move || state.fen.get() on:input=move |event| {
                                    let next_fen = event_target_value(&event);
                                    state.fen.set(next_fen.clone());
                                    clear_search();
                                    state.transition.set(None);
                                    let pos = Position::from_variant_fen(state.variant.get_untracked(), &next_fen).ok();
                                    state.tree.set(pos.as_ref().and_then(build_tree));
                                    bump_board(false);
                                }/>
                            </label>
                        </div>
                    </details>

                    <details class="analysis-tools-details">
                        <summary>{lang.label("Engine diagnostics", "Thông số máy cờ")}</summary>
                        <div class="analysis-tools-body">
                            {move || state.best_uci.get().map(|uci| view! { <code>{format!("UCI · {uci}")}</code> })}
                            <p class="review-technical">{move || {
                                let tel = state.telemetry.get();
                                if tel.is_empty() {
                                    lang.label("Local engine: scalar-search-1 / scalar-hce-1 (single-thread fallback).", "Máy cờ cục bộ: scalar-search-1 / scalar-hce-1 (đơn luồng).").to_owned()
                                } else {
                                    format!("{tel} · scalar-search-1 / scalar-hce-1")
                                }
                            }}</p>
                            <p class="review-technical">{lang.label(
                                "Experimental MultiPV, NNUE and WDL remain disabled until independently qualified.",
                                "MultiPV, NNUE và WDL thử nghiệm vẫn tắt cho đến khi được kiểm định độc lập.",
                            )}</p>
                        </div>
                    </details>
                </div>
            </div>
        </section>
    }
}
