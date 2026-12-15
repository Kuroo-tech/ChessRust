use chess_core::{
    AnalysisTree, Color, Move, NodeId, NodeNote, RecordedGame, Revision, review_data::Eval,
};
use chess_store::records::{Data, Record};
use chess_ui::interaction::{
    BoardInteraction, ContextKey, Ink, Mark, Mode, MoveRequest, move_squares,
};
use leptos::{either::Either, prelude::*, task::spawn_local};

use crate::{
    board::{self, Access, Controls, Frame},
    settings::Settings,
    study_marks,
    ui::{eval_bar, eval_short_label, eval_white_pct},
};

type PrincipalVariation = Signal<Option<Vec<Move>>>;

type ReviewArrows = Signal<Vec<(Move, Ink)>>;

#[derive(Clone, PartialEq, Eq)]
pub(crate) struct RetryPrompt {
    pub(crate) ply: usize,
    pub(crate) expected: Move,
    pub(crate) expected_san: String,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum RetryResult {
    Correct,
    TryAgain,
}

#[derive(Clone, Copy)]
struct Study {
    game: StoredValue<RecordedGame>,
    named_tree: Option<StoredValue<String>>,
    tree: RwSignal<Option<AnalysisTree>>,
    revision: StoredValue<Option<u64>>,
    undo: StoredValue<Option<AnalysisTree>>,
    pending: RwSignal<bool>,
    status: RwSignal<&'static str>,
    node: RwSignal<NodeId>,
}

impl Study {
    fn id(self) -> String {
        if let Some(id) = self.named_tree {
            return id.get_value();
        }
        self.game
            .with_value(|game| format!("marks-{}", game.dto().id))
    }

    fn load(self) {
        let lang = crate::settings::display_language();
        self.pending.set(true);
        spawn_local(async move {
            let saved = chess_store::web::load_study_tree(&self.id()).await;
            if self.tree.is_disposed() {
                return;
            }
            self.pending.set(false);
            let loaded = self.game.with_value(|game| match saved {
                Ok(Some(Record {
                    data: Data::AnalysisTree(tree),
                    revision,
                    ..
                })) => AnalysisTree::from_dto(game, tree)
                    .ok()
                    .map(|tree| (Some(revision), tree)),
                Ok(None) => AnalysisTree::from_record(game)
                    .ok()
                    .map(|tree| (None, tree)),
                _ => None,
            });
            if let Some((revision, tree)) = loaded {
                self.node.set(tree.cursor());
                self.revision.set_value(revision);
                self.tree.set(Some(tree));
                self.status
                    .set(lang.label("Study ready", "Bài học đã sẵn sàng"));
            } else {
                self.status
                    .set(lang.label("Study could not be opened", "Không thể mở bài học"));
            }
        });
    }

    fn edit(self, edit: impl FnOnce(&mut AnalysisTree) -> Result<(), chess_core::TreeError>) {
        if self.pending.get_untracked() {
            return;
        }
        let Some(mut tree) = self.tree.get_untracked() else {
            return;
        };
        if tree
            .select(self.node.get_untracked())
            .and_then(|()| edit(&mut tree))
            .is_err()
        {
            self.status.set(crate::settings::display_language().label(
                "This change could not be applied. The archived mainline is protected.",
                "Không thể áp dụng thay đổi này. Nhánh chính đã lưu được bảo vệ.",
            ));
            return;
        }
        self.commit(tree, true);
    }

    fn commit(self, tree: AnalysisTree, keep_undo: bool) {
        if self.pending.get_untracked() {
            return;
        }
        let lang = crate::settings::display_language();
        let id = self.id();
        let game = self.game.with_value(|game| game.dto().clone());
        let expected = self.revision.get_value();
        let revision = expected.map_or(0, |revision| revision + 1);
        let record = Record {
            id,
            revision,
            data: Data::AnalysisTree(tree.to_dto()),
        };
        self.pending.set(true);
        self.status
            .set(lang.label("Saving study", "Đang lưu bài học"));
        spawn_local(async move {
            let result = chess_store::web::save_study_tree(&game, record, expected).await;
            if self.tree.is_disposed() {
                return;
            }
            self.pending.set(false);
            if result.is_ok() {
                self.undo.set_value(if keep_undo {
                    self.tree.get_untracked()
                } else {
                    None
                });
                self.revision.set_value(Some(revision));
                self.node.set(tree.cursor());
                self.tree.set(Some(tree));
                self.status.set(lang.label("Study saved", "Đã lưu bài học"));
            } else {
                self.status.set(lang.label(
                    "Study save failed. Reload before retrying.",
                    "Lưu bài học thất bại. Hãy tải lại trước khi thử tiếp.",
                ));
            }
        });
    }
}

fn mainline(game: &RecordedGame, tree: &AnalysisTree) -> Vec<NodeId> {
    let mut line = vec![tree.root()];
    for mv in &game.dto().moves {
        let Some(id) = line
            .last()
            .and_then(|id| tree.node(*id).ok())
            .and_then(|node| {
                node.dto().children.iter().copied().find(|id| {
                    tree.node(*id)
                        .is_ok_and(|child| child.dto().uci.as_ref() == Some(&mv.uci))
                })
            })
        else {
            break;
        };
        line.push(id);
    }
    line
}

#[derive(Clone, Copy)]
struct ReviewExtras {
    eval: Signal<Option<Eval>>,
    retry: RwSignal<Option<RetryPrompt>>,
    retry_result: RwSignal<Option<RetryResult>>,
}

pub(crate) fn view(
    game: StoredValue<RecordedGame>,
    ply: RwSignal<usize>,
    arrows: ReviewArrows,
    variation: PrincipalVariation,
    eval: Signal<Option<Eval>>,
    retry: RwSignal<Option<RetryPrompt>>,
    retry_result: RwSignal<Option<RetryResult>>,
) -> impl IntoView {
    editor(
        game,
        ply,
        arrows,
        variation,
        None,
        Some(ReviewExtras {
            eval,
            retry,
            retry_result,
        }),
    )
}

pub(crate) fn named(game: RecordedGame, tree_id: String) -> impl IntoView {
    editor(
        StoredValue::new(game),
        RwSignal::new(0),
        Signal::derive(Vec::new),
        Signal::derive(|| None),
        Some(StoredValue::new(tree_id)),
        None,
    )
}

fn editor(
    game: StoredValue<RecordedGame>,
    ply: RwSignal<usize>,
    arrows: ReviewArrows,
    variation: PrincipalVariation,
    named_tree: Option<StoredValue<String>>,
    extras: Option<ReviewExtras>,
) -> impl IntoView {
    let eval_signal = extras.map(|e| e.eval);
    let retry = extras.map(|e| (e.retry, e.retry_result));
    let compact_drawer = extras.is_some();
    let lang = crate::settings::display_language();
    let study = Study {
        game,
        named_tree,
        tree: RwSignal::new(None),
        revision: StoredValue::new(None),
        undo: StoredValue::new(None),
        pending: RwSignal::new(false),
        status: RwSignal::new(lang.label("Opening study", "Đang mở bài học")),
        node: RwSignal::new(NodeId(0)),
    };
    study.load();
    let reviewing = RwSignal::new(false);
    let preview_step = RwSignal::new(0_usize);
    let playing = RwSignal::new(false);
    // A new report or a cleared checkpoint invalidates the old line even at the same ply.
    Effect::new(move |_| {
        variation.track();
        playing.set(false);
        preview_step.set(0);
    });
    Effect::new(move |_| {
        if !playing.get() {
            return;
        }
        let end = variation.with(|line| line.as_ref().map_or(0, Vec::len));
        let step = preview_step.get();
        if step >= end || !reviewing.get() {
            playing.set(false);
            return;
        }
        let timer = leptos::leptos_dom::helpers::set_timeout_with_handle(
            move || preview_step.set(step + 1),
            std::time::Duration::from_millis(900),
        );
        match timer {
            Ok(handle) => on_cleanup(move || handle.clear()),
            Err(_) => playing.set(false),
        }
    });
    let line = Memo::new(move |_| {
        study.tree.with(|tree| {
            tree.as_ref().map_or_else(Vec::new, |tree| {
                game.with_value(|game| mainline(game, tree))
            })
        })
    });
    let retrying_move = move || retry.is_some_and(|(sig, _)| sig.get().is_some());
    let current = Memo::new(move |_| {
        if let Some((retry_sig, _)) = retry
            && let Some(prompt) = retry_sig.get()
        {
            return line.with(|line| {
                line.get(prompt.ply.saturating_sub(1))
                    .copied()
                    .unwrap_or(NodeId(0))
            });
        }
        if reviewing.get() {
            line.with(|line| {
                line.get(ply.get().saturating_sub(1))
                    .copied()
                    .unwrap_or(NodeId(0))
            })
        } else {
            study.node.get()
        }
    });
    let frame = Signal::derive(move || {
        study.tree.with(|tree| {
            let retrying = retrying_move();
            Some(Frame {
                position: {
                    let mut position = tree.as_ref()?.node(current.get()).ok()?.position().clone();
                    if !retrying && reviewing.get() && preview_step.get() > 0 {
                        for mv in variation.get()?.into_iter().take(preview_step.get()) {
                            position = position.after(mv).ok()?;
                        }
                    }
                    position
                },
                transition: None,
                inspect_targets: !reviewing.get() || retrying,
            })
        })
    });
    let interaction = RwSignal::new(BoardInteraction::default());
    let comment = RwSignal::new(String::new());
    let delete = RwSignal::new(false);
    let position_version = RwSignal::new(0_u64);
    Effect::new(move |_| {
        let id = current.get();
        let notes = study.tree.with(|tree| {
            tree.as_ref()?
                .node(id)
                .ok()
                .map(|node| node.dto().notes.clone())
        });
        position_version.update(|n| *n += 1);
        interaction.update(|input| {
            input.cancel_gesture();
            input.replace_marks(
                notes
                    .as_ref()
                    .map_or_else(Vec::new, |notes| study_marks::read_marks(&notes.after)),
            );
        });
        comment.set(
            notes
                .and_then(|notes| {
                    notes.after.into_iter().find_map(|note| {
                        if study_marks::is_mark(&note) {
                            return None;
                        }
                        match note {
                            NodeNote::Comment(text) => Some(text),
                            _ => None,
                        }
                    })
                })
                .unwrap_or_default(),
        );
        delete.set(false);
    });
    Effect::new(move |previous: Option<usize>| {
        let current = ply.get();
        if previous.is_some() {
            playing.set(false);
            preview_step.set(0);
            reviewing.set(current != 0);
            if let Some((retry_sig, retry_res_sig)) = retry {
                retry_sig.set(None);
                retry_res_sig.set(None);
            }
        }
        current
    });
    if let Some((retry_sig, _)) = retry {
        Effect::new(move |_| {
            let _ = retry_sig.get();
            position_version.update(|n| *n += 1);
            interaction.update(|input| input.position_changed(false));
        });
    }
    let access = Signal::derive(move || {
        let variant = frame.with(|frame| frame.as_ref().map(|frame| frame.position.variant()))?;
        let retrying = retrying_move();
        Some(Access {
            key: ContextKey {
                game: game.with_value(RecordedGame::id),
                revision: Revision(position_version.get()),
                variant,
            },
            mode: if !reviewing.get() || retrying {
                Mode::Analysis
            } else {
                Mode::Inspect
            },
            available: !study.pending.get() || retrying,
        })
    });
    let play = Callback::new(move |request: MoveRequest| {
        if let Some((retry_sig, retry_res_sig)) = retry
            && let Some(prompt) = retry_sig.get_untracked()
        {
            if access
                .get_untracked()
                .is_some_and(|current| current.key == request.key && current.available)
            {
                if request.mv == prompt.expected {
                    retry_res_sig.set(Some(RetryResult::Correct));
                    retry_sig.set(None);
                } else {
                    retry_res_sig.set(Some(RetryResult::TryAgain));
                }
                position_version.update(|n| *n += 1);
                interaction.update(|input| input.position_changed(false));
            }
            return;
        }
        if !reviewing.get_untracked()
            && access
                .get_untracked()
                .is_some_and(|current| current.key == request.key && current.available)
        {
            study.edit(|tree| tree.add_move(request.mv).map(|_| ()));
        }
    });
    let save = Callback::new(move |marks: Vec<Mark>| {
        if reviewing.get_untracked() {
            return;
        }
        study.edit(|tree| {
            let id = tree.cursor();
            let mut notes = tree.node(id)?.dto().notes.clone();
            study_marks::replace_marks(&mut notes.after, &marks);
            tree.set_notes(id, notes)
        });
    });
    let suggestions = Signal::derive(move || {
        if !reviewing.get() || preview_step.get() > 0 || retrying_move() {
            return Vec::new();
        }
        frame.with(|frame| {
            frame.as_ref().map_or_else(Vec::new, |frame| {
                arrows
                    .get()
                    .into_iter()
                    .filter_map(|(mv, ink)| {
                        let (from, to) = move_squares(&frame.position, mv)?;
                        Some(Mark { from, to, ink })
                    })
                    .collect()
            })
        })
    });
    let tree_heading = NodeRef::<leptos::html::H4>::new();
    let select = move |node| {
        playing.set(false);
        reviewing.set(false);
        preview_step.set(0);
        study.node.set(node);
    };
    let jump = move |node| {
        select(node);
        if let Some(target) = tree_heading.get_untracked() {
            let _ = target.focus();
        }
    };
    let review_ply = move |index| {
        reviewing.set(index != 0);
        ply.set(index);
        if index == 0 {
            select(NodeId(0));
        }
    };
    let settings = expect_context::<Settings>();
    let edit_branch = move |_| {
        let index = ply.get_untracked();
        if let Some(id) = line.with_untracked(|line| line.get(index.saturating_sub(1)).copied()) {
            select(id);
        }
    };
    let board_view = {
        let interactive = board::interactive_board(
            frame,
            board::facing(Color::White, settings),
            Controls {
                access,
                interaction,
                play,
                premove: false,
                save: Some(save),
                suggestions: Some(suggestions),
            },
        );
        if let Some(sig) = eval_signal {
            let white_pct = Signal::derive(move || eval_white_pct(sig.get()));
            let label = Signal::derive(move || eval_short_label(sig.get()));
            Either::Left(view! {
                <div class="board-with-eval">
                    {eval_bar(white_pct, label)}
                    {interactive}
                </div>
            })
        } else {
            Either::Right(interactive)
        }
    };
    view! {
        <div id="study-tree" class="board-column">
            {board_view}
            <div class="actions">
                {board::flip_button(settings)}
                <button type="button" class="btn-ghost btn-sm" on:click=move |_| review_ply(0)>{lang.label("Start", "Đầu ván")}</button>
                <button type="button" class="btn-ghost btn-sm" on:click=move |_| review_ply(ply.get_untracked().saturating_sub(1))
                    disabled=move || ply.get() == 0>{lang.label("Previous ply", "Nước trước")}</button>
                <button type="button" class="btn-ghost btn-sm" on:click=move |_| review_ply(ply.get_untracked() + 1)
                    disabled=move || { ply.get() + 1 >= line.with(Vec::len) }>{lang.label("Next ply", "Nước sau")}</button>
                <button type="button" class="btn-ghost btn-sm" disabled=move || line.with(Vec::is_empty)
                    on:click=move |_| review_ply(line.with_untracked(Vec::len).saturating_sub(1))>{lang.label("Final ply", "Nước cuối")}</button>
                <button type="button" class="btn-secondary btn-sm" disabled=move || !reviewing.get() on:click=edit_branch>{lang.label("Explore from this position", "Thử biến từ thế cờ này")}</button>
            </div>
            {move || (reviewing.get() && !retrying_move()).then(|| variation.get()).flatten().map(|moves| {
                let len = moves.len();
                view! {
                    <div class="actions" aria-label=lang.label("Best line replay", "Phát lại phương án tốt nhất")>
                        <span id="pv-position" class="badge badge-neutral">{move || format!("PV {} / {len}", preview_step.get())}</span>
                        <button type="button" class="btn-secondary btn-sm" disabled=move || len == 0 || playing.get() on:click=move |_| {
                            if preview_step.get_untracked() >= len { preview_step.set(0); }
                            playing.set(true);
                        }>{lang.label("Play line", "Chạy biến")}</button>
                        <button type="button" class="btn-ghost btn-sm" disabled=move || !playing.get() on:click=move |_| playing.set(false)>{lang.label("Pause line", "Tạm dừng")}</button>
                        <button type="button" class="btn-ghost btn-sm" on:click=move |_| { playing.set(false); preview_step.set(0); }>{lang.label("Stop line", "Dừng")}</button>
                        <button type="button" class="btn-ghost btn-sm" disabled=move || preview_step.get() == 0 on:click=move |_| {
                            playing.set(false);
                            preview_step.update(|step| *step = step.saturating_sub(1));
                        }>{lang.label("Previous PV move", "Nước PV trước")}</button>
                        <button type="button" class="btn-ghost btn-sm" disabled=move || preview_step.get() == len on:click=move |_| {
                            playing.set(false);
                            preview_step.update(|step| *step = (*step + 1).min(len));
                        }>{lang.label("Next PV move", "Nước PV sau")}</button>
                        <button type="button" class="btn-secondary btn-sm" disabled=study.pending on:click=move |_| {
                            let Some(start) = line.with_untracked(|line| line.get(ply.get_untracked().saturating_sub(1)).copied())
                            else { return };
                            select(start);
                            study.edit(|tree| {
                                for &mv in &moves { tree.add_move(mv)?; }
                                Ok(())
                            });
                        }>{lang.label("Save best line as variation", "Lưu phương án tốt nhất làm biến")}</button>
                    </div>
                }
            })}
            <details class="review-study-drawer" prop:open=move || !compact_drawer || !reviewing.get()>
                <summary>{lang.label("Variations & study notes", "Cây biến & ghi chú")}</summary>
                <div class="analysis-tools-body">
                    <label>{lang.label("Archived move ", "Nước đã lưu ")}<select prop:value=move || ply.get().to_string()
                        on:change=move |event| {
                            if let Ok(index) = event_target_value(&event).parse() { review_ply(index); }
                        }>
                        <option value="0">{lang.label("Start", "Đầu ván")}</option>
                        {move || study.tree.with(|tree| tree.as_ref().map(|tree| {
                            line.get().into_iter().enumerate().skip(1).filter_map(|(index, id)| {
                                let san = tree.node(id).ok()?.dto().san.as_ref()?;
                                Some(view! { <option value=index.to_string()>{format!("{index}. {san}")}</option> })
                            }).collect_view()
                        }))}
                    </select></label>
                    <h4 node_ref=tree_heading tabindex="-1">{lang.label("Variation tree", "Cây biến")}</h4>
                    <p class="tree-mode">{move || if reviewing.get() {
                        lang.label("Review position · Explore to edit a copy", "Thế cờ phân tích · Nhấn Thử biến để chỉnh sửa bản sao")
                    } else { lang.label("Analysis copy · Original game unchanged", "Bản sao phân tích · Ván gốc giữ nguyên") }}</p>
                    <p role="status" id="study-status">{study.status}</p>
                    {move || study.tree.with(|tree| {
                        let tree = tree.as_ref()?;
                        let id = current.get();
                        let node = tree.node(id).ok()?;
                        let parent = node.dto().parent;
                        // Keep navigation bounded even for very deep imported games.
                        let mut path = Vec::new();
                        let mut ancestor = parent;
                        while let Some(key) = ancestor {
                            let previous = tree.node(key).ok()?.dto();
                            if path.len() == 6 || previous.san.is_none() { break; }
                            let san = previous.san.clone()?;
                            path.push(view! { <button type="button" class="btn-ghost btn-sm" on:click=move |_| jump(key)>{san}</button> });
                            ancestor = previous.parent;
                        }
                        path.reverse();
                        let count = node.dto().children.len();
                        let children = node.dto().children.iter().copied().filter_map(|id| {
                            let san = tree.node(id).ok()?.dto().san.clone()?;
                            Some(view! { <li><button type="button" class="btn-ghost btn-sm" on:click=move |_| jump(id)>{san}</button></li> })
                        }).collect_view();
                        let variation = !line.with(|line| line.contains(&id));
                        Some(view! {
                            <div class="study-path actions" role="group" aria-label=lang.label("Recent positions", "Các thế cờ gần đây")>
                                <button type="button" class="btn-ghost btn-sm" disabled=parent.is_none() on:click=move |_| jump(NodeId(0))>{lang.label("Root", "Gốc")}</button>
                                {path}
                            </div>
                            <p id="study-node" aria-live="polite">{node.dto().san.clone().unwrap_or_else(|| lang.label("Root position", "Thế cờ gốc").into())}</p>
                            <button type="button" class="btn-ghost btn-sm" disabled=parent.is_none() on:click=move |_| { if let Some(parent) = parent { jump(parent); } }>
                                {lang.label("Parent position", "Thế cờ cha")}
                            </button>
                            <details open class="continuations">
                                <summary>{format!("{} ({count})", lang.label("Continuations", "Nước tiếp theo"))}</summary>
                                <ul class="study-children">{children}</ul>
                            </details>
                            <div class="actions">
                                <button type="button" class="btn-ghost btn-sm" disabled=move || !variation || reviewing.get() || study.pending.get() on:click=move |_| study.edit(|tree| tree.promote_branch(id))>{lang.label("Promote branch", "Đẩy nhánh lên")}</button>
                                <button type="button" class="btn-ghost btn-sm" disabled=move || !variation || reviewing.get() || study.pending.get() on:click=move |_| delete.set(true)>{lang.label("Delete branch", "Xóa nhánh")}</button>
                                {move || delete.get().then(|| view! {
                                    <button type="button" class="btn-destructive btn-sm" on:click=move |_| study.edit(|tree| tree.delete_branch(id, true))>{lang.label("Confirm delete branch", "Xác nhận xóa nhánh")}</button>
                                    <button type="button" class="btn-ghost btn-sm" on:click=move |_| delete.set(false)>{lang.label("Keep branch", "Giữ nhánh")}</button>
                                })}
                            </div>
                        })
                    })}
                    <label for="study-comment">{lang.label("Node comment", "Ghi chú nước đi")}</label>
                    <textarea id="study-comment" rows="2" maxlength="262144" prop:value=comment
                        disabled=move || reviewing.get() || study.pending.get()
                        on:input=move |event| comment.set(event_target_value(&event))></textarea>
                    <div class="actions">
                        <button type="button" class="btn-secondary btn-sm" disabled=move || reviewing.get() || study.pending.get() on:click=move |_| {
                            study.edit(|tree| {
                                let node = tree.cursor();
                                let mut notes = tree.node(node)?.dto().notes.clone();
                                let text = comment.get_untracked();
                                let existing = notes.after.iter().position(|note| !study_marks::is_mark(note)
                                    && matches!(note, NodeNote::Comment(_)));
                                match (existing, text.is_empty()) {
                                    (Some(index), true) => { notes.after.remove(index); }
                                    (Some(index), false) => notes.after[index] = NodeNote::Comment(text),
                                    (None, false) => notes.after.push(NodeNote::Comment(text)),
                                    (None, true) => {}
                                }
                                tree.set_notes(node, notes)
                            });
                        }>{lang.label("Save comment", "Lưu ghi chú")}</button>
                        <button type="button" class="btn-ghost btn-sm" disabled=move || study.pending.get() || study.undo.with_value(Option::is_none) on:click=move |_| {
                            if let Some(tree) = study.undo.get_value() { study.commit(tree, false); }
                        }>{lang.label("Undo study edit", "Hoàn tác sửa bài học")}</button>
                        <button type="button" class="btn-ghost btn-sm" disabled=move || study.pending.get() on:click=move |_| study.load()>{lang.label("Reload study", "Tải lại bài học")}</button>
                        <button type="button" class="btn-ghost btn-sm" on:click=move |_| {
                            let pgn = study.tree.with_untracked(|tree| game.with_value(|game| tree.as_ref()?.export_annotated_pgn(game).ok()));
                            if let Some(pgn) = pgn && crate::library::download("study.pgn", &pgn).is_err() {
                                study.status.set(lang.label("Could not export study", "Không thể xuất bài học"));
                            }
                        }>{lang.label("Export annotated PGN", "Xuất PGN có chú thích")}</button>
                    </div>
                </div>
            </details>
        </div>
    }
}

pub(crate) fn preview(
    game: StoredValue<RecordedGame>,
    ply: usize,
    moves: Vec<Move>,
) -> impl IntoView {
    let lang = crate::settings::display_language();
    let san = game.with_value(|game| {
        let mut position = game.initial_position().clone();
        for entry in game.dto().moves.iter().take(ply.saturating_sub(1)) {
            position = position.after(position.parse_uci(&entry.uci).ok()?).ok()?;
        }
        let mut line = Vec::new();
        for mv in moves {
            line.push(position.san(mv).ok()?);
            position = position.after(mv).ok()?;
        }
        Some(line.join(" "))
    });
    view! { <p>{san.map(|line| format!("{} · {line}", lang.label("Best line", "Phương án tốt nhất")))}</p> }
}
