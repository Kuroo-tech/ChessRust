use std::collections::BTreeMap;

use chess_core::{Move, RecordHash, Variant};

use super::{MoveClass, PlyReport, Puzzle, PuzzleGoal, PuzzleSource, ReviewJobKey};

pub use chess_core::review_data::PUZZLE_POLICY_VERSION;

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
    Some(Puzzle {
        id: chess_core::review_data::puzzle_identity(goal, context),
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
