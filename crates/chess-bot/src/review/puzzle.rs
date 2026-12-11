use std::collections::BTreeMap;

use chess_core::trainer::{PuzzleChallenge, TrainerError};
use chess_core::{Color, GameId, Move, Position, RecordHash, Variant};
use sha2::{Digest, Sha256};

use super::{LineEvidence, MoveClass, PlyReport, ReviewJobKey};

pub const PUZZLE_POLICY_VERSION: u16 = 1;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PuzzleGoal {
    Checkmate { within_plies: u8 },
    ImproveExpectedScore,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PuzzleSource {
    pub job: ReviewJobKey,
    pub game: GameId,
    pub ply: usize,
    pub played: Move,
    pub best: LineEvidence,
    pub root_fen: String,
    pub solutions: Vec<Move>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Puzzle {
    id: RecordHash,
    goal: PuzzleGoal,
    variant: Variant,
    mover: Color,
    provenance: Vec<PuzzleSource>,
}

impl Puzzle {
    pub fn id(&self) -> RecordHash {
        self.id
    }

    pub fn goal(&self) -> PuzzleGoal {
        self.goal
    }

    pub fn variant(&self) -> Variant {
        self.variant
    }

    pub fn mover(&self) -> Color {
        self.mover
    }

    pub fn provenance(&self) -> &[PuzzleSource] {
        &self.provenance
    }

    /// Bind an attempt to the accepted solutions of a specific Review source.
    pub fn training_challenge(
        &self,
        source: &ReviewJobKey,
        ply: usize,
    ) -> Result<PuzzleChallenge, TrainerError> {
        let source = self
            .provenance
            .iter()
            .find(|item| item.job == *source && item.ply == ply)
            .ok_or(TrainerError::IncorrectPuzzle)?;
        let position = Position::from_variant_fen(self.variant, &source.root_fen)
            .map_err(|_| TrainerError::InvalidSolutions)?;
        PuzzleChallenge::new(self.id, position, source.solutions.clone())
    }

    /// Each immutable source retains its own accepted set and evidence.
    pub fn accepts(&self, source: &ReviewJobKey, ply: usize, mv: Move) -> bool {
        self.provenance
            .iter()
            .any(|item| item.job == *source && item.ply == ply && item.solutions.contains(&mv))
    }
}

/// Merge new provenance by stable identity without overwriting existing evidence.
#[derive(Default)]
pub struct PuzzleCollection(BTreeMap<RecordHash, Puzzle>);

impl PuzzleCollection {
    pub fn merge(&mut self, puzzle: Puzzle) {
        self.0
            .entry(puzzle.id)
            .and_modify(|existing| {
                for source in &puzzle.provenance {
                    if !existing
                        .provenance
                        .iter()
                        .any(|old| old.job == source.job && old.ply == source.ply)
                    {
                        existing.provenance.push(source.clone());
                    }
                }
            })
            .or_insert(puzzle);
    }

    pub fn get(&self, id: &RecordHash) -> Option<&Puzzle> {
        self.0.get(id)
    }
}

pub(super) fn extract(
    key: &ReviewJobKey,
    report: &PlyReport,
    variant: Variant,
    root_fen: String,
    context: RecordHash,
    goal: PuzzleGoal,
    solutions: Vec<Move>,
) -> Option<Puzzle> {
    if !matches!(
        report.class(),
        Some(MoveClass::Mistake | MoveClass::Blunder)
    ) || solutions.is_empty()
    {
        return None;
    }
    let best = report.best.as_ref()?.clone();
    let mut hash = Sha256::new();
    hash.update(b"chessrust/puzzle");
    hash.update(PUZZLE_POLICY_VERSION.to_be_bytes());
    hash.update(match goal {
        PuzzleGoal::Checkmate { within_plies } => [0, within_plies],
        PuzzleGoal::ImproveExpectedScore => [1, 0],
    });
    hash.update(context);
    Some(Puzzle {
        id: hash.finalize().into(),
        goal,
        variant,
        mover: report.mover,
        provenance: vec![PuzzleSource {
            job: key.clone(),
            game: key.game_id,
            ply: report.ply,
            played: report.played_move,
            best,
            root_fen,
            solutions,
        }],
    })
}
