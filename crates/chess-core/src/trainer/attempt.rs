use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{Move, Position};

use super::{Grade, PuzzleId, TrainerError, random_id};

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize, Deserialize)]
pub struct AttemptId([u8; 16]);

impl AttemptId {
    pub fn generate() -> Result<Self, TrainerError> {
        random_id().map(Self)
    }

    pub(super) const fn bytes(self) -> [u8; 16] {
        self.0
    }

    pub const fn from_bytes(bytes: [u8; 16]) -> Self {
        Self(bytes)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReviewSource {
    Scheduled,
    Manual,
}

/// Position and equivalent solutions snapshotted when beginning a puzzle.
pub struct PuzzleChallenge {
    puzzle_id: PuzzleId,
    position: Position,
    solutions: Vec<Move>,
}

impl PuzzleChallenge {
    pub fn new(
        puzzle_id: PuzzleId,
        position: Position,
        solutions: Vec<Move>,
    ) -> Result<Self, TrainerError> {
        let mut seen = Vec::with_capacity(solutions.len().min(256));
        if solutions.is_empty()
            || solutions.iter().any(|&mv| {
                if seen.contains(&mv) || position.validate(mv).is_err() {
                    return true;
                }
                seen.push(mv);
                false
            })
        {
            return Err(TrainerError::InvalidSolutions);
        }
        Ok(Self {
            puzzle_id,
            position,
            solutions,
        })
    }

    pub fn begin(self, id: AttemptId, source: ReviewSource) -> PuzzleAttempt {
        PuzzleAttempt {
            challenge: self,
            id,
            source,
            wrong_answers: 0,
            solved: false,
            hint_used: false,
        }
    }
}

pub struct PuzzleAttempt {
    challenge: PuzzleChallenge,
    id: AttemptId,
    source: ReviewSource,
    wrong_answers: u32,
    solved: bool,
    hint_used: bool,
}

impl PuzzleAttempt {
    pub fn use_hint(&mut self) {
        if !self.solved {
            self.hint_used = true;
        }
    }

    /// Wrong legal answers allow retries. The first solve fixes the attempt's outcome.
    pub fn submit(&mut self, mv: Move) -> Result<bool, TrainerError> {
        if self.solved {
            return Ok(true);
        }
        self.challenge
            .position
            .validate(mv)
            .map_err(|_| TrainerError::IllegalAnswer)?;
        self.solved = self.challenge.solutions.contains(&mv);
        if !self.solved {
            self.wrong_answers = self.wrong_answers.saturating_add(1);
        }
        Ok(self.solved)
    }

    pub fn finish(self) -> AttemptResult {
        AttemptResult {
            attempt_id: self.id,
            puzzle_id: self.challenge.puzzle_id,
            source: self.source,
            wrong_answers: self.wrong_answers,
            correctness: self.solved,
            hint_used: self.hint_used,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AttemptResult {
    pub(super) attempt_id: AttemptId,
    pub(super) puzzle_id: PuzzleId,
    pub(super) source: ReviewSource,
    pub(super) wrong_answers: u32,
    pub(super) correctness: bool,
    pub(super) hint_used: bool,
}

impl AttemptResult {
    pub fn id(self) -> AttemptId {
        self.attempt_id
    }

    pub fn puzzle_id(self) -> PuzzleId {
        self.puzzle_id
    }

    pub fn solved(self) -> bool {
        self.correctness
    }

    pub fn suggested_grade(self) -> Option<Grade> {
        if self.hint_used || self.wrong_answers > 0 {
            Some(Grade::Again)
        } else {
            self.correctness.then_some(Grade::Good)
        }
    }

    pub fn allows_grade(self, grade: Grade) -> bool {
        match self.suggested_grade() {
            Some(Grade::Again) => grade == Grade::Again,
            Some(Grade::Good) => grade != Grade::Again,
            _ => false,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SolveProgress {
    pub recorded_attempts: usize,
    pub solved_count: u64,
}

impl SolveProgress {
    /// Legacy solves precede the attempt log and provide no scheduling input.
    pub fn summarize(
        puzzle: PuzzleId,
        legacy_solved: u64,
        attempts: impl IntoIterator<Item = AttemptResult>,
    ) -> Result<Self, TrainerError> {
        let mut distinct = BTreeMap::new();
        for attempt in attempts {
            if attempt.puzzle_id != puzzle {
                return Err(TrainerError::IncorrectPuzzle);
            }
            if let Some(existing) = distinct.insert(attempt.attempt_id, attempt)
                && existing != attempt
            {
                return Err(TrainerError::AttemptConflict);
            }
        }
        Ok(Self {
            recorded_attempts: distinct.len(),
            solved_count:
                legacy_solved.saturating_add(
                    distinct.values().filter(|attempt| attempt.solved()).count() as u64,
                ),
        })
    }
}
