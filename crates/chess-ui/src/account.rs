use std::{rc::Rc, time::Duration};

use chess_connect::{
    Action, Error, Session,
    browser::{Channel, Client, State},
};
use leptos::{ev, prelude::*, task::spawn_local};

#[derive(Clone, Copy)]
struct Account {
    vi: bool,
    client: StoredValue<Client, LocalStorage>,
    session: StoredValue<Option<Rc<Session>>, LocalStorage>,
    channel: StoredValue<Option<Channel>, LocalStorage>,
    mode: RwSignal<Action>,
    name: RwSignal<Option<String>>,
    recovery: RwSignal<Option<String>>,
    message: RwSignal<&'static str>,
    busy: RwSignal<bool>,
    confirmed: RwSignal<bool>,
    state: RwSignal<State>,
    started: RwSignal<f64>,
    expires: RwSignal<f64>,
}

fn now() -> f64 {
    window().performance().map_or(0., |p| p.now())
}

impl Account {
    fn label(self, en: &'static str, vi: &'static str) -> &'static str {
        if self.vi { vi } else { en }
    }

    fn error(self, error: Error) -> &'static str {
        match error {
            Error::Handle => self.label(
                "Use 3–24 letters A–Z, numbers or underscores.",
                "Dùng 3–24 chữ cái A–Z, chữ số hoặc dấu gạch dưới.",
            ),
            Error::Password => self.label(
                "Use at least 12 characters and at most 256 bytes.",
                "Dùng ít nhất 12 ký tự và tối đa 256 byte.",
            ),
            Error::Code => self.label(
                "Enter the 43-character recovery code.",
                "Nhập mã khôi phục gồm 43 ký tự.",
            ),
            Error::Credentials => self.label(
                "Check your username and credentials.",
                "Kiểm tra tên và thông tin đăng nhập.",
            ),
            Error::Conflict => self.label(
                "Username unavailable. Try another.",
                "Tên đã được sử dụng. Hãy thử tên khác.",
            ),
            Error::Limited => self.label(
                "Too many attempts. Wait a minute and try again.",
                "Quá nhiều yêu cầu. Hãy thử lại sau một phút.",
            ),
            Error::Denied => self.label(
                "Session changed. Check again before continuing.",
                "Phiên đã thay đổi. Hãy kiểm tra lại.",
            ),
            Error::Offline | Error::Invalid => self.label(
                "Couldn’t confirm the session. Check your connection and try again.",
                "Không xác nhận được phiên. Hãy kiểm tra kết nối rồi thử lại.",
            ),
        }
    }

    fn switch(self, mode: Action) {
        self.message.set("");
        self.mode.set(mode);
        self.confirmed.set(false);
    }

    fn clear(self) {
        self.channel.set_value(None);
        self.session.set_value(None);
        self.name.set(None);
        self.state.set(State::Disconnected);
        self.recovery.set(None);
        self.switch(Action::Login);
    }

    fn tick(self) {
        if self.busy.get_untracked() || self.name.with_untracked(Option::is_none) {
            return;
        }
        let elapsed = now() - self.started.get_untracked();
        let state = self
            .channel
            .with_value(|socket| socket.as_ref().map_or(State::Disconnected, Channel::state));
        if now() >= self.expires.get_untracked() {
            self.clear();
            self.message.set(self.label(
                "Session expired. Sign in again.",
                "Phiên đã hết hạn. Hãy đăng nhập lại.",
            ));
        } else if state == State::Disconnected || (state == State::Connecting && elapsed > 12_000.)
        {
            self.channel.set_value(None);
            if self.state.get_untracked() != State::Disconnected {
                self.state.set(State::Disconnected);
                // A closed socket can mean that another device revoked the session.
                // Never keep displaying an unverified identity or replay a mutation.
                self.mode.set(Action::Resume);
                self.message.set(self.label(
                    "Connection lost. Check your session to continue.",
                    "Đã mất kết nối. Hãy kiểm tra lại phiên.",
                ));
            }
        } else if state != self.state.get_untracked() {
            self.state.set(state);
        }
    }

    fn request(self, action: Action) {
        if self.busy.get_untracked() {
            return;
        }
        let input = |id: &str| {
            use leptos::wasm_bindgen::JsCast;
            document()
                .get_element_by_id(id)
                .and_then(|el| el.dyn_into::<web_sys::HtmlInputElement>().ok())
                .map(|el| {
                    let value = el.value();
                    if id != "handle" {
                        el.set_value("");
                    }
                    value
                })
                .unwrap_or_default()
        };
        let (handle, password, code) =
            if matches!(action, Action::Login | Action::Signup | Action::Recover) {
                (input("handle"), input("password"), input("code"))
            } else {
                Default::default()
            };
        self.message.set("");
        self.busy.set(true);
        let client = self.client.get_value();
        let previous = self.session.get_value();
        let started = now();
        spawn_local(async move {
            let result = client
                .send(
                    action,
                    handle.trim(),
                    &password,
                    code.trim(),
                    previous.as_deref(),
                )
                .await;
            match result {
                Ok(Some(mut session)) => {
                    self.clear();
                    self.started.set(started);
                    self.expires
                        .set(started + 1000. * f64::from(session.expires_in));
                    self.recovery.set(session.recovery_code.take());
                    self.name
                        .set(Some(session.handle.clone().unwrap_or_default()));
                    self.session.set_value(Some(Rc::new(session)));
                    self.state.set(State::Connecting);
                    self.channel.set_value(client.connect().ok());
                }
                Ok(None) => {
                    self.clear();
                    self.message.set(self.label("Signed out.", "Đã đăng xuất."));
                }
                Err(Error::Credentials) if action == Action::Resume || action.ends_session() => {
                    self.clear();
                    if previous.is_some() {
                        self.message.set(self.label(
                            "Session ended. Sign in again.",
                            "Phiên đã kết thúc. Hãy đăng nhập lại.",
                        ));
                    }
                }
                Err(error) => {
                    if action.ends_session()
                        || action == Action::Resume
                        || matches!(error, Error::Offline | Error::Invalid)
                    {
                        self.channel.set_value(None);
                        self.state.set(State::Disconnected);
                        self.mode.set(Action::Resume);
                    }
                    self.message.set(self.error(error));
                }
            }
            self.busy.set(false);
            self.tick();
        });
    }

    fn sign_in(self, mode: Action) -> impl IntoView {
        let login = self.label("Sign in", "Đăng nhập");
        let create = self.label("Create account", "Tạo tài khoản");
        let recovering = mode == Action::Recover;
        let title = match mode {
            Action::Signup => create,
            Action::Recover => self.label("Reset password", "Đặt lại mật khẩu"),
            _ => login,
        };
        let show = RwSignal::new(false);
        view! {
            <h1>{title}</h1>
            <form on:submit=move |event| {event.prevent_default(); self.request(mode);}>
                <label for="handle">{self.label("Username","Tên đăng nhập")}</label>
                <input id="handle" required maxlength="24" autocomplete="username" spellcheck="false" autocapitalize="none"/>
                {(mode==Action::Signup).then(||view!{<small>{self.label("3–24 letters A–Z, numbers or underscores","3–24 chữ cái A–Z, chữ số hoặc dấu gạch dưới")}</small>})}
                {recovering.then(||view!{
                    <label for="code">{self.label("Recovery code","Mã khôi phục")}</label>
                    <input id="code" type="password" required maxlength="43" autocomplete="off"/>
                })}
                <label for="password">{if recovering {self.label("New password","Mật khẩu mới")} else {self.label("Password","Mật khẩu")}}</label>
                <div class="password-field">
                    <input id="password" type=move || if show.get() {"text"} else {"password"} required maxlength="256"
                        autocomplete=if mode==Action::Login {"current-password"} else {"new-password"}/>
                    <button id="show" type="button" class="btn-ghost" aria-pressed=move ||show.get().to_string()
                        on:click=move |_| show.update(|s| *s = !*s)>{move || if show.get() {self.label("Hide","Ẩn")} else {self.label("Show","Hiện")}}</button>
                </div>
                {(mode!=Action::Login).then(||view!{<small>{self.label("At least 12 characters","Tối thiểu 12 ký tự")}</small>})}
                {(mode==Action::Login).then(||view!{
                    <button type="button" id="recover" class="btn-ghost" on:click=move |_|self.switch(Action::Recover)>
                        {self.label("Forgot password?","Quên mật khẩu?")}
                    </button>
                })}
                <button class="btn-primary" type="submit">{title}</button>
            </form>
            {if mode==Action::Login {
                view!{
                    <button id="create" class="btn-secondary" on:click=move |_|self.switch(Action::Signup)>{create}</button>
                    <button id="guest" class="btn-ghost" on:click=move |_|self.request(Action::Guest)>
                        {self.label("Continue as guest · 15 min","Tiếp tục với tư cách khách · 15 phút")}
                    </button>
                }.into_any()
            } else {
                view!{<button id="login" class="btn-secondary" on:click=move |_|self.switch(Action::Login)>{self.label("Back to sign in","Quay lại đăng nhập")}</button>}.into_any()
            }}
        }
    }

    fn body(self) -> impl IntoView {
        if let Some(code) = self.recovery.get() {
            return view!{
                <h1>{self.label("Save your recovery code","Lưu mã khôi phục")}</h1>
                <p>{self.label("Store this code privately. It’s shown only once and lets you reset your password.","Lưu mã này ở nơi an toàn. Mã chỉ hiện một lần và cho phép đặt lại mật khẩu.")}</p>
                <code id="recovery">{code}</code>
                <button class="btn-primary" id="saved" on:click=move |_|self.recovery.set(None)>{self.label("I’ve saved my code","Tôi đã lưu mã")}</button>
            }.into_any();
        }
        let mode = self.mode.get();
        if mode == Action::Resume {
            return view!{
                <h1>{self.label("Account","Tài khoản")}</h1>
                <button class="btn-primary" id="retry" on:click=move |_|self.request(Action::Resume)>{self.label("Check session","Kiểm tra phiên")}</button>
            }.into_any();
        }
        let Some(name) = self.name.get() else {
            return self.sign_in(mode).into_any();
        };
        let guest = name.is_empty();
        view!{
            <h1 id="identity">{if guest {self.label("Guest","Khách").to_owned()} else {name}}</h1>
            <p role="status" id="connection" data-live=move ||(self.state.get()==State::Connected).to_string()>{move ||match self.state.get() {
                State::Connecting=>self.label("Connecting…","Đang kết nối…"),
                State::Connected=>self.label("Connected","Đã kết nối"),
                State::Disconnected=>self.label("Connection lost · Session unconfirmed","Mất kết nối · Chưa xác nhận phiên"),
            }}</p>
            {document().get_element_by_id("online-play").map(|_|view!{<a class="btn-primary" href="/online.html">{self.label("Play Online","Chơi trực tuyến")}</a>})}
            <button id="refresh" class="btn-secondary" on:click=move |_|self.request(Action::Resume)>{self.label("Check session","Kiểm tra phiên")}</button>
            <button id="logout" class="btn-primary" on:click=move |_|self.request(Action::Logout)>{self.label("Sign out","Đăng xuất")}</button>
            {(!guest).then(||view!{
                {move || if self.confirmed.get() {
                    view!{
                        <p>{self.label("Sign out on every device, including this one?","Đăng xuất trên mọi thiết bị, kể cả thiết bị này?")}</p>
                        <button class="btn-danger" id="confirm" on:click=move |_|self.request(Action::RevokeAll)>{self.label("Sign out everywhere","Đăng xuất mọi nơi")}</button>
                        <button class="btn-ghost" id="cancel" on:click=move |_|self.confirmed.set(false)>{self.label("Cancel","Hủy")}</button>
                    }.into_any()
                } else {
                    view!{<button class="btn-ghost" id="revoke" on:click=move |_|self.confirmed.set(true)>{self.label("Sign out on all devices","Đăng xuất trên mọi thiết bị")}</button>}.into_any()
                }}
            })}
        }.into_any()
    }
}

pub fn page() -> impl IntoView {
    let vi = window()
        .navigator()
        .language()
        .is_some_and(|s| s.split('-').next() == Some("vi"));
    if let Some(root) = document().document_element() {
        let _ = root.set_attribute("lang", if vi { "vi" } else { "en" });
    }
    let pin = document()
        .get_element_by_id("account-origin")
        .and_then(|el| el.get_attribute("content"))
        .unwrap_or_default();
    let Ok(client) = Client::new(window(), &pin) else {
        return view!{<main><a href="/">{if vi {"Chơi ngoại tuyến"} else {"Play offline"}}</a></main>}.into_any();
    };
    document().set_title(if vi {
        "Tài khoản · ChessRust"
    } else {
        "Account · ChessRust"
    });
    let state = Account {
        vi,
        client: StoredValue::new_local(client),
        session: StoredValue::new_local(None),
        channel: StoredValue::new_local(None),
        mode: RwSignal::new(Action::Resume),
        name: RwSignal::new(None),
        recovery: RwSignal::new(None),
        message: RwSignal::new(""),
        busy: RwSignal::new(false),
        confirmed: RwSignal::new(false),
        state: RwSignal::new(State::Disconnected),
        started: RwSignal::new(0.),
        expires: RwSignal::new(0.),
    };
    state.request(Action::Resume);
    let timer = set_interval_with_handle(move || state.tick(), Duration::from_secs(1)).ok();
    let focus =
        leptos::leptos_dom::helpers::window_event_listener(ev::focus, move |_| state.tick());
    on_cleanup(move || {
        if let Some(timer) = timer {
            timer.clear();
        }
        focus.remove();
    });
    view!{
        <main class="app account" data-theme="system">
            <a class="wordmark" href="/">"Chess"<span>"Rust"</span></a>
            <section class="card">
                <fieldset disabled=move ||state.busy.get()>{move ||state.body()}</fieldset>
                <div id="message" role="status" aria-live="polite">{move ||if state.busy.get() {state.label("Please wait…","Vui lòng chờ…")} else {state.message.get()}}</div>
            </section>
            <p>{state.label("Your offline games stay on this device.","Ván ngoại tuyến vẫn ở trên thiết bị này.")}</p>
            <a class="btn-ghost" href="/">{state.label("Play offline","Chơi ngoại tuyến")}</a>
        </main>
    }.into_any()
}
