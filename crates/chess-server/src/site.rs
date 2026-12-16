//! Explicit, loopback-only staging of a packaged release. No filesystem access per request.
use std::{fs, path::Path, sync::Arc};

use axum::{
    Router,
    body::Bytes,
    http::{HeaderMap, StatusCode, header},
    response::IntoResponse,
    routing::get,
};
use serde::Deserialize;
use sha2::{Digest, Sha256};

#[derive(Deserialize)]
struct Release {
    files: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    path: String,
    bytes: usize,
    sha256: String,
}

fn mime(path: &str) -> Option<&'static str> {
    let name = path.strip_prefix('/')?;
    if !name
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
    {
        return None;
    }
    match name {
        "index.html" | "account.html" | "online.html" => Some("text/html; charset=utf-8"),
        _ => match name.rsplit_once('.')?.1 {
            "js" => Some("text/javascript"),
            "wasm" => Some("application/wasm"),
            "css" => Some("text/css"),
            "webmanifest" => Some("application/manifest+json"),
            "png" => Some("image/png"),
            _ => None,
        },
    }
}

fn read(root: &Path, file: &str, limit: usize) -> Option<Bytes> {
    let path = root.join(file);
    let meta = path.symlink_metadata().ok()?;
    if !meta.is_file() || meta.len() > limit as u64 {
        return None;
    }
    Some(fs::read(path).ok()?.into())
}

pub fn mount(mut router: Router, root: &Path, origin: &str) -> Option<Router> {
    let host: Arc<str> = origin.strip_prefix("https://")?.into();
    let sw = read(root, "sw.js", 128 * 1024)?;
    let line = std::str::from_utf8(&sw).ok()?.lines().next()?;
    let release: Release =
        serde_json::from_str(line.strip_prefix("const RELEASE = ")?.strip_suffix(';')?).ok()?;
    if release.files.len() > 64 {
        return None;
    }
    let mut remaining = 24 * 1024 * 1024;
    let mut assets = std::collections::BTreeMap::new();
    assets.insert("/sw.js".to_owned(), sw);
    for item in release.files {
        mime(&item.path)?;
        let data = read(root, &item.path[1..], remaining)?;
        if data.len() != item.bytes || format!("{:x}", Sha256::digest(&data)) != item.sha256 {
            return None;
        }
        remaining -= data.len();
        if assets.insert(item.path, data).is_some() {
            return None;
        }
    }
    let pin = format!(r#"<meta id="account-origin" content="{origin}">"#);
    for name in ["/index.html", "/account.html"] {
        if !std::str::from_utf8(assets.get(name)?).ok()?.contains(&pin) {
            return None;
        }
    }
    if let Some(page) = assets.get("/online.html")
        && !std::str::from_utf8(page).ok()?.contains(&pin)
    {
        return None;
    }
    let csp: Arc<str> = format!(
        "default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; worker-src 'self'; \
         style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; connect-src 'self' wss://{host}; \
         manifest-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'none'"
    ).into();
    for (path, bytes) in assets {
        let mime = mime(&path)?;
        let (host, csp) = (host.clone(), csp.clone());
        let route = get(move |headers: HeaderMap| async move {
            if crate::single_header(&headers, header::HOST) != Some(&host) {
                return StatusCode::MISDIRECTED_REQUEST.into_response();
            }
            (
                [
                    ("content-type", mime),
                    ("cache-control", "no-store"),
                    ("content-security-policy", &csp),
                    ("cross-origin-opener-policy", "same-origin"),
                    ("cross-origin-embedder-policy", "require-corp"),
                    ("cross-origin-resource-policy", "same-origin"),
                    ("referrer-policy", "no-referrer"),
                    ("x-content-type-options", "nosniff"),
                ],
                bytes,
            )
                .into_response()
        });
        if path == "/index.html" {
            router = router
                .route("/", route.clone())
                .route("/opponents/{slug}", route.clone());
        }
        router = router.route(&path, route);
    }
    Some(router)
}
