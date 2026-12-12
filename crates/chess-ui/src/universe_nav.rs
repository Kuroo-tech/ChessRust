use std::{collections::VecDeque, time::Duration};

use leptos::{
    ev,
    leptos_dom::helpers::{set_timeout, window_event_listener},
    prelude::*,
};
use wasm_bindgen::{JsCast, JsValue};
use web_sys::HtmlElement;

const MAX_VIEWS: usize = 32;

#[derive(Clone, Default)]
struct Place {
    scroll: f64,
    focus: String,
}

#[derive(Clone, Copy)]
pub struct Navigation {
    pub location: RwSignal<String>,
    places: StoredValue<VecDeque<(String, Place)>>,
    orientations: RwSignal<VecDeque<(String, bool)>>,
}

fn location() -> String {
    let url = window().location();
    format!(
        "{}{}",
        url.pathname().unwrap_or_default(),
        url.hash().unwrap_or_default()
    )
}

impl Navigation {
    pub fn mount() -> Self {
        let nav = Self {
            location: RwSignal::new(location()),
            places: StoredValue::new(VecDeque::new()),
            orientations: RwSignal::new(VecDeque::new()),
        };
        if let Ok(history) = window().history() {
            let _ = js_sys::Reflect::set(&history, &"scrollRestoration".into(), &"manual".into());
        }
        let scroll = window_event_listener(ev::scroll, move |_| nav.remember());
        let focus = window_event_listener(ev::focusin, move |_| nav.remember());
        let pop = window_event_listener(ev::popstate, move |_| nav.sync());
        let hash = window_event_listener(ev::hashchange, move |_| nav.sync());
        on_cleanup(move || {
            scroll.remove();
            focus.remove();
            pop.remove();
            hash.remove();
        });
        nav
    }

    pub fn fragment(&self) -> String {
        self.location.with(|path| {
            path.split_once('#')
                .map_or(String::new(), |(_, hash)| format!("#{hash}"))
        })
    }

    pub fn flipped(self, replay: &str, default: bool) -> bool {
        self.orientations.with(|states| {
            states
                .iter()
                .find(|(key, _)| key == replay)
                .map_or(default, |(_, flipped)| *flipped)
        })
    }

    pub fn flip(self, replay: String, default: bool) {
        let flipped = !untrack(|| self.flipped(&replay, default));
        self.orientations.update(|states| {
            if let Some(index) = states.iter().position(|(key, _)| *key == replay) {
                states.remove(index);
            }
            states.push_front((replay, flipped));
            states.truncate(MAX_VIEWS);
        });
    }

    pub fn open(self, target: &str, replace_ply: bool) {
        let target = if target.starts_with('#') {
            let current = self.location.get_untracked();
            format!("{}{target}", current.split('#').next().unwrap_or("/"))
        } else {
            target.into()
        };
        if self.location.with_untracked(|path| *path == target) {
            return;
        }
        self.remember();
        if let Ok(history) = window().history() {
            let written = if replace_ply {
                history.replace_state_with_url(&JsValue::NULL, "", Some(&target))
            } else {
                history.push_state_with_url(&JsValue::NULL, "", Some(&target))
            };
            if written.is_ok() {
                self.sync();
            }
        }
    }

    fn remember(self) {
        let path = self.location.get_untracked();
        let scroll = window().scroll_y().unwrap_or_default();
        let focus = document().active_element().map_or(String::new(), |e| {
            e.get_attribute("data-nav-focus").unwrap_or_else(|| e.id())
        });
        self.places.update_value(|places| {
            if let Some(index) = places.iter().position(|(key, _)| *key == path) {
                places.remove(index);
            }
            places.push_front((path, Place { scroll, focus }));
            places.truncate(MAX_VIEWS);
        });
    }

    fn sync(self) {
        let path = location();
        if self.location.with_untracked(|current| *current == path) {
            return;
        }
        let place = self.places.with_value(|places| {
            places
                .iter()
                .find(|(key, _)| *key == path)
                .map(|(_, place)| place.clone())
        });
        self.location.set(path.clone());
        set_timeout(
            move || {
                if self.location.get_untracked() != path {
                    return;
                }
                if let Some(place) = place {
                    if !place.focus.is_empty() {
                        let target = document().get_element_by_id(&place.focus).or_else(|| {
                            let nodes = document().query_selector_all("[data-nav-focus]").ok()?;
                            (0..nodes.length()).find_map(|index| {
                                let node =
                                    nodes.item(index)?.dyn_into::<web_sys::Element>().ok()?;
                                (node.get_attribute("data-nav-focus").as_deref()
                                    == Some(&place.focus))
                                .then_some(node)
                            })
                        });
                        if let Some(element) = target.and_then(|e| e.dyn_into::<HtmlElement>().ok())
                        {
                            let _ = element.focus();
                        }
                    }
                    window().scroll_to_with_x_and_y(0.0, place.scroll);
                } else if path.contains("#simulated/") || path.contains("#saved/") {
                    if let Some(target) = document().get_element_by_id("history-title") {
                        target.scroll_into_view();
                    }
                } else if path.starts_with("/opponents/")
                    && !path.contains('#')
                    && let Some(target) = document().get_element_by_id("bot-profile")
                {
                    target.scroll_into_view();
                }
            },
            Duration::from_millis(20),
        );
    }
}
