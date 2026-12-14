use std::collections::BTreeSet;

use chess_core::{
    BotId, RealtimePreset, Variant,
    universe::{BotProfile, OpponentProfiles, ROSTER},
};
use leptos::prelude::*;

use super::{Arena, PAGE_SIZE, StartChoice, avatar};

pub(super) fn view(arena: Arena, page: RwSignal<usize>) -> impl IntoView {
    let lang = crate::settings::display_language();
    move || {
        match arena.route.get() {
        "" => view! {
            <h3>{lang.label("Bot Universe", "Vũ trụ AI")}</h3>
            <ul id="bot-roster">
                {ROSTER.iter().skip(page.get() * PAGE_SIZE).take(PAGE_SIZE).map(|bot| view! {
                    <li><button on:click=move |_| arena.open(bot.slug)>
                        <img src=avatar(bot) alt="" width="36" height="36"/>{bot.handle}
                    </button></li>
                }).collect_view()}
            </ul>
            <button disabled=move || page.get() == 0 on:click=move |_| page.update(|p| *p -= 1)>{lang.label("Previous opponents", "Đối thủ trước")}</button>
            <button disabled={move || (page.get() + 1) * PAGE_SIZE >= ROSTER.len()} on:click=move |_| page.update(|p| *p += 1)>{lang.label("More opponents", "Thêm đối thủ")}</button>
            {move || arena.profiles.with(|profiles| {
                let rivals = profiles.as_ref().map(OpponentProfiles::rivals).unwrap_or_default();
                (!rivals.is_empty()).then(|| view! {
                    <h3>{lang.label("Practice rivals", "Đối thủ hay gặp")}</h3>
                    <ul id="practice-rivals">{rivals.into_iter().filter_map(BotProfile::by_id).map(|bot| view! {
                        <li><button on:click=move |_| arena.open(bot.slug)>{bot.handle}</button></li>
                    }).collect_view()}</ul>
                })
            })}
            {move || arena.profiles.with(|profiles| {
                let Some(profiles) = profiles else { return ().into_any(); };
                view! {
                    <div class="universe-saved">
                        {saved_opponents(arena, lang.label("Favorites", "Yêu thích"), profiles.favorites())}
                        {saved_opponents(arena, lang.label("Marked rivals", "Đối thủ đánh dấu"), profiles.marked_rivals())}
                    </div>
                }.into_any()
            })}
        }.into_any(),
        slug => view! {
            <button on:click=move |_| arena.open("")>{lang.label("All opponents", "Tất cả đối thủ")}</button>
            {BotProfile::by_slug(slug).map_or_else(
                || view! { <p>{lang.label("Opponent unavailable", "Không tìm thấy đối thủ")}</p> }.into_any(),
                |bot| profile(arena, bot).into_any(),
            )}
        }.into_any(),
    }
    }
}

fn saved_opponents(arena: Arena, label: &'static str, ids: &BTreeSet<BotId>) -> impl IntoView {
    (!ids.is_empty()).then(|| {
        view! {
            <h4>{label}</h4>
            <ul>{ids.iter().copied().filter_map(BotProfile::by_id).map(|bot| view! {
                <li><button on:click=move |_| arena.open(bot.slug)>{bot.handle}</button></li>
            }).collect_view()}</ul>
        }
    })
}

fn profile(arena: Arena, bot: &'static BotProfile) -> impl IntoView {
    let lang = crate::settings::display_language();
    view! {
        <article id="bot-profile">
            <img src=avatar(bot) alt="" width="88" height="88"/>
            <h3>{bot.handle}</h3>
            <p>{lang.label("Fictional AI · Estimated practice difficulty ", "AI hư cấu · Độ khó tập ước tính ")}{bot.difficulty()}</p>
            <p>{if RealtimePreset::ALL.into_iter().any(|time| {
                [Variant::Standard, Variant::Chess960].into_iter().any(|variant| bot.qualified_anchor(variant, time).is_some())
            }) {
                lang.label("Qualified anchor for supported ranked configurations", "Mốc chuẩn đủ điều kiện cho các cấu hình xếp hạng được hỗ trợ")
            } else {
                lang.label("No qualified ranked anchor", "Chưa có mốc chuẩn xếp hạng")
            }}</p>
            <p>{bot.style.label()}" · "{bot.description}</p>
            <p>{lang.label("Configured repertoire: ", "Khai cuộc cấu hình: ")}{bot.repertoire}</p>
            <p>{lang.label("Standard and Chess960 · Untimed, Bullet, Blitz and Rapid", "Cờ tiêu chuẩn và Chess960 · Không đồng hồ, Siêu chớp, Chớp và Nhanh")}</p>
            <p id="profile-corpus-totals">{crate::history::corpus_totals(bot.id)}</p>
            <button id="challenge-bot" disabled=move || !arena.ready_for_game()
                on:click=move |_| {
                    arena.request(StartChoice::Challenge(bot.id));
                    if let Some(heading) = document().get_element_by_id("opponents-heading") {
                        heading.scroll_into_view();
                    }
                }>{lang.label("Challenge AI", "Thách đấu AI")}</button>
            <button id="favorite-bot" disabled=move || arena.favorite_writing.get() || arena.profiles.with(Option::is_none)
                on:click=move |_| arena.mark_opponent(bot.id, false)>
                {move || arena.profiles.with(|profiles| {
                    if profiles.as_ref().is_some_and(|p| p.favorites().contains(&bot.id)) {
                        lang.label("Remove favorite", "Bỏ yêu thích")
                    } else { lang.label("Add favorite", "Thêm yêu thích") }
                })}
            </button>
            <button id="rival-bot" disabled=move || arena.favorite_writing.get() || arena.profiles.with(Option::is_none)
                on:click=move |_| arena.mark_opponent(bot.id, true)>
                {move || arena.profiles.with(|profiles| {
                    if profiles.as_ref().is_some_and(|p| p.marked_rivals().contains(&bot.id)) {
                        lang.label("Unmark rival", "Bỏ đánh dấu đối thủ")
                    } else { lang.label("Mark rival", "Đánh dấu đối thủ") }
                })}
            </button>
            <p id="personal-history">{move || arena.profiles.with(|profiles| {
                let variant = arena.variant.get();
                let Some(profiles) = profiles.as_ref() else {
                    return lang.label("Local history unavailable", "Lịch sử cục bộ không khả dụng").into();
                };
                let totals = profiles.head_to_head(bot.id, variant);
                if totals.games() == 0 {
                    lang.label("No completed personal games for this variant", "Chưa có ván cá nhân hoàn chỉnh cho biến thể này").into()
                } else {
                    format!("{} · {} {} · {} {} · {} {} · {} {}",
                        lang.label("Personal practice", "Đấu tập cá nhân"),
                        totals.games(), lang.label("games", "ván"),
                        totals.wins, lang.label("wins", "thắng"),
                        totals.draws, lang.label("draws", "hòa"),
                        totals.losses, lang.label("losses", "thua"))
                }
            })}</p>
        </article>
    }
}
