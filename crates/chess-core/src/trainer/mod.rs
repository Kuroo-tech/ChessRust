//! Offline trainer domain. Callers supply UTC time and commit proposals with a repository revision.
mod attempt;
mod log;
mod queue;
mod scheduler;

pub use attempt::*;
pub use log::*;
pub use queue::*;
pub use scheduler::*;

use std::{error::Error, fmt};

use serde::{Deserialize, Serialize};

use crate::RecordHash;

pub type PuzzleId = RecordHash;
pub const SECONDS_PER_DAY: i64 = 86_400;
const MAX_UTC: i64 = 253_402_300_799;

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize, Deserialize)]
#[serde(try_from = "i64", into = "i64")]
pub struct UtcSeconds(i64);

impl TryFrom<i64> for UtcSeconds {
    type Error = TrainerError;

    fn try_from(seconds: i64) -> Result<Self, Self::Error> {
        if (0..=MAX_UTC).contains(&seconds) {
            Ok(Self(seconds))
        } else {
            Err(TrainerError::InvalidTime)
        }
    }
}

impl From<UtcSeconds> for i64 {
    fn from(time: UtcSeconds) -> Self {
        time.0
    }
}

impl UtcSeconds {
    pub fn utc_day(self) -> i64 {
        self.0 / SECONDS_PER_DAY
    }

    fn after(self, seconds: i64) -> Self {
        Self((self.0 + seconds).min(MAX_UTC))
    }
}

/// The caller supplies its last trusted observation when the wall clock rolls back.
/// Import/replay evaluates future-dated entries only up to this effective time.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ReviewClock {
    pub observed: UtcSeconds,
    pub high_water: Option<UtcSeconds>,
}

impl ReviewClock {
    pub fn now(self) -> UtcSeconds {
        self.high_water
            .map_or(self.observed, |time| time.max(self.observed))
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TrainerError {
    EntropyUnavailable,
    InvalidTime,
    InvalidParameters,
    InvalidLimits,
    InvalidSolutions,
    InvalidEvent,
    UnknownVersion,
    IncorrectPuzzle,
    IllegalAnswer,
    GradeUnavailable,
    EventConflict,
    AttemptConflict,
    CorrectionConflict,
}

impl fmt::Display for TrainerError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::EntropyUnavailable => "system entropy is unavailable",
            Self::InvalidTime => "UTC seconds outside supported range",
            Self::InvalidParameters => "invalid FSRS parameters",
            Self::InvalidLimits => "invalid trainer queue limits",
            Self::InvalidSolutions => "puzzle solutions must be unique legal moves",
            Self::InvalidEvent => "review event failed semantic validation",
            Self::UnknownVersion => "unsupported trainer version",
            Self::IncorrectPuzzle => "puzzle and source disagree",
            Self::IllegalAnswer => "answer is not a legal move in this position",
            Self::GradeUnavailable => "grade does not match the attempt outcome",
            Self::EventConflict => "different log entries share an event ID",
            Self::AttemptConflict => "attempt already has a different grade",
            Self::CorrectionConflict => "correction conflicts with the referenced review",
        })
    }
}

impl Error for TrainerError {}

fn random_id() -> Result<[u8; 16], TrainerError> {
    let mut bytes = [0; 16];
    getrandom::getrandom(&mut bytes).map_err(|_| TrainerError::EntropyUnavailable)?;
    Ok(bytes)
}
