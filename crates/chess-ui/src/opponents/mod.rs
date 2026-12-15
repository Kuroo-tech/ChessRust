use std::{
    cell::RefCell,
    collections::{HashMap, VecDeque},
    time::Duration,
};

use chess_bot::{ColorChoice, universe::PendingPractice};
use chess_core::{
    Action, BotId, Color, GameStatus, MonotonicMs, RealtimePreset, Variant,
    universe::{BotProfile, OpponentProfiles, ROSTER},
    worker,
};
use chess_store::{Page, ProfileUpdate, StorageError};
use chess_ui::interaction::{BoardInteraction, ContextKey};
use leptos::{
    either::Either,
    ev,
    leptos_dom::helpers::{set_interval_with_handle, window_event_listener},
    prelude::*,
    task::spawn_local,
};
use wasm_bindgen::JsCast;

use crate::{
    audio::Audio,
    game_lease::GameLease,
    local_game::{GameWrite, LocalGame},
    router::Router,
    settings::display_language,
    ui::{
        ICON_BOT, ICON_CLOCK, ICON_PLAY, ICON_USERS, format_time_control, icon, page_header,
        speed_category,
    },
    worker_client::Handle,
};

mod game_view;
mod persistence;
mod roster;
mod session;

pub(super) const CHECKPOINT_MS: u64 = 10_000;

#[derive(Clone, Copy)]
pub(crate) enum StartChoice {
    Find,
    Challenge(BotId),
    Hotseat,
    Rematch,
}

pub type WorkerDecision = Option<(String, worker::BotResponse)>;

#[derive(Clone, Copy)]
pub(crate) struct Arena {
    pub router: Router,
    pub worker: StoredValue<Option<Handle>, LocalStorage>,
    pub active: RwSignal<bool>,
    pub pending: RwSignal<Option<PendingPractice>>,
    pub game: RwSignal<Option<LocalGame>>,
    pub now: RwSignal<MonotonicMs>,
    pub variant: RwSignal<Variant>,
    pub time: RwSignal<Option<RealtimePreset>>,
    pub color: RwSignal<ColorChoice>,
    pub selected_bot: RwSignal<&'static str>,
    pub message: RwSignal<&'static str>,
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
                let svg = window().btoa(bot.avatar).unwrap_or_default();
                format!("data:image/svg+xml;base64,{svg}")
            })
            .clone()
    })
}

impl Arena {
    pub(crate) fn mount(
        router: Router,
        worker: Option<Handle>,
        active: RwSignal<bool>,
        decision: RwSignal<WorkerDecision>,
        worker_failure: RwSignal<u64>,
    ) -> Self {
        let initial_bot = router.bot_slug.get_untracked();
        let arena = Self {
            router,
            worker: StoredValue::new_local(worker),
            active,
            pending: RwSignal::new(None),
            game: RwSignal::new(None),
            now: RwSignal::new(time_now()),
            variant: RwSignal::new(Variant::Standard),
            time: RwSignal::new(None),
            color: RwSignal::new(ColorChoice::White),
            selected_bot: RwSignal::new(if initial_bot.is_empty() {
                ROSTER[0].slug
            } else {
                initial_bot
            }),
            message: RwSignal::new(""),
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

        Effect::new(move |_| {
            let slug = router.bot_slug.get();
            if !slug.is_empty() {
                arena.selected_bot.set(slug);
            }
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
        let visibility =
            window_event_listener(ev::visibilitychange, move |_| arena.checkpoint_now());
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
        let route_change = window_event_listener(ev::hashchange, move |_| {
            arena
                .interaction
                .update(|input| input.position_changed(false));
        });
        on_cleanup(move || {
            hidden.remove();
            visibility.remove();
            leave.remove();
            zen_key.remove();
            route_change.remove();
        });

        arena.load_recovery(None);
        Effect::new(move |_| {
            if worker_failure.get() > 0 {
                arena.worker_failed();
            }
        });
        if let Ok(timer) = set_interval_with_handle(move || arena.tick(), Duration::from_millis(50))
        {
            on_cleanup(move || timer.clear());
        }
        let lang = display_language();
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
        arena
    }

    pub(crate) fn has_live_game(self) -> bool {
        self.game.with(|g| {
            g.as_ref().is_some_and(|g| {
                matches!(
                    g.board.status(),
                    GameStatus::Ongoing | GameStatus::Paused(_)
                )
            })
        })
    }

    pub(super) fn open(self, slug: &'static str) {
        self.selected_bot.set(slug);
        self.router.open_bot(slug);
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

    pub(crate) fn ready_for_game(self) -> bool {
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
                    Err(_) => self.message.set(display_language().label(
                        "Could not save opponent preference",
                        "Không thể lưu tùy chọn đối thủ",
                    )),
                }
                self.favorite_writing.set(false);
            });
        }
    }

    pub(crate) fn comparison_dialog(self) -> impl IntoView {
        let lang = display_language();
        move || {
            self.comparison.with(|state| {
                state.as_ref().map(|(_, summary)| {
                    let dialog = NodeRef::<leptos::html::Dialog>::new();
                    Effect::new(move |_| {
                        if let Some(d) = dialog.get()
                            && d.show_modal().is_err()
                        {
                            self.comparison.set(None);
                            self.message.set(lang.label(
                                "Cannot open saved game comparison",
                                "Không mở được phần so sánh ván",
                            ));
                        }
                    });
                    let title = lang.label("Compare games", "So sánh ván cờ");
                    view! {
                        <dialog class="panel modal-dialog" node_ref=dialog aria-label=title on:close=move |_| self.comparison.set(None)>
                            <h3>{title}</h3>
                            <p>{summary.clone()}</p>
                            <div class="button-row">
                                <button type="button" id="keep-draft" class="btn-secondary" autofocus
                                    on:click=move |_| self.comparison.set(None)>{lang.label("Keep draft", "Giữ bản nháp")}</button>
                                <button type="button" id="discard-draft" class="btn-primary" disabled=self.saving
                                    on:click=move |_| self.compare()>{lang.label("Discard draft and open saved game", "Bỏ bản nháp và mở ván đã lưu")}</button>
                            </div>
                        </dialog>
                    }
                })
            })
        }
    }
}

pub(crate) fn save_banner(arena: Arena) -> impl IntoView {
    let lang = display_language();
    let displayed_game = Memo::new(move |_| arena.game.with(|g| g.as_ref().map(|g| g.board.id())));
    view! {
        <div class="arena-notices">
            <p id="arena-status" class="status-note" aria-live="polite">{arena.message}</p>
            <p id="local-save-status" class="save-pill" role="status">{move || {
                if arena.temporary.get() {
                    lang.label("Temporary game · Not saved", "Ván tạm · Chưa lưu")
                } else if let Some(error) = arena.save_error.get() {
                    if error == StorageError::Version {
                        lang.label("Unsaved · Storage version unsupported. Update the app.", "Chưa lưu · Phiên bản dữ liệu không tương thích. Hãy cập nhật ứng dụng.")
                    } else if error == StorageError::Permission {
                        lang.label("Unsaved · Storage permission denied", "Chưa lưu · Không có quyền lưu trữ")
                    } else if error == StorageError::Capacity {
                        lang.label("Unsaved · Storage full. Download a copy first.", "Chưa lưu · Hết dung lượng. Hãy tải bản sao trước.")
                    } else if error == StorageError::Conflict {
                        lang.label("Unsaved · Another window changed local storage", "Chưa lưu · Cửa sổ khác đã thay đổi bộ nhớ cục bộ")
                    } else {
                        lang.label("Unsaved · Local storage could not commit", "Chưa lưu · Bộ nhớ cục bộ không ghi được")
                    }
                } else if arena.saving.get() {
                    lang.label("Saving", "Đang lưu")
                } else if displayed_game.get().is_some() {
                    lang.label("Saved on this device", "Đã lưu trên thiết bị này")
                } else {
                    ""
                }
            }}</p>
            <div class="button-row">
                {move || matches!(arena.save_error.get(), Some(StorageError::Permission | StorageError::Unavailable | StorageError::Capacity | StorageError::Aborted)).then(|| view! {
                    <button type="button" id="retry-save" class="btn-secondary btn-sm" disabled=move || arena.saving.get()
                        on:click=move |_| arena.save()>{lang.label("Retry save", "Thử lưu lại")}</button>
                })}
                {move || matches!(arena.save_error.get(), Some(StorageError::Permission | StorageError::Unavailable)).then(|| view! {
                    <button type="button" id="play-temporary" class="btn-secondary btn-sm" disabled=arena.saving on:click=move |_| {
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
                    <button type="button" id="export-draft" class="btn-secondary btn-sm" on:click=move |_| {
                        let result = arena.game.with_untracked(|game| game.as_ref()?.draft(time_now()));
                        if !result.is_some_and(|data| crate::library::download("chessrust-draft.json", &data).is_ok()) {
                            arena.message.set(lang.label("Download failed. Your draft is still here.", "Không tải được. Bản nháp vẫn còn."));
                        }
                    }>{lang.label("Download a separate copy", "Tải bản sao riêng")}</button>
                })}
                {move || (arena.save_error.get() == Some(StorageError::Conflict)).then(|| view! {
                    <button type="button" id="compare-game" class="btn-primary btn-sm" disabled=arena.saving
                        on:click=move |_| arena.compare()>{lang.label("Compare with saved game", "So sánh với ván đã lưu")}</button>
                })}
            </div>
        </div>
    }
}

fn play_mode_tabs(arena: Arena, local_active: bool) -> impl IntoView {
    let lang = display_language();
    let tabs = [
        (
            "play",
            ICON_BOT,
            lang.label("Play Computer", "Đấu với máy"),
            !local_active,
        ),
        (
            "play/local",
            ICON_USERS,
            lang.label("Local Two Players", "Hai người tại chỗ"),
            local_active,
        ),
    ];
    view! {
        <div class="play-mode-bar">
            <div class="segmented" role="navigation" aria-label=lang.label("Play modes", "Chế độ chơi")>
                {tabs.into_iter().map(|(route, ic, text, pressed)| view! {
                    <button type="button" class="seg-btn" aria-pressed=pressed.to_string()
                        on:click=move |_| arena.router.go(route)>
                        {icon(ic, 16)}
                        {text}
                    </button>
                }).collect_view()}
            </div>
            <div class="mode-availability" aria-label=lang.label("Online modes", "Chế độ trực tuyến")>
                <span class="badge badge-muted">{lang.label("Play Online · Offline build", "Đấu trực tuyến · Bản ngoại tuyến")}</span>
                <span class="badge badge-muted">{lang.label("Play a Friend · Offline build", "Đấu với bạn · Bản ngoại tuyến")}</span>
            </div>
        </div>
    }
}

pub(crate) fn time_picker(arena: Arena) -> impl IntoView {
    let lang = display_language();
    let speed = RwSignal::new(match arena.time.get_untracked() {
        None => 0_u8,
        Some(RealtimePreset::Bullet1_0) => 1,
        Some(
            RealtimePreset::Blitz3_0
            | RealtimePreset::Blitz3_2
            | RealtimePreset::Blitz5_0
            | RealtimePreset::Blitz5_3,
        ) => 2,
        Some(_) => 3,
    });
    let summary = move || {
        let variant = lang.variant(arena.variant.get());
        let time = match arena.time.get() {
            None => lang.label("Untimed", "Không đồng hồ").to_owned(),
            Some(preset) => format!(
                "{} {}",
                speed_category(preset, lang),
                format_time_control(Some(preset.time_control()), lang)
            ),
        };
        format!("{variant} · {time}")
    };
    view! {
        <div class="setup-group">
            <div class="setup-label-row">
                <span class="setup-label">{icon(ICON_CLOCK, 15)} " " {lang.label("Time control", "Thời gian")}</span>
                <span class="badge badge-neutral">{summary}</span>
            </div>
            <div class="segmented" role="group" aria-label=lang.label("Time category", "Nhóm thời gian")>
                {[
                    (0_u8, lang.label("Untimed", "Không đh"), None),
                    (1, lang.label("Bullet", "Siêu chớp"), Some(RealtimePreset::Bullet1_0)),
                    (2, lang.label("Blitz", "Chớp"), Some(RealtimePreset::Blitz3_2)),
                    (3, lang.label("Rapid", "Nhanh"), Some(RealtimePreset::Rapid10_0)),
                ].into_iter().map(|(id, label, default_preset)| view! {
                    <button type="button" class="seg-btn"
                        aria-pressed=move || (speed.get() == id).to_string()
                        on:click=move |_| {
                            speed.set(id);
                            arena.time.set(default_preset);
                        }>{label}</button>
                }).collect_view()}
            </div>
            {move || {
                let active_speed = speed.get();
                (active_speed > 0).then(|| {
                    let presets = RealtimePreset::ALL.into_iter().filter(move |preset| match active_speed {
                        1 => matches!(preset, RealtimePreset::Bullet1_0),
                        2 => matches!(
                            preset,
                            RealtimePreset::Blitz3_0
                                | RealtimePreset::Blitz3_2
                                | RealtimePreset::Blitz5_0
                                | RealtimePreset::Blitz5_3
                        ),
                        _ => matches!(
                            preset,
                            RealtimePreset::Rapid10_0
                                | RealtimePreset::Rapid10_5
                                | RealtimePreset::Rapid15_10
                                | RealtimePreset::Rapid30_0
                        ),
                    });
                    view! {
                        <div class="preset-chips" role="group" aria-label=lang.label("Time presets", "Mốc thời gian")>
                            {presets.map(|preset| {
                                let text = format_time_control(Some(preset.time_control()), lang);
                                view! {
                                    <button type="button" class="chip-btn"
                                        aria-pressed=move || (arena.time.get() == Some(preset)).to_string()
                                        on:click=move |_| arena.time.set(Some(preset))>
                                        {text}
                                    </button>
                                }
                            }).collect_view()}
                        </div>
                    }
                })
            }}
        </div>
    }
}

pub(crate) fn variant_picker(arena: Arena) -> impl IntoView {
    let lang = display_language();
    let variants = [
        (Variant::Standard, lang.label("Standard", "Tiêu chuẩn")),
        (Variant::Chess960, "Chess960"),
    ];
    view! {
        <div class="setup-group">
            <span class="setup-label">{lang.label("Variant", "Biến thể")}</span>
            <div class="segmented" role="group" aria-label=lang.label("Variant", "Biến thể")>
                {variants.into_iter().map(|(variant, text)| view! {
                    <button type="button" class="seg-btn"
                        aria-pressed=move || (arena.variant.get() == variant).to_string()
                        on:click=move |_| arena.variant.set(variant)>
                        {text}
                    </button>
                }).collect_view()}
            </div>
        </div>
    }
}

pub(crate) fn play_view(arena: Arena) -> impl IntoView {
    let lang = display_language();
    let displayed_game = Memo::new(move |_| arena.game.with(|g| g.as_ref().map(|g| g.board.id())));
    view! {
        <section id="play-workspace" class="workspace-page play-page" aria-labelledby="opponents-heading">
            {page_header(
                "opponents-heading",
                lang.label("Play Computer", "Đấu với máy").into(),
                lang.label(
                    "Unrated offline practice against 24 distinct AI personalities.",
                    "Đấu tập ngoại tuyến không tính Elo với 24 cá tính AI riêng biệt.",
                ).into(),
                view! {
                    <span class="badge badge-neutral">{lang.label("Unrated · Practice", "Không tính Elo")}</span>
                }.into_any(),
            )}

            {play_mode_tabs(arena, false)}

            {move || arena.has_live_game().then(|| view! {
                <div class="resume-banner card">
                    <div class="resume-info">
                        <span class="badge badge-accent">{lang.label("Active game running", "Ván đang diễn ra")}</span>
                        <span class="muted">{lang.label("Finish or resign your current game before starting another.", "Hoàn tất hoặc đầu hàng ván hiện tại trước khi bắt đầu ván mới.")}</span>
                    </div>
                    <button type="button" class="btn-primary btn-sm" on:click=move |_| arena.router.go("game")>
                        {icon(ICON_PLAY, 16)}
                        {lang.label("Return to game", "Quay lại ván")}
                    </button>
                </div>
            })}

            {save_banner(arena)}
            {persistence::recovery_list(arena, displayed_game)}

            <div class="play-computer-grid">
                <div class="play-roster-col">
                    {roster::browser(arena)}
                </div>
                <aside class="play-setup-col card">
                    {roster::setup_panel(arena)}
                </aside>
            </div>
        </section>
    }
}

pub(crate) fn local_play_view(arena: Arena) -> impl IntoView {
    let lang = display_language();
    let displayed_game = Memo::new(move |_| arena.game.with(|g| g.as_ref().map(|g| g.board.id())));
    view! {
        <section id="local-play-workspace" class="workspace-page play-page" aria-labelledby="local-play-heading">
            {page_header(
                "local-play-heading",
                lang.label("Local Two Players", "Hai người tại chỗ").into(),
                lang.label(
                    "Pass-and-play on this device with legal move enforcement and optional clocks.",
                    "Chơi hai người luân phiên trên thiết bị này với đầy đủ luật cờ và đồng hồ tùy chọn.",
                ).into(),
                view! {
                    <span class="badge badge-neutral">{lang.label("Unrated · Same device", "Không tính Elo · Tại chỗ")}</span>
                }.into_any(),
            )}

            {play_mode_tabs(arena, true)}
            {save_banner(arena)}
            {persistence::recovery_list(arena, displayed_game)}

            <div class="card local-setup-card">
                <h3>{lang.label("Match settings", "Thiết lập ván cờ")}</h3>
                {variant_picker(arena)}
                {time_picker(arena)}
                <p class="muted">{lang.label(
                    "Both players share this screen. You can flip the board manually or play with fixed orientation.",
                    "Hai người chơi dùng chung màn hình này. Có thể lật bàn cờ bất kỳ lúc nào.",
                )}</p>
                <div class="local-setup-cta">
                    <button type="button" id="start-hotseat" class="btn-primary btn-lg"
                        disabled=move || !arena.ready_for_game()
                        on:click=move |_| arena.request(StartChoice::Hotseat)>
                        {icon(ICON_PLAY, 18)}
                        {lang.label("Start Two-Player Game", "Bắt đầu ván hai người")}
                    </button>
                </div>
            </div>
        </section>
    }
}

pub(crate) fn game_workspace(arena: Arena) -> impl IntoView {
    let lang = display_language();
    let displayed_game = Memo::new(move |_| arena.game.with(|g| g.as_ref().map(|g| g.board.id())));
    view! {
        {move || {
            if let Some(id) = displayed_game.get()
                && let Some(human) = arena.game.with_untracked(|g| g.as_ref().map(|g| g.human()))
            {
                return Either::Left(game_view::view(arena, id, human));
            }
            Either::Right(view! {
                <section id="practice-game" class="workspace-page empty-game-page">
                    <div class="card empty-state">
                        <h2>{lang.label("No active game", "Chưa có ván đang chơi")}</h2>
                        <p class="muted">{lang.label(
                            "Start a game against the computer, play locally with a friend, or resume a paused game.",
                            "Bắt đầu ván đấu với máy, chơi hai người tại chỗ hoặc tiếp tục ván đang tạm dừng.",
                        )}</p>
                        <div class="button-row">
                            <button type="button" class="btn-primary" on:click=move |_| arena.router.go("play")>
                                {icon(ICON_BOT, 18)}
                                {lang.label("Play Computer", "Đấu với máy")}
                            </button>
                            <button type="button" class="btn-secondary" on:click=move |_| arena.router.go("play/local")>
                                {icon(ICON_USERS, 18)}
                                {lang.label("Local Two Players", "Hai người tại chỗ")}
                            </button>
                        </div>
                    </div>
                    {persistence::recovery_list(arena, displayed_game)}
                </section>
            })
        }}
    }
}
