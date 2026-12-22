//! Abstract HTTP transport and CORS-safe browser Fetch implementation.

use std::future::Future;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransportError {
    Timeout,
    Network,
    ResponseTooLarge,
    DisallowedRedirect,
    Cancelled,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HttpResponse {
    pub status: u16,
    pub content_type: Option<String>,
    pub retry_after: Option<String>,
    pub body: Vec<u8>,
}

/// Single-threaded friendly GET transport so WASM and offline mock transports share one interface.
pub trait HttpTransport {
    fn get(
        &self,
        url: &str,
        max_bytes: usize,
        timeout_ms: u64,
    ) -> impl Future<Output = Result<HttpResponse, TransportError>>;
}

/// Browser Fetch transport using simple CORS `GET` requests with zero custom headers.
#[cfg(target_arch = "wasm32")]
#[derive(Clone)]
pub struct BrowserTransport {
    window: web_sys::Window,
}

#[cfg(target_arch = "wasm32")]
impl BrowserTransport {
    pub fn new(window: web_sys::Window) -> Self {
        Self { window }
    }
}

#[cfg(target_arch = "wasm32")]
impl HttpTransport for BrowserTransport {
    async fn get(
        &self,
        url: &str,
        max_bytes: usize,
        timeout_ms: u64,
    ) -> Result<HttpResponse, TransportError> {
        use wasm_bindgen::JsCast;
        use wasm_bindgen_futures::JsFuture;
        use web_sys::{
            AbortSignal, Request, RequestCache, RequestCredentials, RequestInit, RequestMode,
            RequestRedirect, Response,
        };

        if !url.starts_with(super::CHESSCOM_API_PREFIX) {
            return Err(TransportError::Network);
        }

        let init = RequestInit::new();
        init.set_method("GET");
        init.set_mode(RequestMode::Cors);
        init.set_credentials(RequestCredentials::Omit);
        init.set_cache(RequestCache::Default);
        init.set_redirect(RequestRedirect::Error);

        let timeout = u32::try_from(timeout_ms).unwrap_or(u32::MAX);
        let signal = AbortSignal::timeout_with_u32(timeout);
        init.set_signal(Some(&signal));

        // Do not attach User-Agent or custom headers that fail or trigger CORS preflight.
        let request =
            Request::new_with_str_and_init(url, &init).map_err(|_| TransportError::Network)?;
        let response: Response = JsFuture::from(self.window.fetch_with_request(&request))
            .await
            .map_err(|_| {
                if signal.aborted() {
                    TransportError::Timeout
                } else {
                    TransportError::Network
                }
            })?
            .dyn_into()
            .map_err(|_| TransportError::Network)?;

        let headers = response.headers();
        if let Some(length) = headers
            .get("content-length")
            .ok()
            .flatten()
            .and_then(|value| value.parse::<usize>().ok())
            && length > max_bytes
        {
            return Err(TransportError::ResponseTooLarge);
        }

        let status = response.status();
        let content_type = headers.get("content-type").ok().flatten();
        let retry_after = headers.get("retry-after").ok().flatten();

        let text = JsFuture::from(response.text().map_err(|_| TransportError::Network)?)
            .await
            .map_err(|_| {
                if signal.aborted() {
                    TransportError::Timeout
                } else {
                    TransportError::Network
                }
            })?
            .as_string()
            .ok_or(TransportError::Network)?;
        let body = text.into_bytes();
        if body.len() > max_bytes {
            return Err(TransportError::ResponseTooLarge);
        }

        Ok(HttpResponse {
            status,
            content_type,
            retry_after,
            body,
        })
    }
}
