//! Only the pinned same-origin cookie transport is available to the web client.
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::{
    AbortSignal, Request, RequestCache, RequestCredentials, RequestInit, RequestMode,
    RequestRedirect, Response, WebSocket, Window,
};

use super::{Action, Error, Session};

#[derive(Clone)]
pub struct Client {
    window: Window,
    origin: String,
}

impl Client {
    pub fn new(window: Window, pin: &str) -> Result<Self, Error> {
        let origin = window.location().origin().map_err(|_| Error::Denied)?;
        if origin != pin || !origin.starts_with("https://") || !window.is_secure_context() {
            return Err(Error::Denied);
        }
        Ok(Self { window, origin })
    }

    pub fn connect(&self) -> Result<Channel, Error> {
        let url = format!("wss://{}/v1/ws", &self.origin["https://".len()..]);
        WebSocket::new_with_str(&url, "chessrust.v1")
            .map(|socket| Channel(socket, None))
            .map_err(|_| Error::Offline)
    }

    pub async fn send(
        &self,
        action: Action,
        handle: &str,
        password: &str,
        code: &str,
        session: Option<&Session>,
    ) -> Result<Option<Session>, Error> {
        let body = action.body(handle, password, code)?;
        let csrf = if action.ends_session() {
            Some(session.ok_or(Error::Denied)?.csrf())
        } else {
            None
        };
        let text = self
            .request(action, action.path(), Some(&body), csrf, 1024)
            .await?;
        if action.ends_session() {
            return Ok(None);
        }
        Session::decode(action, handle, &text).map(Some)
    }

    pub async fn lobby(&self, session: &Session, body: &str) -> Result<String, Error> {
        self.request(
            Action::Resume,
            "/v1/lobby",
            Some(body),
            Some(session.csrf()),
            2048,
        )
        .await
    }

    pub async fn read(&self, resource: Resource<'_>) -> Result<String, Error> {
        let path = match resource {
            Resource::Key => "/v1/receipt-key".to_owned(),
            Resource::Receipt(id) => format!("/v1/games/{}/receipt", game(id)?),
            Resource::Snapshot(id, from) => {
                format!("/v1/games/{}/snapshot?from_ply={from}", game(id)?)
            }
        };
        self.request(Action::Resume, &path, None, None, 64 * 1024)
            .await
    }

    async fn request(
        &self,
        action: Action,
        path: &str,
        body: Option<&str>,
        csrf: Option<&str>,
        limit: usize,
    ) -> Result<String, Error> {
        let init = RequestInit::new();
        init.set_method(if body.is_some() { "POST" } else { "GET" });
        init.set_mode(RequestMode::SameOrigin);
        init.set_credentials(RequestCredentials::SameOrigin);
        init.set_cache(RequestCache::NoStore);
        init.set_redirect(RequestRedirect::Error);
        init.set_signal(Some(&AbortSignal::timeout_with_u32(15_000)));
        if let Some(body) = body {
            init.set_body(&JsValue::from_str(body));
        }
        let request = Request::new_with_str_and_init(&format!("{}{}", self.origin, path), &init)
            .map_err(|_| Error::Invalid)?;
        request
            .headers()
            .set("content-type", "application/json")
            .map_err(|_| Error::Invalid)?;
        if let Some(csrf) = csrf {
            request
                .headers()
                .set("x-csrf-token", csrf)
                .map_err(|_| Error::Denied)?;
        }
        let response: Response = JsFuture::from(self.window.fetch_with_request(&request))
            .await
            .map_err(|_| Error::Offline)?
            .dyn_into()
            .map_err(|_| Error::Invalid)?;
        action.status(response.status())?;
        if action.ends_session() {
            return Ok(String::new());
        }
        let headers = response.headers();
        let length = headers
            .get("content-length")
            .ok()
            .flatten()
            .and_then(|n| n.parse::<usize>().ok())
            .ok_or(Error::Invalid)?;
        if !(1..=limit).contains(&length)
            || headers.get("content-type").ok().flatten().as_deref() != Some("application/json")
            || headers.has("content-encoding").unwrap_or(true)
        {
            return Err(Error::Invalid);
        }
        let text = JsFuture::from(response.text().map_err(|_| Error::Invalid)?)
            .await
            .map_err(|_| Error::Offline)?
            .as_string()
            .ok_or(Error::Invalid)?;
        if text.len() != length {
            return Err(Error::Invalid);
        }
        Ok(text)
    }
}

pub enum Resource<'a> {
    Key,
    Receipt(&'a str),
    Snapshot(&'a str, u32),
}

fn game(id: &str) -> Result<&str, Error> {
    if id.len() == 36
        && id.bytes().enumerate().all(|(i, b)| {
            if matches!(i, 8 | 13 | 18 | 23) {
                b == b'-'
            } else {
                b.is_ascii_hexdigit()
            }
        })
    {
        Ok(id)
    } else {
        Err(Error::Invalid)
    }
}

type Listener = wasm_bindgen::closure::Closure<dyn FnMut(web_sys::MessageEvent)>;
pub struct Channel(WebSocket, Option<Listener>);

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum State {
    Connecting,
    Connected,
    Disconnected,
}

impl Channel {
    pub fn listen(&mut self, mut receive: impl FnMut(String) + 'static) {
        let listener = Listener::new(move |event: web_sys::MessageEvent| {
            if let Some(text) = event.data().as_string().filter(|s| s.len() <= 65536) {
                receive(text);
            }
        });
        self.0
            .set_onmessage(Some(listener.as_ref().unchecked_ref()));
        self.1 = Some(listener);
    }

    pub fn send(&self, body: &str) -> Result<(), Error> {
        if body.len() > 4096 || self.state() != State::Connected || self.0.buffered_amount() > 65536
        {
            return Err(Error::Offline);
        }
        self.0.send_with_str(body).map_err(|_| Error::Offline)
    }
    pub fn state(&self) -> State {
        match self.0.ready_state() {
            WebSocket::CONNECTING => State::Connecting,
            WebSocket::OPEN if self.0.protocol() == "chessrust.v1" => State::Connected,
            _ => State::Disconnected,
        }
    }
}

impl Drop for Channel {
    fn drop(&mut self) {
        self.0.set_onmessage(None);
        let _ = self.0.close();
    }
}
