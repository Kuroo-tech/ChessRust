use chess_core::{Color, Piece, Position, Square};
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

fn name(piece: Piece) -> &'static str {
    match piece {
        Piece::King => "King",
        Piece::Queen => "Queen",
        Piece::Rook => "Rook",
        Piece::Bishop => "Bishop",
        Piece::Knight => "Knight",
        Piece::Pawn => "Pawn",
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
    view! {
        <button type="button" class="flip-board" disabled=move || settings.loading() aria-pressed=move || settings.flipped().to_string()
            on:click=move |_| settings.flip()>
            <span aria-hidden="true">"⇅"</span>" Flip board"
        </button>
    }
}

pub(crate) fn board(frame: Signal<Option<Frame>>, facing: Signal<Color>) -> impl IntoView {
    let settings = expect_context::<Settings>();
    let focus = RwSignal::new(at(56, facing.get_untracked()));
    let selected = RwSignal::new(None::<Square>);
    let stopped = RwSignal::new(None::<Position>);
    let grid = NodeRef::<html::Div>::new();
    let change =
        Memo::new(move |_| frame.with(|frame| frame.as_ref().map(|frame| frame.position.clone())));
    Effect::new(move |_| {
        change.track();
        selected.set(None);
    });
    let freeze = move || stopped.set(change.get_untracked());
    let resize = window_event_listener(ev::resize, move |_| freeze());
    on_cleanup(move || resize.remove());
    Effect::new(move |previous: Option<Color>| {
        let side = facing.get();
        if previous.is_some_and(|old| old != side) {
            freeze();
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
        if !settings.targets() {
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
                    let t = Transition::legal(&frame.position, mv)?;
                    let travel = t.moving[0]?;
                    t.target(source, travel.to)
                        .then_some((travel.to, t.capture.is_some()))
                })
                .collect()
        })
    });
    let press = move |square| {
        focus.set(square);
        if selected.get_untracked() == Some(square) {
            selected.set(None);
        } else {
            selected.set(Some(square));
        }
    };
    view! {
        <div class="board" role="grid" aria-label="Chessboard" node_ref=grid
            class:motion-off=move || !settings.motion() || stopped.get() == change.get()
            on:keydown=move |event| {
                if event.alt_key() || event.ctrl_key() || event.meta_key() || event.shift_key() { return; }
                let side = facing.get_untracked();
                let slot = index(focus.get_untracked(), side);
                let next = match event.key().as_str() {
                    "ArrowUp" => if slot >= 8 { slot - 8 } else { slot },
                    "ArrowDown" => if slot < 56 { slot + 8 } else { slot },
                    "ArrowLeft" => if !slot.is_multiple_of(8) { slot - 1 } else { slot },
                    "ArrowRight" => if slot % 8 < 7 { slot + 1 } else { slot },
                    "Home" => slot & !7,
                    "End" => slot | 7,
                    "Escape" => { selected.set(None); event.prevent_default(); return; }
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
                        let target = move || targets.with(|t| t.iter().find(|(s, _)| *s == square()).map(|(_, capture)| *capture));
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
                                        let description = occupied.get().map_or("empty".into(), |(color, piece)| format!("{color:?} {}", name(piece)));
                                        let last = if last() { ", last move" } else { "" };
                                        let check = if check() { ", in check" } else { "" };
                                        let target = match target() { Some(true) => ", legal capture", Some(false) => ", legal target", None => "" };
                                        format!("{}: {description}{last}{check}{target}", square())
                                    }
                                    on:focus=move |_| focus.set(at(slot, facing.get_untracked()))
                                    on:click=move |_| press(at(slot, facing.get_untracked()))>
                                    <span class="coordinate rank" aria-hidden="true">
                                        {move || (col == 0 && settings.coordinates()).then(|| square().rank().to_string())}
                                    </span>
                                    <span class="coordinate file" aria-hidden="true">
                                        {move || (row == 7 && settings.coordinates()).then(|| square().file().to_string())}
                                    </span>
                                    <span aria-hidden="true" class="target"
                                        class:quiet=move || target() == Some(false)
                                        class:capture=move || target() == Some(true)></span>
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
        </div>
        <span class="sr-only" role="status">{move || selected.get().map(|square| format!("{square} selected"))}</span>
    }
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
                <div class="player-meta">{format!("{color:?}")}" · "{player.rating_label}</div>
                <div class="material">
                    <span class="sr-only">{move || {
                        let list = captures().into_iter().map(|(piece, count)| format!("{count} {}", name(piece))).collect::<Vec<_>>();
                        if list.is_empty() { "No captures".into() } else { format!("Captured {}", list.join(", ")) }
                    }}</span>
                    <span class="captures" aria-hidden="true">
                        {move || captures().into_iter().map(|(piece, count)| format!("{}{}", glyph(piece), if count > 1 { count.to_string() } else { String::new() })).collect::<Vec<_>>().join(" ")}
                    </span>
                    <span title="Material difference" class="material-score"><span class="sr-only">"Material "</span>{material_text}</span>
                </div>
            </div>
            <div class="clock-block">
                <span class="clock-state">
                    {move || match clock_state() {
                        Some((0, _)) => "Time expired",
                        Some((ms, true)) if ms < 10_000 => "Low time · Active",
                        Some((ms, false)) if ms < 10_000 => "Low time",
                        Some((_, true)) => "Active",
                        _ => "",
                    }}
                </span>
                <span class="clock" id=player.clock_id role="timer" class:active-clock=move || clock_state().is_some_and(|(_, running)| running)>
                    {move || clock_state().map_or("Untimed".into(), |(ms, _)| {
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
