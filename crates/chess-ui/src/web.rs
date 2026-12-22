use chess_core::worker;
use leptos::{ev, leptos_dom::helpers::window_event_listener, mount::mount_to_body, prelude::*};

use crate::{
    analysis,
    opponents::{Arena, WorkerDecision},
    router::{Route, Router},
    settings::{Settings, display_language},
    ui::{
        ICON_ANALYSIS, ICON_GAMES, ICON_HOME, ICON_LEARN, ICON_MORE, ICON_PLAY, ICON_PROFILE,
        ICON_PUZZLE, ICON_SETTINGS, ICON_SUN_MOON, icon, page_header_plain,
    },
    worker_client::{Client, Notice},
};

pub fn mount() {
    mount_to_body(|| {
        let settings = Settings::mount();
        let router = Router::mount();
        #[cfg(feature = "world-explorer")]
        let world = crate::world_explorer::State::mount();
        // Profile is unmounted while a player card is open. Keep the bounded replay cache.
        let history = StoredValue::new(crate::history::Navigation::default());
        let lang = display_language();
        let worker_state = RwSignal::new("starting");
        let elapsed = RwSignal::new(0.0);
        let clock = web_sys::window().and_then(|window| window.performance());
        let ready_at = clock.as_ref().map_or(0.0, |clock| clock.now());

        let arena_active = RwSignal::new(false);
        let install = crate::update::browser::panel(arena_active);
        let opponent_decision = RwSignal::new(None::<(String, worker::BotResponse)>);
        let worker_failure = RwSignal::new(0_u64);
        let analysis = analysis::State::new(lang);
        let handle = clock.and_then(|clock| {
            Client::mount(clock, move |event| match event {
                Notice::Ready(ms) => {
                    worker_state.set("compat");
                    elapsed.set(ms);
                }
                Notice::Started(priority, progress) => {
                    analysis.on_started(priority, progress, lang);
                }
                Notice::Finished(priority, search) => {
                    if arena_active.get_untracked() {
                        return;
                    }
                    analysis.on_finished(priority, search, lang);
                }
                Notice::Practice(id, decision) if id != "local-position" => {
                    opponent_decision.set(Some((id, decision)));
                }
                Notice::Practice(_, decision) => {
                    analysis.on_practice(decision, lang);
                }
                Notice::Cancelled => {
                    analysis.on_cancelled(lang);
                }
                Notice::Failed(reason) => {
                    worker_failure.update(|count| *count += 1);
                    analysis.on_failed(reason);
                }
            })
        });
        if handle.is_none() {
            worker_state.set("Worker unavailable");
        }
        analysis.attach_worker(handle.clone());

        let arena = Arena::mount(
            router,
            handle,
            arena_active,
            opponent_decision as RwSignal<WorkerDecision>,
            worker_failure,
        );

        let route_reset = window_event_listener(ev::hashchange, move |_| {
            analysis.on_hash_change();
        });
        on_cleanup(move || route_reset.remove());

        let position_pair = analysis.position_pair();

        view! {
            <div class="app" data-theme=move || settings.theme() data-palette=move || settings.palette()>
                {navigation(router, arena, settings)}
                <main class="app-main">
                    {move || arena.temporary.get().then(|| view! {
                        <div class="temp-banner card" role="status">
                            <a href="#game">{lang.label(
                                "Temporary game · Download before leaving. Import later in Games.",
                                "Ván tạm · Tải bản sao trước khi thoát. Nhập lại trong Kho ván.",
                            )}</a>
                        </div>
                    })}
                    {move || match router.route.get() {
                        Route::Home => crate::home::view(arena, router).into_any(),
                        Route::Play | Route::BotProfile(_) => crate::opponents::play_view(arena).into_any(),
                        Route::PlayLocal => crate::opponents::local_play_view(arena).into_any(),
                        Route::Game => crate::opponents::game_workspace(arena).into_any(),
                        Route::Puzzles { starter, id } => {
                            if arena_active.get() {
                                active_game_guard(
                                    arena,
                                    lang.label(
                                        "Finish your active game before opening Puzzles.",
                                        "Hãy hoàn tất ván đang chơi trước khi mở Bài tập.",
                                    ),
                                ).into_any()
                            } else if starter {
                                crate::trainer::mates().into_any()
                            } else {
                                crate::trainer::view(id).into_any()
                            }
                        }
                        Route::Learn { .. } => {
                            if arena_active.get() {
                                active_game_guard(
                                    arena,
                                    lang.label(
                                        "Finish your active game before opening Study or Explorer.",
                                        "Hãy hoàn tất ván đang chơi trước khi mở Học hoặc Khai cuộc.",
                                    ),
                                ).into_any()
                            } else {
                                router.hash.with(|hash| {
                                    let target = if hash == "#learn" || hash.is_empty() {
                                        "#study"
                                    } else {
                                        hash.as_str()
                                    };
                                    crate::study_workspace::route(target, position_pair)
                                })
                            }
                        }
                        Route::Analysis if arena_active.get() => active_game_guard(
                            arena, lang.label(
                                "Finish the active game before using Analysis.",
                                "Hãy hoàn tất ván đang chơi trước khi phân tích.",
                            ),
                        ).into_any(),
                        Route::Analysis => analysis::view(analysis, arena_active, settings).into_any(),
                        Route::Games => crate::library::view().into_any(),
                        Route::Review(_) => crate::local_review::view(
                            arena.worker,
                            arena_active,
                            arena.saving,
                            arena.save_error,
                        ).into_any(),
                        Route::Profile => profile_workspace(arena, router, history).into_any(),
                        Route::Settings => settings_workspace(settings, arena.audio).into_any(),
                        #[cfg(feature = "world-explorer")]
                        Route::World(target) => {
                            if arena_active.get() {
                                active_game_guard(
                                    arena,
                                    lang.label(
                                        "Finish your active game before opening World Explorer.",
                                        "Hãy hoàn tất ván đang chơi trước khi mở Khám phá Thế giới.",
                                    ),
                                ).into_any()
                            } else {
                                crate::world_explorer::view(world, router, target).into_any()
                            }
                        }
                    }}
                    {arena.comparison_dialog()}
                    {install}
                </main>
                <div class="sr-only" aria-hidden="true">
                    <output id="worker">{worker_state}</output>
                    <output id="ui-ms">{ready_at}</output>
                    <output id="worker-ms">{elapsed}</output>
                </div>
            </div>
        }
    });
}

fn active_game_guard(arena: Arena, msg: &'static str) -> impl IntoView {
    let lang = display_language();
    view! {
        <section class="workspace-page">
            <div class="card empty-state" role="status">
                <p>{msg}</p>
                <button type="button" class="btn-primary" on:click=move |_| arena.router.go("game")>
                    {icon(ICON_PLAY, 16)}
                    {lang.label("Return to active game", "Quay lại ván đang chơi")}
                </button>
            </div>
        </section>
    }
}

fn account_link() -> Option<impl IntoView> {
    let origin = window().location().origin().ok()?;
    let pin = document()
        .get_element_by_id("account-origin")?
        .get_attribute("content")?;
    if origin != pin || !pin.starts_with("https://") {
        return None;
    }
    let lang = display_language();
    Some(view! {
        <section class="card settings-card">
            <h3>{lang.label("ChessRust account", "Tài khoản ChessRust")}</h3>
            <p>{lang.label("Local games stay on this device.", "Ván ngoại tuyến vẫn ở trên thiết bị này.")}</p>
            {document().get_element_by_id("online-play").map(|_|view!{<a class="btn-primary" href="/online.html">{lang.label("Play Online","Chơi trực tuyến")}</a>})}
            <a href="/account.html" target="_blank" rel="noopener noreferrer">
                {lang.label("Sign in or manage account ↗", "Đăng nhập hoặc quản lý tài khoản ↗")}
            </a>
        </section>
    })
}

fn profile_workspace(
    arena: Arena,
    router: Router,
    history: StoredValue<crate::history::Navigation>,
) -> impl IntoView {
    let lang = display_language();
    let bot_slug = RwSignal::new("");
    view! {
        <section id="profile-workspace" class="workspace-page" aria-labelledby="profile-title">
            {page_header_plain(
                "profile-title",
                lang.label("Profile & Statistics", "Hồ sơ & Thống kê"),
                lang.label(
                    "Personal offline practice records, opponent encounters and verified simulated history.",
                    "Lịch sử đấu tập cá nhân ngoại tuyến, đối đầu và kho ván mô phỏng đã xác minh.",
                ),
            )}
            {account_link()}
            <div class="card">
                {crate::history::view(history, bot_slug, arena.profiles, move |slug| router.open_bot(slug))}
            </div>
        </section>
    }
}

fn settings_workspace(settings: Settings, audio: crate::audio::Audio) -> impl IntoView {
    let lang = display_language();
    let open_settings = move || {
        leptos::leptos_dom::helpers::request_animation_frame(move || {
            if let Some(el) = document().get_element_by_id("settings") {
                let _ = el.set_attribute("open", "");
            }
        });
    };
    open_settings();
    view! {
        <section id="settings-workspace" class="workspace-page settings-page" aria-labelledby="settings-page-title">
            {page_header_plain(
                "settings-page-title",
                lang.label("Settings", "Cài đặt"),
                lang.label(
                    "Appearance, board and pieces, audio, accessibility and local privacy.",
                    "Giao diện, bàn cờ và quân cờ, âm thanh, trợ năng và quyền riêng tư cục bộ.",
                ),
            )}
            {account_link()}
            {settings.controls()}
            <section class="card settings-card" id="game-audio" aria-labelledby="audio-settings-title">
                <h3 id="audio-settings-title">{lang.label("Sound and haptics", "Âm thanh và rung")}</h3>
                <div class="audio-controls-grid">
                    {audio.controls()}
                </div>
            </section>
            <section class="card settings-card" aria-labelledby="language-about-title">
                <h3 id="language-about-title">{lang.label("Language, data & about", "Ngôn ngữ, dữ liệu & thông tin")}</h3>
                <p id="app-version"><strong>"ChessRust " {env!("CARGO_PKG_VERSION")}</strong>
                    " · " {lang.label("Testing release", "Bản thử nghiệm")}
                </p>
                <p class="muted">{format!(
                    "{}: {}",
                    lang.label("Active display language (follows browser locale)", "Ngôn ngữ hiển thị hiện tại (theo trình duyệt)"),
                    lang.label("English", "Tiếng Việt"),
                )}</p>
                <p class="muted">{lang.label(
                    "ChessRust · GPL-3.0-or-later · Local games, studies and FSRS cards are stored exclusively on this device unless exported.",
                    "ChessRust · GPL-3.0-or-later · Ván đấu, bài học và thẻ FSRS được lưu cục bộ trên thiết bị này cho đến khi bạn xuất tệp.",
                )}</p>
            </section>
        </section>
    }
}

const TOOLS_ENTRY: &str = "chessrust-tools";

fn tools_open() -> bool {
    document()
        .get_element_by_id("more-tools")
        .is_some_and(|el| el.matches(":popover-open").unwrap_or(false))
}

fn tools_entry(history: &web_sys::History) -> bool {
    history.state().ok().and_then(|s| s.as_string()).as_deref() == Some(TOOLS_ENTRY)
}

fn toggle_tools() {
    if let Some(button) = document()
        .get_element_by_id("tools-toggle")
        .and_then(|node| wasm_bindgen::JsCast::dyn_into::<web_sys::HtmlElement>(node).ok())
    {
        button.click();
    }
}

fn tools_changed(_: ev::Event) {
    if let Ok(history) = window().history() {
        match (tools_open(), tools_entry(&history)) {
            (true, false) => {
                let _ = history.push_state(&TOOLS_ENTRY.into(), "");
            }
            (false, true) => {
                let _ = history.back();
            }
            _ => {}
        }
    }
}

fn navigation(router: Router, arena: Arena, settings: Settings) -> impl IntoView {
    let language = display_language();
    let label = move |en, vi| language.label(en, vi);
    let history = window_event_listener(ev::popstate, move |_| {
        if let Ok(history) = window().history()
            && tools_open() != tools_entry(&history)
        {
            toggle_tools();
        }
    });
    on_cleanup(move || history.remove());

    let active_section = move || router.route.with(Route::nav_section);
    let nav_links = [
        (
            "home",
            "#home",
            label("Home", "Trang chủ"),
            ICON_HOME,
            false,
        ),
        ("play", "#play", label("Play", "Chơi"), ICON_PLAY, false),
        (
            "puzzles",
            "#train/mate",
            label("Puzzles", "Bài tập"),
            ICON_PUZZLE,
            false,
        ),
        ("learn", "#study", label("Learn", "Học"), ICON_LEARN, true),
        (
            "analysis",
            "#analysis",
            label("Analysis", "Phân tích"),
            ICON_ANALYSIS,
            true,
        ),
        (
            "games",
            "#games",
            label("Games", "Ván cờ"),
            ICON_GAMES,
            false,
        ),
        (
            "profile",
            "#profile",
            label("Profile", "Hồ sơ"),
            ICON_PROFILE,
            true,
        ),
        #[cfg(feature = "world-explorer")]
        (
            "world",
            "#world",
            label("World", "Thế giới"),
            crate::ui::ICON_GLOBE,
            true,
        ),
    ];

    view! {
        <header class="app-header" lang=language.code()>
            <div class="header-inner">
                <div class="brand-row">
                    <a class="brand-link" href="#home" on:click=move |event| {
                        event.prevent_default();
                        router.go("home");
                    }>
                        <h1 aria-label="ChessRust">"Chess"<span>"Rust"</span></h1>
                    </a>
                    <div class="mobile-header-actions">
                        {move || (arena.has_live_game() && !matches!(router.route.get(), Route::Game)).then(|| view! {
                            <button type="button" class="btn-primary btn-sm" on:click=move |_| router.go("game")>
                                {icon(ICON_PLAY, 14)}
                                {label("Game", "Ván")}
                            </button>
                        })}
                        <a class="mobile-settings-btn" href="#settings"
                            aria-label=label("Settings", "Cài đặt")
                            aria-current=move || (active_section() == "settings").then_some("page")
                            on:click=move |event| {
                                event.prevent_default();
                                router.go("settings");
                            }>
                            {icon(ICON_SETTINGS, 20)}
                        </a>
                    </div>
                </div>

                <nav class="primary-nav" aria-label=label("Main", "Điều hướng chính")>
                    {nav_links.into_iter().map(|(section, href, text, icon_path, desktop_only)| view! {
                        <a class="nav-item" class:nav-desktop-only=desktop_only href=href
                            aria-current=move || (active_section() == section).then_some("page")
                            on:click=move |event| {
                                event.prevent_default();
                                router.go(href);
                            }>
                            {icon(icon_path, 20)}
                            <span class="nav-label">{text}</span>
                            {(section == "play").then_some(move || arena.has_live_game().then(|| view! {
                                <span class="live-dot" aria-hidden="true"></span>
                            }))}
                        </a>
                    }).collect_view()}
                    <button type="button" id="tools-toggle" class="nav-item nav-mobile-only" popovertarget="more-tools">
                        {icon(ICON_MORE, 20)}
                        <span class="nav-label">{label("More", "Thêm")}</span>
                    </button>
                </nav>

                <div class="sidebar-footer">
                    <a class="nav-item" href="#settings"
                        aria-current=move || (active_section() == "settings").then_some("page")
                        on:click=move |event| {
                            event.prevent_default();
                            router.go("#settings");
                        }>
                        {icon(ICON_SETTINGS, 20)}
                        <span class="nav-label">{label("Settings", "Cài đặt")}</span>
                    </a>
                    <button type="button" class="nav-item theme-cycle-btn"
                        aria-label=label("Switch theme", "Đổi giao diện")
                        on:click=move |_| settings.cycle_theme()>
                        {icon(ICON_SUN_MOON, 20)}
                        <span class="nav-label">{move || match settings.theme() {
                            "dark" => label("Theme: Dark", "Giao diện: Tối"),
                            "light" => label("Theme: Light", "Giao diện: Sáng"),
                            _ => label("Theme: System", "Giao diện: Hệ thống"),
                        }}</span>
                    </button>
                </div>

                <div id="more-tools" popover="auto" on:toggle=tools_changed>
                    {[
                        ("#analysis", label("Analysis", "Phân tích")),
                        ("#study", label("Learn · Studies", "Học · Bài học")),
                        ("#explorer", label("Opening Explorer", "Khai cuộc")),
                        #[cfg(feature = "world-explorer")]
                        ("#world", label("World Explorer", "Khám phá Thế giới")),
                        ("#profile", label("Profile & Stats", "Hồ sơ & Thống kê")),
                        ("#play/local", label("Local Two Players", "Hai người tại chỗ")),
                        ("#settings", label("Settings", "Cài đặt")),
                    ].into_iter().map(|(href, text)| view! {
                        <a href=href on:click=move |event| {
                            event.prevent_default();
                            if tools_open() { toggle_tools(); }
                            router.go(href);
                        }>{text}</a>
                    }).collect_view()}
                </div>
            </div>
        </header>
    }
}
