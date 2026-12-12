use std::sync::OnceLock;

use chess_core::{
    AnalysisTree, Color, NodeId, Variant,
    corpus::{Corpus, CorpusError, CorpusGame, LABEL, PAGE_SIZE, result_label},
    universe::BotProfile,
};
use chess_ui::interaction::BoardInteraction;
use leptos::{ev, leptos_dom::helpers::window_event_listener, prelude::*};

use crate::{
    board::{self, Frame, Material, Player},
    board_model::Transition,
    opponents::avatar,
    settings::Settings,
};

const INDEX: &[u8] = include_bytes!("../../../assets/bot-corpus/v1/manifest.json");
const MANIFEST_HASH: &str = include_str!("../../../assets/bot-corpus/v1/manifest.sha256");
const PACK: &[u8] = include_bytes!("../../../assets/bot-corpus/v1/games.jsonl");

fn archive() -> Result<&'static Corpus<'static>, CorpusError> {
    static ARCHIVE: OnceLock<Result<Corpus<'static>, CorpusError>> = OnceLock::new();
    ARCHIVE
        .get_or_init(|| Corpus::load_verified(INDEX, PACK, MANIFEST_HASH))
        .as_ref()
        .map_err(|error| *error)
}

fn location() -> String {
    window().location().hash().unwrap_or_default()
}

pub fn view(
    route: RwSignal<&'static str>,
    open: impl Fn(&'static str) + Copy + Send + Sync + 'static,
) -> impl IntoView {
    let fragment = RwSignal::new(location());
    let prior = window_event_listener(ev::popstate, move |_| fragment.set(location()));
    let hash = window_event_listener(ev::hashchange, move |_| fragment.set(location()));
    on_cleanup(move || {
        prior.remove();
        hash.remove();
    });
    let expanded = RwSignal::new(fragment.with_untracked(|s| s.starts_with("#simulated")));
    let page = RwSignal::new(0_usize);
    let variant = RwSignal::new(None::<Variant>);
    Effect::new(move |_| {
        route.track();
        page.set(0);
        fragment.set(location());
    });
    let selected_game = Memo::new(move |_| {
        if !expanded.get() {
            return None;
        }
        fragment
            .with(|target| replay_target(target).map(|(version, id, _)| (version, id.to_owned())))
    });
    let decoded = Memo::new(move |_| {
        let (version, id) = selected_game.get()?;
        let corpus = archive().ok()?;
        if corpus.version() != version {
            return None;
        }
        let game = corpus.game(&id).ok()?;
        let tree = AnalysisTree::from_record(game.record()).ok()?;
        Some(std::sync::Arc::new(Replay { game, tree }))
    });
    view! {
        <section aria-labelledby="history-title">
            <h3 id="history-title">"Simulated AI history"</h3>
            <button id="toggle-history" aria-expanded=move || expanded.get().to_string()
                on:click=move |_| expanded.update(|shown| *shown = !*shown)>
                {move || if expanded.get() { "Hide simulated history" } else { "Browse simulated history" }}
            </button>
            {move || {
                if !expanded.get() {
                    return ().into_any();
                }
                let Ok(corpus) = archive() else {
                    return view! { <p role="status">"Simulated history is unavailable. Personal practice remains available."</p> }.into_any();
                };
                let target = fragment.get();
                if target.starts_with("#simulated/") {
                    let profile = move |slug| {
                        open(slug);
                        fragment.set(location());
                    };
                    return decoded.with(|decoded| {
                        replay_target(&target).zip(decoded.as_deref()).map_or_else(
                            missing_replay, |((_, _, ply), game)| replay(corpus.version(), game, ply, profile),
                        )
                    });
                }
                let bot = BotProfile::by_slug(route.get()).map(|p| p.id);
                let selected = variant.get();
                let total = corpus.count(bot, selected);
                let current = page.get();
                view! {
                    <label>"History variant "
                        <select id="history-variant" prop:value=match selected {
                            Some(Variant::Standard) => "standard", Some(Variant::Chess960) => "960", None => "",
                        } on:change=move |event| {
                            variant.set(match event_target_value(&event).as_str() {
                                "standard" => Some(Variant::Standard), "960" => Some(Variant::Chess960), _ => None,
                            });
                            page.set(0);
                        }>
                            <option value="">"Both variants"</option><option value="standard">"Standard"</option><option value="960">"Chess960"</option>
                        </select>
                    </label>
                    <p id="simulated-count">{if let Some(id) = bot {
                        let stats = corpus.totals(id, selected);
                        format!("{total} simulated games · {} wins · {} draws · {} losses", stats.wins, stats.draws, stats.losses)
                    } else { format!("{total} simulated games") }}</p>
                    <ul id="simulated-games">{corpus.page(bot, selected, current).into_iter().map(|game| {
                        let [white, black] = game.bots.map(|id| BotProfile::by_id(id).map_or("AI", |bot| bot.handle));
                        view! {
                            <li><a href=replay_link(corpus.version(), &game.id, 0)>
                                {format!("{white} vs {black} · {:?} · {}", game.variant, result_label(game.outcome.result))}
                            </a></li>
                        }
                    }).collect_view()}</ul>
                    <button disabled={current == 0} on:click=move |_| page.update(|p| *p = p.saturating_sub(1))>"Previous games"</button>
                    <button disabled={(current + 1) * PAGE_SIZE >= total} on:click=move |_| page.update(|p| *p += 1)>"More games"</button>
                }.into_any()
            }}
        </section>
    }
}

fn replay_link(version: u16, id: &str, ply: u32) -> String {
    format!("#simulated/{version}/{id}/{ply}")
}

fn replay_target(fragment: &str) -> Option<(u16, &str, u32)> {
    let (version, rest) = fragment.strip_prefix("#simulated/")?.split_once('/')?;
    let (id, ply) = rest.split_once('/')?;
    if id.len() != 32 {
        return None;
    }
    Some((version.parse().ok()?, id, ply.parse().ok()?))
}

struct Replay {
    game: CorpusGame,
    tree: AnalysisTree,
}

impl PartialEq for Replay {
    fn eq(&self, other: &Self) -> bool {
        self.game.record().hash() == other.game.record().hash()
    }
}

fn replay(
    version: u16,
    replay: &Replay,
    ply: u32,
    open: impl Fn(&'static str) + Copy + Send + Sync + 'static,
) -> AnyView {
    let game = &replay.game;
    let dto = game.record().dto();
    let total = dto.moves.len() as u32;
    let ply = ply.min(total);
    let Ok(node) = replay.tree.node(NodeId(ply)) else {
        return missing_replay();
    };
    let settings = expect_context::<Settings>();
    let facing = board::facing(Color::White, settings);
    let transitions = || {
        (0..ply).filter_map(|index| {
            let before = replay.tree.node(NodeId(index)).ok()?.position();
            let mv = before.parse_uci(&dto.moves[index as usize].uci).ok()?;
            Transition::legal(before, mv)
        })
    };
    let material = StoredValue::new(Material::new(node.position(), transitions()));
    let frame = StoredValue::new(Frame {
        position: node.position().clone(),
        transition: transitions().next_back(),
        inspect_targets: false,
    });
    let input = RwSignal::new(BoardInteraction::default());
    let (save, save_status) = crate::study_marks::mount(
        game.record().clone(),
        replay.tree.clone(),
        NodeId(ply),
        input,
    );
    let board_frame = Signal::derive(move || Some(frame.get_value()));
    let controls = board::inspection(board_frame, input, Some(save));
    let strip = move |color: Color| {
        let side = &game.opponents()[color as usize];
        let bot = BotProfile::by_id(side.id());
        Player {
            name: format!("{} · AI", side.handle()),
            rating_label: "Practice only",
            avatar: bot.map(avatar),
            open: bot.map(|bot| Callback::new(move |()| open(bot.slug))),
            clock_id: if color == Color::White {
                "replay-white-clock"
            } else {
                "replay-black-clock"
            },
        }
    };
    let white = StoredValue::new(strip(Color::White));
    let black = StoredValue::new(strip(Color::Black));
    let player = move |color| {
        let player = if color == Color::White { white } else { black };
        player.with_value(|player| {
            board::strip(
                color,
                player.clone(),
                Signal::derive(move || material.get_value()),
                Signal::derive(|| None),
            )
        })
    };
    view! {
        <article id="simulated-replay">
            <a href="#simulated">"Back to simulated games"</a>
            <div class="workspace">
                <div class="board-column">
                    {move || player(!facing.get())}
                    {board::interactive_board(board_frame, facing, controls)}
                    <p role="status">{save_status}</p>
                    {move || player(facing.get())}
                </div>
                <div class="side-panel panel">
            <h4>{LABEL}</h4>
            {board::flip_button(settings)}
            <p>{format!("{:?} · Untimed · {} · {:?} · Practice-only anchor snapshot",
                dto.variant, result_label(dto.outcome.result), dto.outcome.reason)}</p>
            <p id="simulated-ply">{format!("Ply {ply} of {total}")}</p>
            {(ply > 0).then(|| view! {
                <a href=replay_link(version, &dto.id, ply - 1)>"Previous move"</a>
            })}
            {(ply < total).then(|| view! {
                <a href=replay_link(version, &dto.id, ply + 1)>"Next move"</a>
            })}
            <details><summary>"Canonical PGN"</summary><pre>{game.pgn().to_owned()}</pre></details>
                </div>
            </div>
        </article>
    }
    .into_any()
}

fn missing_replay() -> AnyView {
    view! {
        <p role="status">"Simulated game unavailable."</p>
        <a href="#simulated">"Back to simulated games"</a>
    }
    .into_any()
}
