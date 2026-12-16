mod record;
mod view;

use crate::settings::{Settings, display_language};
use chess_connect::{
    Action, Error, Session,
    browser::{Channel, Client, State},
};
use chess_core::{Color, RealtimePreset, Variant};
use chess_ui::interaction::BoardInteraction;
use leptos::{prelude::*, task::spawn_local};
use record::{Phase, Record};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{rc::Rc, time::Duration};

fn now() -> f64 {
    window().performance().map_or(0., |p| p.now())
}
fn t(en: &'static str, vi: &'static str) -> &'static str {
    display_language().label(en, vi)
}

#[derive(Deserialize)]
#[serde(tag = "state", rename_all = "snake_case", deny_unknown_fields)]
enum Lobby {
    Idle,
    Waiting {
        generation: String,
        private: bool,
        code: Option<String>,
        variant: Variant,
        preset: RealtimePreset,
        ranked: bool,
    },
    Game {
        game_id: String,
        white: bool,
    },
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Screen {
    Login,
    Setup,
    Waiting,
    Game,
}

#[derive(Clone, Copy)]
struct Online {
    client: StoredValue<Client, LocalStorage>,
    session: StoredValue<Option<Rc<Session>>, LocalStorage>,
    channel: StoredValue<Option<Channel>, LocalStorage>,
    ticket: StoredValue<String>,
    id: StoredValue<String>,
    code: RwSignal<Option<String>>,
    identity: RwSignal<String>,
    screen: RwSignal<Screen>,
    message: RwSignal<&'static str>,
    busy: RwSignal<bool>,
    ranked: RwSignal<bool>,
    private: RwSignal<bool>,
    variant: RwSignal<Variant>,
    preset: RwSignal<RealtimePreset>,
    side: RwSignal<Color>,
    game: RwSignal<Option<Record>>,
    cursor: RwSignal<usize>,
    interaction: RwSignal<BoardInteraction>,
    live: RwSignal<bool>,
    pending: RwSignal<Option<String>>,
    clock: RwSignal<f64>,
    retry: StoredValue<f64>,
    backoff: StoredValue<f64>,
    deadline: StoredValue<f64>,
    latest: StoredValue<u64>,
    reading: StoredValue<bool>,
    synced: StoredValue<bool>,
    generation: StoredValue<u64>,
}

impl Online {
    fn lost(self) {
        self.generation.update_value(|n| *n += 1);
        self.channel.set_value(None);
        self.live.set(false);
        self.reading.set_value(false);
        self.synced.set_value(false);
        self.pending.set(None);
        self.interaction.set(BoardInteraction::default());
        self.message.set(t(
            "Connection lost · Reconnecting…",
            "Mất kết nối · Đang kết nối lại…",
        ));
        self.retry.set_value(now() + self.backoff.get_value());
        self.backoff
            .update_value(|ms| *ms = (*ms * 2.).min(30_000.));
    }

    fn failure(self, e: Error) {
        if matches!(e, Error::Credentials | Error::Denied) {
            self.lost();
            self.ranked.set(false);
            self.screen.set(Screen::Login);
            self.game.set(None);
            self.identity.set(String::new());
            self.session.set_value(None);
            self.code.set(None);
            self.message.set(t(
                "Session expired or unavailable. Sign in to continue.",
                "Phiên không còn hiệu lực. Đăng nhập để tiếp tục.",
            ));
        } else if e == Error::Offline {
            self.lost();
        } else {
            self.message.set(match e {
                Error::Conflict => t(
                    "Check your active game or queue. If the rated pair limit was reached, choose casual play.",
                    "Kiểm tra hàng chờ và ván đang chơi. Nếu đã đạt giới hạn, hãy chọn chơi không tính Elo.",
                ),
                Error::Limited => t(
                    "Request limit reached. Please wait.",
                    "Quá nhiều yêu cầu. Vui lòng chờ.",
                ),
                _ => t(
                    "Check the code, settings and eligibility. Try casual play.",
                    "Kiểm tra mã, cài đặt và điều kiện. Hãy thử chơi không tính Elo.",
                ),
            });
            self.retry.set_value(now() + 5000.);
        }
    }

    fn lobby(self, action: &'static str, invite: Option<String>) {
        if self.busy.get_untracked() {
            return;
        }
        let body = match action {
            "status" => json!({"action":action}),
            "cancel" => json!({"action":action,"generation":self.ticket.get_value()}),
            _ => {
                let mut config = json!({"action":action,"variant":self.variant.get_untracked(),"preset":self.preset.get_untracked(),"ranked":self.ranked.get_untracked()});
                if let Some(code) = invite {
                    config["code"] = code.into();
                }
                config
            }
        };
        self.busy.set(true);
        let client = self.client.get_value();
        spawn_local(async move {
            let result = async {
                let session = if let Some(session) = self.session.get_value() {
                    session
                } else {
                    let s = client
                        .send(Action::Resume, "", "", "", None)
                        .await?
                        .ok_or(Error::Credentials)?;
                    self.identity.set(s.handle.clone().unwrap_or_default());
                    let session = Rc::new(s);
                    self.session.set_value(Some(session.clone()));
                    session
                };
                let raw = client.lobby(&session, &body.to_string()).await?;
                serde_json::from_str::<Lobby>(&raw).map_err(|_| Error::Invalid)
            }
            .await;
            self.busy.set(false);
            let reply = match result {
                Ok(r) => r,
                Err(e) => {
                    self.failure(e);
                    return;
                }
            };
            self.retry.set_value(now() + 1400.);
            self.backoff.set_value(1000.);
            self.message.set("");
            match reply {
                Lobby::Idle => {
                    if action == "status" && self.screen.get_untracked() == Screen::Waiting {
                        self.message.set(t(
                            "Search ended. Start again when ready.",
                            "Đã ngừng tìm. Bạn có thể tìm lại.",
                        ));
                    }
                    self.code.set(None);
                    self.screen.set(Screen::Setup);
                }
                Lobby::Waiting {
                    generation,
                    private,
                    code,
                    variant,
                    preset,
                    ranked,
                } => {
                    if self.ticket.get_value() != generation {
                        self.code.set(code);
                    }
                    self.ticket.set_value(generation);
                    self.private.set(private);
                    self.variant.set(variant);
                    self.preset.set(preset);
                    self.ranked.set(ranked);
                    self.screen.set(Screen::Waiting);
                }
                Lobby::Game { game_id, white } => {
                    self.code.set(None);
                    self.id.set_value(game_id);
                    self.side
                        .set(if white { Color::White } else { Color::Black });
                    self.screen.set(Screen::Game);
                    self.connect();
                }
            }
        });
    }

    fn connect(self) {
        self.message.set(t("Connecting…", "Đang kết nối…"));
        self.deadline.set_value(now() + 10_000.);
        self.synced.set_value(false);
        self.latest.set_value(0);
        let Ok(mut channel) = self.client.get_value().connect() else {
            self.lost();
            return;
        };
        channel.listen(move |text| self.receive(&text));
        self.channel.set_value(Some(channel));
    }

    fn send(self, kind: &str, payload: Value) {
        if kind != "sync" && (!self.live.get_untracked() || self.pending.get_untracked().is_some())
        {
            return;
        }
        let revision = self
            .game
            .with_untracked(|g| g.as_ref().map_or(0, |r| r.key.revision.0));
        let mut nonce = [0u8; 16];
        if window()
            .crypto()
            .and_then(|c| c.get_random_values_with_u8_array(&mut nonce))
            .is_err()
        {
            self.lost();
            return;
        }
        let id = format!("{:032x}", u128::from_le_bytes(nonce));
        let body = json!({"protocol_version":1,"message_type":"command","command_id":id,"game_id":self.id.get_value(),"expected_revision":revision,"kind":kind,"payload":payload});
        if self.channel.with_value(|s| {
            s.as_ref()
                .is_some_and(|ch| ch.send(&body.to_string()).is_ok())
        }) {
            self.pending.set(Some(id));
            self.deadline.set_value(now() + 10_000.);
        } else {
            self.lost();
        }
    }

    fn receive(self, text: &str) {
        #[derive(Deserialize)]
        struct Envelope {
            protocol_version: u8,
            message_type: String,
            game_id: String,
            kind: String,
            seq: u64,
            payload: Value,
        }
        let Ok(event) = serde_json::from_str::<Envelope>(text) else {
            self.lost();
            return;
        };
        if event.protocol_version != 1
            || event.message_type != "event"
            || event.game_id != self.id.get_value()
        {
            self.lost();
            return;
        }
        if matches!(event.kind.as_str(), "ack" | "error") {
            if self.pending.get_untracked().as_deref() != event.payload["command_id"].as_str() {
                return;
            }
            self.pending.set(None);
            if event.kind == "error" || event.payload["disposition"] == "resync_required" {
                self.message.set(t(
                    "Command declined. Check the updated position.",
                    "Lệnh bị từ chối. Kiểm tra thế cờ mới.",
                ));
            } else {
                self.message.set("");
            }
        } else if event.seq <= self.latest.get_value() && event.kind != "snapshot" {
            return;
        }
        self.latest.update_value(|s| *s = (*s).max(event.seq));
        if self.pending.get_untracked().is_none() {
            self.refresh();
        }
    }

    fn refresh(self) {
        if self.reading.get_value() {
            return;
        }
        self.reading.set_value(true);
        self.live.set(false);
        self.deadline.set_value(now() + 15_000.);
        let epoch = self.generation.get_value();
        spawn_local(async move {
            let result = Record::read(&self.client.get_value(), &self.id.get_value()).await;
            if epoch != self.generation.get_value() {
                return;
            }
            self.reading.set_value(false);
            match result {
                Ok(r) => {
                    if r.seq < self.latest.get_value() {
                        self.refresh();
                        return;
                    }
                    self.latest.set_value(r.seq);
                    self.deadline.set_value(now() + 20_000.);
                    let finished = r.snapshot.state == Phase::Finished;
                    if !self
                        .game
                        .with_untracked(|old| old.as_ref().is_some_and(|old| old.key == r.key))
                    {
                        self.interaction.update(|i| i.position_changed(true));
                    }
                    self.cursor.set(r.snapshot.moves.len());
                    if !self
                        .game
                        .with_untracked(|old| old.as_ref().is_some_and(|old| old.key == r.key))
                    {
                        self.game.set(Some(r));
                    } else {
                        self.game.update_untracked(|old| *old = Some(r));
                    }
                    self.backoff.set_value(1000.);
                    self.live.set(!finished);
                    if finished {
                        self.channel.set_value(None);
                    }
                }
                Err(Error::Credentials | Error::Denied) => self.failure(Error::Credentials),
                Err(_) => self.lost(),
            }
        });
    }

    fn tick(self) {
        let time = now();
        if self.busy.get_untracked() {
            return;
        }
        if self.screen.get_untracked() == Screen::Waiting && time >= self.retry.get_value() {
            self.lobby("status", None);
        }
        if self.screen.get_untracked() != Screen::Game
            || self.game.with_untracked(|g| {
                g.as_ref()
                    .is_some_and(|r| r.snapshot.state == Phase::Finished)
            })
        {
            return;
        }
        self.clock.set(time);
        let state = self.channel.with_value(|s| s.as_ref().map(Channel::state));
        if state.is_none() {
            if time >= self.retry.get_value() && window().navigator().on_line() {
                self.session.set_value(None);
                self.lobby("status", None);
            }
        } else if !window().navigator().on_line()
            || state == Some(State::Disconnected)
            || (!self.live.get_untracked() || self.pending.get_untracked().is_some())
                && time > self.deadline.get_value()
        {
            self.lost();
        } else if state == Some(State::Connected)
            && (!self.synced.get_value()
                || (self.live.get_untracked()
                    && self.pending.get_untracked().is_none()
                    && time > self.deadline.get_value()))
        {
            self.synced.set_value(true);
            self.send("sync", json!({"last_seq":0}));
        }
    }
}

pub(super) fn page() -> impl IntoView {
    let settings = Settings::mount();
    let pin = document()
        .get_element_by_id("account-origin")
        .and_then(|p| p.get_attribute("content"))
        .unwrap_or_default();
    let Ok(client) = Client::new(window(), &pin) else {
        return view! {<a href="/">{t("Play offline","Chơi ngoại tuyến")}</a>}.into_any();
    };
    let app = Online {
        client: StoredValue::new_local(client),
        session: StoredValue::new_local(None),
        channel: StoredValue::new_local(None),
        ticket: StoredValue::new(String::new()),
        id: StoredValue::new(String::new()),
        code: RwSignal::new(None),
        identity: RwSignal::new(String::new()),
        screen: RwSignal::new(Screen::Login),
        message: RwSignal::new(t("Connecting…", "Đang kết nối…")),
        busy: RwSignal::new(false),
        ranked: RwSignal::new(false),
        private: RwSignal::new(false),
        variant: RwSignal::new(Variant::Standard),
        preset: RwSignal::new(RealtimePreset::Rapid10_0),
        side: RwSignal::new(Color::White),
        game: RwSignal::new(None),
        cursor: RwSignal::new(0),
        interaction: RwSignal::new(BoardInteraction::default()),
        live: RwSignal::new(false),
        pending: RwSignal::new(None),
        clock: RwSignal::new(now()),
        retry: StoredValue::new(0.),
        backoff: StoredValue::new(1000.),
        deadline: StoredValue::new(0.),
        latest: StoredValue::new(0),
        reading: StoredValue::new(false),
        synced: StoredValue::new(false),
        generation: StoredValue::new(0),
    };
    app.lobby("status", None);
    let timer = set_interval_with_handle(move || app.tick(), Duration::from_millis(100)).ok();
    on_cleanup(move || {
        if let Some(timer) = timer {
            timer.clear();
        }
    });
    view::layout(app, settings).into_any()
}
