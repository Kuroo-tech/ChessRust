//! Resolve the exact immutable game selected at the end of offline play.
use chess_store::{
    Key,
    ipc::Request,
    records::{Data, Kind},
};
use leptos::{ev, leptos_dom::helpers::window_event_listener, prelude::*, task::spawn_local};

fn fragment() -> String {
    window().location().hash().unwrap_or_default()
}

pub(super) fn view(
    active: RwSignal<bool>,
    saving: RwSignal<bool>,
    save_error: RwSignal<Option<chess_store::StorageError>>,
) -> impl IntoView {
    let route = RwSignal::new(fragment());
    let change = window_event_listener(ev::hashchange, move |_| route.set(fragment()));
    on_cleanup(move || change.remove());
    let game = RwSignal::new(None);
    Effect::new(move |_| {
        let path = route.get();
        game.set(None);
        if active.get() || saving.get() || save_error.get().is_some() {
            return;
        }
        let Some(id) = path
            .strip_prefix("#review/")
            .filter(|id| {
                id.len() == 32
                    && id
                        .bytes()
                        .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
            })
            .map(str::to_owned)
        else {
            return;
        };
        spawn_local(async move {
            let record = chess_store::web::local_game(Request::Read {
                key: Key::new(Kind::Game, &id),
            })
            .await;
            if route.get_untracked() != path
                || active.get_untracked()
                || saving.get_untracked()
                || save_error.get_untracked().is_some()
            {
                return;
            }
            game.set(Some(match record {
                Ok(Some(row)) => match row.data {
                    Data::Game(dto) if dto.id == id => Some(dto),
                    _ => None,
                },
                _ => None,
            }));
        });
    });
    view! {
        {move || route.with(|route| route.strip_prefix("#review/").map(str::to_owned)).map(|id| {
            let label = if active.get() { "Finish the active game before opening Review.".into() }
            else if saving.get() || save_error.get().is_some() { "Review opens after the finished game is saved.".into() }
            else { game.with(|game| match game {
                Some(Some(dto)) if dto.id == id => format!("{:?} · {:?} · {} plies · Unrated",
                    dto.variant, dto.outcome.result, dto.moves.len()),
                Some(_) => "Saved game unavailable".into(),
                None if id.len() == 32 => "Opening saved game".into(),
                None => "Saved game unavailable".into(),
            }) };
            view! {
                <section id="local-review" class="panel" data-game-id=id>
                    <h3>"Review selected game"</h3>
                    <p role="status">{label}</p>
                    <a href="#opponents">"Return to Play"</a>
                </section>
            }
        })}
    }
}
