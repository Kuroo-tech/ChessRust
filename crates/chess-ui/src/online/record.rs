//! Reconstruct only committed pages. A partially synchronized board never accepts input.
use crate::{board::Frame, board_model::Transition};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use chess_connect::{
    Error,
    browser::{Client, Resource},
};
use chess_core::{ClockView, Color, GameId, Position, RealtimePreset, Revision, Variant};
use chess_store::receipt::{
    Clock, ClockStatus, CommittedMove, Finished, Match, Mode, RatingStatus, Receipt, ReceiptTrust,
    Side, Started, Transcript,
};
use chess_ui::interaction::ContextKey;
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Page {
    protocol_version: u16,
    message_type: String,
    game_id: String,
    revision: u64,
    seq: u64,
    kind: String,
    payload: Snapshot,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Snapshot {
    #[serde(rename = "match")]
    pub settings: Match,
    pub state: Phase,
    pub clock: Clock,
    position_fen: String,
    ply: u32,
    pub white_ready: bool,
    pub black_ready: bool,
    pub draw_offer_id: Option<String>,
    pub moves: Vec<CommittedMove>,
    page_from_ply: u32,
    next_from_ply: Option<u32>,
    pub terminal: Option<Finished>,
}
#[derive(Deserialize, PartialEq, Eq, Clone, Copy)]
#[serde(rename_all = "snake_case")]
pub(super) enum Phase {
    Waiting,
    Ready,
    Playing,
    Finished,
}

pub(super) struct Record {
    pub snapshot: Snapshot,
    pub seq: u64,
    pub key: ContextKey,
    pub frames: Vec<Frame>,
    pub sampled: f64,
    pub result: Option<String>,
    pub preset: RealtimePreset,
}

impl Record {
    pub fn clock(&self, now: f64) -> Option<ClockView> {
        let clock = &self.snapshot.clock;
        let mut remaining_ms = [clock.white_ms?, clock.black_ms?];
        let active_side = clock.active_side.map(|v| {
            if v == Side::White {
                Color::White
            } else {
                Color::Black
            }
        });
        if let Some(side) = active_side {
            // Only a terminal event can announce a flag.
            let ms = &mut remaining_ms[side as usize];
            *ms = ms.saturating_sub((now - self.sampled) as u64).max(1);
        }
        Some(ClockView {
            remaining_ms,
            active_side,
            deadline: None,
        })
    }

    pub async fn read(client: &Client, id: &str) -> Result<Self, Error> {
        let mut moves = Vec::new();
        let mut offset = 0;
        let mut sequence = None;
        loop {
            let page: Page =
                serde_json::from_str(&client.read(Resource::Snapshot(id, offset)).await?)
                    .map_err(|_| Error::Invalid)?;
            let mut snap = page.payload;
            if page.protocol_version != 1
                || page.message_type != "event"
                || page.game_id != id
                || page.kind != "snapshot"
                || snap.page_from_ply != offset
                || snap.ply > 60_000
                || snap.moves.len() > 128
                || sequence.is_some_and(|s| s != page.seq)
            {
                return Err(Error::Invalid);
            }
            sequence = Some(page.seq);
            moves.append(&mut snap.moves);
            if let Some(next) = snap.next_from_ply {
                if next <= offset || next >= snap.ply || next as usize != moves.len() {
                    return Err(Error::Invalid);
                }
                offset = next;
                continue;
            }
            snap.moves = moves;
            let variant = snap.settings.variant;
            let key = ContextKey {
                game: GameId(
                    u128::from_str_radix(&id.replace('-', ""), 16).map_err(|_| Error::Invalid)?,
                ),
                revision: Revision(page.revision),
                variant,
            };
            let preset = RealtimePreset::ALL
                .into_iter()
                .find(|p| p.control_id() == snap.settings.time_control_id)
                .ok_or(Error::Invalid)?;
            let frames = replay(&snap, variant).ok_or(Error::Invalid)?;
            let sampled = super::now();
            let result = if snap.terminal.as_ref().is_some_and(|f| f.receipt_available) {
                receipt(client, id, &snap, preset).await
            } else {
                None
            };
            return Ok(Self {
                snapshot: snap,
                seq: page.seq,
                key,
                frames,
                sampled,
                result,
                preset,
            });
        }
    }
}

fn replay(s: &Snapshot, variant: Variant) -> Option<Vec<Frame>> {
    if s.moves.len() != s.ply as usize
        || s.terminal.is_some() != (s.state == Phase::Finished)
        || !matches!(
            s.settings.mode,
            Mode::PublicRanked | Mode::FriendRanked | Mode::Casual
        )
    {
        return None;
    }
    let mut position = Position::from_variant_fen(variant, &s.settings.start_fen).ok()?;
    let mut frames = vec![Frame {
        position: position.clone(),
        transition: None,
        inspect_targets: false,
    }];
    for (i, item) in s.moves.iter().enumerate() {
        let mv = position.parse_uci(&item.uci).ok()?;
        if item.ply as usize != i + 1 || position.san(mv).ok()? != item.san {
            return None;
        }
        let transition = Some(if i == 0 {
            crate::board_model::record_transition(variant, &s.settings.start_fen, mv)?
        } else {
            Transition::legal(&position, mv)?
        });
        position = position.after(mv).ok()?;
        frames.push(Frame {
            position: position.clone(),
            transition,
            inspect_targets: false,
        });
    }
    (position.to_string() == s.position_fen).then_some(frames)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Key {
    key_id: String,
    public_key: String,
}

async fn receipt(
    client: &Client,
    id: &str,
    s: &Snapshot,
    preset: RealtimePreset,
) -> Option<String> {
    let key: Key = serde_json::from_str(&client.read(Resource::Key).await.ok()?).ok()?;
    let public = URL_SAFE_NO_PAD
        .decode(key.public_key)
        .ok()?
        .try_into()
        .ok()?;
    let trust = ReceiptTrust::from_pins([(key.key_id, public)]).ok()?;
    let r: Receipt = serde_json::from_str(&client.read(Resource::Receipt(id)).await.ok()?).ok()?;
    trust.verify(&r).ok()?;
    let control = preset.time_control();
    let finished = s.terminal.clone()?;
    let transcript = Transcript {
        schema_version: 1,
        game_id: id.into(),
        realtime_control: Some(control),
        started: Started {
            settings: s.settings.clone(),
            clock: Clock {
                status: ClockStatus::Running,
                active_side: Some(Side::White),
                white_ms: Some(control.base_ms),
                black_ms: Some(control.base_ms),
                ..s.clock.clone()
            },
        },
        moves: s.moves.clone(),
        finished: finished.clone(),
        anchor: None,
    };
    if r.game_id != id
        || r.transcript_sha256 != transcript.sha256().ok()?
        || r.result != finished.result
        || r.rating_status != finished.rating_status
        || r.rating_status != RatingStatus::Rated
    {
        return None;
    }
    let mut lines = Vec::new();
    for player in [&s.settings.white, &s.settings.black] {
        let event = r.rating_events.iter().find(|e| e.account_id == player.id)?;
        lines.push(format!(
            "{}  {} ({:+})",
            player.handle,
            event.after.get(),
            event.delta
        ));
    }
    Some(lines.join("  ·  "))
}
