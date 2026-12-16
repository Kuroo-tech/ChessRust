use chess_bot::ColorChoice;
use chess_core::{
    universe::{BotProfile, OpponentProfiles, ROSTER},
    worker::PlayStyle,
};
use leptos::{either::Either, prelude::*};

use super::{Arena, StartChoice, avatar, time_picker, variant_picker};
use crate::{
    settings::display_language,
    ui::{ICON_PLAY, ICON_STAR, bot_style_class, format_time_control, icon, style_label},
};

pub(super) fn difficulty(bot: &BotProfile) -> &'static str {
    let lang = display_language();
    if bot.difficulty() == "Moderate" {
        lang.label("Moderate", "Vừa")
    } else {
        lang.label("Challenging", "Khó")
    }
}

pub(super) fn description(bot: &BotProfile) -> &'static str {
    display_language().label(
        bot.description,
        match bot.slug {
            "cinder-kite" => "Thích đẩy tốt gây sức ép và tìm cơ hội phản công.",
            "ember-pike" => "Tìm cột mở để tấn công và cơ hội chiếu vua.",
            "flint-moth" => "Tiến tốt để tăng sức ép.",
            "copper-comet" => "Ưu tiên giành thế chủ động khi có nhiều lựa chọn.",
            "slate-shell" => "Chú trọng che chắn cho vua và đáp trả an toàn.",
            "moss-lantern" => "Thích củng cố phần sân nhà trước.",
            "porcelain-reef" => "Âm thầm gia cố các điểm yếu.",
            "basalt-heron" => "Tìm cách giảm những mối đe dọa trước mắt.",
            "quartz-jackal" => "Ưa bắt quân và phong cấp.",
            "silver-vesper" => "Tìm đòn đe dọa trực tiếp trong thế cờ mở.",
            "ochre-latch" => "Ưu tiên nước ép buộc khi các lựa chọn ngang nhau.",
            "teal-kestrel" => "Tìm cách phá kế hoạch của đối thủ.",
            "juniper-loom" => "Kiểm soát trung tâm và từng bước cải thiện thế cờ.",
            "velvet-rook" => "Tìm ô tốt hơn cho quân mình trước khi mở thế cờ.",
            "ivory-tern" => "Kiên nhẫn điều quân qua trung tâm.",
            "saffron-cairn" => "Tăng sức ép bằng cách sắp xếp lại quân.",
            "umber-dune" => "Thích đổi quân và đưa vua vào cuộc ở tàn cuộc.",
            "glacier-fern" => "Tìm cách dùng vua hiệu quả khi còn ít quân.",
            "granite-quill" => "Thiên về đổi quân khi các lựa chọn ngang nhau.",
            "indigo-ford" => "Thích đổi bớt quân để chuyển hóa ưu thế.",
            "prism-nettle" => "Thử đi quân ở cột biên khi thế cờ cho phép.",
            "orbit-wren" => "Thử các cách khai cuộc từ hai cánh.",
            "opal-thimble" => "Tìm đường đi hiệu quả ngoài trung tâm.",
            "marble-finch" => "Kết hợp lối chơi quen thuộc với thử nghiệm ở hai cánh.",
            _ => bot.description,
        },
    )
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum LevelFilter {
    All,
    Moderate,
    Challenging,
    Favorites,
}

pub(super) fn browser(arena: Arena) -> impl IntoView {
    let lang = display_language();
    let level = RwSignal::new(LevelFilter::All);
    let style_filter = RwSignal::new(None::<PlayStyle>);

    let style_options = [
        (None, lang.label("All styles", "Mọi phong cách")),
        (
            Some(PlayStyle::Aggressive),
            style_label(PlayStyle::Aggressive, lang),
        ),
        (
            Some(PlayStyle::Defensive),
            style_label(PlayStyle::Defensive, lang),
        ),
        (
            Some(PlayStyle::Tactical),
            style_label(PlayStyle::Tactical, lang),
        ),
        (
            Some(PlayStyle::Positional),
            style_label(PlayStyle::Positional, lang),
        ),
        (
            Some(PlayStyle::Endgame),
            style_label(PlayStyle::Endgame, lang),
        ),
        (
            Some(PlayStyle::Unorthodox),
            style_label(PlayStyle::Unorthodox, lang),
        ),
    ];

    view! {
        <div class="card roster-browser" id="opponent-list" tabindex="-1">
            <div class="roster-toolbar">
                <div class="segmented" role="group" aria-label=lang.label("Difficulty filter", "Lọc theo độ khó")>
                    {[
                        (LevelFilter::All, lang.label("All levels", "Tất cả")),
                        (LevelFilter::Moderate, lang.label("Moderate", "Vừa")),
                        (LevelFilter::Challenging, lang.label("Challenging", "Khó")),
                        (LevelFilter::Favorites, lang.label("Favorites", "Yêu thích")),
                    ].into_iter().map(|(opt, text)| view! {
                        <button type="button" class="seg-btn"
                            aria-pressed=move || (level.get() == opt).to_string()
                            on:click=move |_| level.set(opt)>{text}</button>
                    }).collect_view()}
                </div>

                <div class="chip-row" role="group" aria-label=lang.label("Play style filter", "Lọc theo phong cách")>
                    {style_options.into_iter().map(|(opt, text)| view! {
                        <button type="button" class="chip-btn"
                            aria-pressed=move || (style_filter.get() == opt).to_string()
                            on:click=move |_| style_filter.set(opt)>{text}</button>
                    }).collect_view()}
                </div>
            </div>

            {move || {
                let lvl = level.get();
                let st = style_filter.get();
                let active_slug = arena.selected_bot.get();
                let favorites = arena.profiles.with(|p| {
                    p.as_ref().map(|p| p.favorites().clone()).unwrap_or_default()
                });
                let bots: Vec<_> = ROSTER.iter().filter(|b| {
                    let level_ok = match lvl {
                        LevelFilter::All => true,
                        LevelFilter::Moderate => b.difficulty() == "Moderate",
                        LevelFilter::Challenging => b.difficulty() == "Challenging",
                        LevelFilter::Favorites => favorites.contains(&b.id),
                    };
                    let style_ok = st.is_none_or(|s| b.style == s);
                    level_ok && style_ok
                }).collect();

                if bots.is_empty() {
                    return Either::Left(view! {
                        <div class="empty-state">
                            <p class="muted">{lang.label(
                                "No opponents match the selected filters.",
                                "Không có đối thủ phù hợp bộ lọc đã chọn.",
                            )}</p>
                            <button type="button" class="btn-secondary btn-sm" on:click=move |_| {
                                level.set(LevelFilter::All);
                                style_filter.set(None);
                            }>{lang.label("Show all opponents", "Hiện tất cả đối thủ")}</button>
                        </div>
                    });
                }

                Either::Right(view! {
                    <ul id="bot-roster" class="bot-grid">
                        {bots.into_iter().map(|bot| {
                            let is_fav = favorites.contains(&bot.id);
                            let selected = active_slug == bot.slug;
                            let diff = difficulty(bot);
                            view! {
                                <li>
                                    <button type="button"
                                        class="bot-card"
                                        class:selected=selected
                                        aria-pressed=selected.to_string()
                                        aria-label=bot.handle
                                        aria-description=style_label(bot.style, lang)
                                        on:click=move |_| arena.open(bot.slug)>
                                        <span class=format!("bot-avatar-frame {}", bot_style_class(bot.style))>
                                            <img src=avatar(bot) alt="" width="48" height="48"/>
                                            {is_fav.then(|| view! {
                                                <span class="fav-pin" aria-hidden="true">{icon(ICON_STAR, 12)}</span>
                                            })}
                                        </span>
                                        <span class="bot-card-info">
                                            <strong class="bot-card-name">{bot.handle}</strong>
                                            <small class="bot-card-meta">{format!("{diff} · {}", style_label(bot.style, lang))}</small>
                                        </span>
                                    </button>
                                </li>
                            }
                        }).collect_view()}
                    </ul>
                })
            }}

            {move || arena.profiles.with(|profiles| {
                let rivals = profiles.as_ref().map(OpponentProfiles::rivals).unwrap_or_default();
                (!rivals.is_empty()).then(|| view! {
                    <div class="rivals-strip">
                        <span class="muted">{lang.label("Recent rivals", "Đối thủ hay gặp")}</span>
                        <div class="chip-row" id="practice-rivals">
                            {rivals.into_iter().take(6).filter_map(BotProfile::by_id).map(|bot| view! {
                                <button type="button" class="chip-btn"
                                    on:click=move |_| arena.open(bot.slug)>{bot.handle}</button>
                            }).collect_view()}
                        </div>
                    </div>
                })
            })}
        </div>
    }
}

pub(super) fn setup_panel(arena: Arena) -> impl IntoView {
    let lang = display_language();
    view! {
        <div class="play-setup-stack">
            {document().get_element_by_id("online-play").map(|_|view!{<a class="btn-primary" href="/online.html">{lang.label("Play Online","Chơi trực tuyến")}</a>})}
            {move || {
                let slug = arena.selected_bot.get();
                if slug == "missing" {
                    return Either::Left(view! {
                        <div class="empty-state">
                            <p>{lang.label("Opponent unavailable", "Không tìm thấy đối thủ")}</p>
                            <button type="button" class="btn-secondary btn-sm"
                                on:click=move |_| arena.open(ROSTER[0].slug)>
                                {lang.label("Select Cinder Kite", "Chọn Cinder Kite")}
                            </button>
                        </div>
                    });
                }
                let bot = BotProfile::by_slug(slug).unwrap_or(&ROSTER[0]);
                let diff = difficulty(bot);
                Either::Right(view! {
                    <article id="bot-profile" class="bot-hero">
                        <div class="bot-hero-top">
                            <span class=format!("bot-avatar-frame bot-avatar-lg {}", bot_style_class(bot.style))>
                                <img src=avatar(bot) alt="" width="72" height="72"/>
                            </span>
                            <div class="bot-hero-title">
                                <h3>{bot.handle}</h3>
                                <div class="badge-row">
                                    <span class="badge badge-neutral">{diff}</span>
                                    <span class="badge badge-info">{style_label(bot.style, lang)}</span>
                                    <span class="badge badge-muted">{lang.label("Practice AI", "AI đấu tập")}</span>
                                </div>
                            </div>
                        </div>
                        <p class="bot-hero-desc">{description(bot)}</p>
                        <details class="bot-hero-facts">
                            <summary>{lang.label("Repertoire & history", "Khai cuộc & lịch sử")}</summary>
                            <span>{lang.label("Repertoire:", "Khai cuộc:")}" "<strong>{bot.repertoire}</strong></span>
                            <span id="personal-history" class="muted">{move || arena.profiles.with(|profiles| {
                                let variant = arena.variant.get();
                                let Some(profiles) = profiles.as_ref() else {
                                    return lang.label("Local history loading…", "Đang tải lịch sử…").into();
                                };
                                let totals = profiles.head_to_head(bot.id, variant);
                                if totals.games() == 0 {
                                    lang.label("No completed games yet", "Chưa có ván hoàn tất").into()
                                } else {
                                    format!(
                                        "{}: {}W · {}D · {}L",
                                        lang.label("Record", "Thành tích"),
                                        totals.wins, totals.draws, totals.losses
                                    )
                                }
                            })}</span>
                            <small id="profile-corpus-totals" class="muted">{crate::history::corpus_totals(bot.id)}</small>
                        </details>
                        <div class="bot-hero-actions">
                            <button type="button" class="btn-secondary btn-sm change-opponent" on:click=move |_| {
                                if let Some(list) = document().get_element_by_id("opponent-list") {
                                    use wasm_bindgen::JsCast;
                                    if let Some(el) = list.dyn_ref::<web_sys::HtmlElement>() {
                                        let _ = el.focus();
                                        el.scroll_into_view_with_bool(true);
                                    }
                                }
                            }>{lang.label("Change opponent", "Đổi đối thủ")}</button>
                            <button type="button" id="favorite-bot" class="btn-ghost btn-sm"
                                disabled=move || arena.favorite_writing.get() || arena.profiles.with(Option::is_none)
                                on:click=move |_| arena.mark_opponent(bot.id, false)>
                                {icon(ICON_STAR, 15)}
                                {move || arena.profiles.with(|profiles| {
                                    if profiles.as_ref().is_some_and(|p| p.favorites().contains(&bot.id)) {
                                        lang.label("Favorited", "Đã thích")
                                    } else {
                                        lang.label("Favorite", "Yêu thích")
                                    }
                                })}
                            </button>
                            <button type="button" id="rival-bot" class="btn-ghost btn-sm"
                                disabled=move || arena.favorite_writing.get() || arena.profiles.with(Option::is_none)
                                on:click=move |_| arena.mark_opponent(bot.id, true)>
                                {move || arena.profiles.with(|profiles| {
                                    if profiles.as_ref().is_some_and(|p| p.marked_rivals().contains(&bot.id)) {
                                        lang.label("Rival marked", "Đã đánh dấu đối thủ")
                                    } else {
                                        lang.label("Mark rival", "Đánh dấu đối thủ")
                                    }
                                })}
                            </button>
                        </div>
                    </article>
                })
            }}

            <div class="setup-divider"></div>

            {variant_picker(arena)}

            <div class="setup-group">
                <span class="setup-label">{lang.label("Play as", "Cầm quân")}</span>
                <div class="segmented" role="group" aria-label=lang.label("Play as", "Cầm quân")>
                    {[
                        (ColorChoice::White, lang.label("White", "Trắng")),
                        (ColorChoice::Random, lang.label("Random", "Ngẫu nhiên")),
                        (ColorChoice::Black, lang.label("Black", "Đen")),
                    ].into_iter().map(|(choice, label)| view! {
                        <button type="button" class="seg-btn"
                            aria-pressed=move || (arena.color.get() == choice).to_string()
                            on:click=move |_| arena.color.set(choice)>{label}</button>
                    }).collect_view()}
                </div>
            </div>

            {time_picker(arena)}

            <div class="setup-cta-stack">
                {move || {
                    let bot = BotProfile::by_slug(arena.selected_bot.get()).unwrap_or(&ROSTER[0]);
                    let bot_id = bot.id;
                    let handle = bot.handle;
                    view! {
                        <button type="button" id="challenge-bot" class="btn-primary btn-lg"
                            disabled=move || !arena.ready_for_game()
                            on:click=move |_| arena.request(StartChoice::Challenge(bot_id))>
                            {icon(ICON_PLAY, 18)}
                            {format!("{} {handle}", lang.label("Play", "Đấu với"))}
                        </button>
                    }
                }}
                <button type="button" id="find-opponent" class="btn-secondary"
                    disabled=move || !arena.ready_for_game()
                    on:click=move |_| arena.request(StartChoice::Find)>
                    {lang.label("Quick match AI", "Ghép nhanh AI")}
                </button>
            </div>

            {move || arena.pending.with(|pending| {
                let pending = pending.as_ref()?;
                let details = pending.match_details();
                let (variant, preset) = pending.setup();
                let bot = BotProfile::by_id(details.bot)?;
                let time = format_time_control(preset.map(|p| p.time_control()), lang);
                Some(view! {
                    <div id="match-intro" class="match-intro-card" role="status">
                        <img src=avatar(bot) alt="" width="40" height="40"/>
                        <div>
                            <strong>{format!("{} vs {}", lang.label("You", "Bạn"), bot.handle)}</strong>
                            <small class="muted">{format!("{} · {} · {time}", lang.variant(variant), lang.color(details.human_color))}</small>
                        </div>
                        <button type="button" id="cancel-opponent" class="btn-ghost btn-sm"
                            on:click=move |_| {
                                if arena.pending.try_update(Option::take).flatten().is_some() {
                                    arena.active.set(false);
                                    arena.message.set(lang.label("Practice cancelled", "Đã hủy tìm trận tập"));
                                }
                            }>{lang.label("Cancel", "Hủy")}</button>
                    </div>
                })
            })}
        </div>
    }
}
