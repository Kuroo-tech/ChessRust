//! Development-only Chromium fixtures for the production board component.
#[cfg(all(feature = "web", target_arch = "wasm32"))]
#[path = "../src/board.rs"]
mod board;
#[cfg(all(feature = "web", target_arch = "wasm32"))]
#[path = "../src/board_model.rs"]
mod board_model;
#[cfg(all(feature = "web", target_arch = "wasm32"))]
#[path = "../src/settings.rs"]
mod settings;

#[cfg(not(all(feature = "web", target_arch = "wasm32")))]
fn main() {}

#[cfg(all(feature = "web", target_arch = "wasm32"))]
fn main() {
    use board::Frame;
    use chess_core::{Color, Position, Variant};
    use chess_ui::interaction::BoardInteraction;
    use leptos::{mount::mount_to_body, prelude::*};

    let cases = [
        (
            "standard",
            Variant::Standard,
            "k7/8/8/8/8/8/8/4K2R w K - 0 1",
            "e1g1",
        ),
        (
            "king-stays",
            Variant::Chess960,
            "k7/8/8/8/8/8/8/6KR w H - 0 1",
            "g1h1",
        ),
        (
            "rook-stays",
            Variant::Chess960,
            "k7/8/8/8/8/8/8/4KR2 w F - 0 1",
            "e1f1",
        ),
        (
            "swap",
            Variant::Chess960,
            "k7/8/8/8/8/8/8/5KR1 w G - 0 1",
            "f1g1",
        ),
        (
            "en-passant",
            Variant::Standard,
            "k7/8/8/3pP3/8/8/8/7K w - d6 0 2",
            "e5d6",
        ),
        (
            "promotion",
            Variant::Standard,
            "1r5k/P7/8/8/8/8/8/7K w - - 0 1",
            "a7b8n",
        ),
    ];

    mount_to_body(move || {
        let settings = settings::Settings::mount();
        let frame = RwSignal::new(None::<Frame>);
        let input = RwSignal::new(BoardInteraction::default());
        Effect::new(move |_| {
            frame.track();
            input.update(|input| input.position_changed(false));
        });
        let chosen = RwSignal::new(0);
        let cases = StoredValue::new(cases);
        let begin = move |index| {
            let (_, variant, fen, _) = cases.get_value()[index];
            frame.set(
                Position::from_variant_fen(variant, fen)
                    .ok()
                    .map(|position| Frame {
                        position,
                        transition: None,
                        inspect_targets: true,
                    }),
            );
        };
        begin(0);
        view! {
            <main class="app" data-theme=move || settings.theme() data-palette=move || settings.palette()>
                <label>"Transition"
                    <select id="fixture" on:change=move |event| {
                        if let Ok(index) = event_target_value(&event).parse::<usize>() {
                            chosen.set(index);
                            begin(index);
                        }
                    }>
                        {cases.get_value().into_iter().enumerate().map(|(index, (name, _, _, _))| view! {
                            <option value=index.to_string()>{name}</option>
                        }).collect_view()}
                    </select>
                </label>
                <div>{board::flip_button(settings)}
                <button id="advance" on:click=move |_| {
                    let (_, _, _, uci) = cases.get_value()[chosen.get_untracked()];
                    let next = frame.with_untracked(|frame| {
                        let position = &frame.as_ref()?.position;
                        let mv = position.parse_uci(uci).ok()?;
                        let transition = board_model::record_transition(position.variant(), &position.to_string(), mv);
                        Some(Frame { position: position.after(mv).ok()?, transition, inspect_targets: false })
                    });
                    if next.is_some() { frame.set(next); }
                }>"Commit fixture move"</button></div>
                <div class="workspace">
                <div class="board-column">
                    {board::strip(Color::Black, board::Player {
                        name: "Black".into(), rating_label: "Unrated", avatar: None, open: None, clock_id: "black-fixture"
                    }, Signal::derive(move || frame.with(|frame| frame.as_ref().map_or_else(board::Material::default,
                        |frame| board::Material::new(&frame.position, frame.transition.into_iter())))),
                        Signal::derive(|| None))}
                    {board::interactive_board(frame.into(), board::facing(Color::White, settings), board::inspection(frame.into(), input, None))}
                </div>
                </div>
                {settings.controls()}
            </main>
        }
    });
}
