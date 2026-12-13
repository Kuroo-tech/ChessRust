use chess_core::{GameId, Position, Rating, Revision, Variant, worker};
use chess_ui::interaction::{BoardInteraction, ContextKey, Mode, MoveRequest};
use leptos::{
    ev, leptos_dom::helpers::window_event_listener, mount::mount_to_body, prelude::*,
    task::spawn_local,
};

use crate::worker_client::{Client, Notice, Priority};
use crate::{
    board::{self, Frame},
    settings::Settings,
};

pub fn mount() {
    mount_to_body(|| {
        let settings = Settings::mount();
        let lang = crate::settings::display_language();
        let storage = RwSignal::new("opening");
        let worker_state = RwSignal::new("starting");
        let status = RwSignal::new(lang.label("Idle", "Chờ").to_owned());
        let result = RwSignal::new(String::new());
        let elapsed = RwSignal::new(0.0);
        let clock = web_sys::window().and_then(|window| window.performance());
        let ready_at = clock.as_ref().map_or(0.0, |clock| clock.now());

        spawn_local(async move {
            storage.set(chess_store::web::probe().await.unwrap_or("error"));
        });
        let arena_active = RwSignal::new(false);
        let install = crate::update::browser::panel(arena_active);
        let opponent_decision = RwSignal::new(None);
        let worker_failure = RwSignal::new(0_u64);
        let handle = clock.and_then(|clock| {
            Client::mount(clock, move |event| match event {
                Notice::Ready(ms) => {
                    worker_state.set("compat");
                    elapsed.set(ms);
                }
                Notice::Started(priority, progress) => {
                    status.set(format!(
                        "{} · {} {} · {} {}",
                        label(priority, lang),
                        lang.label("Depth", "Độ sâu"),
                        progress.completed_depth,
                        progress.nodes,
                        lang.label("nodes", "nút"),
                    ));
                }
                Notice::Finished(priority, search) => {
                    if arena_active.get_untracked() {
                        return;
                    }
                    status.set(format!(
                        "{} {}",
                        label(priority, lang),
                        lang.label("complete", "hoàn tất"),
                    ));
                    result.set(search.best_move.unwrap_or_else(|| {
                        lang.label("Terminal position", "Thế cờ kết thúc").into()
                    }));
                }
                Notice::Practice(id, decision) if id != "local-position" => {
                    opponent_decision.set(Some((id, decision)));
                }
                Notice::Practice(_, decision) => {
                    status.set(lang.label("Practice decision", "Nước đi luyện tập").into());
                    result.set(match decision.action {
                        worker::BotAction::Play { r#move } => r#move,
                        worker::BotAction::ClaimDraw { .. } => {
                            lang.label("Claim draw", "Đòi hòa").into()
                        }
                        worker::BotAction::AcceptDraw {} => {
                            lang.label("Accept draw", "Chấp nhận hòa").into()
                        }
                        worker::BotAction::Resign {} => lang.label("Resign", "Đầu hàng").into(),
                        worker::BotAction::Terminal {} => {
                            lang.label("Terminal position", "Thế cờ kết thúc").into()
                        }
                    });
                }
                Notice::Cancelled => {
                    status.set(lang.label("Cancelled", "Đã hủy").into());
                    result.set(String::new());
                }
                Notice::Failed(reason) => {
                    worker_failure.update(|count| *count += 1);
                    status.set(reason.into());
                    result.set(String::new());
                }
            })
        });
        if handle.is_none() {
            worker_state.set("Worker unavailable");
        }

        let fen = RwSignal::new(Position::default().to_string());
        let variant = RwSignal::new(Variant::Standard);
        let start = {
            let handle = handle.clone();
            move |priority, practice: bool| {
                if arena_active.get_untracked() {
                    return;
                }
                let Some(handle) = handle.as_ref() else {
                    return;
                };
                let Ok(root) =
                    Position::from_variant_fen(variant.get_untracked(), &fen.get_untracked())
                else {
                    status.set(lang.label("Invalid position", "Thế cờ không hợp lệ").into());
                    return;
                };
                let request = worker::Search {
                    variant: root.variant().into(),
                    initial_fen: root.to_string(),
                    history: Vec::new(),
                    budget: worker::Budget {
                        max_nodes: if practice {
                            20_000
                        } else if priority == Priority::Play {
                            4000
                        } else {
                            1_500_000
                        },
                        max_depth: if practice {
                            5
                        } else if priority == Priority::Play {
                            4
                        } else {
                            12
                        },
                        deadline_ms: None,
                        multi_pv: if practice { 3 } else { 1 },
                        memory_cap_bytes: (1 << 20) + (1 << 18),
                        thread_cap: 1,
                    },
                };
                result.set(String::new());
                status.set(lang.label("Queued", "Đang xếp hàng").into());
                let bot = practice.then_some(worker::BotOptions {
                    policy_version: worker::BOT_POLICY_VERSION,
                    target: Rating::INITIAL,
                    style: worker::PlayStyle::Balanced,
                    seed: 1,
                    turn_started_ms: 0,
                    flag_at_ms: None,
                    opponent_ms: None,
                    offered_draw: false,
                    previous: None,
                });
                Client::enqueue(
                    handle,
                    priority,
                    "local-position".into(),
                    root,
                    request,
                    bot,
                );
            }
        };
        let arena_worker = handle.clone();
        let worker_for_edits = StoredValue::new_local(handle);
        let invalidate = move || {
            if arena_active.get_untracked() {
                return;
            }
            worker_for_edits.with_value(|worker| {
                if let Some(handle) = worker {
                    Client::stop(handle);
                }
            });
        };
        let review = start.clone();
        let practice = start.clone();

        let state = RwSignal::new(BoardInteraction::default());
        let route = window_event_listener(ev::hashchange, move |_| {
            state.update(|input| input.position_changed(false));
        });
        on_cleanup(move || route.remove());
        let revision = RwSignal::new(Revision(0));
        let transition = RwSignal::new(None);
        let key = move || ContextKey {
            game: GameId(0),
            revision: revision.get(),
            variant: variant.get(),
        };
        let reset = move || {
            revision.update(|value| value.0 = value.0.saturating_add(1));
            transition.set(None);
            state.update(|input| input.position_changed(false));
        };
        let play = Callback::new(move |request: MoveRequest| {
            if arena_active.get_untracked() || request.key != untrack(key) {
                return;
            }
            let Ok(before) = Position::from_variant_fen(request.key.variant, &fen.get_untracked())
            else {
                return;
            };
            if let Ok(after) = before.after(request.mv) {
                invalidate();
                transition.set(crate::board_model::Transition::legal(&before, request.mv));
                fen.set(after.to_string());
                revision.update(|value| value.0 = value.0.saturating_add(1));
                state.update(|input| input.position_changed(true));
            }
        });
        let frame = Signal::derive(move || {
            Position::from_variant_fen(variant.get(), &fen.get())
                .ok()
                .map(|position| Frame {
                    position,
                    transition: transition.get(),
                    inspect_targets: !arena_active.get(),
                })
        });
        let controls = board::Controls {
            access: Signal::derive(move || {
                Some(board::Access {
                    key: key(),
                    mode: Mode::Analysis,
                    available: !arena_active.get(),
                })
            }),
            interaction: state,
            play,
            premove: false,
            save: None,
            suggestions: None,
        };
        let facing = board::facing(chess_core::Color::White, settings);
        view! {
            <div class="app" data-theme=move || settings.theme() data-palette=move || settings.palette()>
            {navigation()}
            <main>
                {crate::opponents::view(arena_worker, arena_active, opponent_decision, worker_failure)}
                {crate::library::routes(arena_active, Signal::derive(move || (variant.get(), fen.get())))}
                <section id="analysis" aria-labelledby="analysis-title">
                <h2 id="analysis-title">{lang.label("Position analysis", "Phân tích thế cờ")}</h2>
                <div class="workspace">
                <div class="board-column">
                    {board::interactive_board(frame, facing, controls)}
                    <p role="status">{move || frame.with(|f| f.is_none().then_some(lang.label("Enter a valid FEN for this variant.", "Nhập FEN hợp lệ cho biến thể này.")))}</p>
                </div>
                <div class="side-panel panel analysis-controls">
                <dl class="system-status">
                    <dt>{lang.label("Local storage", "Lưu trữ cục bộ")}</dt><dd id="storage">{storage}</dd>
                    <dt>{lang.label("Engine worker", "Luồng máy cờ")}</dt><dd id="worker">{worker_state}</dd>
                </dl>
                {board::flip_button(settings)}
                <label for="variant">{lang.label("Variant", "Biến thể")}</label>
                <select id="variant" on:change=move |event| {
                    variant.set(if event_target_value(&event) == "chess960" {
                        Variant::Chess960
                    } else {
                        Variant::Standard
                    });
                    reset();
                    invalidate();
                }>
                    <option value="standard">{lang.label("Standard", "Tiêu chuẩn")}</option>
                    <option value="chess960">"Chess960"</option>
                </select>
                <label for="position">{lang.label("Position (FEN)", "Thế cờ (FEN)")}</label>
                <input id="position" maxlength="256" prop:value=move || fen.get() on:input=move |event| {
                    fen.set(event_target_value(&event));
                    reset();
                    invalidate();
                }/>
                <div class="button-row">
                    <a href="#study/position">{lang.label("Study this position", "Học thế cờ này")}</a>
                    <button id="play" on:click=move |_| start(Priority::Play, false)>{lang.label("Play search", "Tìm nước đi")}</button>
                    <button id="review" on:click=move |_| review(Priority::Review, false)>{lang.label("Review search", "Phân tích sâu")}</button>
                    <button id="practice" on:click=move |_| practice(Priority::Play, true)>{lang.label("AI practice move", "Nước tập AI")}</button>
                    <button id="stop" on:click=move |_| invalidate()>{lang.label("Stop", "Dừng")}</button>
                </div>
                <p id="search-status" aria-live="polite">{status}</p>
                <output id="search-result">{result}</output>
                <output id="ui-ms" hidden>{ready_at}</output>
                <output id="worker-ms" hidden>{elapsed}</output>
                </div>
                </div>
                </section>
                {settings.controls()}
                {install}
            </main>
            </div>
        }
    });
}

fn label(priority: Priority, lang: crate::settings::DisplayLanguage) -> &'static str {
    match priority {
        Priority::Play => lang.label("Play", "Đấu"),
        Priority::Review => lang.label("Review", "Xem lại"),
    }
}

fn destination() -> &'static str {
    let hash = window().location().hash().unwrap_or_default();
    match hash.split('/').next() {
        Some("#library" | "#review") => "library",
        Some("#study" | "#explorer") => "study",
        Some("#train") => "train",
        Some("#analysis") => "analysis",
        Some("#settings") => "settings",
        _ => "opponents",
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

// Keep Back scoped to the menu without changing the hash or remounting the workspace.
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

fn navigation() -> impl IntoView {
    let language = crate::settings::display_language();
    let label = move |en, vi| language.label(en, vi);
    let history = window_event_listener(ev::popstate, move |_| {
        if let Ok(history) = window().history()
            && tools_open() != tools_entry(&history)
        {
            toggle_tools();
        }
    });
    on_cleanup(move || history.remove());
    let current = RwSignal::new(destination());
    let listener = window_event_listener(ev::hashchange, move |_| {
        current.set(destination());
        let route = window().location().hash().unwrap_or_default();
        leptos::leptos_dom::helpers::request_animation_frame(move || {
            // A child view may already have accepted input while the route was mounting.
            if route != window().location().hash().unwrap_or_default()
                || route.starts_with("#study/")
            {
                return;
            }
            let target = match destination() {
                "train" => "trainer",
                "study" if document().get_element_by_id("explorer").is_some() => "explorer",
                "library" if document().get_element_by_id("local-review").is_some() => {
                    "local-review"
                }
                id => id,
            };
            if let Some(section) = document().get_element_by_id(target) {
                if section.matches(":focus-within").unwrap_or(false) {
                    return;
                }
                if target == "settings" {
                    let _ = section.set_attribute("open", "");
                }
                let _ = section.set_attribute("tabindex", "-1");
                if let Some(element) =
                    wasm_bindgen::JsCast::dyn_ref::<web_sys::HtmlElement>(&section)
                {
                    let _ = element.focus();
                }
                section.scroll_into_view();
            }
        });
    });
    on_cleanup(move || listener.remove());
    let icon = |path: &'static str| {
        view! {
            <svg viewBox="0 0 24 24" width="22" height="22" aria-hidden="true" fill="none"
                stroke="currentColor" stroke-width="1.8" stroke-linejoin="round" stroke-linecap="round">
                <path d=path/>
            </svg>
        }
    };
    let link = move |id: &'static str, label: &'static str, path| {
        view! {
            <a href=format!("#{id}") aria-current=move || (current.get()==id).then_some("page")>
                {icon(path)}{label}
            </a>
        }
    };
    view! {
        <header class="app-header" lang=language.code()>
            <div class="header-inner">
                <h1>"Chess"<span>"Rust"</span></h1>
                <nav aria-label=label("Main","Điều hướng chính")>
                    {link("opponents",label("Play","Chơi"),"M6 3L20 12L6 21Z")}
                    {link("library",label("Library","Thư viện"),"M4 4V20M9 4V20M14 4L20 20")}
                    {link("train",label("Train","Luyện"),"M12 2V6M12 18V22M2 12H6M18 12H22M20 12A8 8 0 1 1 4 12A8 8 0 1 1 20 12M11 12H13")}
                    {link("study",label("Study","Học"),"M12 6Q7 3 2 5V19Q7 17 12 20Q17 17 22 19V5Q17 3 12 6V20")}
                    <button type="button" id="tools-toggle" popovertarget="more-tools">
                        {icon("M4 12H5M11 12H12M18 12H19")}{label("More","Thêm")}
                    </button>
                </nav>
                <div id="more-tools" popover="auto" on:toggle=tools_changed>
                    {[("#analysis",label("Position analysis","Phân tích thế cờ")), ("#explorer",label("Opening Explorer","Khai cuộc")), ("#opponents",label("Opponents","Đối thủ"))].into_iter().map(|(href, text)| view!{
                        <a href=href on:click=move |event| {
                            if window().history().is_ok_and(|h| tools_entry(&h)) {
                                event.prevent_default();
                                if window().location().hash().ok().as_deref()!=Some(href) {
                                    let _ = window().location().replace(href);
                                }
                            }
                            if tools_open() { toggle_tools(); }
                        }>{text}</a>
                    }).collect_view()}
                </div>
                <a class="settings-link" href="#settings" aria-current=move || (current.get()=="settings").then_some("page")
                    on:click=move |_| {
                        if let Some(settings) = document().get_element_by_id("settings") {
                            let _ = settings.set_attribute("open", "");
                        }
                    }>
                    {icon("M3 7H8M12 7H21M3 17H13M17 17H21M12 7A2 2 0 1 1 8 7A2 2 0 1 1 12 7M17 17A2 2 0 1 1 13 17A2 2 0 1 1 17 17")}
                    {label("Settings","Cài đặt")}
                </a>
            </div>
        </header>
    }
}
