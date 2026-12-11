//! Closed v1 local engine messages, shared by the UI and engine worker.

use serde::{Deserialize, Serialize};
use serde_json::value::RawValue;
use sha2::{Digest, Sha256};

use crate::{DrawClaim, Position, Variant};

pub const VERSION: u8 = 1;
pub const BOT_POLICY_VERSION: u16 = 1;
pub const SAFE_INTEGER: u64 = (1 << 53) - 1;
pub const MESSAGE_BYTES: usize = 1 << 20;
pub const LOADED: &str = "chessrust/worker/1:loaded";
pub const HELLO: &str = "chessrust/worker/1:hello";
pub const ENGINE_VERSION: &str = "scalar-search-1";
pub const EVAL_VERSION: &str = "scalar-hce-1";
pub const JOB_LIMIT_MS: u64 = 10_000;
pub const NO_ASSET: &str = "none";

pub fn ready_frame() -> String {
    format!("chessrust/worker/{VERSION}:ready:{ENGINE_VERSION}:{EVAL_VERSION}")
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct Identity {
    pub request_id: String,
    pub game_id: String,
    pub position_key: String,
    pub generation: u64,
}

#[derive(Debug, Serialize)]
pub struct Message {
    protocol_version: u8,
    #[serde(flatten)]
    pub identity: Identity,
    #[serde(flatten)]
    pub body: Body,
}

#[derive(Debug, Serialize)]
#[serde(tag = "kind", content = "payload", rename_all = "snake_case")]
pub enum Body {
    Search(Search),
    BotTurn(BotRequest),
    BotDecision(BotResponse),
    Cancel(Cancel),
    Progress(Progress),
    Result(SearchResult),
    Error(WorkerError),
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Cancel {}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Search {
    pub variant: WireVariant,
    pub initial_fen: String,
    pub history: Vec<String>,
    pub budget: Budget,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BotRequest {
    pub search: Search,
    pub options: BotOptions,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BotOptions {
    pub policy_version: u16,
    pub target: crate::Rating,
    pub style: PlayStyle,
    pub seed: u64,
    pub turn_started_ms: u64,
    #[serde(deserialize_with = "nullable")]
    pub flag_at_ms: Option<u64>,
    #[serde(deserialize_with = "nullable")]
    pub opponent_ms: Option<u64>,
    pub offered_draw: bool,
    #[serde(deserialize_with = "nullable")]
    pub previous: Option<BotPrevious>,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BotPrevious {
    pub ply: usize,
    pub losing_streak: u8,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlayStyle {
    #[default]
    Balanced,
    Tactical,
    Quiet,
    Aggressive,
    Defensive,
    Positional,
    Endgame,
    Unorthodox,
}

impl PlayStyle {
    pub fn label(self) -> &'static str {
        match self {
            Self::Balanced => "Balanced",
            Self::Tactical => "Tactical",
            Self::Quiet => "Quiet",
            Self::Aggressive => "Aggressive",
            Self::Defensive => "Defensive",
            Self::Positional => "Positional",
            Self::Endgame => "Endgame",
            Self::Unorthodox => "Balanced / unorthodox",
        }
    }
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BotResponse {
    pub policy_version: u16,
    pub action: BotAction,
    pub play_at_ms: u64,
    pub deadline_ms: u64,
    pub nodes: u64,
    pub completed_depth: u8,
    pub search_ms: u64,
    pub partial_fallback: bool,
    pub losing_streak: u8,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum BotAction {
    Play {
        r#move: String,
    },
    ClaimDraw {
        claim: DrawClaim,
        #[serde(deserialize_with = "nullable")]
        proposed: Option<String>,
    },
    AcceptDraw {},
    Resign {},
    Terminal {},
}

impl BotResponse {
    pub fn valid_for(&self, root: &Position, budget: Budget, latest: u64) -> bool {
        self.play_at_ms < self.deadline_ms
            && self.deadline_ms <= latest
            && (Progress {
                nodes: self.nodes,
                completed_depth: self.completed_depth,
            })
            .within(budget)
            && match &self.action {
                BotAction::Play { r#move } => canonical_move(root, r#move).is_some(),
                BotAction::ClaimDraw { proposed, .. } => proposed
                    .as_deref()
                    .is_none_or(|mv| canonical_move(root, mv).is_some()),
                _ => true,
            }
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WireVariant {
    Standard,
    Chess960,
}

impl From<Variant> for WireVariant {
    fn from(value: Variant) -> Self {
        match value {
            Variant::Standard => Self::Standard,
            Variant::Chess960 => Self::Chess960,
        }
    }
}

impl From<WireVariant> for Variant {
    fn from(value: WireVariant) -> Self {
        match value {
            WireVariant::Standard => Self::Standard,
            WireVariant::Chess960 => Self::Chess960,
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Budget {
    pub max_nodes: u64,
    pub max_depth: u8,
    #[serde(deserialize_with = "nullable")]
    pub deadline_ms: Option<u64>,
    pub multi_pv: u8,
    pub memory_cap_bytes: u64,
    pub thread_cap: u8,
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Progress {
    pub nodes: u64,
    pub completed_depth: u8,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SearchResult {
    #[serde(deserialize_with = "nullable")]
    pub best_move: Option<String>,
    pub terminal: bool,
    pub lines: Vec<Line>,
    pub completed_depth: u8,
    pub nodes: u64,
    pub elapsed_ms: u64,
    pub runtime_profile: Profile,
    pub engine_version: String,
    pub eval_version: String,
    pub asset_version: String,
    pub outcome: Outcome,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Line {
    pub r#move: String,
    pub eval: Score,
    pub bound: Bound,
    pub pv: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase", deny_unknown_fields)]
pub enum Score {
    Cp { value: i32 },
    Mate { side: Side, plies: u8 },
}

#[derive(Debug, Clone, Copy, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Side {
    White,
    Black,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Bound {
    Exact,
    Lower,
    Upper,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Profile {
    Compat,
    Simd,
    Threads,
    Native,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Outcome {
    Complete,
    Partial,
    Cancelled,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WorkerError {
    pub code: String,
    pub message: String,
}

#[derive(Debug, Eq, PartialEq)]
pub enum Fault {
    TooLarge,
    Envelope,
    Version,
    Payload,
}

impl Fault {
    pub fn reply(&self) -> WorkerError {
        let (code, message) = match self {
            Self::TooLarge => ("too_large", "Worker message exceeds the byte limit"),
            Self::Envelope => ("invalid_envelope", "Invalid worker message identity"),
            Self::Version => ("unsupported_version", "Unsupported worker protocol version"),
            Self::Payload => ("invalid_payload", "Invalid worker message payload"),
        };
        WorkerError {
            code: code.into(),
            message: message.into(),
        }
    }
}

#[derive(Debug)]
pub struct DecodeError {
    pub identity: Option<Identity>,
    pub fault: Fault,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Envelope<'a> {
    protocol_version: u64,
    request_id: String,
    game_id: String,
    position_key: String,
    generation: u64,
    kind: String,
    #[serde(borrow)]
    payload: &'a RawValue,
}

// Serde's default Option field permits omission. These wire fields require
// explicit null, so check their presence during typed deserialization.
fn nullable<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: serde::Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::<T>::deserialize(deserializer)
}

impl Message {
    pub fn new(identity: Identity, body: Body) -> Self {
        Self {
            protocol_version: VERSION,
            identity,
            body,
        }
    }

    pub fn encode(&self) -> Result<String, Fault> {
        if !self.identity.valid() || !self.body.valid() {
            return Err(Fault::Payload);
        }
        let text = serde_json::to_string(self).map_err(|_| Fault::Payload)?;
        (text.len() <= MESSAGE_BYTES)
            .then_some(text)
            .ok_or(Fault::TooLarge)
    }

    pub fn decode(text: &str) -> Result<Self, DecodeError> {
        Self::decode_inner(text).map_err(|(identity, fault)| DecodeError { identity, fault })
    }

    fn decode_inner(text: &str) -> Result<Self, (Option<Identity>, Fault)> {
        if text.len() > MESSAGE_BYTES {
            return Err((None, Fault::TooLarge));
        }
        let raw: Envelope<'_> = serde_json::from_str(text).map_err(|_| (None, Fault::Envelope))?;
        let identity = Identity {
            request_id: raw.request_id,
            game_id: raw.game_id,
            position_key: raw.position_key,
            generation: raw.generation,
        };
        if !identity.valid() {
            return Err((None, Fault::Envelope));
        }
        if raw.protocol_version != u64::from(VERSION) {
            return Err((Some(identity), Fault::Version));
        }
        let payload = raw.payload.get();
        let body = match raw.kind.as_str() {
            "search" => serde_json::from_str(payload).map(Body::Search),
            "bot_turn" => serde_json::from_str(payload).map(Body::BotTurn),
            "bot_decision" => serde_json::from_str(payload).map(Body::BotDecision),
            "cancel" => serde_json::from_str(payload).map(Body::Cancel),
            "progress" => serde_json::from_str(payload).map(Body::Progress),
            "result" => serde_json::from_str(payload).map(Body::Result),
            "error" => serde_json::from_str(payload).map(Body::Error),
            _ => return Err((Some(identity), Fault::Payload)),
        };
        match body {
            Ok(body) if body.valid() => Ok(Self::new(identity, body)),
            _ => Err((Some(identity), Fault::Payload)),
        }
    }
}

impl Identity {
    fn valid(&self) -> bool {
        text_range(&self.request_id, 128)
            && text_range(&self.game_id, 128)
            && self.generation <= SAFE_INTEGER
            && self.position_key.len() == 64
            && self
                .position_key
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    }
}

impl Search {
    fn valid(&self) -> bool {
        let budget = self.budget;
        text_range(&self.initial_fen, 256)
            && self.history.len() <= 100_000
            && self.history.iter().all(|mv| uci(mv))
            && (1..=SAFE_INTEGER).contains(&budget.max_nodes)
            && (1..=128).contains(&budget.max_depth)
            && budget.deadline_ms.is_none_or(|d| d <= SAFE_INTEGER)
            && (1..=5).contains(&budget.multi_pv)
            && (1..=SAFE_INTEGER).contains(&budget.memory_cap_bytes)
            && (1..=4).contains(&budget.thread_cap)
    }

    /// The canonical FEN and complete variant-aware UCI transcript form the
    /// position identity. NUL delimiters are outside both canonical grammars.
    pub fn position_key(&self) -> String {
        let mut hash = Sha256::new();
        hash.update(b"ChessRust/worker-position/v1\0");
        hash.update([match self.variant {
            WireVariant::Standard => 0,
            WireVariant::Chess960 => 1,
        }]);
        hash.update(self.initial_fen.as_bytes());
        hash.update([0]);
        for mv in &self.history {
            hash.update(mv.as_bytes());
            hash.update([0]);
        }
        format!("{:x}", hash.finalize())
    }

    pub fn checked_start(&self, identity: &Identity) -> Option<Position> {
        let position = Position::from_variant_fen(self.variant.into(), &self.initial_fen).ok()?;
        (position.to_string() == self.initial_fen && self.position_key() == identity.position_key)
            .then_some(position)
    }
}

impl Progress {
    pub fn within(self, budget: Budget) -> bool {
        self.nodes <= budget.max_nodes && self.completed_depth <= budget.max_depth
    }
}

impl SearchResult {
    /// Validate the closed DTO against the submitted root and budget before a
    /// consumer can use any move. Only complete iterations carry exact lines.
    pub fn valid_for(&self, root: &Position, budget: Budget) -> bool {
        let progress = Progress {
            nodes: self.nodes,
            completed_depth: self.completed_depth,
        };
        progress.within(budget)
            && self.lines.len() <= usize::from(budget.multi_pv)
            && if self.terminal || self.outcome == Outcome::Cancelled {
                self.best_move.is_none() && self.lines.is_empty() && self.completed_depth == 0
            } else {
                self.best_move
                    .as_deref()
                    .is_some_and(|mv| canonical_move(root, mv).is_some())
                    && (self.lines.is_empty() == (self.completed_depth == 0))
                    && self
                        .lines
                        .first()
                        .is_none_or(|line| Some(&line.r#move) == self.best_move.as_ref())
                    && self.lines.iter().enumerate().all(|(i, line)| {
                        line.bound == Bound::Exact
                            && line.pv.first() == Some(&line.r#move)
                            && !self.lines[..i].iter().any(|old| old.r#move == line.r#move)
                            && line
                                .pv
                                .iter()
                                .try_fold(root.clone(), |position, mv| {
                                    position.after(canonical_move(&position, mv)?).ok()
                                })
                                .is_some()
                    })
            }
    }
}

pub fn canonical_move(position: &Position, uci: &str) -> Option<crate::Move> {
    let mv = position.parse_uci(uci).ok()?;
    (position.uci(mv).ok()?.as_str() == uci).then_some(mv)
}

fn text_range(s: &str, max: usize) -> bool {
    !s.is_empty() && s.chars().take(max + 1).count() <= max
}

fn uci(s: &str) -> bool {
    let square = |file, rank| (b'a'..=b'h').contains(&file) && (b'1'..=b'8').contains(&rank);
    match *s.as_bytes() {
        [a, b, c, d] => square(a, b) && square(c, d),
        [a, b, c, d, b'q' | b'r' | b'b' | b'n'] => square(a, b) && square(c, d),
        _ => false,
    }
}

impl Body {
    fn valid(&self) -> bool {
        match self {
            Self::Cancel(_) => true,
            Self::Search(search) => search.valid(),
            Self::BotTurn(request) => {
                let options = request.options;
                request.search.valid()
                    && options.policy_version == BOT_POLICY_VERSION
                    && options.seed <= SAFE_INTEGER
                    && options.turn_started_ms <= SAFE_INTEGER
                    && options.flag_at_ms.is_none_or(|ms| ms <= SAFE_INTEGER)
                    && options.opponent_ms.is_none_or(|ms| ms <= SAFE_INTEGER)
                    && options
                        .previous
                        .is_none_or(|prior| prior.ply <= 100_000 && prior.losing_streak <= 2)
            }
            Self::BotDecision(decision) => {
                decision.policy_version == BOT_POLICY_VERSION
                    && decision.play_at_ms <= SAFE_INTEGER
                    && decision.deadline_ms <= SAFE_INTEGER
                    && decision.nodes <= SAFE_INTEGER
                    && decision.completed_depth <= 128
                    && decision.search_ms <= SAFE_INTEGER
                    && decision.losing_streak <= 3
                    && match &decision.action {
                        BotAction::Play { r#move } => uci(r#move),
                        BotAction::ClaimDraw { proposed, .. } => {
                            proposed.as_deref().is_none_or(uci)
                        }
                        _ => true,
                    }
            }
            Self::Progress(progress) => {
                progress.nodes <= SAFE_INTEGER && progress.completed_depth <= 128
            }
            Self::Result(result) => {
                result.best_move.as_deref().is_none_or(uci)
                    && result.completed_depth <= 128
                    && result.nodes <= SAFE_INTEGER
                    && result.elapsed_ms <= SAFE_INTEGER
                    && [
                        &result.engine_version,
                        &result.eval_version,
                        &result.asset_version,
                    ]
                    .iter()
                    .all(|s| text_range(s, 128))
                    && result.lines.len() <= 5
                    && result.lines.iter().all(|line| {
                        uci(&line.r#move)
                            && (1..=128).contains(&line.pv.len())
                            && line.pv.iter().all(|mv| uci(mv))
                            && match line.eval {
                                Score::Cp { value } => (-100_000..=100_000).contains(&value),
                                Score::Mate { plies, .. } => plies <= 128,
                            }
                    })
            }
            Self::Error(error) => text_range(&error.code, 128) && text_range(&error.message, 2048),
        }
    }
}
