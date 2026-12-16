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
            .map(Channel)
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
        let init = RequestInit::new();
        init.set_method("POST");
        init.set_mode(RequestMode::SameOrigin);
        init.set_credentials(RequestCredentials::SameOrigin);
        init.set_cache(RequestCache::NoStore);
        init.set_redirect(RequestRedirect::Error);
        init.set_signal(Some(&AbortSignal::timeout_with_u32(15_000)));
        init.set_body(&JsValue::from_str(&action.body(handle, password, code)?));
        let request =
            Request::new_with_str_and_init(&format!("{}{}", self.origin, action.path()), &init)
                .map_err(|_| Error::Invalid)?;
        request
            .headers()
            .set("content-type", "application/json")
            .map_err(|_| Error::Invalid)?;
        if action.ends_session() {
            let csrf = session.ok_or(Error::Denied)?.csrf();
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
            return Ok(None);
        }
        let headers = response.headers();
        let length = headers
            .get("content-length")
            .ok()
            .flatten()
            .and_then(|n| n.parse::<usize>().ok())
            .ok_or(Error::Invalid)?;
        if !(1..=1024).contains(&length)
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
        Session::decode(action, handle, &text).map(Some)
    }
}

pub struct Channel(WebSocket);

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum State {
    Connecting,
    Connected,
    Disconnected,
}

impl Channel {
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
        let _ = self.0.close();
    }
}
