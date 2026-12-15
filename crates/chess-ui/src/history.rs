use std::{collections::VecDeque, sync::OnceLock};

use chess_core::{
    AnalysisTree, Color, GameId, NodeId, RecordedGame, Variant,
    corpus::{Corpus, CorpusError, CorpusGame, LABEL, PAGE_SIZE, result_label},
    universe::{BotProfile, OpponentProfiles},
};
use chess_ui::interaction::BoardInteraction;
use leptos::{ev, leptos_dom::helpers::window_event_listener, prelude::*, task::spawn_local};
use wasm_bindgen::{JsCast, JsValue};

use crate::{
    board::{self, Frame, Material, Player},
    board_model::Transition,
    opponents::avatar,
};

#[path = "personal_stats.rs"]
mod personal_stats;

const INDEX: &[u8] = include_bytes!("../../../assets/bot-corpus/v1/manifest.json");
const MANIFEST_HASH: &str = include_str!("../../../assets/bot-corpus/v1/manifest.sha256");
const PACK: &[u8] = include_bytes!("../../../assets/bot-corpus/v1/games.jsonl");

pub(crate) fn archive() -> Result<&'static Corpus<'static>, CorpusError> {
    static ARCHIVE: OnceLock<Result<Corpus<'static>, CorpusError>> = OnceLock::new();
    ARCHIVE
        .get_or_init(|| Corpus::load_verified(INDEX, PACK, MANIFEST_HASH))
        .as_ref()
        .map_err(|error| *error)
}

pub(crate) fn corpus_totals(bot: chess_core::BotId) -> String {
    let lang = crate::settings::display_language();
    archive().map_or_else(
        |_| {
            lang.label(
                "Simulated AI history unavailable",
                "Chưa có lịch sử AI mô phỏng",
            )
            .into()
        },
        |corpus| {
            let totals = corpus.totals(bot, None);
            format!(
                "{} v{} · {} {} · {} {} · {} {} · {} {}",
                lang.label("Simulated AI corpus", "Kho ván AI mô phỏng"),
                corpus.version(),
                totals.games(),
                lang.label("games", "ván"),
                totals.wins,
                lang.label("wins", "thắng"),
                totals.draws,
                lang.label("draws", "hòa"),
                totals.losses,
                lang.label("losses", "thua"),
            )
        },
    )
}

fn location() -> String {
    window().location().hash().unwrap_or_default()
}

#[derive(Clone, Copy, Default)]
struct ListState {
    page: usize,
    personal_page: usize,
    variant: Option<Variant>,
    time: Option<Option<chess_core::TimeControl>>,
}

#[derive(Default)]
struct Navigation {
    states: VecDeque<(ViewKey, ViewState)>,
}

#[derive(PartialEq, Eq)]
enum ViewKey {
    Profile(&'static str),
    Replay(String),
}

#[derive(Default)]
struct ViewState {
    filters: ListState,
    flipped: bool,
    focus: Option<String>,
}

impl Navigation {
    fn restore(&self, key: &ViewKey) -> Option<&ViewState> {
        self.states
            .iter()
            .rev()
            .find(|(prior, _)| prior == key)
            .map(|(_, state)| state)
    }

    fn remember(&mut self, key: ViewKey, update: impl FnOnce(&mut ViewState)) {
        let mut state = self
            .states
            .iter()
            .position(|(prior, _)| prior == &key)
            .and_then(|index| self.states.remove(index))
            .map_or_else(ViewState::default, |(_, state)| state);
        update(&mut state);
        self.states.push_back((key, state));
        if self.states.len() > 32 {
            self.states.pop_front();
        }
    }
}

fn visit(fragment: &str, replace: bool, current: RwSignal<String>) {
    if window().location().hash().ok().as_deref() == Some(fragment) {
        return;
    }
    let Ok(history) = window().history() else {
        return;
    };
    let result = if replace {
        history.replace_state_with_url(&JsValue::NULL, "", Some(fragment))
    } else {
        history.push_state_with_url(&JsValue::NULL, "", Some(fragment))
    };
    if result.is_ok() {
        current.set(location());
    }
}

pub fn view(
    route: RwSignal<&'static str>,
    profiles: RwSignal<Option<OpponentProfiles>>,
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
    let personal_expanded = RwSignal::new(false);
    let filters = RwSignal::new(ListState::default());
    let navigation = StoredValue::new(Navigation::default());
    let focus = move |id| {
        navigation.update_value(|cache| {
            cache.remember(ViewKey::Profile(route.get_untracked()), |state| {
                state.focus = Some(id)
            });
        })
    };
    let update = move |state: ListState| {
        navigation.update_value(|cache| {
            cache.remember(ViewKey::Profile(route.get_untracked()), |entry| {
                entry.filters = state
            });
        });
        filters.set(state);
    };
    Effect::new(move |_| {
        let slug = route.get();
        filters.set(navigation.with_value(|cache| {
            cache
                .restore(&ViewKey::Profile(slug))
                .map_or_else(ListState::default, |entry| entry.filters)
        }));
        fragment.set(location());
    });
    Effect::new(move |_| {
        let target = fragment.get();
        if target.starts_with("#simulated") {
            expanded.set(true);
        }
        if target == "#personal-statistics" {
            personal_expanded.set(true);
        }
        if !target.starts_with("#simulated/")
            && !target.starts_with("#practice/")
            && let Some(id) = navigation.with_value(|cache| {
                cache
                    .restore(&ViewKey::Profile(route.get_untracked()))
                    .and_then(|entry| entry.focus.clone())
            })
        {
            leptos::leptos_dom::helpers::request_animation_frame(move || {
                if let Some(element) = document()
                    .get_element_by_id(&id)
                    .and_then(|node| node.dyn_into::<web_sys::HtmlElement>().ok())
                {
                    let _ = element.focus();
                }
            });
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
        Some(std::sync::Arc::new(Replay { game, tree }))
    });
    let personal_id =
        Memo::new(move |_| fragment.with(|hash| practice_target(hash).map(|(id, _)| id)));
    let personal_game = RwSignal::new(None);
    let loading = RwSignal::new(false);
    let generation = StoredValue::new(0_u64);
    Effect::new(move |_| {
        let id = personal_id.get();
        generation.update_value(|stamp| *stamp += 1);
        let stamp = generation.get_value();
        personal_game.set(None);
        let Some(id) = id else {
            loading.set(false);
            return;
        };
        let pinned = profiles.with(|p| p.as_ref().and_then(|p| p.game(id)));
        loading.set(true);
        spawn_local(async move {
            use chess_store::{
                Key,
                ipc::Request,
                records::{Data, Kind},
            };
            let record = chess_store::web::local_game(Request::Read {
                key: Key::new(Kind::Game, crate::local_game::game_id(id)),
            })
            .await
            .ok()
            .flatten();
            let decoded = (|| {
                let Data::Game(dto) = record?.data else {
                    return None;
                };
                let (entry, verified) = pinned?;
                if verified.dto() != &dto {
                    return None;
                }
                let tree = AnalysisTree::from_record(&verified).ok()?;
                Some((entry, verified, tree))
            })();
            if generation.get_value() == stamp {
                personal_game.set(decoded.map(std::sync::Arc::new));
                loading.set(false);
            }
        });
    });
    let profile = move |slug| {
        open(slug);
        fragment.set(location());
    };
    let move_link = move |event: ev::MouseEvent, link: String, replace| {
        if event.ctrl_key() || event.shift_key() || event.alt_key() || event.meta_key() {
            return;
        }
        event.prevent_default();
        visit(&link, replace, fragment);
    };
    let lang = crate::settings::display_language();
    view! {
        {move || {
            let current = fragment.get();
            let Some((id, ply)) = practice_target(&current) else {
                return if current.starts_with("#practice/") { missing_personal() } else { ().into_any() };
            };
            if loading.get() {
                return view! { <p role="status">{lang.label("Loading saved practice game", "Đang tải ván đấu tập đã lưu")}</p> }.into_any();
            }
            personal_game.with(|game| {
                let Some((entry, game, tree)) = game.as_deref().filter(|(entry, _, _)| entry.id == id) else {
                    return missing_personal();
                };
                let key = format!("practice/{}", crate::local_game::game_id(id));
                let players = if entry.human == Color::White { [None, Some(entry.bot)] } else { [Some(entry.bot), None] };
                replay(game, tree, ReplaySource::Practice { human: entry.human, players }, ply,
                    ReplayRoute { key, navigation, open: profile, link: move_link })
            })
        }}
        {personal_stats::view(route, profiles, (filters, personal_expanded), update, focus, profile, move_link)}
        <section aria-labelledby="history-title">
            <div class="section-head">
                <h3 id="history-title">{lang.label("Simulated AI history", "Lịch sử AI mô phỏng")}</h3>
                <button type="button" id="toggle-history" class="btn-secondary btn-sm" aria-expanded=move || expanded.get().to_string()
                    on:click=move |_| expanded.update(|shown| *shown = !*shown)>
                    {move || if expanded.get() { lang.label("Hide simulated history", "Ẩn lịch sử mô phỏng") } else { lang.label("Browse simulated history", "Xem lịch sử mô phỏng") }}
                </button>
            </div>
            {move || {
                if !expanded.get() {
                    return ().into_any();
                }
                let Ok(corpus) = archive() else {
                    return view! { <p role="status">{lang.label("Simulated history is unavailable. Personal practice remains available.", "Lịch sử mô phỏng chưa sẵn sàng. Đấu tập cá nhân vẫn khả dụng.")}</p> }.into_any();
                };
                let target = fragment.get();
                if target.starts_with("#simulated/") {
                    return decoded.with(|decoded| {
                        replay_target(&target).zip(decoded.as_deref()).map_or_else(
                            missing_replay, |((version, id, ply), game)| replay(
                                game.game.record(), &game.tree, ReplaySource::Corpus(&game.game), ply,
                                ReplayRoute { key: format!("simulated/{version}/{id}"), navigation, open: profile, link: move_link },
                            ),
                        )
                    });
                }
                let bot = BotProfile::by_slug(route.get()).map(|p| p.id);
                let state = filters.get();
                let selected = state.variant;
                let total = corpus.count(bot, selected);
                let current = state.page;
                view! {
                    <div class="history-filters">
                        <label>{lang.label("History variant ", "Biến thể lịch sử ")}
                            <select id="history-variant" prop:value=match selected {
                                Some(Variant::Standard) => "standard", Some(Variant::Chess960) => "960", None => "",
                            } on:change=move |event| {
                                let variant = match event_target_value(&event).as_str() {
                                    "standard" => Some(Variant::Standard), "960" => Some(Variant::Chess960), _ => None,
                                };
                                update(ListState { variant, page: 0, personal_page: 0, ..state });
                            }>
                                <option value="">{lang.label("Both variants", "Cả hai biến thể")}</option><option value="standard">{lang.label("Standard", "Tiêu chuẩn")}</option><option value="960">"Chess960"</option>
                            </select>
                        </label>
                    </div>
                    <p id="simulated-count" class="helper-note">{if let Some(id) = bot {
                        let stats = corpus.totals(id, selected);
                        format!("{total} {} · {} {} · {} {} · {} {}",
                            lang.label("simulated games", "ván mô phỏng"),
                            stats.wins, lang.label("wins", "thắng"),
                            stats.draws, lang.label("draws", "hòa"),
                            stats.losses, lang.label("losses", "thua"))
                    } else { format!("{total} {}", lang.label("simulated games", "ván mô phỏng")) }}</p>
                    <ul id="simulated-games" class="library-list">{corpus.page(bot, selected, current).into_iter().map(|game| {
                        let link = replay_link(corpus.version(), &game.id, 0);
                        let anchor = format!("corpus-{}", game.id);
                        let target = link.clone();
                        view! {
                            <li class="library-row"><a id=anchor.clone() class="library-row-main" href=link on:click=move |event| {
                                focus(anchor.clone());
                                move_link(event, target.clone(), false);
                            }>{format!("{} · {} · {} · {}",
                                lang.label("Replay", "Xem lại"),
                                lang.variant(game.variant),
                                result_label(game.outcome.result),
                                lang.label("Untimed", "Không đồng hồ"))}</a>
                            <span class="game-participants">{game.bots.into_iter().filter_map(BotProfile::by_id).map(|bot| view! {
                                <button type="button" class="chip-btn" on:click=move |_| profile(bot.slug)>{bot.handle}</button>
                            }).collect_view()}</span></li>
                        }
                    }).collect_view()}</ul>
                    <div class="actions">
                        <button type="button" class="btn-secondary btn-sm" disabled={current == 0} on:click=move |_| update(ListState { page: current - 1, ..state })>{lang.label("Previous games", "Các ván trước")}</button>
                        <button type="button" class="btn-secondary btn-sm" disabled={(current + 1) * PAGE_SIZE >= total} on:click=move |_| update(ListState { page: current + 1, ..state })>{lang.label("More games", "Thêm ván")}</button>
                    </div>
                }.into_any()
            }}
        </section>
    }
}

fn missing_personal() -> AnyView {
    let lang = crate::settings::display_language();
    view! {
        <p role="status">{lang.label("Saved practice game unavailable.", "Không tìm thấy ván đấu tập đã lưu.")}</p>
        <a href="#personal-statistics">{lang.label("Back to personal games", "Quay lại ván cá nhân")}</a>
    }
    .into_any()
}

fn practice_target(fragment: &str) -> Option<(GameId, u32)> {
    let (id, ply) = fragment.strip_prefix("#practice/")?.split_once('/')?;
    if id.len() != 32 {
        return None;
    }
    Some((
        GameId(u128::from_str_radix(id, 16).ok()?),
        ply.parse().ok()?,
    ))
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

#[derive(Clone, Copy)]
enum ReplaySource<'a> {
    Corpus(&'a CorpusGame),
    Practice {
        human: Color,
        players: [Option<chess_core::BotId>; 2],
    },
}

struct ReplayRoute<Open, Link> {
    key: String,
    navigation: StoredValue<Navigation>,
    open: Open,
    link: Link,
}

fn replay(
    game: &RecordedGame,
    tree: &AnalysisTree,
    source: ReplaySource<'_>,
    ply: u32,
    replay_route: ReplayRoute<
        impl Fn(&'static str) + Copy + Send + Sync + 'static,
        impl Fn(ev::MouseEvent, String, bool) + Copy + Send + Sync + 'static,
    >,
) -> AnyView {
    let ReplayRoute {
        key,
        navigation,
        open,
        link,
    } = replay_route;
    let dto = game.dto();
    let total = dto.moves.len() as u32;
    let ply = ply.min(total);
    let Ok(node) = tree.node(NodeId(ply)) else {
        return missing_replay();
    };
    let lang = crate::settings::display_language();
    let (base, label, dom_id, ply_id, back, pgn) = match source {
        ReplaySource::Corpus(game) => (
            Color::White,
            lang.label(LABEL, "Ván AI mô phỏng (chỉ tham khảo)"),
            "simulated-replay",
            "simulated-ply",
            (
                "#simulated",
                lang.label("Back to simulated games", "Quay lại ván mô phỏng"),
            ),
            Some(game.pgn().to_owned()),
        ),
        ReplaySource::Practice { human, .. } => (
            human,
            lang.label("Personal practice game", "Ván đấu tập cá nhân"),
            "personal-replay",
            "personal-ply",
            (
                "#personal-statistics",
                lang.label("Back to personal games", "Quay lại ván cá nhân"),
            ),
            None,
        ),
    };
    let flipped = RwSignal::new(navigation.with_value(|cache| {
        cache
            .restore(&ViewKey::Replay(key.clone()))
            .is_some_and(|entry| entry.flipped)
    }));
    let facing = Signal::derive(move || if flipped.get() { !base } else { base });
    let transitions = || {
        (0..ply).filter_map(|index| {
            let before = tree.node(NodeId(index)).ok()?.position();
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
    let (save, save_status) =
        crate::study_marks::mount(game.clone(), tree.clone(), NodeId(ply), input);
    let board_frame = Signal::derive(move || Some(frame.get_value()));
    let controls = board::inspection(board_frame, input, Some(save));
    let strip = move |color: Color| {
        let (handle, bot_id) = match source {
            ReplaySource::Corpus(game) => {
                let side = &game.opponents()[color as usize];
                (format!("{} · AI", side.handle()), Some(side.id()))
            }
            ReplaySource::Practice { players, .. } => {
                let id = players[color as usize];
                (
                    id.and_then(BotProfile::by_id)
                        .map_or("You".into(), |bot| format!("{} · AI", bot.handle)),
                    id,
                )
            }
        };
        let bot = bot_id.and_then(BotProfile::by_id);
        Player {
            name: handle,
            rating_label: lang.label("Practice only", "Chỉ đấu tập"),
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
    let control = |cursor, label| {
        let target = format!("#{key}/{cursor}");
        let href = target.clone();
        view! { <a href=href on:click=move |event| link(event, target.clone(), true)>{label}</a> }
    };
    let steps = [
        (
            ply.checked_sub(1),
            lang.label("Previous move", "Nước trước"),
        ),
        (
            (ply < total).then_some(ply + 1),
            lang.label("Next move", "Nước sau"),
        ),
    ]
    .into_iter()
    .filter_map(|(cursor, label)| cursor.map(|cursor| control(cursor, label)))
    .collect_view();
    let time = personal_stats::time_label(dto.time_control);
    view! {
        <article id=dom_id class="workspace-page">
            <a class="btn-ghost btn-sm" href=back.0 on:click=move |event| link(event, back.0.into(), false)>{back.1}</a>
            <div class="workspace">
                <div class="board-column">
                    {move || player(!facing.get())}
                    {board::interactive_board(board_frame, facing, controls)}
                    <p role="status">{save_status}</p>
                    {move || player(facing.get())}
                </div>
                <div class="side-panel card">
            <h4>{label}</h4>
            <button type="button" class="flip-board btn-secondary btn-sm" aria-pressed=move || flipped.get().to_string()
                on:click=move |_| {
                    flipped.update(|flip| *flip = !*flip);
                    navigation.update_value(|cache| {
                        cache.remember(ViewKey::Replay(key.clone()), |entry| entry.flipped = flipped.get_untracked());
                    });
                }>{lang.label("Flip board", "Lật bàn cờ")}</button>
            <p class="helper-note">{format!("{} · {time} · {} · {:?}", lang.variant(dto.variant), result_label(dto.outcome.result), dto.outcome.reason)}</p>
            <p id=ply_id>{format!("{} {ply} {} {total}", lang.label("Ply", "Nước thứ"), lang.label("of", "trên"))}</p>
            <div class="replay-steps">{steps}</div>
            {pgn.map(|pgn| view! { <details class="review-technical"><summary>{lang.label("Canonical PGN", "PGN chuẩn")}</summary><pre>{pgn}</pre></details> })}
                </div>
            </div>
        </article>
    }
    .into_any()
}

fn missing_replay() -> AnyView {
    let lang = crate::settings::display_language();
    view! {
        <p role="status">{lang.label("Simulated game unavailable.", "Không tìm thấy ván mô phỏng.")}</p>
        <a href="#simulated">{lang.label("Back to simulated games", "Quay lại ván mô phỏng")}</a>
    }
    .into_any()
}
