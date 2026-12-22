//! Opt-in Chess.com World Explorer UI (`CONTRACTS/09-universe-study.md §9.4`).
//!
//! No network request fires until the user explicitly triggers a lookup. Remote avatars
//! and tracking URLs are never rendered; games are imported into the local Library only
//! through the existing preview-and-confirm flow and never alter Elo or FSRS state.

use std::rc::Rc;

use chess_connect::world_explorer::{
    ArchiveUrl, BrowserTransport, Cached, ChessComClient, Clock, DEFAULT_PAGE_SIZE, GameRules,
    GamesPage, PlayerProfile, PlayerStats, ProviderError, SkipReason, Username,
    import_chesscom_game,
};
use chess_core::{GameId, MonotonicMs};
use chess_store::{
    StorageError,
    ipc::{ImportPreview, Request},
    web::import_local,
};
use leptos::{ev, prelude::*, task::spawn_local};

use crate::{
    router::Router,
    settings::{DisplayLanguage, display_language},
    ui::page_header_plain,
};

const MAX_HISTORY: usize = 32;

type ExplorerClient = ChessComClient<BrowserTransport, BrowserClock>;

#[derive(Clone, Copy)]
struct BrowserClock;

impl Clock for BrowserClock {
    fn now_ms(&self) -> MonotonicMs {
        let ms = window()
            .performance()
            .map_or(0.0, |perf| perf.now())
            .max(0.0);
        if ms.is_finite() {
            MonotonicMs(ms as u64)
        } else {
            MonotonicMs(0)
        }
    }

    fn now_unix_secs(&self) -> Option<u64> {
        let ms = js_sys::Date::now();
        if ms.is_finite() && ms >= 0.0 {
            Some((ms / 1_000.0) as u64)
        } else {
            None
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) struct State {
    client: StoredValue<Rc<ExplorerClient>, LocalStorage>,
    history: RwSignal<Vec<String>>,
    query: RwSignal<String>,
    busy: RwSignal<bool>,
    status: RwSignal<String>,
    error: RwSignal<Option<String>>,
    request_seq: StoredValue<u64>,
    profile: RwSignal<Option<Cached<PlayerProfile>>>,
    stats: RwSignal<Option<Cached<PlayerStats>>>,
    archives: RwSignal<Vec<ArchiveUrl>>,
    selected_archive: RwSignal<Option<ArchiveUrl>>,
    page: RwSignal<Option<Cached<GamesPage>>>,
    import_busy: RwSignal<bool>,
    import_pgn: StoredValue<Option<String>>,
    import_preview: RwSignal<Option<ImportPreview>>,
    import_guard: StoredValue<Option<crate::update::browser::Write>>,
    import_message: RwSignal<String>,
}

impl State {
    pub(crate) fn mount() -> Self {
        let client = Rc::new(ChessComClient::new(
            BrowserTransport::new(window()),
            BrowserClock,
        ));
        Self {
            client: StoredValue::new_local(client),
            history: RwSignal::new(Vec::new()),
            query: RwSignal::new(String::new()),
            busy: RwSignal::new(false),
            status: RwSignal::new(String::new()),
            error: RwSignal::new(None),
            request_seq: StoredValue::new(0),
            profile: RwSignal::new(None),
            stats: RwSignal::new(None),
            archives: RwSignal::new(Vec::new()),
            selected_archive: RwSignal::new(None),
            page: RwSignal::new(None),
            import_busy: RwSignal::new(false),
            import_pgn: StoredValue::new(None),
            import_preview: RwSignal::new(None),
            import_guard: StoredValue::new(None),
            import_message: RwSignal::new(String::new()),
        }
    }

    fn clear_import(self) {
        self.import_preview.set(None);
        self.import_pgn.set_value(None);
        self.import_guard.set_value(None);
        self.import_message.set(String::new());
    }

    fn next_seq(self) -> u64 {
        self.request_seq.update_value(|seq| {
            *seq = seq.wrapping_add(1);
        });
        self.request_seq.get_value()
    }

    fn is_current(self, seq: u64) -> bool {
        !self.busy.is_disposed() && self.request_seq.try_get_value() == Some(seq)
    }

    fn push_history(self, username: &str) {
        self.history.update(|items| {
            items.retain(|existing| existing != username);
            items.insert(0, username.to_owned());
            items.truncate(MAX_HISTORY);
        });
    }

    fn cancel(self) {
        let lang = display_language();
        self.next_seq();
        self.client.with_value(|client| client.cancel_active());
        self.busy.set(false);
        self.status
            .set(lang.label("Request cancelled.", "Đã hủy tra cứu.").into());
    }

    fn lookup_player(self, router: Router, raw: String) {
        let lang = display_language();
        let trimmed = raw.trim();
        let user = match Username::parse(trimmed) {
            Ok(user) => user,
            Err(err) => {
                self.error.set(Some(format_error(&err, lang)));
                return;
            }
        };
        let normalized = user.as_str().to_owned();
        self.query.set(normalized.clone());
        self.push_history(&normalized);
        self.clear_import();
        self.error.set(None);
        self.client.with_value(|client| client.cancel_active());
        let seq = self.next_seq();
        self.busy.set(true);
        self.status.set(
            lang.label("Loading Chess.com profile…", "Đang tải hồ sơ Chess.com…")
                .into(),
        );
        router.go(&format!("world/{normalized}"));

        let client = self.client.get_value();
        spawn_local(async move {
            match client.fetch_profile(&normalized).await {
                Ok(profile) => {
                    if !self.is_current(seq) {
                        return;
                    }
                    self.profile.set(Some(profile));
                }
                Err(err) => {
                    if !self.is_current(seq) {
                        return;
                    }
                    if err != ProviderError::Cancelled {
                        self.error.set(Some(format_error(&err, lang)));
                    }
                    self.busy.set(false);
                    self.status.set(String::new());
                    return;
                }
            }

            if !self.is_current(seq) {
                return;
            }
            self.status.set(
                lang.label(
                    "Loading Chess.com ratings and archives…",
                    "Đang tải chỉ số và lưu trữ ván đấu…",
                )
                .into(),
            );
            match client.fetch_stats(&normalized).await {
                Ok(stats) if self.is_current(seq) => self.stats.set(Some(stats)),
                Err(ProviderError::Cancelled) => return,
                Err(_) if self.is_current(seq) => self.stats.set(None),
                _ => return,
            }

            if !self.is_current(seq) {
                return;
            }
            match client.fetch_archives(&normalized).await {
                Ok(list) => {
                    if !self.is_current(seq) {
                        return;
                    }
                    let mut newest_first = list.data.archives;
                    newest_first.reverse();
                    let first = newest_first.first().cloned();
                    self.archives.set(newest_first);
                    self.selected_archive.set(first.clone());
                    self.page.set(None);
                    if let Some(archive) = first {
                        let page_res = client
                            .fetch_games_page(&archive, 0, DEFAULT_PAGE_SIZE)
                            .await;
                        if !self.is_current(seq) {
                            return;
                        }
                        match page_res {
                            Ok(page) => {
                                self.page.set(Some(page));
                                self.status.set(String::new());
                            }
                            Err(ProviderError::Cancelled) => return,
                            Err(err) => {
                                self.error.set(Some(format_error(&err, lang)));
                                self.status.set(String::new());
                            }
                        }
                    } else {
                        self.status.set(
                            lang.label(
                                "No monthly game archives found.",
                                "Không tìm thấy lưu trữ ván đấu theo tháng.",
                            )
                            .into(),
                        );
                    }
                }
                Err(ProviderError::Cancelled) => return,
                Err(err) => {
                    if !self.is_current(seq) {
                        return;
                    }
                    self.archives.set(Vec::new());
                    self.selected_archive.set(None);
                    self.page.set(None);
                    self.error.set(Some(format_error(&err, lang)));
                    self.status.set(String::new());
                }
            }
            if self.is_current(seq) {
                self.busy.set(false);
            }
        });
    }

    fn load_archive_page(self, archive: ArchiveUrl, target_page: usize) {
        let lang = display_language();
        self.clear_import();
        self.error.set(None);
        self.client.with_value(|client| client.cancel_active());
        let seq = self.next_seq();
        self.selected_archive.set(Some(archive.clone()));
        self.busy.set(true);
        self.status.set(
            lang.label("Loading games page…", "Đang tải trang ván đấu…")
                .into(),
        );
        let client = self.client.get_value();
        spawn_local(async move {
            let res = client
                .fetch_games_page(&archive, target_page, DEFAULT_PAGE_SIZE)
                .await;
            if !self.is_current(seq) {
                return;
            }
            self.busy.set(false);
            self.status.set(String::new());
            match res {
                Ok(page) => self.page.set(Some(page)),
                Err(ProviderError::Cancelled) => {}
                Err(err) => self.error.set(Some(format_error(&err, lang))),
            }
        });
    }

    fn start_import(self, pgn: String, pending: crate::update::browser::Pending) {
        let lang = display_language();
        self.clear_import();
        self.import_busy.set(true);
        self.import_message.set(
            lang.label(
                "Preparing local import preview…",
                "Đang chuẩn bị bản xem trước nhập vào máy…",
            )
            .into(),
        );
        let write = crate::update::browser::begin(pending);
        spawn_local(async move {
            let _write = write;
            let res = import_local(Request::ImportPgn {
                text: pgn.clone(),
                generation: None,
            })
            .await;
            if self.import_busy.is_disposed() {
                return;
            }
            self.import_busy.set(false);
            match res {
                Ok(Some(details)) => {
                    self.import_guard
                        .set_value(Some(crate::update::browser::begin(pending)));
                    self.import_pgn.set_value(Some(pgn));
                    self.import_preview.set(Some(details));
                    self.import_message.set(
                        lang.label(
                            "Preview ready. Existing local conflicts will be kept.",
                            "Bản xem trước sẵn sàng. Xung đột cục bộ hiện có sẽ được giữ nguyên.",
                        )
                        .into(),
                    );
                }
                Ok(None) => self.import_message.set(
                    lang.label(
                        "Import preview returned no summary.",
                        "Không nhận được thông tin xem trước.",
                    )
                    .into(),
                ),
                Err(err) => self.import_message.set(format!(
                    "{} ({err:?}).",
                    lang.label("Import preview failed", "Xem trước nhập thất bại")
                )),
            }
        });
    }

    fn confirm_import(self, pending: crate::update::browser::Pending) {
        let lang = display_language();
        let Some(details) = self.import_preview.get_untracked() else {
            return;
        };
        let Some(pgn) = self.import_pgn.get_value() else {
            return;
        };
        self.import_preview.set(None);
        self.import_pgn.set_value(None);
        self.import_guard.set_value(None);
        self.import_busy.set(true);
        self.import_message.set(
            lang.label("Saving game to Library…", "Đang lưu ván vào Thư viện…")
                .into(),
        );
        let write = crate::update::browser::begin(pending);
        spawn_local(async move {
            let _write = write;
            let res = import_local(Request::ImportPgn {
                text: pgn,
                generation: Some(details.generation),
            })
            .await;
            if self.import_busy.is_disposed() {
                return;
            }
            self.import_busy.set(false);
            match res {
                Ok(None) => self.import_message.set(
                    lang.label(
                        "Imported into local Library as read-only PGN (no Elo or FSRS change).",
                        "Đã nhập vào Thư viện cục bộ dạng PGN (không ảnh hưởng Elo hay FSRS).",
                    )
                    .into(),
                ),
                Ok(Some(_)) | Err(StorageError::Conflict) => self.import_message.set(
                    lang.label(
                        "Library changed during import. Open a new preview.",
                        "Thư viện đã thay đổi khi nhập. Hãy mở bản xem trước mới.",
                    )
                    .into(),
                ),
                Err(err) => self.import_message.set(format!(
                    "{} ({err:?}).",
                    lang.label("Import failed", "Nhập thất bại")
                )),
            }
        });
    }
}

pub(crate) fn view(
    state: State,
    router: Router,
    initial_username: Option<String>,
) -> impl IntoView {
    let lang = display_language();
    let pending = expect_context::<crate::update::browser::Pending>();

    // Strict opt-in: never auto-fetch on route navigation; only pre-fill the input box.
    if let Some(target) = initial_username {
        let already_loaded = state.profile.with_untracked(|p| {
            p.as_ref()
                .is_some_and(|c| c.data.username.eq_ignore_ascii_case(&target))
        });
        if !already_loaded && state.query.with_untracked(|q| q.is_empty()) {
            state.query.set(target);
        }
    }

    view! {
        <section id="world-explorer" class="workspace-page" aria-labelledby="world-title">
            {page_header_plain(
                "world-title",
                lang.label("World Explorer (Chess.com)", "Khám phá Thế giới (Chess.com)"),
                lang.label(
                    "Opt-in read-only public lookup. External avatars are blocked; importing never changes ChessRust Elo or FSRS.",
                    "Tra cứu công khai chỉ đọc khi bạn bấm tìm. Ảnh đại diện ngoài bị chặn; nhập ván không đổi Elo hay FSRS.",
                ),
            )}

            <div class="card">
                <form class="library-filters" on:submit=move |event: ev::SubmitEvent| {
                    event.prevent_default();
                    state.lookup_player(router, state.query.get_untracked());
                }>
                    <label class="field" for="world-username">
                        {lang.label("Chess.com username", "Tên tài khoản Chess.com")}
                        <input
                            id="world-username"
                            type="search"
                            maxlength="32"
                            autocomplete="off"
                            placeholder="hikaru"
                            prop:value=move || state.query.get()
                            on:input=move |event| state.query.set(event_target_value(&event))
                        />
                    </label>
                    <div class="button-row">
                        <button type="submit" class="btn-primary btn-sm" disabled=state.busy>
                            {lang.label("Look up", "Tra cứu")}
                        </button>
                        {move || state.busy.get().then(|| view! {
                            <button type="button" class="btn-secondary btn-sm" on:click=move |_| state.cancel()>
                                {lang.label("Cancel", "Hủy")}
                            </button>
                        })}
                    </div>
                </form>

                {move || state.history.with(|items| (!items.is_empty()).then(|| {
                    let chips = items.iter().cloned().map(|name| {
                        let click_name = name.clone();
                        view! {
                            <button
                                type="button"
                                class="chip-btn"
                                disabled=state.busy
                                on:click=move |_| state.lookup_player(router, click_name.clone())
                            >
                                {name}
                            </button>
                        }
                    }).collect::<Vec<_>>();
                    view! {
                        <div class="chip-row" aria-label=lang.label("Recent lookups", "Tra cứu gần đây")>
                            <span class="muted">{format!("{} ({}/{}):", lang.label("History", "Lịch sử"), items.len(), MAX_HISTORY)}</span>
                            {chips}
                        </div>
                    }
                }))}

                {move || (!state.status.with(String::is_empty)).then(|| view! {
                    <p role="status" class="muted">{move || state.status.get()}</p>
                })}
                {move || state.error.get().map(|msg| view! {
                    <p role="alert" class="badge badge-danger">{msg}</p>
                })}
            </div>

            {move || state.profile.get().map(|cached| profile_card(cached, state.stats.get(), lang))}

            {move || (!state.import_message.with(String::is_empty) || state.import_preview.get().is_some()).then(|| view! {
                <div class="card" role="status">
                    <p>{move || state.import_message.get()}</p>
                    {move || state.import_preview.get().map(|details| view! {
                        <div class="button-row">
                            <span class="badge badge-neutral">{format!(
                                "{} {} · {} {} · {} {}",
                                details.records,
                                lang.label("records", "bản ghi"),
                                details.identical,
                                lang.label("already present", "đã có"),
                                details.conflicts,
                                lang.label("conflicts", "xung đột"),
                            )}</span>
                            <button
                                type="button"
                                class="btn-primary btn-sm"
                                disabled=state.import_busy
                                on:click=move |_| state.confirm_import(pending)
                            >
                                {lang.label("Confirm import (keep existing conflicts)", "Xác nhận nhập (giữ xung đột hiện có)")}
                            </button>
                            <button
                                type="button"
                                class="btn-ghost btn-sm"
                                on:click=move |_| state.clear_import()
                            >
                                {lang.label("Cancel import", "Hủy nhập")}
                            </button>
                            <a class="btn-secondary btn-sm" href="#games">
                                {lang.label("Open Library", "Mở Thư viện")}
                            </a>
                        </div>
                    })}
                </div>
            })}

            {move || {
                let archive_list = state.archives.get();
                let current_archive = state.selected_archive.get();
                let cached_page = state.page.get();
                (!archive_list.is_empty() || cached_page.is_some()).then(|| view! {
                    <div class="card library-card">
                        <div class="library-filters">
                            <label class="field" for="world-archive-select">
                                {lang.label("Monthly archive", "Lưu trữ theo tháng")}
                                <select
                                    id="world-archive-select"
                                    disabled=state.busy
                                    on:change=move |event| {
                                        let selected = event_target_value(&event);
                                        if let Some(found) = state.archives.with_untracked(|list| {
                                            list.iter().find(|item| item.as_str() == selected).cloned()
                                        }) {
                                            state.load_archive_page(found, 0);
                                        }
                                    }
                                >
                                    {archive_list.iter().map(|arch| {
                                        let val = arch.as_str().to_owned();
                                        let label_text = format!("{:04}-{:02}", arch.year(), arch.month());
                                        let is_selected = current_archive.as_ref().is_some_and(|c| c == arch);
                                        view! {
                                            <option value=val selected=is_selected>{label_text}</option>
                                        }
                                    }).collect_view()}
                                </select>
                            </label>
                        </div>

                        {cached_page.map(|cached| games_section(cached, state, router, pending, lang))}
                    </div>
                })
            }}
        </section>
    }
}

fn initials(username: &str) -> String {
    let mut chars = username
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_uppercase());
    let first = chars.next().unwrap_or('?');
    let second = chars.next();
    match second {
        Some(c) => format!("{first}{c}"),
        None => format!("{first}"),
    }
}

fn format_fetched_at(cached: &impl CachedMeta, lang: DisplayLanguage) -> String {
    match cached.fetched_at_unix_secs() {
        Some(secs) => {
            let date = js_sys::Date::new(&wasm_bindgen::JsValue::from_f64((secs as f64) * 1_000.0));
            let iso = date
                .to_iso_string()
                .as_string()
                .unwrap_or_else(|| format!("{secs}s"));
            let short = iso.split('.').next().unwrap_or(&iso).replace('T', " ");
            format!("{} {short} UTC", lang.label("Fetched", "Tải lúc"))
        }
        None => format!(
            "{} +{}ms",
            lang.label("Fetched", "Tải lúc"),
            cached.fetched_at_ms()
        ),
    }
}

trait CachedMeta {
    fn fetched_at_ms(&self) -> u64;
    fn fetched_at_unix_secs(&self) -> Option<u64>;
}

impl<T> CachedMeta for Cached<T> {
    fn fetched_at_ms(&self) -> u64 {
        self.fetched_at_ms
    }

    fn fetched_at_unix_secs(&self) -> Option<u64> {
        self.fetched_at_unix_secs
    }
}

fn profile_card(
    cached: Cached<PlayerProfile>,
    stats: Option<Cached<PlayerStats>>,
    lang: DisplayLanguage,
) -> impl IntoView {
    let avatar_text = initials(&cached.data.username);
    let fetched = format_fetched_at(&cached, lang);
    let stale = cached.stale;
    let p = cached.data;
    let rating_badges = stats.map(|st| {
        let s = st.data;
        let items = [
            (
                "Blitz",
                s.chess_blitz.and_then(|m| m.last).map(|r| r.rating),
            ),
            (
                "Bullet",
                s.chess_bullet.and_then(|m| m.last).map(|r| r.rating),
            ),
            (
                "Rapid",
                s.chess_rapid.and_then(|m| m.last).map(|r| r.rating),
            ),
            (
                "Daily",
                s.chess_daily.and_then(|m| m.last).map(|r| r.rating),
            ),
            (
                "Chess960",
                s.chess960_daily.and_then(|m| m.last).map(|r| r.rating),
            ),
            ("FIDE", s.fide),
        ];
        items
            .into_iter()
            .filter_map(|(name, value)| {
                value.map(|v| {
                    view! {
                        <span class="badge badge-info">{format!("Chess.com {name}: {v}")}</span>
                    }
                })
            })
            .collect_view()
    });

    view! {
        <div class="card">
            <div class="badge-row">
                // Local inline SVG placeholder — external avatars are never loaded.
                <svg viewBox="0 0 48 48" width="48" height="48" role="img" aria-label=p.username.clone()>
                    <rect width="48" height="48" rx="24" fill="#2b2f38"/>
                    <text x="24" y="30" text-anchor="middle" fill="#ff9d42" font-size="16" font-weight="700">{avatar_text}</text>
                </svg>
                <div>
                    <h3>{format!("{}{}", p.title.as_deref().map_or(String::new(), |t| format!("{t} ")), p.username)}</h3>
                    {p.name.map(|n| view! { <p class="muted">{n}</p> })}
                </div>
            </div>
            <div class="badge-row">
                <span class="badge badge-neutral">{lang.label("Source: Chess.com (read-only)", "Nguồn: Chess.com (chỉ đọc)")}</span>
                <span class="badge badge-muted">{fetched}</span>
                {stale.then(|| view! {
                    <span class="badge badge-danger">{lang.label("Stale cache", "Dữ liệu cũ (cache)")}</span>
                })}
                {p.country_code.map(|cc| view! { <span class="badge badge-muted">{cc}</span> })}
                <span class="badge badge-muted">{format!("{} {}", p.followers, lang.label("followers", "người theo dõi"))}</span>
            </div>
            {rating_badges.map(|badges| view! { <div class="badge-row">{badges}</div> })}
            <p class="muted">{lang.label(
                "Note: Chess.com ratings and games are external reference data only. They never change ChessRust ratings or schedules.",
                "Lưu ý: Chỉ số và ván đấu Chess.com chỉ mang tính tham khảo ngoài, không bao giờ thay đổi Elo hay lịch FSRS của ChessRust.",
            )}</p>
            {p.profile_url.map(|url| view! {
                <a class="btn-ghost btn-sm" href=url target="_blank" rel="noopener noreferrer">
                    {lang.label("Open profile on Chess.com ↗", "Mở hồ sơ trên Chess.com ↗")}
                </a>
            })}
        </div>
    }
}

fn games_section(
    cached: Cached<GamesPage>,
    state: State,
    router: Router,
    pending: crate::update::browser::Pending,
    lang: DisplayLanguage,
) -> impl IntoView {
    let fetched = format_fetched_at(&cached, lang);
    let stale = cached.stale;
    let page_data = cached.data;
    let current_page = page_data.page;
    let total_pages = page_data.total_games.div_ceil(page_data.page_size.max(1));
    let has_next = page_data.has_next;

    view! {
        <div>
            <div class="badge-row">
                <span class="badge badge-neutral">{format!(
                    "{} {} · {} {}/{}",
                    page_data.total_games,
                    lang.label("games", "ván"),
                    lang.label("Page", "Trang"),
                    if total_pages == 0 { 0 } else { current_page + 1 },
                    total_pages
                )}</span>
                <span class="badge badge-muted">{fetched}</span>
                {stale.then(|| view! {
                    <span class="badge badge-danger">{lang.label("Stale cache", "Dữ liệu cũ (cache)")}</span>
                })}
            </div>

            {if page_data.items.is_empty() {
                view! {
                    <div class="empty-state">
                        <p class="muted">{lang.label("No games on this page.", "Không có ván đấu trên trang này.")}</p>
                    </div>
                }.into_any()
            } else {
                let rows = page_data.items.into_iter().map(|game| {
                    let white_name = game.white.username.clone();
                    let black_name = game.black.username.clone();
                    let white_click = white_name.clone();
                    let black_click = black_name.clone();
                    let summary = format!(
                        "({}) {} — ({}) {}",
                        game.white.rating, game.white.result,
                        game.black.rating, game.black.result
                    );
                    let variant_label = match &game.rules {
                        GameRules::Chess => lang.label("Standard", "Cờ chuẩn").to_owned(),
                        GameRules::Chess960 => "Chess960".to_owned(),
                        GameRules::Unsupported(other) => format!("{} ({other})", lang.label("Unsupported", "Không hỗ trợ")),
                    };
                    let can_import = matches!(game.rules, GameRules::Chess | GameRules::Chess960)
                        && game.pgn.as_deref().is_some_and(|s| !s.trim().is_empty());
                    let import_game = game.clone();
                    let ext_url = game.url.clone();
                    view! {
                        <li class="library-row">
                            <div class="library-row-text">
                                <div class="button-row">
                                    <button type="button" class="btn-ghost btn-sm" disabled=state.busy
                                        on:click=move |_| state.lookup_player(router, white_click.clone())>
                                        {white_name}
                                    </button>
                                    <span class="muted">"vs"</span>
                                    <button type="button" class="btn-ghost btn-sm" disabled=state.busy
                                        on:click=move |_| state.lookup_player(router, black_click.clone())>
                                        {black_name}
                                    </button>
                                </div>
                                <span class="muted">{format!("{variant_label} · {} · {summary}", game.time_control)}</span>
                            </div>
                            <div class="library-row-actions">
                                {ext_url.map(|u| view! {
                                    <a class="btn-ghost btn-sm" href=u target="_blank" rel="noopener noreferrer">
                                        {lang.label("View ↗", "Xem ↗")}
                                    </a>
                                })}
                                <button
                                    type="button"
                                    class="btn-secondary btn-sm"
                                    disabled=move || state.import_busy.get() || !can_import
                                    on:click=move |_| {
                                        match import_chesscom_game(&import_game, GameId(1)) {
                                            Ok(_) => {
                                                if let Some(pgn) = import_game.pgn.clone() {
                                                    state.start_import(pgn, pending);
                                                }
                                            }
                                            Err(reason) => {
                                                state.import_message.set(format_skip(&reason, lang));
                                            }
                                        }
                                    }
                                >
                                    {if can_import {
                                        lang.label("Import to Library", "Nhập vào Thư viện")
                                    } else {
                                        lang.label("Not importable", "Không thể nhập")
                                    }}
                                </button>
                            </div>
                        </li>
                    }
                }).collect_view();
                view! { <ul class="library-list">{rows}</ul> }.into_any()
            }}

            <div class="button-row">
                <button
                    type="button"
                    class="btn-secondary btn-sm"
                    disabled=move || state.busy.get() || current_page == 0
                    on:click=move |_| {
                        if let Some(archive) = state.selected_archive.get_untracked() {
                            state.load_archive_page(archive, current_page.saturating_sub(1));
                        }
                    }
                >
                    {lang.label("Previous page", "Trang trước")}
                </button>
                <button
                    type="button"
                    class="btn-secondary btn-sm"
                    disabled=move || state.busy.get() || !has_next
                    on:click=move |_| {
                        if let Some(archive) = state.selected_archive.get_untracked() {
                            state.load_archive_page(archive, current_page.saturating_add(1));
                        }
                    }
                >
                    {lang.label("Next page", "Trang sau")}
                </button>
            </div>
        </div>
    }
}

fn format_error(err: &ProviderError, lang: DisplayLanguage) -> String {
    match err {
        ProviderError::InvalidUsername => lang
            .label(
                "Invalid username (1-32 ASCII letters, digits, '_' or '-').",
                "Tên tài khoản không hợp lệ (1-32 ký tự chữ/số ASCII, '_' hoặc '-').",
            )
            .into(),
        ProviderError::DisallowedUrl => lang
            .label(
                "Blocked URL outside Chess.com allowlist.",
                "URL bị chặn ngoài danh sách cho phép.",
            )
            .into(),
        ProviderError::InFlightBusy => lang
            .label(
                "Another request is already running.",
                "Đang có một yêu cầu khác chạy.",
            )
            .into(),
        ProviderError::CircuitOpen { retry_after_ms } => format!(
            "{} ({}s).",
            lang.label(
                "Chess.com temporarily paused after errors",
                "Tạm dừng gọi Chess.com sau nhiều lỗi"
            ),
            retry_after_ms.div_ceil(1_000)
        ),
        ProviderError::RateLimited { retry_after_ms } => format!(
            "{} ({}s).",
            lang.label(
                "Rate limited by Chess.com",
                "Bị giới hạn tần suất từ Chess.com"
            ),
            retry_after_ms.div_ceil(1_000)
        ),
        ProviderError::NotFound => lang
            .label(
                "Player or archive not found on Chess.com.",
                "Không tìm thấy kỳ thủ hoặc lưu trữ trên Chess.com.",
            )
            .into(),
        ProviderError::Gone => lang
            .label(
                "Resource is no longer available on Chess.com.",
                "Tài nguyên không còn khả dụng trên Chess.com.",
            )
            .into(),
        ProviderError::Timeout => lang
            .label("Request timed out (5s).", "Hết thời gian chờ (5 giây).")
            .into(),
        ProviderError::Network => lang
            .label(
                "Network error while reaching Chess.com.",
                "Lỗi mạng khi kết nối Chess.com.",
            )
            .into(),
        other => format!("{other}"),
    }
}

fn format_skip(reason: &SkipReason, lang: DisplayLanguage) -> String {
    match reason {
        SkipReason::UnsupportedVariant(name) => format!(
            "{}: {name}",
            lang.label(
                "Skipped unsupported variant",
                "Bỏ qua biến thể không hỗ trợ"
            )
        ),
        SkipReason::MissingPgn => lang
            .label("Skipped: game has no PGN.", "Bỏ qua: ván không có PGN.")
            .into(),
        SkipReason::PgnTooLarge => lang
            .label(
                "Skipped: PGN exceeds 256 KiB limit.",
                "Bỏ qua: PGN vượt giới hạn 256 KiB.",
            )
            .into(),
        SkipReason::MultiGamePayload => lang
            .label(
                "Skipped: payload contains multiple PGN games.",
                "Bỏ qua: dữ liệu chứa nhiều ván PGN.",
            )
            .into(),
        SkipReason::VariantMismatch => lang
            .label(
                "Skipped: PGN variant does not match metadata.",
                "Bỏ qua: biến thể PGN không khớp.",
            )
            .into(),
        SkipReason::Parse(kind) => format!(
            "{} ({kind:?}).",
            lang.label("Skipped: invalid PGN", "Bỏ qua: PGN không hợp lệ")
        ),
    }
}
