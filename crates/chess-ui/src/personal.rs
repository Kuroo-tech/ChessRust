use std::{
    collections::{BTreeMap, VecDeque},
    time::Duration,
};

use chess_core::{BotId, Color, GameResult, Side, TimeControl, Variant};
use chess_store::{
    StorageError,
    history::{Game, Page, Source, TimeFilter, TrainingCounts},
};
use leptos::{leptos_dom::helpers::set_timeout, prelude::*, task::spawn_local};

use crate::universe_nav::Navigation;

pub(crate) fn source(source: Source) -> &'static str {
    match source {
        Source::Practice => "Practice",
        Source::Hotseat => "Local two players",
        Source::Imported => "Imported",
        Source::Ranked => "Ranked receipt history",
        Source::ServerCasual => "Server casual receipt history",
        Source::SimulationCopy => "Saved simulated AI replay",
        Source::LocalOther => "Other local games",
    }
}

fn game_clock(game: &Game) -> String {
    if game.source == Source::Ranked && game.clock.is_none() {
        "Correspondence".into()
    } else {
        clock(game.clock)
    }
}

fn clock(control: Option<TimeControl>) -> String {
    control.map_or_else(
        || "Untimed".into(),
        |time| {
            format!(
                "{} min + {} s",
                time.base_ms as f64 / 60_000.0,
                time.increment_ms as f64 / 1000.0
            )
        },
    )
}

pub(crate) fn rival_button(bot: BotId) -> impl IntoView {
    let rivals = RwSignal::new(None::<Vec<BotId>>);
    let busy = RwSignal::new(false);
    let error = RwSignal::new(false);
    spawn_local(async move {
        match chess_store::web::tracked_rivals(None).await {
            Ok(ids) => {
                let _ = rivals.try_set(Some(ids));
            }
            Err(_) => {
                let _ = error.try_set(true);
            }
        }
    });
    let selected =
        move || rivals.with(|rivals| rivals.as_ref().is_some_and(|rivals| rivals.contains(&bot)));
    view! {
        <button id="track-rival" disabled=move || busy.get() || rivals.with(Option::is_none)
            aria-pressed=move || selected().to_string()
            on:click=move |_| {
                let update = !untrack(selected);
                busy.set(true);
                spawn_local(async move {
                    match chess_store::web::tracked_rivals(Some((bot, update))).await {
                        Ok(ids) => { let _ = rivals.try_set(Some(ids)); let _ = error.try_set(false); }
                        Err(_) => { let _ = error.try_set(true); }
                    }
                    let _ = busy.try_set(false);
                });
            }>{move || if selected() { "Untrack rival" } else { "Track rival" }}</button>
        <p role="status">{move || error.get().then_some("Rival preference could not be saved.")}</p>
    }
}

pub(crate) fn rival_list(
    open: impl Fn(&'static str) + Copy + Send + Sync + 'static,
) -> impl IntoView {
    let rivals = RwSignal::new(Vec::<BotId>::new());
    spawn_local(async move {
        if let Ok(ids) = chess_store::web::tracked_rivals(None).await {
            let _ = rivals.try_set(ids);
        }
    });
    view! {
        {move || rivals.with(|rivals| (!rivals.is_empty()).then(|| view! {
            <h3>"Tracked rivals"</h3>
            <ul id="tracked-rivals">{rivals.iter().filter_map(|id| chess_core::universe::BotProfile::by_id(*id))
                .map(|bot| view! { <li><button on:click=move |_| open(bot.slug)>{bot.handle}</button></li> })
                .collect_view()}</ul>
        }))}
    }
}

async fn prepare() -> Result<(), StorageError> {
    let mut conflicts = 0;
    loop {
        match chess_store::web::history_index_step().await {
            Ok(true) => return Ok(()),
            Ok(false) => conflicts = 0,
            Err(StorageError::Conflict) if conflicts < 3 => conflicts += 1,
            Err(error) => return Err(error),
        }
        // Release the renderer between bounded storage work.
        js_sys::Promise::new(&mut |resolve, _| {
            set_timeout(
                move || {
                    let _ = resolve.call0(&wasm_bindgen::JsValue::UNDEFINED);
                },
                Duration::ZERO,
            );
        })
        .await
        .map_err(|_| StorageError::Unavailable)?;
    }
}

#[derive(Clone, Default)]
struct Browse {
    variant: Option<Variant>,
    time: TimeFilter,
    cursors: VecDeque<Option<String>>,
}

#[derive(PartialEq)]
struct PageKey {
    bot: Option<BotId>,
    variant: Option<Variant>,
    time: TimeFilter,
    cursor: Option<String>,
    generation: u64,
}

async fn page_for(
    cache: StoredValue<VecDeque<(PageKey, Page)>>,
    bot: Option<BotId>,
    browse: Browse,
) -> Result<Page, StorageError> {
    prepare().await?;
    let mut key = PageKey {
        bot,
        variant: browse.variant,
        time: browse.time,
        cursor: browse.cursors.back().cloned().flatten(),
        generation: chess_store::web::history_version().await?,
    };
    if let Some(page) = cache
        .try_update_value(|entries| {
            let index = entries
                .iter()
                .position(|(candidate, _)| *candidate == key)?;
            let entry = entries.remove(index)?;
            let page = entry.1.clone();
            entries.push_front(entry);
            Some(page)
        })
        .flatten()
    {
        return Ok(page);
    }
    let page =
        chess_store::web::history_page(bot, key.variant, key.time, key.cursor.clone()).await?;
    key.generation = page.generation;
    cache.try_update_value(|entries| {
        entries.push_front((key, page.clone()));
        entries.truncate(100);
    });
    Ok(page)
}

pub(crate) fn history(
    nav: Navigation,
    route: RwSignal<&'static str>,
    revision: RwSignal<u64>,
    open: impl Fn(&'static str) + Copy + Send + Sync + 'static,
) -> impl IntoView {
    let expanded = RwSignal::new(false);
    let states = RwSignal::new(BTreeMap::<&'static str, Browse>::new());
    let response = RwSignal::new(None::<Result<Page, StorageError>>);
    let cache = StoredValue::new(VecDeque::new());
    let ticket = StoredValue::new(0_u64);
    let filter = move || states.with(|states| states.get(route.get()).cloned().unwrap_or_default());
    Effect::new(move |_| {
        revision.track();
        let widened = expanded.get();
        let current = route.get();
        let state = filter();
        response.set(None);
        let generation = ticket
            .try_update_value(|ticket| {
                *ticket += 1;
                *ticket
            })
            .unwrap_or_default();
        if !widened || current == "missing" {
            return;
        }
        let bot = chess_core::universe::BotProfile::by_slug(current).map(|p| p.id);
        spawn_local(async move {
            let page = page_for(cache, bot, state).await;
            if ticket.try_get_value() == Some(generation) {
                let _ = response.try_set(Some(page));
            }
        });
    });

    view! {
        <section id="saved-history" aria-labelledby="saved-history-title">
            <h3 id="saved-history-title">"Saved game history"</h3>
            <button id="toggle-saved-history" aria-expanded=move || expanded.get().to_string()
                on:click=move |_| expanded.update(|open| *open = !*open)>
                {move || if expanded.get() { "Hide saved games" } else { "Browse saved games" }}
            </button>
            {move || expanded.get().then(|| view! {
                <label>"Saved game variant "
                    <select id="saved-variant" prop:value=move || variant_value(filter().variant)
                        on:change=move |event| {
                            states.update(|states| {
                                let state = states.entry(route.get_untracked()).or_default();
                                state.variant = variant_filter(&event_target_value(&event));
                                state.cursors.clear();
                            });
                        }>
                        <option value="">"Both variants"</option>
                        <option value="standard">"Standard"</option>
                        <option value="960">"Chess960"</option>
                    </select>
                </label>
                <label>"Saved game time control "
                    <select id="saved-time" prop:value=move || time_value(filter().time)
                        on:change=move |event| {
                            states.update(|states| {
                                let state = states.entry(route.get_untracked()).or_default();
                                state.time = time_filter(&event_target_value(&event));
                                state.cursors.clear();
                            });
                        }>
                        <option value="">"All time controls"</option>
                        <option value="untimed">"Untimed"</option>
                        <option value="correspondence">"Correspondence"</option>
                        {chess_core::RealtimePreset::ALL.into_iter().enumerate().map(|(number, preset)| view! {
                            <option value=number.to_string()>{clock(Some(preset.time_control()))}</option>
                        }).collect_view()}
                    </select>
                </label>
                {move || response.with(|page| match page {
                    None => view! { <p role="status">"Reading local history"</p> }.into_any(),
                    Some(Err(_)) => view! {
                        <p role="status">"Saved history is temporarily unavailable."</p>
                        <button on:click=move |_| revision.update(|rev| *rev += 1)>"Retry history"</button>
                    }.into_any(),
                    Some(Ok(page)) => {
                        let next = page.next.clone();
                        view! {
                            {page.games.is_empty().then_some(view! { <p>"No saved games on this page."</p> })}
                            <ul id="saved-games">
                                {page.games.iter().map(|game| game_row(nav, game, open)).collect_view()}
                            </ul>
                            <button id="saved-previous" disabled=move || filter().cursors.is_empty() on:click=move |_| {
                                states.update(|states| { states.entry(route.get_untracked()).or_default().cursors.pop_back(); });
                            }>"Previous saved games"</button>
                            <button id="saved-next" disabled=next.is_none() on:click=move |_| {
                                states.update(|states| {
                                    let cursors = &mut states.entry(route.get_untracked()).or_default().cursors;
                                    if let Some(next) = &next {
                                        if cursors.len() == 32 { cursors.pop_front(); }
                                        cursors.push_back(Some(next.clone()));
                                    }
                                });
                            }>"More saved games"</button>
                        }.into_any()
                    }
                })}
            })}
        </section>
    }
}

fn time_filter(value: &str) -> TimeFilter {
    match value {
        "untimed" => return TimeFilter::Untimed,
        "correspondence" => return TimeFilter::Correspondence,
        _ => (),
    }
    value
        .parse::<usize>()
        .ok()
        .and_then(|n| chess_core::RealtimePreset::ALL.get(n))
        .map_or(TimeFilter::Any, |preset| {
            TimeFilter::Timed(preset.time_control())
        })
}

fn time_value(filter: TimeFilter) -> String {
    match filter {
        TimeFilter::Any => String::new(),
        TimeFilter::Untimed => "untimed".into(),
        TimeFilter::Correspondence => "correspondence".into(),
        TimeFilter::Timed(time) => chess_core::RealtimePreset::ALL
            .iter()
            .position(|preset| preset.time_control() == time)
            .map_or_else(String::new, |position| position.to_string()),
    }
}

pub(crate) fn variant_value(variant: Option<Variant>) -> &'static str {
    match variant {
        Some(Variant::Standard) => "standard",
        Some(Variant::Chess960) => "960",
        None => "",
    }
}
pub(crate) fn variant_filter(value: &str) -> Option<Variant> {
    match value {
        "standard" => Some(Variant::Standard),
        "960" => Some(Variant::Chess960),
        _ => None,
    }
}

fn game_row(
    nav: Navigation,
    game: &Game,
    open: impl Fn(&'static str) + Copy + Send + Sync + 'static,
) -> AnyView {
    let href = format!("#saved/{}/0", game.id);
    let target = href.clone();
    view! {
        <li>
            <strong>{source(game.source)}</strong>
            " · " {format!("{:?} · {} · {}", game.variant, game_clock(game), chess_core::corpus::result_label(game.result))}
            {game.opening.clone().map(|opening| format!(" · {opening}"))}
            <div class="history-seats">
                {(0..2).map(|seat| {
                    let color = if seat == 0 { "White" } else { "Black" };
                    let name = game.players[seat].clone();
                    game.bots[seat].and_then(chess_core::universe::BotProfile::by_id).map_or_else(
                        || view! { <span>{format!("{color} · {name}")}</span> }.into_any(),
                        |bot| view! { <button on:click=move |_| open(bot.slug)>{format!("{color} · {}", bot.handle)}</button> }.into_any(),
                    )
                }).collect_view()}
                <a href=href.clone() data-nav-focus=href on:click=move |ev| { ev.prevent_default(); nav.open(&target, false); }>"Replay saved game"</a>
            </div>
        </li>
    }.into_any()
}

#[derive(Default)]
struct Counts {
    wins: usize,
    draws: usize,
    losses: usize,
    unscored: usize,
    white_wins: usize,
    black_wins: usize,
    player_white_games: usize,
    player_white_wins: usize,
    player_black_games: usize,
    player_black_wins: usize,
}

impl Counts {
    fn add(&mut self, game: &Game) {
        match game.human.filter(|_| game.result != GameResult::Unfinished) {
            Some(Side::White) => self.player_white_games += 1,
            Some(Side::Black) => self.player_black_games += 1,
            None => (),
        }
        match game.result {
            GameResult::Win(color) => {
                match color {
                    Color::White => self.white_wins += 1,
                    Color::Black => self.black_wins += 1,
                }
                let winner = if color == Color::White {
                    Side::White
                } else {
                    Side::Black
                };
                if let Some(human) = game.human {
                    if human == winner {
                        self.wins += 1;
                        match human {
                            Side::White => self.player_white_wins += 1,
                            Side::Black => self.player_black_wins += 1,
                        }
                    } else {
                        self.losses += 1;
                    }
                }
            }
            GameResult::Draw => self.draws += 1,
            GameResult::Unfinished => self.unscored += 1,
        }
    }

    fn label(&self, perspective: bool) -> String {
        let scored = self.white_wins + self.black_wins + self.draws;
        if perspective {
            format!(
                "{scored} scored · {} wins · {} draws · {} losses · {} unscored · White {}/{} wins · Black {}/{} wins",
                self.wins,
                self.draws,
                self.losses,
                self.unscored,
                self.player_white_wins,
                self.player_white_games,
                self.player_black_wins,
                self.player_black_games
            )
        } else {
            format!(
                "{scored} scored · {} White wins · {} draws · {} Black wins · {} unscored",
                self.white_wins, self.draws, self.black_wins, self.unscored
            )
        }
    }
}

#[derive(Default)]
struct Statistics {
    groups: BTreeMap<(String, String, String), Counts>,
    opponents: BTreeMap<BotId, Counts>,
    openings: BTreeMap<String, usize>,
    opening_omitted: usize,
}

impl Statistics {
    fn add(&mut self, game: Game) {
        let time = game_clock(&game);
        let time = if self.groups.len() < 100
            || self.groups.contains_key(&(
                source(game.source).into(),
                format!("{:?}", game.variant),
                time.clone(),
            )) {
            time
        } else {
            "Other time controls".into()
        };
        self.groups
            .entry((
                source(game.source).into(),
                format!("{:?}", game.variant),
                time,
            ))
            .or_default()
            .add(&game);
        if game.source == Source::Practice {
            for bot in game.bots.into_iter().flatten() {
                self.opponents.entry(bot).or_default().add(&game);
            }
            if let Some(opening) = game.opening {
                if self.openings.len() < 128 || self.openings.contains_key(&opening) {
                    *self.openings.entry(opening).or_default() += 1;
                } else {
                    self.opening_omitted += 1;
                }
            }
        }
    }
}

pub(crate) fn dashboard(revision: RwSignal<u64>) -> impl IntoView {
    let expanded = RwSignal::new(false);
    let variant = RwSignal::new(None::<Variant>);
    let choice = RwSignal::new(Some(Source::Practice));
    let data = RwSignal::new(None::<Result<Statistics, StorageError>>);
    let training = RwSignal::new(None::<TrainingCounts>);
    let ticket = StoredValue::new(0_u64);
    Effect::new(move |_| {
        revision.track();
        let selected = choice.get();
        let selected_variant = variant.get();
        let id = ticket
            .try_update_value(|n| {
                *n += 1;
                *n
            })
            .unwrap_or_default();
        data.set(None);
        if !expanded.get() {
            return;
        }
        spawn_local(async move {
            let result = async {
                prepare().await?;
                let mut next = None;
                let mut generation = None;
                let mut stats = Statistics::default();
                loop {
                    if ticket.try_get_value() != Some(id) {
                        return Err(StorageError::Conflict);
                    }
                    let page = chess_store::web::history_page(
                        None,
                        selected_variant,
                        TimeFilter::Any,
                        next,
                    )
                    .await?;
                    if generation.is_some_and(|prior| prior != page.generation) {
                        return Err(StorageError::Conflict);
                    }
                    generation = Some(page.generation);
                    for game in page
                        .games
                        .into_iter()
                        .filter(|game| selected.is_none_or(|selected| selected == game.source))
                    {
                        stats.add(game);
                    }
                    next = page.next;
                    if next.is_none() {
                        return Ok(stats);
                    }
                }
            }
            .await;
            if ticket.try_get_value() == Some(id) {
                let _ = data.try_set(Some(result));
                if let Ok(now) =
                    chess_core::trainer::UtcSeconds::try_from((js_sys::Date::now() / 1000.0) as i64)
                {
                    let counts = chess_store::web::training_counts(now).await.ok();
                    if ticket.try_get_value() == Some(id) {
                        let _ = training.try_set(counts);
                    }
                }
            }
        });
    });
    view! {
        <section id="personal-statistics">
            <h3>"Personal statistics"</h3>
            <button aria-expanded=move || expanded.get().to_string() on:click=move |_| expanded.update(|show| *show = !*show)>
                {move || if expanded.get() { "Hide statistics" } else { "Show statistics" }}
            </button>
            {move || expanded.get().then(|| view! {
                <div class="history-filters">
                <label>"Statistics source " <select id="statistics-source" on:change=move |ev| choice.set(match event_target_value(&ev).as_str() {
                    "practice" => Some(Source::Practice), "hotseat" => Some(Source::Hotseat),
                    "ranked" => Some(Source::Ranked), "imported" => Some(Source::Imported),
                    "casual" => Some(Source::ServerCasual), "simulation" => Some(Source::SimulationCopy), _ => None,
                })>
                    <option value="practice">"AI Practice"</option><option value="hotseat">"Local two players"</option>
                    <option value="ranked">"Ranked receipts"</option><option value="casual">"Server casual receipts"</option>
                    <option value="imported">"Imported"</option><option value="simulation">"Saved simulated replays"</option>
                    <option value="all">"All saved sources"</option>
                </select></label>
                <label>"Statistics variant " <select prop:value=move || variant_value(variant.get())
                    on:change=move |ev| variant.set(variant_filter(&event_target_value(&ev)))>
                    <option value="">"Both variants"</option><option value="standard">"Standard"</option><option value="960">"Chess960"</option>
                </select></label>
                </div>
                {move || data.with(|value| match value {
                    None => view! { <p role="status">"Reading verified local history"</p> }.into_any(),
                    Some(Err(_)) => view! { <p role="status">"Statistics unavailable."</p><button on:click=move |_| revision.update(|n| *n += 1)>"Retry statistics"</button> }.into_any(),
                    Some(Ok(stats)) if stats.groups.is_empty() => view! { <p role="status">"No games in this selection."</p> }.into_any(),
                    Some(Ok(stats)) => stats_view(stats),
                })}
                <p>"Official account Elo requires a confirmed account. This dashboard uses saved game results."</p>
                <p>"Weaknesses · Classified move samples unavailable."</p>
                {move || training.get().map(|counts| view! {
                    <p id="training-counts">{format!("Practice puzzles · {} due · {} new", counts.due, counts.new)}</p>
                })}
            })}
        </section>
    }
}

fn stats_view(stats: &Statistics) -> AnyView {
    let mut openings = stats.openings.iter().collect::<Vec<_>>();
    openings.sort_by_key(|(name, count)| (std::cmp::Reverse(**count), name.as_str()));
    view! {
        <ul id="statistics-breakdown">{stats.groups.iter().map(|((source, variant, time), counts)| {
            let detail = counts.label(source == "Practice");
            view! { <li>{format!("{source} · {variant} · {time} · {detail}")}</li> }
        }).collect_view()}</ul>
        {(!stats.opponents.is_empty()).then(|| view! {
            <h4>"Practice head-to-head"</h4>
            <ul id="statistics-head-to-head">{stats.opponents.iter().filter_map(|(bot, counts)| {
                let bot = chess_core::universe::BotProfile::by_id(*bot)?;
                let detail = counts.label(true);
                Some(view! { <li><a href=format!("/opponents/{}", bot.slug)>{bot.handle}</a>" · "{detail}</li> })
            }).collect_view()}</ul>
        })}
        {(!openings.is_empty()).then(|| view! {
            <h4>"Practice first moves"</h4>
            <p>{format!("{} games in the opening sample", stats.openings.values().sum::<usize>())}
                {(stats.opening_omitted > 0).then(|| format!(" · {} outside the retained sample", stats.opening_omitted))}</p>
            <ul>{openings.into_iter().take(8).map(|(name, count)| {
                view! { <li>{format!("{name} · {count} games")}</li> }
            }).collect_view()}</ul>
        })}
    }.into_any()
}
