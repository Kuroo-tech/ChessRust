use chess_store::records::{BoardPalette, DisplayPreferences, PieceSet, Theme};
use leptos::{prelude::*, task::spawn_local};

#[derive(Clone, Copy)]
pub(crate) struct Settings {
    preferences: RwSignal<DisplayPreferences>,
    ready: RwSignal<bool>,
    writing: RwSignal<bool>,
    attempted: RwSignal<DisplayPreferences>,
    error: RwSignal<&'static str>,
}

impl Settings {
    pub fn mount() -> Self {
        sync_html_lang();
        let lang = display_language();
        let settings = Self {
            preferences: RwSignal::new(DisplayPreferences::default()),
            ready: RwSignal::new(false),
            writing: RwSignal::new(false),
            attempted: RwSignal::new(DisplayPreferences::default()),
            error: RwSignal::new(""),
        };
        spawn_local(async move {
            match chess_store::web::display_preferences(None).await {
                Ok(preferences) => {
                    settings.attempted.set(preferences);
                    settings.preferences.set(preferences);
                }
                Err(_) => settings.error.set(lang.label(
                    "Saved display preferences could not be read.",
                    "Không thể đọc tùy chọn hiển thị đã lưu.",
                )),
            }
            settings.ready.set(true);
        });
        Effect::new(move |_| {
            let desired = settings.preferences.get();
            if settings.ready.get()
                && !settings.writing.get()
                && settings.attempted.get_untracked() != desired
            {
                settings.save(desired);
            }
        });
        provide_context(settings);
        settings
    }

    fn save(self, desired: DisplayPreferences) {
        let lang = display_language();
        self.writing.set(true);
        self.attempted.set(desired);
        spawn_local(async move {
            let saved = chess_store::web::display_preferences(Some(desired))
                .await
                .is_ok();
            self.error.set(if saved {
                ""
            } else {
                lang.label(
                    "Display preferences could not be saved.",
                    "Không thể lưu tùy chọn hiển thị.",
                )
            });
            self.writing.set(false);
        });
    }

    pub fn theme(self) -> &'static str {
        match self.preferences.get().theme {
            Theme::System => "system",
            Theme::Light => "light",
            Theme::Dark => "dark",
        }
    }

    pub fn palette(self) -> &'static str {
        match self.preferences.get().palette {
            BoardPalette::Sage => "sage",
            BoardPalette::Clay => "clay",
        }
    }

    pub fn geometric(self) -> bool {
        self.preferences.get().pieces == PieceSet::Geometric
    }
    pub fn coordinates(self) -> bool {
        self.preferences.get().coordinates
    }
    pub fn highlights(self) -> bool {
        self.preferences.get().highlights
    }
    pub fn targets(self) -> bool {
        self.preferences.get().legal_targets
    }
    pub fn motion(self) -> bool {
        self.preferences.get().animation
    }
    pub fn flipped(self) -> bool {
        self.preferences.get().flipped
    }
    pub fn loading(self) -> bool {
        !self.ready.get()
    }

    pub fn flip(self) {
        if self.ready.get_untracked() {
            self.preferences.update(|p| p.flipped = !p.flipped);
        }
    }

    // Used by the full web shell theme toggle; task16_transitions includes settings.rs standalone.
    #[allow(dead_code)]
    pub fn cycle_theme(self) {
        if self.ready.get_untracked() {
            self.preferences.update(|p| {
                p.theme = match p.theme {
                    Theme::System => Theme::Dark,
                    Theme::Dark => Theme::Light,
                    Theme::Light => Theme::System,
                };
            });
        }
    }

    pub fn controls(self) -> impl IntoView {
        let language = display_language();
        let reset = language.label("Reset display", "Đặt lại hiển thị");
        let confirm = language.label(
            "Restore defaults and keep all games",
            "Khôi phục mặc định và giữ lại các ván cờ",
        );
        view! {
            <details class="panel settings" id="settings">
                <summary>{language.label("Board settings", "Cài đặt bàn cờ")}</summary>
                <fieldset class="settings-fields" disabled=move || self.loading()>
                    <legend class="sr-only">{language.label("Board appearance", "Hiển thị bàn cờ")}</legend>
                    {self.choices(
                        language.label("Theme", "Giao diện"),
                        [
                            ("System", language.label("System", "Hệ thống"), Theme::System),
                            ("Light", language.label("Light", "Sáng"), Theme::Light),
                            ("Dark", language.label("Dark", "Tối"), Theme::Dark),
                        ],
                        |p| &mut p.theme,
                    )}
                    {self.choices(
                        language.label("Board palette", "Bảng màu bàn cờ"),
                        [
                            ("Sage", language.label("Sage", "Xanh xám"), BoardPalette::Sage),
                            ("Clay", language.label("Clay", "Đất nung"), BoardPalette::Clay),
                        ],
                        |p| &mut p.palette,
                    )}
                    {self.choices(
                        language.label("Piece set", "Bộ quân cờ"),
                        [
                            ("Classic", language.label("Classic", "Cổ điển"), PieceSet::Classic),
                            ("Geometric", language.label("Geometric", "Hình học"), PieceSet::Geometric),
                        ],
                        |p| &mut p.pieces,
                    )}
                    {self.toggle(language.label("Coordinates", "Tọa độ"), |p| &mut p.coordinates)}
                    {self.toggle(language.label("Last move and check", "Nước đi cuối và chiếu"), |p| &mut p.highlights)}
                    {self.toggle(language.label("Legal targets", "Ô đi hợp lệ"), |p| &mut p.legal_targets)}
                    {self.toggle(language.label("Move animation", "Chuyển động quân"), |p| &mut p.animation)}
                </fieldset>
                <details lang=language.code()>
                    <summary>{reset}</summary>
                    <button type="button" disabled=move || self.loading() || self.writing.get()
                        on:click=move |_| self.preferences.set(DisplayPreferences::default())>
                        {confirm}
                    </button>
                </details>
                <p>{language.label("ChessRust · Local games and training stay on this device. Keep backup files private.",
                    "ChessRust · Ván cờ và bài tập ngoại tuyến được lưu trên thiết bị này. Hãy giữ kín tệp sao lưu.")}</p>
                <p role="status">{move || if self.loading() { language.label("Loading display preferences…", "Đang tải tùy chọn hiển thị…") }
                    else if self.writing.get() { language.label("Saving display preferences…", "Đang lưu tùy chọn hiển thị…") } else { self.error.get() }}</p>
                {move || (!self.error.get().is_empty()).then(|| view! {
                    <button type="button" disabled=move || self.writing.get()
                        on:click=move |_| self.save(self.preferences.get_untracked())>{language.label("Save current preferences", "Lưu tùy chọn hiện tại")}</button>
                })}
            </details>
        }
    }

    fn choices<T: Copy + PartialEq + Send + Sync + 'static, const N: usize>(
        self,
        label: &'static str,
        options: [(&'static str, &'static str, T); N],
        field: fn(&mut DisplayPreferences) -> &mut T,
    ) -> impl IntoView {
        view! {
            <label><span>{label}</span>
                <select on:change=move |event| {
                    let selected = event_target_value(&event);
                    if let Some((_, _, value)) = options.into_iter().find(|(key, _, _)| *key == selected) {
                        self.preferences.update(|p| *field(p) = value);
                    }
                }>
                    {options.into_iter().map(|(key, text, value)| view! {
                        <option value=key selected=move || *field(&mut self.preferences.get()) == value>{text}</option>
                    }).collect_view()}
                </select>
            </label>
        }
    }

    fn toggle(
        self,
        label: &'static str,
        field: fn(&mut DisplayPreferences) -> &mut bool,
    ) -> impl IntoView {
        view! {
            <label class="setting-toggle">
                <input type="checkbox" prop:checked=move || *field(&mut self.preferences.get())
                    on:change=move |event| self.preferences.update(|p| *field(p) = event_target_checked(&event))/>
                {label}
            </label>
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) enum DisplayLanguage {
    English,
    Vietnamese,
}

pub(crate) fn display_language() -> DisplayLanguage {
    static LANGUAGE: std::sync::OnceLock<DisplayLanguage> = std::sync::OnceLock::new();
    *LANGUAGE.get_or_init(|| {
        match window()
            .navigator()
            .language()
            .as_deref()
            .and_then(|tag| tag.split('-').next())
        {
            Some(lang) if lang.eq_ignore_ascii_case("vi") => DisplayLanguage::Vietnamese,
            _ => DisplayLanguage::English,
        }
    })
}

pub(crate) fn sync_html_lang() {
    if let Some(root) = document().document_element() {
        let _ = root.set_attribute("lang", display_language().code());
    }
}

impl DisplayLanguage {
    pub(crate) fn code(self) -> &'static str {
        self.label("en", "vi")
    }

    pub(crate) fn label(self, english: &'static str, vietnamese: &'static str) -> &'static str {
        match self {
            Self::English => english,
            Self::Vietnamese => vietnamese,
        }
    }

    pub(crate) fn color(self, color: chess_core::Color) -> &'static str {
        match color {
            chess_core::Color::White => self.label("White", "Trắng"),
            chess_core::Color::Black => self.label("Black", "Đen"),
        }
    }

    // Used by chess-ui workspace modules; task16_transitions includes settings.rs standalone.
    #[allow(dead_code)]
    pub(crate) fn variant(self, variant: chess_core::Variant) -> &'static str {
        match variant {
            chess_core::Variant::Standard => self.label("Standard", "Tiêu chuẩn"),
            chess_core::Variant::Chess960 => "Chess960",
        }
    }
}
