use std::collections::BTreeMap;

use chess_core::{
    Color, GameResult, RealtimePreset, TimeControl, Variant,
    corpus::{PAGE_SIZE, result_label},
    universe::{BotProfile, HeadToHead, OpponentProfiles, PracticeGameSummary},
};
use leptos::{ev, prelude::*};

use super::ListState;

pub(super) fn time_label(time: Option<TimeControl>) -> String {
    time.map_or_else(
        || "Untimed".into(),
        |time| {
            format!(
                "{}+{}",
                time.base_ms as f64 / 60_000.0,
                time.increment_ms as f64 / 1_000.0
            )
        },
    )
}

fn describe(totals: HeadToHead) -> String {
    format!(
        "{} games · {} wins · {} draws · {} losses",
        totals.games(),
        totals.wins,
        totals.draws,
        totals.losses
    )
}

fn count(totals: &mut HeadToHead, game: &PracticeGameSummary) {
    match game.result {
        GameResult::Win(color) if color == game.human => totals.wins += 1,
        GameResult::Win(_) => totals.losses += 1,
        GameResult::Draw => totals.draws += 1,
        GameResult::Unfinished => {}
    }
}

pub(super) fn view(
    route: RwSignal<&'static str>,
    profiles: RwSignal<Option<OpponentProfiles>>,
    section: (RwSignal<ListState>, RwSignal<bool>),
    update: impl Fn(ListState) + Copy + Send + Sync + 'static,
    focus: impl Fn(String) + Copy + Send + Sync + 'static,
    open: impl Fn(&'static str) + Copy + Send + Sync + 'static,
    navigate: impl Fn(ev::MouseEvent, String, bool) + Copy + Send + Sync + 'static,
) -> impl IntoView {
    let (filters, expanded) = section;
    view! {
        <section id="personal-statistics" aria-labelledby="personal-statistics-heading">
            <h3 id="personal-statistics-heading">"Personal statistics"</h3>
            <button hidden=move || !route.get().is_empty() aria-expanded=move || expanded.get().to_string()
                on:click=move |_| expanded.update(|open| *open = !*open)>
                {move || if expanded.get() { "Hide personal games" } else { "Browse personal games" }}
            </button>
            {move || {
                let slug = route.get();
                let bot = BotProfile::by_slug(slug);
                if (slug.is_empty() && !expanded.get()) || (!slug.is_empty() && bot.is_none()) {
                    return ().into_any();
                }
                let state = filters.get();
                profiles.with(|profiles| {
                    let Some(profiles) = profiles else {
                        return view! { <p role="status">"Personal history unavailable"</p> }.into_any();
                    };
                    let select_value = match state.variant {
                        Some(Variant::Standard) => "standard", Some(Variant::Chess960) => "960", None => "",
                    };
                    let time_value = match state.time {
                        None => String::new(),
                        Some(None) => "untimed".into(),
                        Some(Some(time)) => RealtimePreset::ALL.iter().position(|preset| preset.time_control() == time)
                            .map_or_else(String::new, |index| index.to_string()),
                    };
                    let mut total = HeadToHead::default();
                    let mut breakdown = BTreeMap::<_, HeadToHead>::new();
                    let mut openings = BTreeMap::new();
                    let mut rows = Vec::with_capacity(PAGE_SIZE);
                    let mut seen = 0;
                    for game in profiles.games(bot.map(|bot| bot.id)).rev().filter(|game| {
                        state.variant.is_none_or(|variant| variant == game.variant)
                            && state.time.is_none_or(|time| time == game.time)
                    }) {
                        if seen / PAGE_SIZE == state.personal_page {
                            rows.push(game);
                        }
                        seen += 1;
                        count(&mut total, game);
                        let color = if game.human == Color::White { "White" } else { "Black" };
                        let variant = match game.variant { Variant::Standard => "Standard", Variant::Chess960 => "Chess960" };
                        let time = time_label(game.time);
                        count(breakdown.entry((variant, time, color)).or_default(), game);
                        if game.variant == Variant::Standard && let Some(first) = &game.first_move {
                            *openings.entry(first).or_insert(0_usize) += 1;
                        }
                    }
                    let sample: usize = openings.values().sum();
                    let first = openings.into_iter().max_by_key(|(_, count)| *count)
                        .map(|(name, count)| format!("Most played Standard first move {name} · {count} of {sample} games with moves"));
                    view! {
                        <h4>"Practice"</h4>
                        <div class="history-filters">
                            <label>"Personal game variant "
                                <select id="personal-variant" prop:value=select_value on:change=move |event| {
                                    let variant = match event_target_value(&event).as_str() {
                                        "standard" => Some(Variant::Standard), "960" => Some(Variant::Chess960), _ => None,
                                    };
                                    update(ListState { variant, page: 0, personal_page: 0, ..state });
                                }><option value="">"Both variants"</option><option value="standard">"Standard"</option><option value="960">"Chess960"</option></select>
                            </label>
                            <label>"Personal time control "
                                <select id="personal-time" prop:value=time_value on:change=move |event| {
                                    let value = event_target_value(&event);
                                    let time = if value == "untimed" { Some(None) } else {
                                        value.parse::<usize>().ok().and_then(|index| RealtimePreset::ALL.get(index))
                                            .map(|preset| Some(preset.time_control()))
                                    };
                                    update(ListState { time, personal_page: 0, ..state });
                                }>
                                    <option value="">"All time controls"</option><option value="untimed">"Untimed"</option>
                                    {RealtimePreset::ALL.into_iter().enumerate().map(|(index, preset)| view! {
                                        <option value=index.to_string()>{time_label(Some(preset.time_control()))}</option>
                                    }).collect_view()}
                                </select>
                            </label>
                        </div>
                        <p class="sample-source">"Completed AI practice games matching these filters. Simulated games and imports are excluded."</p>
                        <p id="practice-totals">{describe(total)}</p>
                        <ul class="practice-breakdown">{breakdown.into_iter().map(|((variant, time, color), stats)| view! {
                            <li>{format!("{variant} · {time} · {color} · {}", describe(stats))}</li>
                        }).collect_view()}</ul>
                        {first.map(|first| view! { <p>{first}</p> })}
                        <p>"Weaknesses require classified review data."</p>
                        <ul id="personal-games">{rows.into_iter().map(|game| {
                            let target = format!("#practice/{:032x}/0", game.id.0);
                            let href = target.clone();
                            let anchor = format!("personal-{:032x}", game.id.0);
                            view! {
                                <li><a id=anchor.clone() href=href on:click=move |event| {
                                    focus(anchor.clone());
                                    navigate(event, target.clone(), false);
                                }>{format!("Replay · {:?} · {} · {} · You played {:?}",
                                    game.variant, time_label(game.time), result_label(game.result), game.human)}</a>
                                {BotProfile::by_id(game.bot).map(|opponent| view! {
                                    <button on:click=move |_| open(opponent.slug)>{opponent.handle}</button>
                                })}</li>
                            }
                        }).collect_view()}</ul>
                        <button disabled={state.personal_page == 0} on:click=move |_| {
                            update(ListState { personal_page: state.personal_page.saturating_sub(1), ..state });
                        }>"Previous personal games"</button>
                        <button disabled={(state.personal_page + 1) * PAGE_SIZE >= seen} on:click=move |_| {
                            update(ListState { personal_page: state.personal_page + 1, ..state });
                        }>"More personal games"</button>
                        <h4>"Ranked"</h4>
                        <p id="ranked-totals">"No signed ranked history for a connected account on this device."</p>
                    }.into_any()
                })
            }}
        </section>
    }
}
