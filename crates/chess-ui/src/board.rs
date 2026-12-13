use chess_core::{Color, GameId, Move, Piece, Position, Promotion, Revision, Square};
use chess_ui::interaction::{
    BoardContext, BoardInteraction, Button, ContextKey, DrawTool, Feedback, Ink, Mark, Mode,
    MoveRequest, Pointer, PointerBinding, move_squares,
};
use leptos::{ev, html, leptos_dom::helpers::window_event_listener, prelude::*};

use crate::{
    board_model::{Transition, at, index},
    settings::Settings,
};

#[derive(Clone, PartialEq, Eq)]
pub(crate) struct Frame {
    pub position: Position,
    pub transition: Option<Transition>,
    pub inspect_targets: bool,
}

fn name(piece: Piece, lang: crate::settings::DisplayLanguage) -> &'static str {
    match piece {
        Piece::King => lang.label("King", "Vua"),
        Piece::Queen => lang.label("Queen", "Hậu"),
        Piece::Rook => lang.label("Rook", "Xe"),
        Piece::Bishop => lang.label("Bishop", "Tượng"),
        Piece::Knight => lang.label("Knight", "Mã"),
        Piece::Pawn => lang.label("Pawn", "Tốt"),
    }
}

pub(crate) fn glyph(piece: Piece) -> &'static str {
    match piece {
        Piece::King => "♚",
        Piece::Queen => "♛",
        Piece::Rook => "♜",
        Piece::Bishop => "♝",
        Piece::Knight => "♞",
        Piece::Pawn => "♟",
    }
}

// Original vector silhouettes in 48-unit coordinates. Both sets use the same optical baseline.
fn silhouette(piece: Piece, geometric: bool) -> &'static str {
    match (piece, geometric) {
        (Piece::Pawn, false) => "M24 7a7 7 0 0 1 4 13l2 9 5 6v5H13v-5l5-6 2-9a7 7 0 0 1 4-13Z",
        (Piece::Knight, false) => {
            "M11 39v-5l13-13-4-2-7 6-5-4L16 9l7-1 3-5 4 6c7 2 10 8 10 16v14Z M20 13h2"
        }
        (Piece::Bishop, false) => {
            "M12 39v-5l6-5v-4c-8-4-6-12 4-21 11 6 15 16 8 21v4l6 5v5Z M20 18l7-7 M17 29h14"
        }
        (Piece::Rook, false) => {
            "M10 39v-5l5-5V19l-4-4V7h6v5h4V7h6v5h4V7h6v8l-4 4v10l5 5v5Z M15 19h18"
        }
        (Piece::Queen, false) => {
            "M9 12a3 3 0 1 1 4 3l6 8 3-13a3 3 0 1 1 4 0l3 13 6-8a3 3 0 1 1 4-2l-6 18 3 4v5H12v-5l3-4Z M15 31h18"
        }
        (Piece::King, false) => {
            "M12 39v-5l5-4-5-7c-6-13 5-16 12-8 7-8 18-5 12 8l-5 7 5 4v5Z M24 15V4 M19 8h10 M17 30h14"
        }
        (Piece::Pawn, true) => "M24 7l8 7-4 8 2 8 7 7v3H11v-3l7-7 2-8-4-8Z M18 30h12",
        (Piece::Knight, true) => {
            "M9 40v-7l14-13-7 3-7-4 5-9 9-1 3-5 11 8 3 9v19Z M18 14h3 M12 34h25"
        }
        (Piece::Bishop, true) => {
            "M24 4l11 13-3 8-5 3 10 8v4H11v-4l10-8-5-3-3-8Z M21 20l8-9 M17 34h14"
        }
        (Piece::Rook, true) => {
            "M8 40v-6l6-5V19l-4-4V7h8v5h12V7h8v8l-4 4v10l6 5v6Z M14 19h20 M14 29h20"
        }
        (Piece::Queen, true) => {
            "M7 10l11 9 6-15 6 15 11-9-7 21 4 5v4H10v-4l4-5Z M14 31h20 M21 25h6"
        }
        (Piece::King, true) => {
            "M21 4h6v5h5v6h-5v4l9-5 4 6-9 11 7 5v4H10v-4l7-5-9-11 4-6 9 5v-4h-5V9h5Z M17 31h14"
        }
    }
}

fn vector(color: Color, piece: Piece, settings: Settings) -> impl IntoView {
    view! {
        <svg class="piece" class:white-piece=color == Color::White
            viewBox="0 0 48 48" aria-hidden="true" focusable="false">
            <path d=move || silhouette(piece, settings.geometric()) />
        </svg>
    }
}

pub(crate) fn facing(base: Color, settings: Settings) -> Signal<Color> {
    Signal::derive(move || if settings.flipped() { !base } else { base })
}

pub(crate) fn flip_button(settings: Settings) -> impl IntoView {
    let lang = crate::settings::display_language();
    view! {
        <button type="button" class="flip-board" disabled=move || settings.loading() aria-pressed=move || settings.flipped().to_string()
            on:click=move |_| settings.flip()>
            <span aria-hidden="true">"⇅"</span>{lang.label(" Flip board", " Lật bàn cờ")}
        </button>
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Access {
    pub key: ContextKey,
    pub mode: Mode,
    pub available: bool,
}

#[derive(Clone, Copy)]
pub(crate) struct Controls {
    pub access: Signal<Option<Access>>,
    pub interaction: RwSignal<BoardInteraction>,
    pub play: Callback<MoveRequest>,
    pub premove: bool,
    pub save: Option<Callback<Vec<Mark>>>,
    pub suggestions: Option<Signal<Vec<Mark>>>,
}

pub(crate) fn inspection(
    frame: Signal<Option<Frame>>,
    interaction: RwSignal<BoardInteraction>,
    save: Option<Callback<Vec<Mark>>>,
) -> Controls {
    Controls {
        access: Signal::derive(move || {
            frame.with(|frame| {
                Some(Access {
                    key: ContextKey {
                        game: GameId(0),
                        revision: Revision(0),
                        variant: frame.as_ref()?.position.variant(),
                    },
                    mode: Mode::Inspect,
                    available: true,
                })
            })
        }),
        interaction,
        play: Callback::new(|_| {}),
        premove: false,
        save,
        suggestions: None,
    }
}

pub(crate) fn interactive_board(
    frame: Signal<Option<Frame>>,
    facing: Signal<Color>,
    controls: Controls,
) -> impl IntoView {
    let settings = expect_context::<Settings>();
    let focus = RwSignal::new(at(56, facing.get_untracked()));
    let state = controls.interaction;
    let selected = Memo::new(move |_| state.with(BoardInteraction::selected));
    let auto_queen = RwSignal::new(false);
    let language = crate::settings::display_language();
    let promotion = Memo::new(move |_| state.with(BoardInteraction::promotion_target));
    let stopped = RwSignal::new(None::<Position>);
    let grid = NodeRef::<html::Div>::new();
    let change =
        Memo::new(move |_| frame.with(|frame| frame.as_ref().map(|frame| frame.position.clone())));
    let submit =
        move |f: &dyn Fn(&mut BoardInteraction, BoardContext<'_>) -> Option<MoveRequest>| {
            let Some(access) = controls.access.get_untracked() else {
                return;
            };
            let request = frame.with_untracked(|f_frame| {
                let frame = f_frame.as_ref()?;
                state
                    .try_update(|input| {
                        f(
                            input,
                            BoardContext {
                                key: access.key,
                                position: &frame.position,
                                mode: access.mode,
                                available: access.available,
                            },
                        )
                    })
                    .flatten()
            });
            if let Some(request) = request {
                controls.play.run(request);
            }
        };
    // Resolve only a newly opened intent, through the same revision and legality checks.
    let finish_move = move |input: &mut BoardInteraction,
                            ctx: BoardContext<'_>,
                            request: Option<MoveRequest>,
                            override_choice: bool| {
        if request.is_none()
            && !override_choice
            && auto_queen.get_untracked()
            && input.promotion_target().is_some()
        {
            input.promote(ctx, Promotion::Queen)
        } else {
            request
        }
    };
    let end_gesture = move || {
        let id = state.with_untracked(BoardInteraction::captured_pointer);
        state.update(BoardInteraction::cancel_gesture);
        if let (Some(grid), Some(id)) = (grid.get_untracked(), id) {
            let _ = grid.release_pointer_capture(id);
        }
    };
    let freeze = move || stopped.set(change.get_untracked());
    let blur = window_event_listener(ev::blur, move |_| end_gesture());
    let resize = window_event_listener(ev::resize, move |_| {
        freeze();
        if state
            .with_untracked(BoardInteraction::captured_pointer)
            .is_some()
        {
            end_gesture();
        }
    });
    on_cleanup(move || {
        resize.remove();
        blur.remove();
    });
    Effect::new(move |previous: Option<Color>| {
        let side = facing.get();
        if previous.is_some_and(|old| old != side) {
            freeze();
            if state
                .with_untracked(BoardInteraction::captured_pointer)
                .is_some()
            {
                end_gesture();
            }
            if let Some(grid) = grid.get_untracked()
                && grid.query_selector(":focus").ok().flatten().is_some()
            {
                focus_square(grid, index(focus.get_untracked(), side));
            }
        }
        side
    });
    let targets = Memo::new(move |_| {
        let Some(source) = selected.get() else {
            return Vec::new();
        };
        if !settings.targets() || state.with(BoardInteraction::tool) != DrawTool::Move {
            return Vec::new();
        }
        frame.with(|frame| {
            let Some(frame) = frame.as_ref().filter(|value| value.inspect_targets) else {
                return Vec::new();
            };
            frame
                .position
                .legal_moves()
                .into_iter()
                .filter_map(|mv| {
                    let (from, to) = move_squares(&frame.position, mv)?;
                    let t = Transition::legal(&frame.position, mv)?;
                    (source == from).then_some((
                        to,
                        t.capture.is_some(),
                        matches!(mv, Move::Castle { .. }),
                    ))
                })
                .collect()
        })
    });
    let point = move |event: &web_sys::PointerEvent| {
        let board = grid.get_untracked()?;
        Some(board_pointer(board, event, facing.get_untracked()))
    };
    let cancel_pointer = move |event: web_sys::PointerEvent| {
        state.update(|input| input.cancel_pointer(event.pointer_id()));
    };
    let restore_focus = move || {
        if let Some(grid) = grid.get_untracked() {
            focus_square(grid, index(focus.get_untracked(), facing.get_untracked()));
        }
    };
    Effect::new(move |previous: Option<bool>| {
        let open = promotion.get().is_some();
        if !open
            && previous == Some(true)
            && document()
                .active_element()
                .is_none_or(|element| element.tag_name() == "BODY")
        {
            restore_focus();
        }
        open
    });
    view! {
        <div class="board" role="grid" aria-label=language.label("Chessboard", "Bàn cờ") node_ref=grid
            class:draw-active=move || state.with(BoardInteraction::tool) != DrawTool::Move
            class:motion-off=move || !settings.motion() || stopped.get() == change.get()
            on:pointerdown=move |event| {
                let button = match event.button() { 0 => Button::Primary, 2 => Button::Secondary, _ => return };
                if !event.is_primary() || state.with_untracked(BoardInteraction::captured_pointer).is_some() { return; }
                let Some(point) = point(&event) else { return; };
                let override_ink = match (event.shift_key(), event.ctrl_key()) {
                    (true, true) => Some(Ink::Red),
                    (true, false) => Some(Ink::Gold),
                    (false, true) => Some(Ink::Blue),
                    _ => None,
                };
                submit(&|input, ctx| {
                    input.down(ctx, point, PointerBinding {
                        button, touch: event.pointer_type() == "touch",
                        modifier_draw: event.alt_key(), ink_override: override_ink,
                    });
                    None
                });
                if let Some(grid) = grid.get_untracked()
                    && state.with_untracked(BoardInteraction::captured_pointer) == Some(point.id)
                {
                    if grid.set_pointer_capture(point.id).is_err() {
                        state.update(|input| input.cancel_pointer(point.id));
                        return;
                    }
                    event.prevent_default();
                    if button == Button::Primary && let Some(square) = point.square {
                        focus_square(grid, index(square, facing.get_untracked()));
                    }
                }
            }
            on:pointermove=move |event| {
                if state.with_untracked(BoardInteraction::captured_pointer) == Some(event.pointer_id())
                    && let Some(point) = point(&event) {
                    state.update(|input| input.motion(point));
                }
            }
            on:pointerup=move |event| {
                if state.with_untracked(BoardInteraction::captured_pointer) != Some(event.pointer_id()) { return; }
                if let Some(point) = point(&event) {
                    if let Some(square) = point.square { focus.set(square); }
                    submit(&|input, ctx| {
                        let request = input.up(ctx, point);
                        finish_move(input, ctx, request, event.shift_key())
                    });
                    state.update(|input| input.cancel_pointer(point.id));
                    if let Some(grid) = grid.get_untracked() {
                        let _ = grid.release_pointer_capture(point.id);
                    }
                    if promotion.get_untracked().is_none() && event.button() == 0 {
                        restore_focus();
                    }
                }
            }
            on:pointercancel=cancel_pointer on:lostpointercapture=cancel_pointer
            on:contextmenu=move |event| {
                if controls.access.get_untracked().is_some() { event.prevent_default(); }
            }
            on:keydown=move |event| {
                if event.is_composing() || event.alt_key() || event.ctrl_key() || event.meta_key() ||
                   (event.shift_key() && !matches!(event.key().as_str(), " " | "Enter")) { return; }
                let side = facing.get_untracked();
                let slot = index(focus.get_untracked(), side);
                let next = match event.key().as_str() {
                    "ArrowUp" => if slot >= 8 { slot - 8 } else { slot },
                    "ArrowDown" => if slot < 56 { slot + 8 } else { slot },
                    "ArrowLeft" => if !slot.is_multiple_of(8) { slot - 1 } else { slot },
                    "ArrowRight" => if slot % 8 < 7 { slot + 1 } else { slot },
                    "Home" => slot & !7,
                    "End" => slot | 7,
                    "Escape" => {
                        end_gesture();
                        state.update(BoardInteraction::cancel_premove);
                        restore_focus();
                        event.prevent_default();
                        return;
                    }
                    " " | "Enter" => {
                        event.prevent_default();
                        if !event.repeat() { submit(&|input, ctx| {
                            let request = input.activate(ctx, focus.get_untracked());
                            finish_move(input, ctx, request, event.shift_key())
                        }); }
                        return;
                    }
                    "f" | "F" if !event.repeat() => {
                        settings.flip();
                        event.prevent_default();
                        return;
                    }
                    _ => return,
                };
                event.prevent_default();
                if let Some(grid) = grid.get_untracked() { focus_square(grid, next); }
            }>
            {(0..8).map(|row| view! {
                <div class="board-row" role="row">
                    {(0..8).map(|col| {
                        let slot = row * 8 + col;
                        let square = move || at(slot, facing.get());
                        let occupied = Memo::new(move |_| frame.with(|f| f.as_ref()?.position.piece_at(square())));
                        let target = move || targets.with(|t| t.iter().find(|(s, _, _)| *s == square()).map(|(_, capture, castle)| (*capture, *castle)));
                        let last = move || settings.highlights() && frame.with(|f| {
                            f.as_ref().and_then(|f| f.transition).is_some_and(|t| {
                                t.moving.into_iter().flatten().any(|m| m.from == square() || m.to == square())
                            })
                        });
                        let check = move || settings.highlights() && frame.with(|f| {
                            f.as_ref().is_some_and(|f| f.position.in_check()
                                && occupied.get() == Some((f.position.side_to_move(), Piece::King)))
                        });
                        view! {
                            <div role="gridcell" aria-selected=move || (selected.get() == Some(square())).to_string()
                                class="square" class:dark-square=(row + col) % 2 == 1
                                class:selected=move || selected.get() == Some(square())
                                class:last-move=last class:in-check=check>
                                <button type="button" data-slot=slot data-square=move || square().to_string()
                                    tabindex=move || if focus.get() == square() { 0 } else { -1 }
                                    aria-label=move || {
                                        let description = occupied.get().map_or_else(
                                            || language.label("empty", "trống").to_owned(),
                                            |(color, piece)| format!("{} {}", language.color(color), name(piece, language)),
                                        );
                                        let last = if last() { language.label(", last move", ", nước vừa đi") } else { "" };
                                        let check = if check() { language.label(", in check", ", đang chiếu") } else { "" };
                                        let target = match target() {
                                            Some((_, true)) => language.label(", castle target", ", ô nhập thành"),
                                            Some((true, false)) => language.label(", legal capture", ", ăn quân hợp lệ"),
                                            Some((false, false)) => language.label(", legal target", ", ô đi hợp lệ"),
                                            None => "",
                                        };
                                        format!("{}: {description}{last}{check}{target}", square())
                                    }
                                    on:focus=move |_| focus.set(at(slot, facing.get_untracked()))
                                    on:click=move |event| {
                                        // Pointer actions finish at pointerup, including when the browser synthesizes click.
                                        if event.detail() == 0 && event.is_trusted() {
                                            submit(&|input, ctx| {
                                                let request = input.activate(ctx, at(slot, facing.get_untracked()));
                                                finish_move(input, ctx, request, event.shift_key())
                                            });
                                        }
                                    }>
                                    <span class="coordinate rank" aria-hidden="true">
                                        {move || (col == 0 && settings.coordinates()).then(|| square().rank().to_string())}
                                    </span>
                                    <span class="coordinate file" aria-hidden="true">
                                        {move || (row == 7 && settings.coordinates()).then(|| square().file().to_string())}
                                    </span>
                                    <span aria-hidden="true" class="target"
                                        class:quiet=move || target().is_some_and(|(capture, _)| !capture)
                                        class:capture=move || target() == Some((true, false))></span>
                                    {move || frame.with(|f| {
                                        let side = facing.get();
                                        tiles(f.as_ref(), at(slot, side), side, settings)
                                    })}
                                </button>
                            </div>
                        }
                    }).collect_view()}
                </div>
            }).collect_view()}
            <svg class="annotations" viewBox="0 0 8 8" aria-hidden="true" focusable="false">
                {move || state.with(|input| {
                    let side = facing.get();
                    input.marks().iter().copied().map(|mark| mark_view(mark, side, false))
                        .chain(input.mark_preview().map(|mark| mark_view(mark, side, true)))
                        .chain(controls.suggestions.map(|suggestions| suggestions.get()).unwrap_or_default()
                            .into_iter().map(|mark| mark_view(mark, side, true))).collect_view()
                })}
            </svg>
            {move || state.with(|input| {
                let side = facing.get();
                let outline = |square, class| {
                    let (x, y) = center(square, side);
                    view! { <span class=class data-square=square.to_string()
                        style:left=format!("{}%", (x - 0.5) * 12.5) style:top=format!("{}%", (y - 0.5) * 12.5)></span> }
                };
                let ghost = |from, to, class| frame.with(|frame| {
                    let (color, piece) = frame.as_ref()?.position.piece_at(from)?;
                    let (x, y) = center(to, side);
                    Some(view! {
                        <span aria-hidden="true" class=class style:left=format!("{}%", (x - 0.5) * 12.5)
                            style:top=format!("{}%", (y - 0.5) * 12.5)>{vector(color, piece, settings)}</span>
                    })
                });
                view! {
                    {input.queued_squares().map(|(from, to)| view! {
                        {outline(from, "premove-source")}
                        {outline(to, "premove-target")}
                        {ghost(from, to, "premove-ghost")}
                    })}
                    {input.drag_squares().and_then(|(from, to)| ghost(from, to?, "drag-ghost"))}
                }
            })}
        </div>
        {move || promotion.get().map(|target| {
            let dialog = NodeRef::<html::Dialog>::new();
            Effect::new(move |_| {
                if let Some(modal) = dialog.get() && modal.show_modal().is_err() {
                    end_gesture();
                    restore_focus();
                }
            });
            let dismiss = move || {
                if let Some(modal) = dialog.get_untracked() { modal.close(); }
                end_gesture();
                restore_focus();
            };
            let pick = move |piece| {
                if let Some(modal) = dialog.get_untracked() { modal.close(); }
                submit(&|input, ctx| input.promote(ctx, piece));
                restore_focus();
            };
            view! {
                <dialog node_ref=dialog class="promotion-choices" aria-label=format!("{} {target}", language.label("Promote on", "Phong cấp tại"))
                    on:keydown=move |event| { if event.key() == "Escape" { event.prevent_default(); event.stop_propagation(); dismiss(); } } on:cancel=move |event: web_sys::Event| { event.prevent_default(); dismiss(); }>
                    <strong>{format!("{} {target}", language.label("Promote on", "Phong cấp tại"))}</strong>
                    <button autofocus on:click=move |_| pick(Promotion::Queen)>{language.label("Queen", "Hậu")}</button>
                    <button on:click=move |_| pick(Promotion::Rook)>{language.label("Rook", "Xe")}</button>
                    <button on:click=move |_| pick(Promotion::Bishop)>{language.label("Bishop", "Tượng")}</button>
                    <button on:click=move |_| pick(Promotion::Knight)>{language.label("Knight", "Mã")}</button>
                    <button on:click=move |_| dismiss()>{language.label("Cancel promotion", "Hủy phong cấp")}</button>
                </dialog>
            }
        })}
        <div class="board-tools">
            <label>{language.label("Board tool", "Công cụ bàn cờ")}
                <select on:change=move |event| {
                    end_gesture();
                    let tool = match event_target_value(&event).as_str() {
                        "arrow" => DrawTool::Arrow, "square" => DrawTool::Square, _ => DrawTool::Move,
                    };
                    state.update(|input| input.set_tool(tool));
                }>
                    <option value="move">{language.label("Move", "Đi quân")}</option>
                    <option value="arrow">{language.label("Draw arrow", "Vẽ mũi tên")}</option>
                    <option value="square">{language.label("Mark square", "Đánh dấu ô")}</option>
                </select>
            </label>
            <label>{language.label("Mark color", "Màu đánh dấu")}
                <select on:change=move |event| {
                    let name = event_target_value(&event);
                    if let Some(ink) = Ink::ALL.into_iter().find(|ink| ink.label() == name) {
                        state.update(|input| input.set_ink(ink));
                    }
                }>
                    {Ink::ALL.into_iter().map(|ink| {
                        let label = match ink {
                            Ink::Green => language.label("Green", "Xanh lá"),
                            Ink::Gold => language.label("Gold", "Vàng"),
                            Ink::Blue => language.label("Blue", "Xanh lam"),
                            Ink::Red => language.label("Red", "Đỏ"),
                        };
                        view! { <option value=ink.label()>{label}</option> }
                    }).collect_view()}
                </select>
            </label>
            <button type="button" disabled=move || state.with(|input| input.marks().is_empty())
                on:click=move |_| state.update(BoardInteraction::clear_marks)>{language.label("Clear marks", "Xóa dấu")}</button>
            <label><input type="checkbox" on:change=move |event| {
                state.update(|input| input.set_retain_marks(event_target_checked(&event)));
            }/>{language.label("Keep marks after a move", "Giữ dấu sau nước đi")}</label>
            {controls.save.map(|save| view! {
                <button type="button" on:click=move |_| save.run(state.with_untracked(|input| input.marks().to_vec()))>
                    {language.label("Save study annotations", "Lưu chú thích học")}
                </button>
            })}
            {controls.premove.then(|| view! {
                <label><input type="checkbox" on:change=move |event| {
                    state.update(|input| input.set_premove_enabled(event_target_checked(&event)));
                }/>{language.label("Enable premove", "Bật đi trước")}</label>
                <button type="button" disabled=move || state.with(|input| input.queued_squares().is_none())
                    on:click=move |_| state.update(BoardInteraction::cancel_premove)>{language.label("Cancel premove", "Hủy đi trước")}</button>
            })}
            {move || controls.access.get().is_some_and(|a| a.mode != Mode::Inspect).then(|| view! {
                <label lang=language.code()><input type="checkbox" prop:checked=auto_queen
                    on:change=move |event| auto_queen.set(event_target_checked(&event))/>
                    {language.label("Auto-queen on this board", "Tự phong hậu trên bàn này")}
                </label>
                {move || auto_queen.get().then(|| view! {
                    <span class="muted" lang=language.code()>{language.label(
                        "Hold Shift or turn off auto-queen to choose a piece.",
                        "Giữ Shift hoặc tắt tự phong hậu để chọn quân.")}</span>
                })}
            })}
            <details><summary>{language.label("Drawing controls", "Hướng dẫn vẽ")}</summary>
                <p>{language.label(
                    "Right-click marks a square. Right-drag or Alt-drag draws an arrow. Shift uses gold, Ctrl uses blue and Shift+Ctrl uses red. To draw by touch or keyboard, choose a Board tool. Select the same mark again to erase it.",
                    "Nhấn chuột phải để đánh dấu ô. Kéo chuột phải hoặc Alt+kéo để vẽ mũi tên. Shift dùng màu vàng, Ctrl dùng màu xanh lam và Shift+Ctrl dùng màu đỏ. Trên cảm ứng hoặc bàn phím, chọn Công cụ bàn cờ. Chọn lại dấu cũ để xóa.",
                )}</p>
            </details>
            <ul class="sr-only" aria-label=language.label("Board annotations", "Chú thích bàn cờ")>
                {move || state.with(|input| input.marks().iter().map(|mark| {
                    let color_label = match mark.ink {
                        Ink::Green => language.label("Green", "Xanh lá"),
                        Ink::Gold => language.label("Gold", "Vàng"),
                        Ink::Blue => language.label("Blue", "Xanh lam"),
                        Ink::Red => language.label("Red", "Đỏ"),
                    };
                    let text = if mark.from == mark.to {
                        format!("{color_label} {} {}", language.label("square mark on", "đánh dấu ô"), mark.from)
                    } else {
                        format!("{color_label} {} {} {} {}", language.label("arrow from", "mũi tên từ"), mark.from, language.label("to", "đến"), mark.to)
                    };
                    view! { <li>{text}</li> }
                }).collect_view())}
            </ul>
        </div>
        <span class:sr-only=move || state.with(BoardInteraction::feedback) == Feedback::None
            role="status">{move || state.with(|input| {
            match input.feedback() {
                Feedback::None => input.selected().map(|square| format!("{square} {}", language.label("selected", "đã chọn"))),
                Feedback::Invalid => Some(language.label("Illegal move", "Nước đi không hợp lệ").into()),
                Feedback::PremoveQueued => input.queued_squares().map(|(from, to)| format!("{} {from} {} {to}", language.label("Premove queued from", "Đã đặt đi trước từ"), language.label("to", "đến"))),
                Feedback::PremoveCancelled => Some(language.label("Premove cancelled", "Đã hủy đi trước").into()),
                Feedback::MarkLimit => Some(language.label("Board annotation limit reached", "Đã đạt giới hạn chú thích bàn cờ").into()),
            }
        })}</span>
    }
}

fn board_pointer(
    board: web_sys::HtmlDivElement,
    event: &web_sys::PointerEvent,
    side: Color,
) -> Pointer {
    let rect = board.get_bounding_client_rect();
    let (x, y) = (f64::from(event.client_x()), f64::from(event.client_y()));
    let col = (x - rect.left()) * 8.0 / rect.width();
    let row = (y - rect.top()) * 8.0 / rect.height();
    let square = ((0.0..8.0).contains(&row) && (0.0..8.0).contains(&col))
        .then(|| at(row as usize * 8 + col as usize, side));
    Pointer {
        id: event.pointer_id(),
        square,
        x,
        y,
    }
}

fn center(square: Square, side: Color) -> (f64, f64) {
    let slot = index(square, side);
    ((slot % 8) as f64 + 0.5, (slot / 8) as f64 + 0.5)
}

fn mark_view(mark: Mark, side: Color, preview: bool) -> AnyView {
    let (x, y) = center(mark.from, side);
    let (to_x, to_y) = center(mark.to, side);
    let color = match mark.ink {
        Ink::Green => "#086443",
        Ink::Gold => "#ab6000",
        Ink::Blue => "#175cc9",
        Ink::Red => "#bb3454",
    };
    let opacity = if preview { "0.55" } else { "0.9" };
    let from = mark.from.to_string();
    let to = mark.to.to_string();
    if mark.from == mark.to {
        return view! {
            <circle data-mark-from=from data-mark-to=to cx=x cy=y r=".42"
                fill="none" stroke=color stroke-width=".12" opacity=opacity />
        }
        .into_any();
    }
    let len = (to_x - x).hypot(to_y - y);
    let dx = (to_x - x) / len;
    let dy = (to_y - y) / len;
    let tip_x = to_x - dx * 0.10;
    let tip_y = to_y - dy * 0.10;
    let base_x = tip_x - dx * 0.32;
    let base_y = tip_y - dy * 0.32;
    let head = format!(
        "{tip_x},{tip_y} {},{} {},{}",
        base_x - dy * 0.20,
        base_y + dx * 0.20,
        base_x + dy * 0.20,
        base_y - dx * 0.20
    );
    view! {
        <g data-mark-from=from data-mark-to=to opacity=opacity>
            <line x1=x y1=y x2=base_x y2=base_y stroke=color stroke-width=".16" stroke-linecap="round" />
            <polygon points=head fill=color />
        </g>
    }.into_any()
}

fn focus_square(grid: web_sys::HtmlDivElement, slot: usize) {
    use wasm_bindgen::JsCast;
    if let Ok(Some(button)) = grid.query_selector(&format!("[data-slot='{slot}']"))
        && let Ok(button) = button.dyn_into::<web_sys::HtmlElement>()
    {
        let _ = button.focus();
    }
}

fn tiles(
    frame: Option<&Frame>,
    square: Square,
    facing: Color,
    settings: Settings,
) -> impl IntoView + use<> {
    let transition = frame.and_then(|frame| frame.transition);
    let motion = transition.and_then(|t| {
        t.moving
            .into_iter()
            .flatten()
            .find(|m| m.to == square && m.from != m.to)
    });
    let victim = transition
        .and_then(|t| t.capture)
        .filter(|(at, _, _)| *at == square);
    let occupant = frame.and_then(|f| f.position.piece_at(square));
    let (offset_x, offset_y) = motion.map_or((String::new(), String::new()), |m| {
        let a = index(m.from, facing) as i32;
        let b = index(m.to, facing) as i32;
        (
            format!("{}%", (a % 8 - b % 8) * 100),
            format!("{}%", (a / 8 - b / 8) * 100),
        )
    });
    let promote = motion
        .zip(occupant)
        .filter(|(m, (_, piece))| m.piece != *piece);
    view! {
        {victim.map(|(_, color, piece)| view! { <span class="tile victim">{vector(color, piece, settings)}</span> })}
        {occupant.map(|(color, piece)| view! {
            <span class="tile" data-piece=format!("{color:?} {piece:?}") class:travel=motion.is_some()
                class:promoted=promote.is_some() style=("--move-x", offset_x) style=("--move-y", offset_y)>
                {promote.map(|(travel, _)| view! { <span class="before-promotion">{vector(color, travel.piece, settings)}</span> })}
                <span class="settled">{vector(color, piece, settings)}</span>
            </span>
        })}
    }
}

#[derive(Default, Clone, PartialEq, Eq)]
pub(crate) struct Material {
    captures: [[usize; 6]; 2],
    difference: i32,
}

impl Material {
    pub fn new(position: &Position, history: impl Iterator<Item = Transition>) -> Self {
        let mut result = Self {
            difference: crate::board_model::material(position),
            ..Self::default()
        };
        for (victor, piece) in history.filter_map(|t| Some((t.side, t.capture?.2))) {
            result.captures[victor as usize][piece as usize] += 1;
        }
        result
    }
}

#[derive(Clone)]
pub(crate) struct Player {
    pub name: String,
    pub rating_label: &'static str,
    pub avatar: Option<String>,
    pub open: Option<Callback<()>>,
    pub clock_id: &'static str,
}

pub(crate) fn strip(
    color: Color,
    player: Player,
    material: Signal<Material>,
    clock: Signal<Option<chess_core::ClockView>>,
) -> impl IntoView {
    let lang = crate::settings::display_language();
    let initial = player.name.chars().next().unwrap_or('?');
    let identity = view! {
        <span class="avatar" aria-hidden="true">
            {initial}
            {player.avatar.map(|url| view! {
                <img src=url alt="" width="36" height="36"
                    on:error=move |event| { let _ = event_target::<web_sys::HtmlElement>(&event).set_attribute("hidden", ""); }/>
            })}
        </span>
        <span class="identity-name">{player.name}</span>
    };
    let material_text = move || {
        material.with(|m| {
            let diff = if color == Color::White {
                m.difference
            } else {
                -m.difference
            };
            format!("{diff:+}")
        })
    };
    let captures = move || {
        material.with(|m| {
            [
                Piece::Queen,
                Piece::Rook,
                Piece::Bishop,
                Piece::Knight,
                Piece::Pawn,
            ]
            .into_iter()
            .filter_map(|piece| {
                let count = m.captures[color as usize][piece as usize];
                (count > 0).then_some((piece, count))
            })
            .collect::<Vec<_>>()
        })
    };
    let clock_state = move || {
        clock.with(|clock| {
            clock.map(|clock| {
                let ms = clock.remaining_ms[color as usize];
                (ms, clock.active_side == Some(color))
            })
        })
    };
    view! {
        <div class="player-strip" data-color=format!("{color:?}")>
            <div class="player-info">
                {match player.open {
                    Some(open) => view! { <button class="identity" type="button" on:click=move |_| open.run(())>{identity}</button> }.into_any(),
                    None => view! { <div class="identity">{identity}</div> }.into_any(),
                }}
                <div class="player-meta">{lang.color(color)}" · "{player.rating_label}</div>
                <div class="material">
                    <span class="sr-only">{move || {
                        let list = captures().into_iter().map(|(piece, count)| format!("{count} {}", name(piece, lang))).collect::<Vec<_>>();
                        if list.is_empty() { lang.label("No captures", "Chưa ăn quân").into() }
                        else { format!("{} {}", lang.label("Captured", "Đã ăn"), list.join(", ")) }
                    }}</span>
                    <span class="captures" aria-hidden="true">
                        {move || captures().into_iter().map(|(piece, count)| format!("{}{}", glyph(piece), if count > 1 { count.to_string() } else { String::new() })).collect::<Vec<_>>().join(" ")}
                    </span>
                    <span title=lang.label("Material difference", "Chênh lệch quân") class="material-score"><span class="sr-only">{lang.label("Material ", "Lực lượng ")}</span>{material_text}</span>
                </div>
            </div>
            <div class="clock-block">
                <span class="clock-state" class:urgent=move || clock_state().is_some_and(|(ms, _)| ms < 10_000)>
                    {move || match clock_state() {
                        Some((0, _)) => lang.label("Time expired", "Hết giờ"),
                        Some((ms, true)) if ms < 10_000 => lang.label("Low time · Active", "Sắp hết giờ · Đang chạy"),
                        Some((ms, false)) if ms < 10_000 => lang.label("Low time", "Sắp hết giờ"),
                        Some((_, true)) => lang.label("Active", "Đang chạy"),
                        _ => "",
                    }}
                </span>
                <span class="clock" id=player.clock_id role="timer" class:active-clock=move || clock_state().is_some_and(|(_, running)| running)>
                    {move || clock_state().map_or_else(|| lang.label("Untimed", "Không đồng hồ").into(), |(ms, _)| {
                        if ms < 10_000 { format!("0:{:02}.{}", ms / 1000, (ms % 1000) / 100) }
                        else {
                            let seconds = ms.div_ceil(1000);
                            format!("{}:{:02}", seconds / 60, seconds % 60)
                        }
                    })}
                </span>
            </div>
        </div>
    }
}
