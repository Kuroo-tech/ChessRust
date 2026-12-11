//! Loopback-only Task 1 HTTPS and WebSocket feasibility fixture.

use std::{
    env,
    error::Error,
    net::{Ipv4Addr, TcpListener},
};

use axum::{
    Router,
    extract::{State, WebSocketUpgrade, ws::Message},
    http::{HeaderMap, StatusCode, header::ORIGIN},
    response::{IntoResponse, Response},
    routing::get,
};

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    chess_core::probe_rules()?;
    let mut args = env::args_os().skip(1);
    let cert = args
        .next()
        .ok_or("expected test certificate and key paths")?;
    let key = args.next().ok_or("expected test certificate key path")?;
    if args.next().is_some() {
        return Err("unexpected argument".into());
    }

    let tls = axum_server::tls_rustls::RustlsConfig::from_pem_file(cert, key).await?;
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
    let address = listener.local_addr()?;
    let app = Router::new()
        .route("/health", get(|| async { "task1:ok" }))
        .route("/ws", get(upgrade))
        .with_state(format!("https://{address}"));

    println!("ready:{address}");
    axum_server::from_tcp_rustls(listener, tls)?
        .serve(app.into_make_service())
        .await?;
    Ok(())
}

async fn upgrade(
    State(origin): State<String>,
    headers: HeaderMap,
    ws: WebSocketUpgrade,
) -> Response {
    if headers.get(ORIGIN).and_then(|header| header.to_str().ok()) != Some(origin.as_str()) {
        return StatusCode::FORBIDDEN.into_response();
    }
    ws.max_message_size(64)
        .max_frame_size(64)
        .on_upgrade(|mut socket| async move {
            if let Some(Ok(Message::Text(message))) = socket.recv().await {
                let reply = if message == "task1:ping" {
                    "task1:pong"
                } else {
                    "task1:reject"
                };
                let _ = socket.send(Message::Text(reply.into())).await;
            }
        })
}
