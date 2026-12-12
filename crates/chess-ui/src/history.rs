use std::{
    collections::BTreeMap,
    sync::{Arc, OnceLock},
};

use chess_core::{
    AnalysisTree, BotId, Color, NodeId, RecordedGame, Variant,
    corpus::{Corpus, CorpusError, LABEL, PAGE_SIZE, result_label},
    universe::BotProfile,
};
use chess_ui::interaction::BoardInteraction;
use leptos::{prelude::*, task::spawn_local};

use crate::{
    board::{self, Frame, Material, Player},
    board_model::Transition,
    opponents::avatar,
    settings::Settings,
    universe_nav::Navigation,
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

pub fn view(
    nav: Navigation,
    route: RwSignal<&'static str>,
    open: impl Fn(&'static str) + Copy + Send + Sync + 'static,
    revision: RwSignal<u64>,
) -> impl IntoView {
    let fragment = Signal::derive(move || nav.fragment());
    let expanded = RwSignal::new(untrack(|| nav.fragment()).starts_with("#simulated"));
    let filters = RwSignal::new(BTreeMap::<&'static str, (Option<Variant>, usize)>::new());
    let current_filter =
        move || filters.with(|filters| filters.get(route.get()).copied().unwrap_or_default());
    Effect::new(move |_| {
        if fragment.get().starts_with("#simulated") {
            expanded.set(true);
        }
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
        Some(Arc::new(Replay {
            bots: [
                Some(game.opponents()[0].id()),
                Some(game.opponents()[1].id()),
            ],
            players: game
                .opponents()
                .each_ref()
                .map(|opponent| opponent.handle().into()),
            pgn: Some(game.pgn().into()),
            source: LABEL,
            record: game.record().clone(),
            tree,
        }))
    });
    let saved = Memo::new(move |_| saved_target(&fragment.get()).map(|(id, _)| id.to_owned()));
    let local = RwSignal::new(None::<Result<Arc<Replay>, ()>>);
    let ticket = StoredValue::new(0_u64);
    Effect::new(move |_| {
        let id = saved.get();
        let generation = ticket
            .try_update_value(|n| {
                *n += 1;
                *n
            })
            .unwrap_or_default();
        local.set(None);
        let Some(id) = id else { return };
        spawn_local(async move {
            let item = async {
                let row = chess_store::web::history_replay(id).await.ok().flatten()?;
                let record = RecordedGame::from_dto(row.record).ok()?;
                let tree = AnalysisTree::from_record(&record).ok()?;
                Some(Arc::new(Replay {
                    record,
                    tree,
                    pgn: None,
                    source: crate::personal::source(row.game.source),
                    bots: row.game.bots,
                    players: row.game.players,
                }))
            }
            .await;
            if ticket.try_get_value() == Some(generation) {
                let _ = local.try_set(Some(item.ok_or(())));
            }
        });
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
                    return decoded.with(|decoded| {
                        replay_target(&target).zip(decoded.as_deref()).map_or_else(
                            missing_replay, |((_, _, ply), game)| replay(nav, Some(corpus.version()), game, ply, open),
                        )
                    });
                }
                let bot = BotProfile::by_slug(route.get()).map(|p| p.id);
                let (selected, current) = current_filter();
                let total = corpus.count(bot, selected);
                view! {
                    <label>"History variant "
                        <select id="history-variant" prop:value=match selected {
                            Some(Variant::Standard) => "standard", Some(Variant::Chess960) => "960", None => "",
                        } on:change=move |event| {
                            filters.update(|filters| {
                                filters.insert(route.get_untracked(), (crate::personal::variant_filter(&event_target_value(&event)), 0));
                            });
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
                        let href = replay_link(Some(corpus.version()), &game.id, 0);
                        let target = href.clone();
                        view! {
                            <li>
                                <a href=href.clone() data-nav-focus=href
                                    on:click=move |ev| { ev.prevent_default(); nav.open(&target, false); }>
                                    {format!("{white} vs {black} · {:?} · {}", game.variant, result_label(game.outcome.result))}
                                </a>
                                <div class="history-seats">
                                    {game.bots.into_iter().filter_map(BotProfile::by_id).map(|bot| view! {
                                        <button on:click=move |_| open(bot.slug)>{bot.handle}</button>
                                    }).collect_view()}
                                </div>
                            </li>
                        }
                    }).collect_view()}</ul>
                    <button disabled={current == 0} on:click=move |_| filters.update(|filters| {
                        filters.entry(route.get_untracked()).or_default().1 = current.saturating_sub(1);
                    })>"Previous games"</button>
                    <button disabled={(current + 1) * PAGE_SIZE >= total} on:click=move |_| filters.update(|filters| {
                        filters.entry(route.get_untracked()).or_default().1 = current + 1;
                    })>"More games"</button>
                }.into_any()
            }}
        </section>
        {crate::personal::history(nav, route, revision, open)}
        {move || {
            let target = fragment.get();
            if !target.starts_with("#saved/") { return ().into_any(); }
            let Some((_, ply)) = saved_target(&target) else {
                return view! { <p role="status">"Saved game unavailable."</p> }.into_any();
            };
            local.with(|local| match local {
                None => view! { <p role="status">"Opening saved replay"</p> }.into_any(),
                Some(Err(())) => view! { <p role="status">"Saved game unavailable."</p> }.into_any(),
                Some(Ok(game)) => replay(nav, None, game, ply, open),
            })
        }}
    }
}

fn replay_link(version: Option<u16>, id: &str, ply: u32) -> String {
    version.map_or_else(
        || format!("#saved/{id}/{ply}"),
        |version| format!("#simulated/{version}/{id}/{ply}"),
    )
}

fn saved_target(fragment: &str) -> Option<(&str, u32)> {
    let (id, ply) = fragment.strip_prefix("#saved/")?.split_once('/')?;
    if id.len() != 32
        || !id
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    {
        return None;
    }
    Some((id, ply.parse().ok()?))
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
    record: RecordedGame,
    bots: [Option<BotId>; 2],
    players: [String; 2],
    pgn: Option<String>,
    source: &'static str,
    tree: AnalysisTree,
}

impl PartialEq for Replay {
    fn eq(&self, other: &Self) -> bool {
        self.record.hash() == other.record.hash()
    }
}

fn replay(
    nav: Navigation,
    version: Option<u16>,
    replay: &Replay,
    ply: u32,
    open: impl Fn(&'static str) + Copy + Send + Sync + 'static,
) -> AnyView {
    let dto = replay.record.dto();
    let total = dto.moves.len() as u32;
    let ply = ply.min(total);
    let Ok(node) = replay.tree.node(NodeId(ply)) else {
        return missing_replay();
    };
    let settings = expect_context::<Settings>();
    let key = StoredValue::new(replay_link(version, &dto.id, 0));
    let flipped = move || key.with_value(|key| nav.flipped(key, settings.flipped()));
    let flip = Callback::new(move |()| nav.flip(key.get_value(), settings.flipped()));
    let facing = Signal::derive(move || {
        if flipped() {
            Color::Black
        } else {
            Color::White
        }
    });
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
    let marks = version.map(|_| {
        crate::study_marks::mount(
            replay.record.clone(),
            replay.tree.clone(),
            NodeId(ply),
            input,
        )
    });
    let board_frame = Signal::derive(move || Some(frame.get_value()));
    let controls = board::Controls {
        flip: Some(flip),
        ..board::inspection(board_frame, input, marks.map(|(save, _)| save))
    };
    let strip = move |color: Color| {
        let bot = replay.bots[color as usize].and_then(BotProfile::by_id);
        let name = &replay.players[color as usize];
        Player {
            name: if bot.is_some() {
                format!("{name} · AI")
            } else {
                name.clone()
            },
            rating_label: replay.source,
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
    let time = dto.time_control.map_or_else(
        || {
            if replay.source.contains("Ranked") {
                "Recorded time control"
            } else {
                "Untimed"
            }
            .into()
        },
        |time| {
            format!(
                "{} min + {} s",
                time.base_ms as f64 / 60_000.0,
                time.increment_ms as f64 / 1000.0
            )
        },
    );
    let previous = replay_link(version, &dto.id, ply.saturating_sub(1));
    let next = replay_link(version, &dto.id, ply + 1);
    let notation = (0..ply)
        .filter_map(|index| {
            let position = replay.tree.node(NodeId(index)).ok()?.position();
            let mv = position
                .parse_uci(&dto.moves.get(index as usize)?.uci)
                .ok()?;
            position.san(mv).ok()
        })
        .collect::<Vec<_>>()
        .join(" ");
    view! {
        <article id=if version.is_some() { "simulated-replay" } else { "saved-replay" }>
            {if version.is_some() {
                view! { <a href="#simulated">"Back to simulated games"</a> }.into_any()
            } else {
                view! { <a href="#saved-history">"Back to saved games"</a> }.into_any()
            }}
            <div class="workspace">
                <div class="board-column">
                    {move || player(!facing.get())}
                    {board::interactive_board(board_frame, facing, controls)}
                    {marks.map(|(_, status)| view! { <p role="status">{status}</p> })}
                    {move || player(facing.get())}
                </div>
                <div class="side-panel panel">
            <h4>{replay.source}</h4>
            {version.is_some().then_some(view! { <p>"Practice-only anchor snapshots · Bundled self-play corpus"</p> })}
            <button class="flip-board" aria-pressed=move || flipped().to_string()
                on:click=move |_| flip.run(())>"Flip board"</button>
            <p>{format!("{:?} · {time} · {} · {:?}",
                dto.variant, result_label(dto.outcome.result), dto.outcome.reason)}</p>
            <p id=if version.is_some() { "simulated-ply" } else { "saved-ply" }>{format!("Ply {ply} of {total}")}</p>
            {(ply > 0).then(|| view! {
                <a href=previous.clone() data-nav-focus="previous-replay-move"
                    on:click=move |ev| { ev.prevent_default(); nav.open(&previous, true); }>"Previous move"</a>
            })}
            {(ply < total).then(|| view! {
                <a href=next.clone() data-nav-focus="next-replay-move"
                    on:click=move |ev| { ev.prevent_default(); nav.open(&next, true); }>"Next move"</a>
            })}
            {version.is_none().then(|| view! {
                <p class="saved-notation">{notation}</p>
                <a href=format!("#review/{}", dto.id)>"Review selected game"</a>
            })}
            {replay.pgn.clone().map(|pgn| view! { <details><summary>"Canonical PGN"</summary><pre>{pgn}</pre></details> })}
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
