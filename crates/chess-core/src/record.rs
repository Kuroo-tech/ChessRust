//! Immutable, replay-validated game records and their versioned portable DTOs.

use std::collections::HashSet;
use std::fmt;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{
    Action, ChessGame, Color, GameCommand, GameId, GameMode, GameRecord, GameResult, GameStatus,
    MonotonicMs, MoveProvenance, Outcome, Position, RULES_VERSION, Revision, ScharnaglIndex,
    StartGame, StartPosition, StartSelection, TerminationReason, TimeControl, Variant, import_pgn,
};

pub const RECORD_VERSION: u16 = 1;
pub const MAX_PORTABLE_BYTES: usize = 64 * 1024 * 1024;
pub const MAX_TEXT_BYTES: usize = 256 * 1024;
pub const MAX_GAME_NODES: usize = 100_000;
pub const MAX_RAV_DEPTH: usize = 128;
pub(crate) const MAX_TAGS: usize = 256;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum Side {
    White,
    Black,
}

impl From<Color> for Side {
    fn from(color: Color) -> Self {
        match color {
            Color::White => Self::White,
            Color::Black => Self::Black,
        }
    }
}

impl From<Side> for Color {
    fn from(side: Side) -> Self {
        match side {
            Side::White => Self::White,
            Side::Black => Self::Black,
        }
    }
}

impl From<&crate::MoveRecord> for RecordedMove {
    fn from(mv: &crate::MoveRecord) -> Self {
        Self {
            uci: mv.uci.clone(),
            provenance: mv.provenance,
            clock_after_ms: mv.clock_after_ms,
        }
    }
}

impl From<crate::Chess960Start> for IndexedStartDto {
    fn from(start: crate::Chess960Start) -> Self {
        Self {
            index: start.index().get(),
            selection: start.selection(),
        }
    }
}

pub(crate) mod color_serde {
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    use super::{Color, Side};

    pub fn serialize<S: Serializer>(color: &Color, serializer: S) -> Result<S::Ok, S::Error> {
        Side::from(*color).serialize(serializer)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Color, D::Error> {
        Ok(Color::from(Side::deserialize(deserializer)?))
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PgnTag {
    pub name: String,
    pub value: String,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum ParticipantKind {
    Local,
    Human,
    Bot,
    PrivatePeer,
    Imported,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Participant {
    pub kind: ParticipantKind,
    pub label: Option<String>,
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GameMetadata {
    /// Entries are White, then Black.
    pub participants: Option<[Participant; 2]>,
    pub started_at_ms: Option<u64>,
    pub finished_at_ms: Option<u64>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SignedReceiptRef {
    pub id: String,
    pub sha256: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum RecordSource {
    Local,
    ImportedPgn,
    /// Historical reference only. Reading a DTO grants no authority to rate a match.
    OfficialMatch {
        match_id: String,
        rating_event_id: Option<String>,
        receipt: Option<SignedReceiptRef>,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IndexedStartDto {
    pub index: u16,
    pub selection: StartSelection,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RecordedMove {
    pub uci: String,
    pub provenance: MoveProvenance,
    /// Entries are White, then Black.
    pub clock_after_ms: Option<[u64; 2]>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GameRecordDto {
    pub record_version: u16,
    pub id: String,
    pub revision: u64,
    pub rules_version: u16,
    pub variant: Variant,
    pub indexed_start: Option<IndexedStartDto>,
    pub initial_fen: String,
    pub source: RecordSource,
    pub mode: GameMode,
    pub time_control: Option<TimeControl>,
    pub metadata: GameMetadata,
    pub tags: Vec<PgnTag>,
    pub moves: Vec<RecordedMove>,
    pub outcome: Outcome,
    pub original_pgn: Option<String>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RecordError {
    Limit,
    Json,
    Version,
    Identity,
    InitialPosition,
    Source,
    Metadata,
    IllegalMove { ply: u32 },
    Outcome,
    ImpossibleClaim,
    OriginalPgn,
}

impl fmt::Display for RecordError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "invalid game record ({self:?})")
    }
}

impl std::error::Error for RecordError {}

pub type RecordHash = [u8; 32];

/// Clones share immutable canonical data. The portable DTO is only exposed read-only.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RecordedGame {
    id: GameId,
    hash: RecordHash,
    dto: Arc<GameRecordDto>,
    initial: Position,
    final_position: Position,
}

impl RecordedGame {
    /// An immutable replay root for a study created from a position.
    pub fn study_position(id: GameId, initial: &Position) -> Result<Self, RecordError> {
        let game = analysis_game(id, initial)?;
        let outcome = match game.status() {
            GameStatus::Ongoing | GameStatus::Paused(_) => Outcome {
                result: GameResult::Unfinished,
                reason: TerminationReason::Aborted,
            },
            GameStatus::Finished(outcome) => outcome,
        };
        Self::checked(GameRecordDto {
            record_version: RECORD_VERSION,
            id: game_id_text(id),
            revision: 0,
            rules_version: RULES_VERSION,
            variant: initial.variant(),
            indexed_start: None,
            initial_fen: initial.to_string(),
            source: RecordSource::Local,
            mode: GameMode::Casual,
            time_control: None,
            metadata: GameMetadata::default(),
            tags: vec![PgnTag {
                name: "ChessRustStudyRoot".into(),
                value: "1".into(),
            }],
            moves: Vec::new(),
            outcome,
            original_pgn: None,
        })
    }

    pub fn from_finalized(
        record: &GameRecord<'_>,
        source: RecordSource,
        metadata: GameMetadata,
    ) -> Result<Self, RecordError> {
        if source == RecordSource::ImportedPgn {
            return Err(RecordError::Source);
        }
        let dto = GameRecordDto {
            record_version: RECORD_VERSION,
            id: game_id_text(record.game_id()),
            revision: record.revision().0,
            rules_version: record.rules_version(),
            variant: record.variant(),
            indexed_start: record.chess960_start().map(IndexedStartDto::from),
            initial_fen: record.initial_position().to_string(),
            source,
            mode: record.mode(),
            time_control: record.time_control(),
            metadata,
            tags: Vec::new(),
            moves: record.moves().map(RecordedMove::from).collect(),
            outcome: record.outcome(),
            original_pgn: None,
        };
        Self::checked(dto)
    }

    pub fn from_json(bytes: &[u8]) -> Result<Self, RecordError> {
        if bytes.len() > MAX_PORTABLE_BYTES {
            return Err(RecordError::Limit);
        }
        Self::from_dto(serde_json::from_slice(bytes).map_err(|_| RecordError::Json)?)
    }

    pub fn from_dto(dto: GameRecordDto) -> Result<Self, RecordError> {
        let record = Self::checked(dto)?;
        if let Some(raw) = record.original_pgn() {
            let document = import_pgn(raw, |_| record.id).map_err(|_| RecordError::OriginalPgn)?;
            if document.games().len() != 1 || document.games()[0].record() != &record {
                return Err(RecordError::OriginalPgn);
            }
        }
        Ok(record)
    }

    pub fn to_json(&self) -> Result<Vec<u8>, RecordError> {
        let data = serde_json::to_vec(self.dto()).map_err(|_| RecordError::Json)?;
        if data.len() > MAX_PORTABLE_BYTES {
            return Err(RecordError::Limit);
        }
        Ok(data)
    }

    pub fn id(&self) -> GameId {
        self.id
    }
    pub fn hash(&self) -> RecordHash {
        self.hash
    }
    pub fn dto(&self) -> &GameRecordDto {
        &self.dto
    }
    pub fn initial_position(&self) -> &Position {
        &self.initial
    }
    pub fn final_position(&self) -> &Position {
        &self.final_position
    }
    pub fn original_pgn(&self) -> Option<&[u8]> {
        self.dto.original_pgn.as_ref().map(String::as_bytes)
    }

    pub(crate) fn checked(dto: GameRecordDto) -> Result<Self, RecordError> {
        if dto.record_version != RECORD_VERSION || dto.rules_version != RULES_VERSION {
            return Err(RecordError::Version);
        }
        if dto.moves.len() >= MAX_GAME_NODES
            || dto
                .original_pgn
                .as_ref()
                .is_some_and(|raw| raw.len() > MAX_PORTABLE_BYTES)
        {
            return Err(RecordError::Limit);
        }
        let id = parse_game_id(&dto.id)?;
        validate_source(&dto)?;
        validate_tags(&dto.tags)?;
        let initial = Position::from_variant_fen(dto.variant, &dto.initial_fen)
            .map_err(|_| RecordError::InitialPosition)?;
        if initial.to_string() != dto.initial_fen
            || dto.indexed_start.is_some_and(|start| {
                initial.scharnagl_index().map(ScharnaglIndex::get) != Some(start.index)
            })
        {
            return Err(RecordError::InitialPosition);
        }
        if dto.mode == GameMode::Ranked
            && match dto.variant {
                Variant::Standard => initial != Position::default(),
                Variant::Chess960 => dto.indexed_start.is_none(),
            }
        {
            return Err(RecordError::Source);
        }
        validate_outcome(dto.outcome, &dto.source)?;
        let mut game = analysis_game(id, &initial)?;
        for (index, entry) in dto.moves.iter().enumerate() {
            if entry.clock_after_ms.is_some() != dto.time_control.is_some()
                || (dto.source == RecordSource::ImportedPgn
                    && entry.provenance != MoveProvenance::Human)
            {
                return Err(RecordError::Metadata);
            }
            let error = RecordError::IllegalMove {
                ply: (index + 1) as u32,
            };
            let mv = game.position().parse_uci(&entry.uci).map_err(|_| error)?;
            game.apply(GameCommand {
                game_id: id,
                expected_revision: game.revision(),
                now: MonotonicMs(0),
                action: Action::Play {
                    mv,
                    provenance: entry.provenance,
                },
            })
            .map_err(|_| error)?;
        }
        match game.status() {
            GameStatus::Finished(outcome) if outcome != dto.outcome => {
                return Err(RecordError::Outcome);
            }
            GameStatus::Ongoing if is_board_termination(dto.outcome.reason) => {
                return Err(RecordError::Outcome);
            }
            _ => {}
        }
        // Local v1 records omit the intended move. Prove feasibility only.
        if dto.source == RecordSource::Local
            && let TerminationReason::Claimed(claim) = dto.outcome.reason
            && !game.can_claim(claim, None)
            && !game
                .position()
                .legal_moves()
                .into_iter()
                .any(|mv| game.can_claim(claim, Some(mv)))
        {
            return Err(RecordError::ImpossibleClaim);
        }
        let hash = record_hash(&dto)?;
        Ok(Self {
            id,
            hash,
            dto: Arc::new(dto),
            initial,
            final_position: game.position().clone(),
        })
    }
}

impl GameRecordDto {
    /// Name shown in the archive. Participant labels take precedence over PGN tags.
    pub fn player_name(&self, side: Color) -> Option<&str> {
        let (index, tag) = match side {
            Color::White => (0, "White"),
            Color::Black => (1, "Black"),
        };
        self.metadata
            .participants
            .as_ref()
            .and_then(|players| players[index].label.as_deref())
            .map(str::trim)
            .filter(|name| !name.is_empty() && *name != "?")
            .or_else(|| {
                self.tags
                    .iter()
                    .find(|item| item.name.eq_ignore_ascii_case(tag))
                    .map(|item| item.value.trim())
                    .filter(|name| !name.is_empty() && *name != "?")
            })
    }

    pub fn is_study_root(&self) -> bool {
        self.source == RecordSource::Local
            && self.moves.is_empty()
            && self
                .tags
                .iter()
                .any(|tag| tag.name == "ChessRustStudyRoot" && tag.value == "1")
    }
}

pub(crate) fn analysis_game(id: GameId, initial: &Position) -> Result<ChessGame, RecordError> {
    ChessGame::start(StartGame {
        game_id: id,
        expected_revision: Revision(0),
        mode: GameMode::Casual,
        position: StartPosition::Custom(initial.clone()),
        time_control: None,
        now: MonotonicMs(0),
    })
    .map_err(|_| RecordError::InitialPosition)
}

fn validate_source(dto: &GameRecordDto) -> Result<(), RecordError> {
    let valid = match &dto.source {
        RecordSource::Local => dto.mode == GameMode::Casual && dto.original_pgn.is_none(),
        RecordSource::ImportedPgn => {
            dto.mode == GameMode::Casual && dto.original_pgn.is_some() && dto.time_control.is_none()
        }
        RecordSource::OfficialMatch {
            match_id,
            rating_event_id,
            receipt,
        } => {
            dto.mode == GameMode::Ranked
                && dto.original_pgn.is_none()
                && valid_identifier(match_id)
                && rating_event_id.as_deref().is_none_or(valid_identifier)
                && receipt
                    .as_ref()
                    .is_none_or(|r| valid_identifier(&r.id) && is_hex(&r.sha256, 64))
        }
    };
    if !valid {
        return Err(RecordError::Source);
    }
    let meta = &dto.metadata;
    if matches!((meta.started_at_ms, meta.finished_at_ms), (Some(start), Some(end)) if start > end)
        || dto.time_control.is_some_and(|clock| clock.base_ms == 0)
        || meta.participants.as_ref().is_some_and(|sides| {
            sides.iter().any(|side| {
                side.label.as_ref().is_some_and(|label| {
                    label.len() > MAX_TEXT_BYTES || label.chars().any(char::is_control)
                })
            })
        })
    {
        return Err(RecordError::Metadata);
    }
    Ok(())
}

fn validate_outcome(outcome: Outcome, source: &RecordSource) -> Result<(), RecordError> {
    use GameResult::{Draw, Unfinished, Win};
    use TerminationReason::*;
    let valid = match outcome.reason {
        Imported => *source == RecordSource::ImportedPgn,
        Checkmate => matches!(outcome.result, Win(_)),
        Stalemate | DeadPosition | Claimed(_) | FivefoldRepetition | SeventyFiveMove
        | AgreedDraw => outcome.result == Draw,
        Timeout { flagged } => matches!(outcome.result, Draw) || outcome.result == Win(!flagged),
        Resignation { side } => outcome.result == Win(!side),
        Aborted | AdjudicationUncertain { .. } => outcome.result == Unfinished,
    };
    if valid {
        Ok(())
    } else {
        Err(RecordError::Outcome)
    }
}

fn is_board_termination(reason: TerminationReason) -> bool {
    matches!(
        reason,
        TerminationReason::Checkmate
            | TerminationReason::Stalemate
            | TerminationReason::DeadPosition
            | TerminationReason::FivefoldRepetition
            | TerminationReason::SeventyFiveMove
    )
}

fn validate_tags(tags: &[PgnTag]) -> Result<(), RecordError> {
    if tags.len() > MAX_TAGS {
        return Err(RecordError::Limit);
    }
    let mut seen = HashSet::new();
    let mut bytes = 0;
    for tag in tags {
        bytes += tag.name.len().saturating_add(tag.value.len());
        if tag.value.len() > MAX_TEXT_BYTES || bytes > MAX_PORTABLE_BYTES {
            return Err(RecordError::Limit);
        }
        if tag.name.is_empty()
            || tag.name.len() > 64
            || !tag.name.as_bytes()[0].is_ascii_alphanumeric()
            || !tag
                .name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_')
            || tag.value.chars().any(char::is_control)
            || !seen.insert(&tag.name)
        {
            return Err(RecordError::Metadata);
        }
    }
    Ok(())
}

pub(crate) fn game_id_text(id: GameId) -> String {
    format!("{:032x}", id.0)
}

pub(crate) fn parse_game_id(id: &str) -> Result<GameId, RecordError> {
    if !is_hex(id, 32) {
        return Err(RecordError::Identity);
    }
    u128::from_str_radix(id, 16)
        .map(GameId)
        .map_err(|_| RecordError::Identity)
}

pub(crate) fn is_hex(s: &str, len: usize) -> bool {
    s.len() == len && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

fn valid_identifier(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 128
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))
}

fn record_hash(dto: &GameRecordDto) -> Result<RecordHash, RecordError> {
    const HEADER: &[u8] = b"ChessRust/GameRecord/v1\0";
    let json = serde_json::to_vec(dto).map_err(|_| RecordError::Limit)?;
    if HEADER.len().saturating_add(json.len()) > MAX_PORTABLE_BYTES {
        return Err(RecordError::Limit);
    }
    let mut hash = Sha256::new();
    hash.update(HEADER);
    hash.update(&json);
    Ok(hash.finalize().into())
}
