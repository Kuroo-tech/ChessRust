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
                Err(_) => settings
                    .error
                    .set("Saved display preferences could not be read."),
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
        self.writing.set(true);
        self.attempted.set(desired);
        spawn_local(async move {
            let saved = chess_store::web::display_preferences(Some(desired))
                .await
                .is_ok();
            self.error.set(if saved {
                ""
            } else {
                "Display preferences could not be saved."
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

    pub fn controls(self) -> impl IntoView {
        let language = display_language();
        let reset = language.label("Reset display", "Đặt lại hiển thị");
        let confirm = language.label(
            "Restore defaults and keep all games",
            "Khôi phục mặc định và giữ lại các ván cờ",
        );
        view! {
            <details class="panel settings" id="settings">
                <summary>"Board settings"</summary>
                <fieldset class="settings-fields" disabled=move || self.loading()>
                    <legend class="sr-only">"Board appearance"</legend>
                    {self.choices("Theme", [("System", Theme::System), ("Light", Theme::Light), ("Dark", Theme::Dark)], |p| &mut p.theme)}
                    {self.choices("Board palette", [("Sage", BoardPalette::Sage), ("Clay", BoardPalette::Clay)], |p| &mut p.palette)}
                    {self.choices("Piece set", [("Classic", PieceSet::Classic), ("Geometric", PieceSet::Geometric)], |p| &mut p.pieces)}
                    {self.toggle("Coordinates", |p| &mut p.coordinates)}
                    {self.toggle("Last move and check", |p| &mut p.highlights)}
                    {self.toggle("Legal targets", |p| &mut p.legal_targets)}
                    {self.toggle("Move animation", |p| &mut p.animation)}
                </fieldset>
                <details lang=language.code()>
                    <summary>{reset}</summary>
                    <button type="button" disabled=move || self.loading() || self.writing.get()
                        on:click=move |_| self.preferences.set(DisplayPreferences::default())>
                        {confirm}
                    </button>
                </details>
                <p>{display_language().label("ChessRust · Local games and training stay on this device. Keep backup files private.",
                    "ChessRust · Ván cờ và bài tập ngoại tuyến được lưu trên thiết bị này. Hãy giữ kín tệp sao lưu.")}</p>
                <p role="status">{move || if self.loading() { "Loading display preferences…" }
                    else if self.writing.get() { "Saving display preferences…" } else { self.error.get() }}</p>
                {move || (!self.error.get().is_empty()).then(|| view! {
                    <button type="button" disabled=move || self.writing.get()
                        on:click=move |_| self.save(self.preferences.get_untracked())>"Save current preferences"</button>
                })}
            </details>
        }
    }

    fn choices<T: Copy + PartialEq + Send + Sync + 'static, const N: usize>(
        self,
        label: &'static str,
        options: [(&'static str, T); N],
        field: fn(&mut DisplayPreferences) -> &mut T,
    ) -> impl IntoView {
        view! {
            <label><span>{label}</span>
                <select on:change=move |event| {
                    let selected = event_target_value(&event);
                    if let Some((_, value)) = options.into_iter().find(|(name, _)| *name == selected) {
                        self.preferences.update(|p| *field(p) = value);
                    }
                }>
                    {options.into_iter().map(|(name, value)| view! {
                        <option value=name selected=move || *field(&mut self.preferences.get()) == value>{name}</option>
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
    match window()
        .navigator()
        .language()
        .as_deref()
        .and_then(|tag| tag.split('-').next())
    {
        Some(lang) if lang.eq_ignore_ascii_case("vi") => DisplayLanguage::Vietnamese,
        _ => DisplayLanguage::English,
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
}
