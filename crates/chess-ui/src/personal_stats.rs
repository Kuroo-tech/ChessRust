use std::collections::BTreeMap;

use chess_core::{
    GameResult, RealtimePreset, TimeControl, Variant,
    corpus::{PAGE_SIZE, result_label},
    universe::{BotProfile, HeadToHead, OpponentProfiles, PracticeGameSummary},
};
use leptos::{ev, prelude::*};

use super::ListState;

pub(super) fn time_label(time: Option<TimeControl>) -> String {
    let lang = crate::settings::display_language();
    time.map_or_else(
        || lang.label("Untimed", "Không đồng hồ").into(),
        |time| {
            format!(
                "{}+{}",
                time.base_ms as f64 / 60_000.0,
                time.increment_ms as f64 / 1_000.0
            )
        },
    )
}

fn describe(totals: HeadToHead, lang: crate::settings::DisplayLanguage) -> String {
    format!(
        "{} {} · {} {} · {} {} · {} {}",
        totals.games(),
        lang.label("games", "ván"),
        totals.wins,
        lang.label("wins", "thắng"),
        totals.draws,
        lang.label("draws", "hòa"),
        totals.losses,
        lang.label("losses", "thua"),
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
    let lang = crate::settings::display_language();
    let (filters, expanded) = section;
    view! {
        <section id="personal-statistics" aria-labelledby="personal-statistics-heading">
            <div class="section-head">
                <h3 id="personal-statistics-heading">{lang.label("Personal statistics", "Thống kê cá nhân")}</h3>
                <button type="button" class="btn-secondary btn-sm" hidden=move || !route.get().is_empty() aria-expanded=move || expanded.get().to_string()
                    on:click=move |_| expanded.update(|open| *open = !*open)>
                    {move || if expanded.get() { lang.label("Hide personal games", "Ẩn ván cá nhân") } else { lang.label("Browse personal games", "Xem ván cá nhân") }}
                </button>
            </div>
            {move || {
                let slug = route.get();
                let bot = BotProfile::by_slug(slug);
                if (slug.is_empty() && !expanded.get()) || (!slug.is_empty() && bot.is_none()) {
                    return ().into_any();
                }
                let state = filters.get();
                profiles.with(|profiles| {
                    let Some(profiles) = profiles else {
                        return view! { <p role="status">{lang.label("Personal history unavailable", "Chưa thể tải lịch sử cá nhân")}</p> }.into_any();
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
                        let color = lang.color(game.human);
                        let variant = lang.variant(game.variant);
                        let time = time_label(game.time);
                        count(breakdown.entry((variant, time, color)).or_default(), game);
                        if game.variant == Variant::Standard && let Some(first) = &game.first_move {
                            *openings.entry(first).or_insert(0_usize) += 1;
                        }
                    }
                    let sample: usize = openings.values().sum();
                    let first = openings.into_iter().max_by_key(|(_, count)| *count)
                        .map(|(name, count)| format!("{} {name} · {count} {} {sample} {}",
                            lang.label("Most played Standard first move", "Nước đầu tiêu chuẩn hay đi nhất"),
                            lang.label("of", "trên"),
                            lang.label("games with moves", "ván có nước đi"),
                        ));
                    view! {
                        <div class="stats-summary">
                            <div class="stat-pill"><strong>{total.games()}</strong><span>{lang.label("Games", "Số ván")}</span></div>
                            <div class="stat-pill"><strong>{total.wins}</strong><span>{lang.label("Wins", "Thắng")}</span></div>
                            <div class="stat-pill"><strong>{total.draws}</strong><span>{lang.label("Draws", "Hòa")}</span></div>
                            <div class="stat-pill"><strong>{total.losses}</strong><span>{lang.label("Losses", "Thua")}</span></div>
                        </div>
                        <h4>{lang.label("Practice", "Luyện tập")}</h4>
                        <div class="history-filters">
                            <label>{lang.label("Personal game variant ", "Biến thể ván cá nhân ")}
                                <select id="personal-variant" prop:value=select_value on:change=move |event| {
                                    let variant = match event_target_value(&event).as_str() {
                                        "standard" => Some(Variant::Standard), "960" => Some(Variant::Chess960), _ => None,
                                    };
                                    update(ListState { variant, page: 0, personal_page: 0, ..state });
                                }><option value="">{lang.label("Both variants", "Cả hai biến thể")}</option><option value="standard">{lang.label("Standard", "Tiêu chuẩn")}</option><option value="960">"Chess960"</option></select>
                            </label>
                            <label>{lang.label("Personal time control ", "Nhịp thời gian cá nhân ")}
                                <select id="personal-time" prop:value=time_value on:change=move |event| {
                                    let value = event_target_value(&event);
                                    let time = if value == "untimed" { Some(None) } else {
                                        value.parse::<usize>().ok().and_then(|index| RealtimePreset::ALL.get(index))
                                            .map(|preset| Some(preset.time_control()))
                                    };
                                    update(ListState { time, personal_page: 0, ..state });
                                }>
                                    <option value="">{lang.label("All time controls", "Mọi nhịp thời gian")}</option><option value="untimed">{lang.label("Untimed", "Không đồng hồ")}</option>
                                    {RealtimePreset::ALL.into_iter().enumerate().map(|(index, preset)| view! {
                                        <option value=index.to_string()>{time_label(Some(preset.time_control()))}</option>
                                    }).collect_view()}
                                </select>
                            </label>
                        </div>
                        <p class="sample-source helper-note">{lang.label(
                            "Completed AI practice games matching these filters. Simulated games and imports are excluded.",
                            "Các ván đấu tập AI hoàn chỉnh khớp bộ lọc này. Không tính ván mô phỏng và ván nhập.",
                        )}</p>
                        <p id="practice-totals">{describe(total, lang)}</p>
                        <ul class="practice-breakdown">{breakdown.into_iter().map(|((variant, time, color), stats)| view! {
                            <li>{format!("{variant} · {time} · {color} · {}", describe(stats, lang))}</li>
                        }).collect_view()}</ul>
                        {first.map(|first| view! { <p class="helper-note">{first}</p> })}
                        <p class="helper-note">{lang.label("Weaknesses require classified review data.", "Điểm yếu cần dữ liệu phân tích đã phân loại.")}</p>
                        <ul id="personal-games" class="library-list">{rows.into_iter().map(|game| {
                            let id = crate::local_game::game_id(game.id);
                            let target = format!("#practice/{id}/0");
                            let href = target.clone();
                            let anchor = format!("personal-{id}");
                            view! {
                                <li class="library-row">
                                    <a id=anchor.clone() class="library-row-main" href=href on:click=move |event| {
                                        focus(anchor.clone());
                                        navigate(event, target.clone(), false);
                                    }>{format!("{} · {} · {} · {} · {} {}",
                                        lang.label("Replay", "Xem lại"),
                                        lang.variant(game.variant),
                                        time_label(game.time),
                                        result_label(game.result),
                                        lang.label("You played", "Bạn cầm"),
                                        lang.color(game.human))}</a>
                                    {BotProfile::by_id(game.bot).map(|opponent| view! {
                                        <button type="button" class="chip-btn" on:click=move |_| open(opponent.slug)>{opponent.handle}</button>
                                    })}
                                </li>
                            }
                        }).collect_view()}</ul>
                        <div class="actions">
                            <button type="button" class="btn-secondary btn-sm" disabled={state.personal_page == 0} on:click=move |_| {
                                update(ListState { personal_page: state.personal_page.saturating_sub(1), ..state });
                            }>{lang.label("Previous personal games", "Ván cá nhân trước")}</button>
                            <button type="button" class="btn-secondary btn-sm" disabled={(state.personal_page + 1) * PAGE_SIZE >= seen} on:click=move |_| {
                                update(ListState { personal_page: state.personal_page + 1, ..state });
                            }>{lang.label("More personal games", "Thêm ván cá nhân")}</button>
                        </div>
                        <h4>{lang.label("Ranked", "Xếp hạng")}</h4>
                        <p id="ranked-totals" class="helper-note">{lang.label(
                            "No signed ranked history for a connected account on this device.",
                            "Chưa có lịch sử xếp hạng đã ký cho tài khoản nào trên thiết bị này.",
                        )}</p>
                    }.into_any()
                })
            }}
        </section>
    }
}
