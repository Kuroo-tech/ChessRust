use chess_core::universe::BotProfile;
use leptos::{ev, leptos_dom::helpers::window_event_listener, prelude::*};
use wasm_bindgen::{JsCast, JsValue};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Route {
    Home,
    Play,
    PlayLocal,
    BotProfile(&'static str),
    Game,
    Puzzles {
        starter: bool,
        id: Option<String>,
    },
    Learn {
        explorer: bool,
        study: Option<String>,
        from_game: Option<String>,
        from_position: bool,
    },
    Analysis,
    Games,
    Review(String),
    Profile,
    Settings,
    #[cfg(feature = "world-explorer")]
    World(Option<String>),
}

impl Route {
    pub(crate) fn parse(hash: &str, pathname: &str) -> Self {
        if hash.is_empty() || hash == "#" {
            if let Some(slug) = pathname.strip_prefix("/opponents/") {
                return Self::BotProfile(BotProfile::by_slug(slug).map_or("missing", |b| b.slug));
            }
            return Self::Home;
        }
        if let Some(slug) = hash.strip_prefix("#play/bot/") {
            return Self::BotProfile(BotProfile::by_slug(slug).map_or("missing", |b| b.slug));
        }
        if let Some(id) = hash.strip_prefix("#review/") {
            return Self::Review(id.to_owned());
        }
        if let Some(id) = hash.strip_prefix("#train/") {
            return Self::Puzzles {
                starter: id == "mate",
                id: (id != "mate").then(|| id.to_owned()),
            };
        }
        if let Some(tail) = hash.strip_prefix("#study/") {
            if tail == "position" {
                return Self::Learn {
                    explorer: false,
                    study: None,
                    from_game: None,
                    from_position: true,
                };
            }
            if let Some(game) = tail.strip_prefix("from/") {
                return Self::Learn {
                    explorer: false,
                    study: None,
                    from_game: Some(game.to_owned()),
                    from_position: false,
                };
            }
            return Self::Learn {
                explorer: false,
                study: Some(tail.to_owned()),
                from_game: None,
                from_position: false,
            };
        }
        #[cfg(feature = "world-explorer")]
        if let Some(name) = hash.strip_prefix("#world/") {
            return Self::World((!name.is_empty()).then(|| name.to_owned()));
        }
        match hash {
            #[cfg(feature = "world-explorer")]
            "#world" => Self::World(None),
            "#home" => Self::Home,
            "#play" | "#play/computer" | "#opponents" | "#opponents-heading" => {
                if let Some(slug) = pathname.strip_prefix("/opponents/")
                    && hash == "#opponents"
                {
                    return Self::BotProfile(
                        BotProfile::by_slug(slug).map_or("missing", |b| b.slug),
                    );
                }
                Self::Play
            }
            "#play/local" => Self::PlayLocal,
            "#game" => Self::Game,
            "#puzzles" | "#train" => Self::Puzzles {
                starter: false,
                id: None,
            },
            "#learn" | "#study" => Self::Learn {
                explorer: false,
                study: None,
                from_game: None,
                from_position: false,
            },
            "#explorer" => Self::Learn {
                explorer: true,
                study: None,
                from_game: None,
                from_position: false,
            },
            "#analysis" => Self::Analysis,
            "#games" | "#library" => Self::Games,
            "#profile" | "#personal-statistics" | "#simulated" => Self::Profile,
            s if s.starts_with("#simulated/") || s.starts_with("#practice/") => Self::Profile,
            "#settings" => Self::Settings,
            _ => Self::Home,
        }
    }

    pub(crate) fn nav_section(&self) -> &'static str {
        match self {
            Self::Home => "home",
            Self::Play | Self::PlayLocal | Self::BotProfile(_) | Self::Game => "play",
            Self::Puzzles { .. } => "puzzles",
            Self::Learn { .. } => "learn",
            Self::Analysis => "analysis",
            Self::Games | Self::Review(_) => "games",
            Self::Profile => "profile",
            Self::Settings => "settings",
            #[cfg(feature = "world-explorer")]
            Self::World(_) => "world",
        }
    }

    pub(crate) fn focus_target(&self) -> &'static str {
        match self {
            Self::Home => "home-workspace",
            Self::Play => "play-workspace",
            Self::BotProfile(_) => "bot-profile",
            Self::PlayLocal => "local-play-workspace",
            Self::Game => "practice-game",
            Self::Puzzles { .. } => "trainer",
            Self::Learn { explorer: true, .. } => "explorer",
            Self::Learn { .. } => "study",
            Self::Analysis => "analysis",
            Self::Games => "library",
            Self::Review(_) => "local-review",
            Self::Profile => "profile-workspace",
            Self::Settings => "settings-workspace",
            #[cfg(feature = "world-explorer")]
            Self::World(_) => "world-explorer",
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Router {
    pub route: RwSignal<Route>,
    pub hash: RwSignal<String>,
    pub bot_slug: RwSignal<&'static str>,
}

fn current_parts() -> (String, String) {
    let loc = window().location();
    (
        loc.hash().unwrap_or_default(),
        loc.pathname().unwrap_or_default(),
    )
}

impl Router {
    pub(crate) fn mount() -> Self {
        let (hash, pathname) = current_parts();
        let initial = Route::parse(&hash, &pathname);
        let initial_slug = match initial {
            Route::BotProfile(slug) => slug,
            _ => "",
        };
        let router = Self {
            route: RwSignal::new(initial),
            hash: RwSignal::new(hash),
            bot_slug: RwSignal::new(initial_slug),
        };
        let sync = move || {
            let (hash, pathname) = current_parts();
            let parsed = Route::parse(&hash, &pathname);
            if router.hash.with_untracked(|cur| *cur == hash)
                && router.route.with_untracked(|cur| *cur == parsed)
            {
                return;
            }
            if let Route::BotProfile(slug) = parsed {
                router.bot_slug.set(slug);
            } else if matches!(parsed, Route::Play) && !pathname.starts_with("/opponents/") {
                router.bot_slug.set("");
            }
            router.hash.set(hash);
            router.route.set(parsed.clone());
            focus_workspace(parsed.focus_target());
        };
        let on_hash = window_event_listener(ev::hashchange, move |_| sync());
        let on_pop = window_event_listener(ev::popstate, move |_| sync());
        on_cleanup(move || {
            on_hash.remove();
            on_pop.remove();
        });
        provide_context(router);
        router
    }

    pub(crate) fn go(self, fragment: &str) {
        let clean = fragment.trim_start_matches('#');
        let target_hash = format!("#{clean}");
        let (cur_hash, cur_path) = current_parts();
        if cur_path.starts_with("/opponents/") {
            if let Ok(history) = window().history() {
                let _ = history.push_state_with_url(
                    &JsValue::NULL,
                    "",
                    Some(&format!("/{target_hash}")),
                );
                let parsed = Route::parse(&target_hash, "/");
                self.hash.set(target_hash);
                self.route.set(parsed.clone());
                focus_workspace(parsed.focus_target());
            }
            return;
        }
        if cur_hash != target_hash {
            let _ = window().location().set_hash(clean);
        } else {
            let parsed = Route::parse(&target_hash, &cur_path);
            self.route.set(parsed.clone());
            focus_workspace(parsed.focus_target());
        }
    }

    pub(crate) fn open_bot(self, slug: &'static str) {
        let path = if slug.is_empty() {
            "/#play".to_owned()
        } else {
            format!("/opponents/{slug}")
        };
        let (cur_hash, cur_path) = current_parts();
        let target_path = if slug.is_empty() { "/" } else { &path };
        if (cur_path != target_path || !cur_hash.is_empty())
            && let Ok(history) = window().history()
        {
            let _ = history.push_state_with_url(&JsValue::NULL, "", Some(&path));
        }
        self.bot_slug.set(slug);
        let parsed = if slug.is_empty() {
            Route::Play
        } else {
            Route::BotProfile(slug)
        };
        self.hash.set(if slug.is_empty() {
            "#play".into()
        } else {
            String::new()
        });
        focus_workspace(parsed.focus_target());
        self.route.set(parsed);
    }
}

pub(crate) fn focus_workspace(target: &'static str) {
    leptos::leptos_dom::helpers::request_animation_frame(move || {
        if let Some(el) = document().get_element_by_id(target) {
            if el.matches(":focus-within").unwrap_or(false) {
                return;
            }
            let _ = el.set_attribute("tabindex", "-1");
            if let Some(html) = el.dyn_ref::<web_sys::HtmlElement>() {
                let _ = html.focus();
            }
        }
        // Focus can scroll tall workspaces to their midpoint. Anchor after the handoff.
        window().scroll_to_with_x_and_y(0.0, 0.0);
    });
}
