use std::{
    cell::RefCell,
    collections::{HashMap, VecDeque},
    time::Duration,
};

use chess_bot::{ColorChoice, universe::PendingPractice};
use chess_core::{
    Action, BotId, Color, MonotonicMs, RealtimePreset, Variant,
    universe::{BotProfile, OpponentProfiles},
    worker,
};
use chess_store::{Page, ProfileUpdate, StorageError};
use chess_ui::interaction::{BoardInteraction, ContextKey};
use leptos::{
    ev,
    leptos_dom::helpers::{set_interval_with_handle, window_event_listener},
    prelude::*,
    task::spawn_local,
};
use wasm_bindgen::{JsCast, JsValue};

use crate::{
    audio::Audio,
    game_lease::GameLease,
    local_game::{GameWrite, LocalGame},
    worker_client::Handle,
};

mod game_view;
mod persistence;
mod roster;
mod session;

pub(super) const PAGE_SIZE: usize = 12;
pub(super) const CHECKPOINT_MS: u64 = 10_000;

#[derive(Clone, Copy)]
pub(super) enum StartChoice {
    Find,
    Challenge(BotId),
    Hotseat,
    Rematch,
}

pub type WorkerDecision = Option<(String, worker::BotResponse)>;

#[derive(Clone, Copy)]
pub(super) struct Arena {
    pub worker: StoredValue<Option<Handle>, LocalStorage>,
    pub active: RwSignal<bool>,
    pub pending: RwSignal<Option<PendingPractice>>,
    pub game: RwSignal<Option<LocalGame>>,
    pub now: RwSignal<MonotonicMs>,
    pub variant: RwSignal<Variant>,
    pub time: RwSignal<Option<RealtimePreset>>,
    pub color: RwSignal<ColorChoice>,
    pub message: RwSignal<&'static str>,
    pub route: RwSignal<&'static str>,
    pub profiles: RwSignal<Option<OpponentProfiles>>,
    pub favorite_writing: RwSignal<bool>,
    pub saving: RwSignal<bool>,
    pub save_error: RwSignal<Option<StorageError>>,
    pub expected_revision: StoredValue<Option<u64>>,
    pub session: StoredValue<u64>,
    pub sequence: StoredValue<u64>,
    pub temporary: RwSignal<bool>,
    pub comparison: RwSignal<Option<(chess_store::records::Record, String)>>,
    pub writes: StoredValue<VecDeque<(u64, GameWrite)>>,
    pub checkpoint: StoredValue<MonotonicMs>,
    pub recovery: RwSignal<Option<Page>>,
    pub lease: StoredValue<Option<GameLease>, LocalStorage>,
    pub previous: StoredValue<Option<worker::BotPrevious>>,
    pub search_key: StoredValue<Option<ContextKey>>,
    pub interaction: RwSignal<BoardInteraction>,
    pub cursor: RwSignal<Option<usize>>,
    pub quick_sheet: RwSignal<Option<Color>>,
    pub profile_focus: StoredValue<Option<web_sys::HtmlElement>, LocalStorage>,
    pub confirm: RwSignal<Option<Action>>,
    pub zen: RwSignal<bool>,
    pub audio: Audio,
    pub low_time: StoredValue<[bool; 2]>,
}

pub(super) fn time_now() -> MonotonicMs {
    window().performance().map_or(MonotonicMs(0), |clock| {
        MonotonicMs((clock.time_origin() + clock.now()) as u64)
    })
}

pub(crate) fn avatar(bot: &BotProfile) -> String {
    thread_local! {
        static CACHE: RefCell<HashMap<[u8; 16], String>> = RefCell::new(HashMap::new());
    }
    CACHE.with(|cache| {
        cache
            .borrow_mut()
            .entry(bot.id.0)
            .or_insert_with(|| {
                // The browser encodes only immutable ASCII SVG resources embedded at build time.
                let svg = window().btoa(bot.avatar).unwrap_or_default();
                format!("data:image/svg+xml;base64,{svg}")
            })
            .clone()
    })
}

fn opponent_path() -> &'static str {
    let path = window().location().pathname().unwrap_or_default();
    let Some(slug) = path.strip_prefix("/opponents/") else {
        return "";
    };
    BotProfile::by_slug(slug).map_or("missing", |bot| bot.slug)
}

impl Arena {
    pub(super) fn open(self, slug: &'static str) {
        let path = if slug.is_empty() {
            "/".into()
        } else {
            format!("/opponents/{slug}")
        };
        if window().location().pathname().ok().as_deref() == Some(path.as_str())
            && window().location().hash().is_ok_and(|hash| hash.is_empty())
        {
            return;
        }
        let _ = window()
            .history()
            .and_then(|history| history.push_state_with_url(&JsValue::NULL, "", Some(&path)));
        self.interaction
            .update(|input| input.position_changed(false));
        self.route.set(slug);
    }

    pub(super) fn open_profile(self, color: Color) {
        self.profile_focus.set_value(
            document()
                .active_element()
                .and_then(|element| element.dyn_into().ok()),
        );
        self.quick_sheet.set(Some(color));
    }

    pub(super) fn close_profile(self) {
        self.quick_sheet.set(None);
        if let Some(target) = self.profile_focus.try_update_value(Option::take).flatten() {
            let _ = target.focus();
        }
    }

    pub(super) fn ready_for_game(self) -> bool {
        !self.active.get() && !self.saving.get() && self.save_error.with(Option::is_none)
    }

    pub(super) fn mark_opponent(self, id: BotId, rival: bool) {
        if self.favorite_writing.get_untracked() {
            return;
        }
        let selected = self.profiles.with_untracked(|p| {
            p.as_ref().map(|profiles| {
                let selected = if rival {
                    profiles.marked_rivals()
                } else {
                    profiles.favorites()
                };
                !selected.contains(&id)
            })
        });
        if let Some(selected) = selected {
            self.favorite_writing.set(true);
            spawn_local(async move {
                let update = if rival {
                    ProfileUpdate::Rival { bot: id, selected }
                } else {
                    ProfileUpdate::Favorite { bot: id, selected }
                };
                match chess_store::web::profiles(Some(update)).await {
                    Ok(profiles) => self.profiles.set(Some(profiles)),
                    Err(_) => self.message.set(crate::settings::display_language().label(
                        "Could not save opponent preference",
                        "Không thể lưu tùy chọn đối thủ",
                    )),
                }
                self.favorite_writing.set(false);
            });
        }
    }
}

pub fn view(
    worker: Option<Handle>,
    active: RwSignal<bool>,
    decision: RwSignal<WorkerDecision>,
    worker_failure: RwSignal<u64>,
) -> impl IntoView {
    let arena = Arena {
        worker: StoredValue::new_local(worker),
        active,
        pending: RwSignal::new(None),
        game: RwSignal::new(None),
        now: RwSignal::new(time_now()),
        variant: RwSignal::new(Variant::Standard),
        time: RwSignal::new(None),
        color: RwSignal::new(ColorChoice::White),
        message: RwSignal::new(""),
        route: RwSignal::new(opponent_path()),
        profiles: RwSignal::new(None),
        favorite_writing: RwSignal::new(false),
        saving: RwSignal::new(false),
        save_error: RwSignal::new(None),
        expected_revision: StoredValue::new(None),
        session: StoredValue::new(0),
        sequence: StoredValue::new(0),
        temporary: RwSignal::new(false),
        comparison: RwSignal::new(None),
        writes: StoredValue::new(VecDeque::new()),
        checkpoint: StoredValue::new(time_now()),
        recovery: RwSignal::new(None),
        lease: StoredValue::new_local(None),
        previous: StoredValue::new(None),
        search_key: StoredValue::new(None),
        cursor: RwSignal::new(None),
        quick_sheet: RwSignal::new(None),
        profile_focus: StoredValue::new_local(None),
        confirm: RwSignal::new(None),
        zen: RwSignal::new(false),
        audio: Audio::new(),
        low_time: StoredValue::new([false; 2]),
        interaction: RwSignal::new(BoardInteraction::default()),
    };
    let listener = window_event_listener(ev::popstate, move |_| {
        arena
            .interaction
            .update(|input| input.position_changed(false));
        arena.route.set(opponent_path());
    });
    let hidden = window_event_listener(ev::pagehide, move |event| {
        arena.checkpoint_now();
        arena
            .interaction
            .update(|input| input.position_changed(false));
        if js_sys::Reflect::get(event.as_ref(), &"persisted".into())
            .ok()
            .and_then(|value| value.as_bool())
            != Some(true)
        {
            arena.lease.set_value(None);
        }
    });
    let visibility = window_event_listener(ev::visibilitychange, move |_| arena.checkpoint_now());
    let leave = window_event_listener(ev::beforeunload, move |event| {
        if arena.active.get_untracked()
            || arena.temporary.get_untracked()
            || arena.saving.get_untracked()
            || arena.save_error.get_untracked().is_some()
        {
            arena.checkpoint_now();
            event.prevent_default();
            event.set_return_value("A local game is active or unsaved");
        }
    });
    let zen_key = window_event_listener(ev::keydown, move |event| {
        if event.key() != "Escape" {
            return;
        }
        if arena.quick_sheet.get_untracked().is_some() {
            arena.close_profile();
        } else if arena.confirm.get_untracked().is_some() {
            arena.confirm.set(None);
        } else if arena.zen.get_untracked() {
            arena.zen.set(false);
        }
    });
    on_cleanup(move || {
        listener.remove();
        hidden.remove();
        visibility.remove();
        leave.remove();
        zen_key.remove();
    });
    arena.load_recovery(None);
    Effect::new(move |_| {
        if worker_failure.get() > 0 {
            arena.worker_failed();
        }
    });
    if let Ok(timer) = set_interval_with_handle(move || arena.tick(), Duration::from_millis(50)) {
        on_cleanup(move || timer.clear());
    }
    let lang = crate::settings::display_language();
    spawn_local(async move {
        match chess_store::web::profiles(None).await {
            Ok(profiles) => arena.profiles.set(Some(profiles)),
            Err(_) => arena.message.set(lang.label(
                "Local opponent profiles unavailable",
                "Hồ sơ đối thủ cục bộ không khả dụng",
            )),
        }
    });
    Effect::new(move |_| {
        let available = decision.with(Option::is_some);
        if available
            && let Some((id, decision)) = decision.try_update_untracked(Option::take).flatten()
        {
            spawn_local(async move {
                arena.receive(&id, decision);
            });
        }
    });
    let route_change = window_event_listener(ev::hashchange, move |_| {
        arena
            .interaction
            .update(|input| input.position_changed(false));
    });
    on_cleanup(move || route_change.remove());
    let page = RwSignal::new(0);
    let displayed_game = Memo::new(move |_| arena.game.with(|g| g.as_ref().map(|g| g.board.id())));

    view! {
        {move || arena.temporary.get().then(|| view! {
            <p role="status" class="panel"><a href="#opponents">{lang.label("Temporary game · Download before leaving. Import later in Library.", "Ván tạm · Tải bản sao trước khi thoát. Nhập lại trong Thư viện.")}</a></p>
        })}
        <section id="opponents" aria-labelledby="opponents-heading">
            <h2 id="opponents-heading">{lang.label("Offline play", "Chơi ngoại tuyến")}</h2>
            <div class="practice-setup panel">
                <p><strong>{lang.label("Unrated", "Không tính Elo")}</strong>" "{lang.label(
                    "Offline games never change Elo. AI practice target 1200.",
                    "Ván ngoại tuyến không bao giờ đổi Elo. Mức tập AI mục tiêu 1200.",
                )}</p>
                <label for="opponent-variant">{lang.label("Practice variant", "Biến thể")}</label>
                <select id="opponent-variant" on:change=move |event| {
                    arena.variant.set(if event_target_value(&event) == "960" { Variant::Chess960 } else { Variant::Standard });
                }>
                    <option value="standard">{lang.label("Standard", "Tiêu chuẩn")}</option><option value="960">"Chess960"</option>
                </select>
                <label for="opponent-time">{lang.label("Time", "Thời gian")}</label>
                <select id="opponent-time" on:change=move |event| {
                    arena.time.set(event_target_value(&event).parse::<usize>().ok()
                        .and_then(|index| RealtimePreset::ALL.get(index).copied()));
                }>
                    <option value="">{lang.label("Untimed", "Không đồng hồ")}</option>
                    {RealtimePreset::ALL.into_iter().enumerate().map(|(index, preset)| {
                        let t = preset.time_control();
                        view! { <option value=index.to_string()>{format!("{}+{}", t.base_ms / 60_000, t.increment_ms / 1000)}</option> }
                    }).collect_view()}
                </select>
                <label for="opponent-color">{lang.label("Play as", "Cầm quân")}</label>
                <select id="opponent-color" on:change=move |event| {
                    arena.color.set(match event_target_value(&event).as_str() {
                        "black" => ColorChoice::Black,
                        "random" => ColorChoice::Random,
                        _ => ColorChoice::White,
                    });
                }>
                    <option value="white">{lang.label("White", "Trắng")}</option>
                    <option value="black">{lang.label("Black", "Đen")}</option>
                    <option value="random">{lang.label("Random", "Ngẫu nhiên")}</option>
                </select>
                <button id="find-opponent" disabled=move || !arena.ready_for_game() on:click=move |_| arena.request(StartChoice::Find)>{lang.label("Find practice AI", "Tìm AI đấu tập")}</button>
                <button id="start-hotseat" disabled=move || !arena.ready_for_game() on:click=move |_| arena.request(StartChoice::Hotseat)>{lang.label("Local two players", "Hai người tại chỗ")}</button>
                <div class="online-availability">
                    <button disabled aria-describedby="online-reason">{lang.label("Online play", "Chơi trực tuyến")}</button>
                    <span id="online-reason">{lang.label(
                        "Offline preview. Online matches and official Elo are unavailable.",
                        "Bản xem trước ngoại tuyến chưa hỗ trợ đấu trực tuyến và Elo chính thức.")}</span>
                </div>
                <button id="cancel-opponent" disabled=move || arena.pending.with(Option::is_none) on:click=move |_| {
                    if arena.pending.try_update(Option::take).flatten().is_some() {
                        arena.active.set(false);
                        arena.message.set(lang.label("Practice cancelled", "Đã hủy tìm trận tập"));
                    }
                }>{lang.label("Cancel practice", "Hủy đấu tập")}</button>
                {move || arena.pending.with(|pending| {
                    let pending = pending.as_ref()?;
                    let details = pending.match_details();
                    let (variant, preset) = pending.setup();
                    let bot = BotProfile::by_id(details.bot)?;
                    let time = preset.map_or_else(|| lang.label("Untimed", "Không đồng hồ").into(), |preset| {
                        let control = preset.time_control();
                        format!("{}+{}", control.base_ms / 60_000, control.increment_ms / 1_000)
                    });
                    Some(view! {
                        <div id="match-intro" role="status">
                            <span class="initials" aria-hidden="true">{lang.label("Y", "B")}</span>
                            <span>{format!("{} · {} · {} {}",
                                lang.label("You", "Bạn"),
                                lang.color(details.human_color),
                                lang.label("target", "mục tiêu"),
                                details.target.get())}</span>
                            <img src=avatar(bot) alt="" width="40" height="40"/>
                            <span>{format!("{} · AI · {} · {}", bot.handle, bot.difficulty(), lang.color(!details.human_color))}</span>
                            <span>{format!("{} · {time}", lang.variant(variant))}</span>
                            {(details.route == chess_bot::AiRoute::WidenedPractice).then_some(lang.label(
                                "Wider range · no nearby AI available",
                                "Mở rộng khoảng Elo · không có AI gần mức",
                            ))}
                        </div>
                    })
                })}
            </div>
            <p id="arena-status" aria-live="polite">{arena.message}</p>
            <p id="local-save-status" role="status">{move || {
                if arena.temporary.get() { lang.label("Temporary game · Not saved", "Ván tạm · Chưa lưu") }
                else if let Some(error) = arena.save_error.get() {
                    if error == StorageError::Version { lang.label("Unsaved · Storage version unsupported. Update the app.", "Chưa lưu · Phiên bản dữ liệu không tương thích. Hãy cập nhật ứng dụng.") }
                    else if error == StorageError::Permission { lang.label("Unsaved · Storage permission denied", "Chưa lưu · Không có quyền lưu trữ") }
                    else if error == StorageError::Capacity { lang.label("Unsaved · Storage full. Download a copy first.", "Chưa lưu · Hết dung lượng. Hãy tải bản sao trước.") }
                    else if error == StorageError::Conflict { lang.label("Unsaved · Another window changed local storage", "Chưa lưu · Cửa sổ khác đã thay đổi bộ nhớ cục bộ") }
                    else { lang.label("Unsaved · Local storage could not commit", "Chưa lưu · Bộ nhớ cục bộ không ghi được") }
                } else if arena.saving.get() { lang.label("Saving", "Đang lưu") }
                else if displayed_game.get().is_some() { lang.label("Saved on this device", "Đã lưu trên thiết bị này") }
                else { "" }
            }}</p>
            {move || matches!(arena.save_error.get(), Some(StorageError::Permission | StorageError::Unavailable | StorageError::Capacity | StorageError::Aborted)).then(|| view! {
                <button id="retry-save" disabled=move || arena.saving.get() on:click=move |_| arena.save()>{lang.label("Retry save", "Thử lưu lại")}</button>
            })}
            {move || matches!(arena.save_error.get(),Some(StorageError::Permission | StorageError::Unavailable)).then(|| view! {
                <button id="play-temporary" disabled=arena.saving on:click=move |_| {
                    if !arena.saving.get_untracked() && matches!(arena.save_error.get_untracked(), Some(StorageError::Permission | StorageError::Unavailable)) {
                        arena.temporary.set(true);
                        arena.writes.update_value(VecDeque::clear);
                        arena.save_error.set(None);
                        arena.message.set("");
                        arena.search();
                    }
                }>{lang.label("Continue without saving · Closing loses this game", "Chơi tạm · Đóng ứng dụng sẽ mất ván này")}</button>
            })}
            {move || (arena.temporary.get() || arena.save_error.get().is_some()).then(|| view! {
                <button id="export-draft" on:click=move |_| {
                    let result = arena.game.with_untracked(|game| game.as_ref()?.draft(time_now()));
                    if !result.is_some_and(|data| crate::library::download("chessrust-draft.json",&data).is_ok()) {
                        arena.message.set(lang.label("Download failed. Your draft is still here.", "Không tải được. Bản nháp vẫn còn."));
                    }
                }>{lang.label("Download a separate copy", "Tải bản sao riêng")}</button>
            })}
            {move || arena.comparison.with(|state| state.as_ref().map(|(_,summary)| {
                let dialog = NodeRef::<leptos::html::Dialog>::new();
                Effect::new(move |_| {
                    if let Some(d) = dialog.get() && d.show_modal().is_err() {
                        arena.comparison.set(None);
                        arena.message.set(lang.label("Cannot open saved game comparison", "Không mở được phần so sánh ván"));
                    }
                });
                let title = lang.label("Compare games","So sánh ván cờ");
                view! {
                    <dialog class="panel" node_ref=dialog aria-label=title on:close=move |_| arena.comparison.set(None)>
                        <h3>{title}</h3>
                        <p>{summary.clone()}</p>
                        <button id="keep-draft" autofocus on:click=move |_| arena.comparison.set(None)>{lang.label("Keep draft","Giữ bản nháp")}</button>
                        <button id="discard-draft" disabled=arena.saving on:click=move |_| arena.compare()>{lang.label("Discard draft and open saved game","Bỏ bản nháp và mở ván đã lưu")}</button>
                    </dialog>
                }
            }))}
            {move || (arena.save_error.get()==Some(StorageError::Conflict)).then(|| view! {
                <button id="compare-game" disabled=arena.saving on:click=move |_| arena.compare()>{lang.label("Compare with saved game","So sánh với ván đã lưu")}</button>
            })}
            {move || displayed_game.get().and_then(|id| arena.game.with_untracked(|game| {
                let game = game.as_ref()?;
                Some(game_view::view(arena, id, game.human()))
            }))}
            {persistence::recovery_list(arena, displayed_game)}
            {crate::local_review::view(arena.worker, active, arena.saving, arena.save_error)}
            <details id="game-audio"><summary>{lang.label("Game audio and vibration", "Âm thanh và rung")}</summary>{arena.audio.controls()}</details>
            {roster::view(arena, page)}
            {crate::history::view(arena.route, arena.profiles, move |slug| arena.open(slug))}
        </section>
    }
}
