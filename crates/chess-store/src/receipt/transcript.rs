//! Signed history projection of committed game events.

use chess_core::{Color, GameRecordDto, MoveProvenance, Position, RatedScore, Rating, Variant};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::{Mode, Outcome, RatingStatus, Receipt, ReceiptTrust, jcs, utc, variant};
use crate::repository::{Result, SAFE_INTEGER, StorageError, valid_id};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ServerHistory {
    pub receipt: Receipt,
    pub transcript: Transcript,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Transcript {
    pub schema_version: u16,
    pub game_id: String,
    pub realtime_control: Option<chess_core::TimeControl>,
    pub started: Started,
    pub moves: Vec<CommittedMove>,
    pub finished: Finished,
    pub anchor: Option<Anchor>,
}

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Anchor {
    pub bot_id: String,
    pub version: String,
    pub rating: Rating,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Started {
    #[serde(rename = "match")]
    pub settings: Match,
    pub clock: Clock,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Match {
    #[serde(with = "variant")]
    pub variant: Variant,
    pub start_fen: String,
    pub chess960_index: Option<u16>,
    pub mode: Mode,
    pub time_control_id: String,
    pub policy_version: String,
    pub white: Participant,
    pub black: Participant,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Participant {
    pub id: String,
    pub kind: ParticipantKind,
    pub handle: String,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ParticipantKind {
    Human,
    Bot,
    Guest,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CommittedMove {
    pub ply: u32,
    pub uci: String,
    pub san: String,
    pub clock: Clock,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Finished {
    pub result: Outcome,
    pub termination: String,
    pub rating_status: RatingStatus,
    pub receipt_available: bool,
    pub clock: Clock,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Clock {
    pub kind: ClockKind,
    pub white_ms: Option<u64>,
    pub black_ms: Option<u64>,
    pub active_side: Option<Side>,
    pub status: ClockStatus,
    pub correspondence_due_at: Option<String>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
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

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ClockKind {
    Realtime,
    Correspondence,
    Untimed,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ClockStatus {
    Waiting,
    Running,
    Paused,
    Finished,
}

impl Clock {
    fn validate(
        &self,
        kind: ClockKind,
        status: ClockStatus,
        mover: Option<Color>,
    ) -> Result<Option<[u64; 2]>> {
        if self.kind != kind || self.status != status || self.active_side != mover.map(Side::from) {
            return Err(StorageError::Untrusted);
        }
        match (
            kind,
            self.white_ms,
            self.black_ms,
            self.correspondence_due_at.as_deref(),
        ) {
            (ClockKind::Realtime, Some(white), Some(black), None)
                if white <= SAFE_INTEGER && black <= SAFE_INTEGER =>
            {
                Ok(Some([white, black]))
            }
            (ClockKind::Untimed, None, None, None) => Ok(None),
            (ClockKind::Correspondence, None, None, Some(due))
                if status == ClockStatus::Running && utc(due) =>
            {
                Ok(None)
            }
            (ClockKind::Correspondence, None, None, None) if status == ClockStatus::Finished => {
                Ok(None)
            }
            _ => Err(StorageError::Untrusted),
        }
    }
}

impl Transcript {
    pub fn sha256(&self) -> Result<String> {
        let mut hash = Sha256::new();
        hash.update(b"ChessRust/server-transcript/v1\0");
        hash.update(jcs(self)?);
        Ok(format!("{:x}", hash.finalize()))
    }
}

impl ServerHistory {
    pub(crate) fn verify_game(&self, game: &GameRecordDto, trust: &ReceiptTrust) -> Result<()> {
        let receipt = &self.receipt;
        receipt.verify_game(game)?;
        let transcript = &self.transcript;
        let settings = &transcript.started.settings;
        let finished = &transcript.finished;
        if transcript.schema_version != 1
            || transcript.game_id != receipt.game_id
            || transcript.realtime_control != game.time_control
            || settings.mode == Mode::Casual
            || transcript.moves.len() != game.moves.len()
            || transcript.sha256()? != receipt.transcript_sha256
            || settings.variant != receipt.variant
            || settings.start_fen != receipt.start_fen
            || settings.chess960_index != receipt.chess960_index
            || settings.mode != receipt.mode
            || settings.time_control_id != receipt.time_control_id
            || settings.policy_version != receipt.policy_version
            || finished.result != receipt.result
            || finished.termination != receipt.termination
            || finished.termination != termination(game.outcome.reason)
            || finished.rating_status != receipt.rating_status
            || !finished.receipt_available
            || settings.white.id == settings.black.id
        {
            return Err(StorageError::Untrusted);
        }

        let members = [&settings.white, &settings.black];
        for member in members {
            if !valid_id(&member.id)
                || member.handle.is_empty()
                || member.handle.len() > 128
                || member.handle.chars().any(char::is_control)
            {
                return Err(StorageError::Untrusted);
            }
        }
        let expected_bots = usize::from(receipt.mode == Mode::AiRanked);
        if members
            .iter()
            .filter(|member| member.kind == ParticipantKind::Bot)
            .count()
            != expected_bots
            || (receipt.mode != Mode::Casual
                && members
                    .iter()
                    .any(|member| member.kind == ParticipantKind::Guest))
        {
            return Err(StorageError::Untrusted);
        }
        self.verify_rating(trust)?;

        let kind = match (game.time_control, settings.mode) {
            (None, Mode::FriendCorrespondenceRanked) => ClockKind::Correspondence,
            (Some(_), Mode::FriendCorrespondenceRanked) => return Err(StorageError::Untrusted),
            (Some(_), _) => ClockKind::Realtime,
            (None, Mode::Casual) => ClockKind::Untimed,
            (None, _) => return Err(StorageError::Untrusted),
        };
        let mut position = Position::from_variant_fen(settings.variant, &settings.start_fen)
            .map_err(|_| StorageError::Untrusted)?;
        let mut previous = transcript.started.clock.validate(
            kind,
            ClockStatus::Running,
            Some(position.side_to_move()),
        )?;
        if let Some(control) = game.time_control
            && previous != Some([control.base_ms; 2])
        {
            return Err(StorageError::Untrusted);
        }
        let mut deadline = transcript.started.clock.correspondence_due_at.as_deref();
        for (index, (committed, recorded)) in transcript.moves.iter().zip(&game.moves).enumerate() {
            let mover = position.side_to_move();
            let mv = position
                .parse_uci(&recorded.uci)
                .map_err(|_| StorageError::Untrusted)?;
            let san = position.san(mv).map_err(|_| StorageError::Untrusted)?;
            let next = position.after(mv).map_err(|_| StorageError::Untrusted)?;
            let moving_bot = members[mover as usize].kind == ParticipantKind::Bot;
            if committed.ply as usize != index + 1
                || committed.uci != recorded.uci
                || committed.san != san
                || moving_bot != (recorded.provenance == MoveProvenance::Bot)
            {
                return Err(StorageError::Untrusted);
            }
            let status = committed.clock.status;
            if status != ClockStatus::Running
                && (index + 1 != game.moves.len() || status != ClockStatus::Finished)
            {
                return Err(StorageError::Untrusted);
            }
            let remaining = committed.clock.validate(
                kind,
                status,
                (status == ClockStatus::Running).then_some(next.side_to_move()),
            )?;
            if remaining != recorded.clock_after_ms {
                return Err(StorageError::Untrusted);
            }
            if let (Some(prior), Some(current), Some(control)) =
                (previous, remaining, game.time_control)
            {
                let after = current[mover as usize];
                if current[!mover as usize] != prior[!mover as usize]
                    || after <= control.increment_ms
                    || after > prior[mover as usize].saturating_add(control.increment_ms)
                {
                    return Err(StorageError::Untrusted);
                }
            }
            let next_due = committed.clock.correspondence_due_at.as_deref();
            if let (Some(before), Some(after)) = (deadline, next_due)
                && super::utc_instant(before) >= super::utc_instant(after)
            {
                return Err(StorageError::Untrusted);
            }
            deadline = next_due;
            previous = remaining;
            position = next;
        }
        let final_remaining = finished.clock.validate(kind, ClockStatus::Finished, None)?;
        if let (Some(prior), Some(final_clock)) = (previous, final_remaining)
            && (final_clock[0] > prior[0]
                || final_clock[1] > prior[1]
                || final_clock[!position.side_to_move() as usize]
                    != prior[!position.side_to_move() as usize])
        {
            return Err(StorageError::Untrusted);
        }
        if let chess_core::TerminationReason::Timeout { flagged }
        | chess_core::TerminationReason::AdjudicationUncertain { flagged } = game.outcome.reason
            && (flagged != position.side_to_move()
                || kind == ClockKind::Untimed
                || final_remaining.is_some_and(|remaining| remaining[flagged as usize] != 0))
        {
            return Err(StorageError::Untrusted);
        }
        Ok(())
    }

    fn verify_rating(&self, trust: &ReceiptTrust) -> Result<()> {
        let settings = &self.transcript.started.settings;
        let receipt = &self.receipt;
        let members = [&settings.white, &settings.black];
        if let Some(anchor) = &self.transcript.anchor
            && (settings.mode != Mode::AiRanked
                || !trust.anchors.contains(anchor)
                || !members.iter().any(|member| {
                    member.kind == ParticipantKind::Bot && member.id == anchor.bot_id
                }))
        {
            return Err(StorageError::Untrusted);
        }
        if receipt.rating_status != RatingStatus::Rated {
            return Ok(());
        }
        for (index, member) in members
            .iter()
            .enumerate()
            .filter(|(_, member)| member.kind == ParticipantKind::Human)
        {
            let event = receipt
                .rating_events
                .iter()
                .find(|event| event.account_id == member.id)
                .ok_or(StorageError::Untrusted)?;
            let side = if index == 0 {
                Outcome::WhiteWin
            } else {
                Outcome::BlackWin
            };
            let (score, points) = if receipt.result == Outcome::Draw {
                (RatedScore::Draw, 0.5)
            } else if receipt.result == side {
                (RatedScore::Win, 1.0)
            } else {
                (RatedScore::Loss, 0.0)
            };
            let opposition = if settings.mode == Mode::AiRanked {
                self.transcript
                    .anchor
                    .as_ref()
                    .ok_or(StorageError::Untrusted)?
                    .rating
            } else {
                receipt
                    .rating_events
                    .iter()
                    .find(|other| other.account_id == members[1 - index].id)
                    .ok_or(StorageError::Untrusted)?
                    .before
            };
            let count =
                u32::try_from(event.rated_games_before).map_err(|_| StorageError::Untrusted)?;
            if event.score != points
                || chess_core::historical_rating_after(event.before, opposition, count, score)
                    != event.after.get()
            {
                return Err(StorageError::Untrusted);
            }
        }
        Ok(())
    }
}

pub fn termination(reason: chess_core::TerminationReason) -> &'static str {
    use chess_core::{DrawClaim, TerminationReason::*};
    match reason {
        Checkmate => "checkmate",
        Stalemate => "stalemate",
        DeadPosition => "dead_position",
        Claimed(DrawClaim::ThreefoldRepetition) => "threefold_repetition",
        Claimed(DrawClaim::FiftyMove) => "fifty_move",
        FivefoldRepetition => "fivefold_repetition",
        SeventyFiveMove => "seventy_five_move",
        Timeout { .. } => "timeout",
        Resignation { .. } => "resignation",
        AgreedDraw => "agreed_draw",
        Aborted => "aborted",
        Imported => "imported",
        AdjudicationUncertain { .. } => "adjudication_uncertain",
    }
}
