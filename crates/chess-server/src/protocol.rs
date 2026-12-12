use std::{net::SocketAddr, time::Duration};

use axum::{
    extract::{
        ConnectInfo, OriginalUri, Path, Query, State, WebSocketUpgrade,
        rejection::QueryRejection,
        ws::{CloseFrame, Message, WebSocket, close_code},
    },
    http::{HeaderMap, header},
    response::{IntoResponse, Response},
};
use serde::Deserialize;
use uuid::Uuid;

use crate::{Api, App, Error, auth, db, ip, single_header};

const COOKIE_SOCKET_PROTOCOL: &str = "chessrust.v1";
const FRAME: usize = 64 * 1024;
const SAFE_INTEGER: u64 = 9_007_199_254_740_991;
const HEARTBEAT: Duration = Duration::from_secs(15);
const SEND_TIMEOUT: Duration = Duration::from_secs(3);

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum Kind {
    Ready,
    Move,
    ClaimDraw,
    OfferDraw,
    AcceptDraw,
    Resign,
    Abort,
    Sync,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum MessageType {
    Command,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Command<'a> {
    protocol_version: u16,
    message_type: MessageType,
    command_id: String,
    game_id: String,
    expected_revision: u64,
    kind: Kind,
    #[serde(borrow)]
    payload: &'a serde_json::value::RawValue,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Move {
    uci: String,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum NullableUci {
    Uci(String),
    Null(()),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Claim {
    proposed_uci: NullableUci,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Accept {
    offer_id: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Sync {
    last_seq: u64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Empty {}

fn uci(value: &str) -> bool {
    matches!(
        value.as_bytes(),
        [b'a'..=b'h', b'1'..=b'8', b'a'..=b'h', b'1'..=b'8']
            | [
                b'a'..=b'h',
                b'1'..=b'8',
                b'a'..=b'h',
                b'1'..=b'8',
                b'q' | b'r' | b'b' | b'n'
            ]
    )
}

fn bounded_id(value: &str) -> bool {
    !value.is_empty() && value.chars().count() <= 128 && !value.chars().any(char::is_control)
}

fn game_id(value: &str) -> Option<Uuid> {
    let id = Uuid::parse_str(value).ok()?;
    (value == id.hyphenated().to_string()).then_some(id)
}

enum WireError {
    Invalid,
    Version,
}

fn command(text: &str) -> Result<Uuid, WireError> {
    if text.len() > FRAME {
        return Err(WireError::Invalid);
    }
    let Command {
        protocol_version,
        message_type: MessageType::Command,
        game_id: game,
        command_id,
        expected_revision,
        kind,
        payload,
    } = serde_json::from_str(text).map_err(|_| WireError::Invalid)?;
    if protocol_version != 1 {
        return Err(WireError::Version);
    }
    if !bounded_id(&command_id) || expected_revision > SAFE_INTEGER {
        return Err(WireError::Invalid);
    }
    // Variant-aware decoding and legality require the match actor's persisted position.
    let payload = payload.get();
    let valid =
        match kind {
            Kind::Move => serde_json::from_str::<Move>(payload).is_ok_and(|value| uci(&value.uci)),
            Kind::ClaimDraw => {
                serde_json::from_str::<Claim>(payload).is_ok_and(|value| match value.proposed_uci {
                    NullableUci::Uci(value) => uci(&value),
                    NullableUci::Null(()) => true,
                })
            }
            Kind::AcceptDraw => serde_json::from_str::<Accept>(payload)
                .is_ok_and(|value| bounded_id(&value.offer_id)),
            Kind::Sync => serde_json::from_str::<Sync>(payload)
                .is_ok_and(|value| value.last_seq <= SAFE_INTEGER),
            Kind::Ready | Kind::OfferDraw | Kind::Resign | Kind::Abort => {
                serde_json::from_str::<Empty>(payload).is_ok()
            }
        };
    if !valid {
        return Err(WireError::Invalid);
    }
    game_id(&game).ok_or(WireError::Invalid)
}

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Page {
    #[serde(default)]
    from_ply: u64,
}

pub async fn snapshot(
    State(app): State<App>,
    Path(game): Path<String>,
    headers: HeaderMap,
    page: Result<Query<Page>, QueryRejection>,
) -> Api<Response> {
    let page = page.map_err(|_| Error::Invalid)?.0.from_ply;
    if page > SAFE_INTEGER {
        return Err(Error::Invalid);
    }
    resource(app, &game, &headers, Some(page as i64)).await
}

pub async fn receipt(
    State(app): State<App>,
    Path(game): Path<String>,
    headers: HeaderMap,
    OriginalUri(uri): OriginalUri,
) -> Api<Response> {
    if uri.query().is_some() {
        return Err(Error::Invalid);
    }
    resource(app, &game, &headers, None).await
}

async fn resource(app: App, game: &str, headers: &HeaderMap, page: Option<i64>) -> Api<Response> {
    let id = auth::authenticate(&app, headers)
        .await?
        .account
        .ok_or(Error::Denied)?;
    app.limiter.take(format!("read:{id}"), 180)?;
    let game = game_id(game).ok_or(Error::Missing)?;
    let data = db::game_resource(&app.db, id, game, page).await?;
    Ok(([(header::CONTENT_TYPE, "application/json")], data).into_response())
}

pub async fn upgrade(
    State(app): State<App>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    OriginalUri(uri): OriginalUri,
    headers: HeaderMap,
    ws: WebSocketUpgrade,
) -> Api<Response> {
    app.check_origin(&headers)?;
    app.limiter.take(format!("ws:{}", ip(peer)), 40)?;
    if uri.query().is_some() {
        return Err(Error::Invalid);
    }
    if !single_header(&headers, header::SEC_WEBSOCKET_PROTOCOL).is_some_and(|protocols| {
        protocols
            .split(',')
            .any(|p| p.trim() == COOKIE_SOCKET_PROTOCOL)
    }) {
        return Err(Error::Invalid);
    }
    let session = auth::authenticate(&app, &headers).await?;
    app.limiter
        .take(format!("open:{}", session.principal), 12)?;
    let slot = app
        .sockets
        .clone()
        .try_acquire_owned()
        .map_err(|_| Error::Limited)?;
    Ok(ws
        .protocols([COOKIE_SOCKET_PROTOCOL])
        .read_buffer_size(4096)
        .write_buffer_size(0)
        .max_write_buffer_size(FRAME * 2)
        .max_frame_size(FRAME)
        .max_message_size(FRAME)
        .on_upgrade(move |socket| async move {
            let _slot = slot;
            connection(socket, app, session).await;
        }))
}

async fn send(socket: &mut WebSocket, message: Message) -> bool {
    tokio::time::timeout(SEND_TIMEOUT, socket.send(message))
        .await
        .is_ok_and(|result| result.is_ok())
}

async fn close(socket: &mut WebSocket, code: u16, reason: &'static str) {
    send(
        socket,
        Message::Close(Some(CloseFrame {
            code,
            reason: reason.into(),
        })),
    )
    .await;
}

async fn connection(mut socket: WebSocket, app: App, session: auth::Session) {
    let mut heartbeat =
        tokio::time::interval_at(tokio::time::Instant::now() + HEARTBEAT, HEARTBEAT);
    let mut pending = None;
    let mut sequence = 0u64;
    let frame_budget = auth::Limiter::default();
    loop {
        tokio::select! {
            biased;
            _ = heartbeat.tick() => {
                if pending.is_some() || !auth::live(&app.db, &session.token_hash).await.unwrap_or(false) {
                    close(&mut socket, close_code::POLICY, "heartbeat or session expired").await;
                    break;
                }
                sequence += 1;
                let payload = sequence.to_be_bytes();
                if !send(&mut socket, Message::Ping(payload.to_vec().into())).await {
                    break;
                }
                pending = Some(payload);
            }
            frame = socket.recv() => {
                let Some(Ok(frame)) = frame else { break };
                if frame_budget.take("frames".into(), 120).is_err()
                    || app.limiter.take(format!("frames:{}", session.principal), 240).is_err() {
                    close(&mut socket, close_code::POLICY, "frame limit").await;
                    break;
                }
                match frame {
                    Message::Close(_) => break,
                    Message::Pong(bytes) if pending.as_ref().is_some_and(|value| value.as_slice() == &bytes[..]) => {
                        pending = None;
                    }
                    Message::Pong(_) | Message::Ping(_) => {}
                    Message::Binary(_) => {
                        close(&mut socket, close_code::UNSUPPORTED, "text commands only").await;
                        break;
                    }
                    Message::Text(text) => {
                        if !auth::live(&app.db, &session.token_hash).await.unwrap_or(false) {
                            close(&mut socket, close_code::POLICY, "session expired").await;
                            break;
                        }
                        match command(text.as_str()) {
                            Ok(_) => {
                                // No game actor or event writer is active in this foundation.
                                close(&mut socket, close_code::POLICY, "game commands unavailable").await;
                            }
                            Err(WireError::Invalid) => close(&mut socket, close_code::INVALID, "invalid command").await,
                            Err(WireError::Version) => close(&mut socket, close_code::PROTOCOL, "upgrade protocol").await,
                        }
                        break;
                    }
                }
            }
        }
    }
}
