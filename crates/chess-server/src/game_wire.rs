use chess_store::receipt::{Clock, CommittedMove, Finished, Match, Side, Started};
use serde::Serialize;
use uuid::Uuid;

#[derive(Debug, Serialize)]
pub struct Ready {
    pub side: Side,
    pub ready: bool,
}

#[derive(Debug, Serialize)]
pub struct DrawOffer {
    pub offer_id: String,
    pub side: Side,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DeclineReason {
    MovePlayed,
    GameFinished,
}

#[derive(Debug, Serialize)]
pub struct DrawDeclined {
    pub offer_id: String,
    pub reason: DeclineReason,
}

#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    Waiting,
    Ready,
    Playing,
    Finished,
}

#[derive(Debug, Serialize)]
pub struct Snapshot {
    #[serde(rename = "match")]
    pub settings: Match,
    pub state: State,
    pub clock: Clock,
    pub position_fen: String,
    pub ply: u32,
    pub white_ready: bool,
    pub black_ready: bool,
    pub draw_offer_id: Option<String>,
    pub moves: Vec<CommittedMove>,
    pub page_from_ply: u32,
    pub next_from_ply: Option<u32>,
    pub terminal: Option<Finished>,
}

#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Disposition {
    Applied,
    Duplicate,
    ResyncRequired,
}

#[derive(Debug, Serialize)]
pub struct Ack {
    pub command_id: String,
    pub disposition: Disposition,
    pub committed_seq: i64,
}

#[derive(Debug, Serialize)]
pub struct Fault {
    pub command_id: Option<String>,
    pub code: &'static str,
    pub retryable: bool,
    pub message: &'static str,
}

#[derive(Debug, Serialize)]
#[serde(tag = "kind", content = "payload", rename_all = "snake_case")]
pub enum Payload {
    Ready(Ready),
    Started(Started),
    Move(CommittedMove),
    DrawOffer(DrawOffer),
    DrawDeclined(DrawDeclined),
    Finished(Finished),
    Snapshot(Box<Snapshot>),
    Ack(Ack),
    Error(Fault),
}

#[derive(Serialize)]
pub struct Event {
    protocol_version: u16,
    message_type: &'static str,
    game_id: Uuid,
    revision: i64,
    seq: i64,
    #[serde(flatten)]
    pub payload: Payload,
}

impl Event {
    pub fn new(game_id: Uuid, revision: i64, seq: i64, payload: Payload) -> Self {
        Self {
            protocol_version: 1,
            message_type: "event",
            game_id,
            revision,
            seq,
            payload,
        }
    }
}
