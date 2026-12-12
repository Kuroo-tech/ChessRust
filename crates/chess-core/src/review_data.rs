//! Portable Review state shared by the engine and client repository.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::trainer::{PuzzleChallenge, TrainerError};
use crate::{Color, GameId, Move, NodeId, Position, RecordHash, Variant};

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Versions {
    pub engine: String,
    pub evaluator: String,
    pub book: Option<String>,
    pub network: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Checkpoint {
    pub key: ReviewJobKey,
    pub total: usize,
    #[serde(with = "crate::record::color_serde")]
    pub start_side: Color,
    pub reports: Vec<PlyReport>,
    pub puzzles: Vec<Puzzle>,
    pub interrupted_nodes: u64,
    pub interrupted_ms: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Profile {
    Quick,
    Standard,
    Deep,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Limits {
    pub nodes: u64,
    pub depth: u8,
    pub wall_ms: u64,
    pub memory_bytes: usize,
}

impl Profile {
    pub fn limits(self) -> Limits {
        let (nodes, depth, wall_ms) = match self {
            Self::Quick => (40_000, 8, 250),
            Self::Standard => (150_000, 12, 750),
            Self::Deep => (500_000, 16, 2_500),
        };
        Limits {
            nodes,
            depth,
            wall_ms,
            memory_bytes: 4 << 20,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Eval {
    /// Centipawns relative to the root side to move.
    Cp(i32),
    /// Absolute mating side and distance in plies from the root.
    Mate {
        #[serde(with = "crate::record::color_serde")]
        side: Color,
        plies: u8,
    },
}

impl Eval {
    pub fn centipawns_for(self, root_side: Color, perspective: Color) -> Option<i32> {
        match self {
            Self::Cp(cp) if root_side == perspective => Some(cp),
            Self::Cp(cp) => Some(-cp),
            Self::Mate { .. } => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum ScoreBound {
    Exact,
    Lower,
    Upper,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum StopReason {
    Nodes,
    Depth,
    Deadline,
    Ply,
    ClockRegressed,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum SearchStatus {
    Complete,
    Partial(StopReason),
    Cancelled,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum MoveClass {
    Best,
    Accurate,
    Inaccuracy,
    Mistake,
    Blunder,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReviewJobKey {
    #[serde(with = "game_id")]
    pub game_id: GameId,
    pub game_hash: RecordHash,
    pub path_hash: RecordHash,
    pub versions: Versions,
    pub profile: Profile,
    pub limits: Limits,
    pub policy_version: u16,
    pub model_version: u16,
    pub classifier_version: u16,
    pub confidence_version: u16,
    pub accuracy_version: u16,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum MateEvidence {
    None,
    EngineReported,
    Verified,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LineEvidence {
    pub mover_score: Eval,
    pub white_score: Eval,
    pub bound: ScoreBound,
    pub mate: MateEvidence,
    pub pv: Vec<Move>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SearchWork {
    pub depth: u8,
    pub nodes: u64,
    pub wall_ms: u64,
    pub memory_bytes: usize,
    pub status: SearchStatus,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Uncertainty {
    Budget,
    IncompleteSearch,
    UnverifiedMate,
    ConflictingEvidence,
    Boundary,
    DrawClaim,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Assessment {
    Confident { class: MoveClass, loss: f64 },
    Unknown(Uncertainty),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlyReport {
    pub ply: usize,
    pub node: Option<NodeId>,
    #[serde(with = "crate::record::color_serde")]
    pub mover: Color,
    pub played_move: Move,
    pub best: Option<LineEvidence>,
    pub played: Option<LineEvidence>,
    pub initial_search: Option<SearchWork>,
    pub verification: Option<SearchWork>,
    /// Number of moves in a restricted deeper pass. None means the full root.
    pub verification_root_moves: Option<usize>,
    pub evidence_depth: u8,
    pub total_nodes: u64,
    pub total_wall_ms: u64,
    pub outside_multi_pv: bool,
    pub assessment: Assessment,
}

impl PlyReport {
    pub fn class(&self) -> Option<MoveClass> {
        match self.assessment {
            Assessment::Confident { class, .. } => Some(class),
            Assessment::Unknown(_) => None,
        }
    }

    pub fn delta_cp(&self) -> Option<i32> {
        let Eval::Cp(best) = self.best.as_ref()?.mover_score else {
            return None;
        };
        let Eval::Cp(played) = self.played.as_ref()?.mover_score else {
            return None;
        };
        Some(best - played)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum PuzzleGoal {
    Checkmate { within_plies: u8 },
    ImproveExpectedScore,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PuzzleSource {
    pub job: ReviewJobKey,
    #[serde(with = "game_id")]
    pub game: GameId,
    pub ply: usize,
    pub played: Move,
    pub best: LineEvidence,
    pub root_fen: String,
    pub solutions: Vec<Move>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Puzzle {
    pub id: RecordHash,
    pub goal: PuzzleGoal,
    pub variant: Variant,
    #[serde(with = "crate::record::color_serde")]
    pub mover: Color,
    pub provenance: Vec<PuzzleSource>,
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

mod game_id {
    use super::*;

    pub(super) fn serialize<S: serde::Serializer>(
        id: &GameId,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&crate::record::game_id_text(*id))
    }

    pub(super) fn deserialize<'de, D: serde::Deserializer<'de>>(de: D) -> Result<GameId, D::Error> {
        crate::record::parse_game_id(&String::deserialize(de)?).map_err(serde::de::Error::custom)
    }
}

pub fn path_identity<'a>(
    entries: impl IntoIterator<Item = (&'a str, Option<NodeId>)>,
) -> RecordHash {
    let mut hash = Sha256::new();
    hash.update(b"chessrust/review-path/v1");
    for (uci, node) in entries {
        hash.update([u8::from(node.is_some()), uci.len() as u8]);
        hash.update(node.map_or(0, |id| id.0).to_be_bytes());
        hash.update(uci.as_bytes());
    }
    hash.finalize().into()
}

pub const PUZZLE_POLICY_VERSION: u16 = 1;

pub fn puzzle_identity(goal: PuzzleGoal, context: RecordHash) -> RecordHash {
    let mut hash = Sha256::new();
    hash.update(b"chessrust/puzzle");
    hash.update(PUZZLE_POLICY_VERSION.to_be_bytes());
    hash.update(match goal {
        PuzzleGoal::Checkmate { within_plies } => [0, within_plies],
        PuzzleGoal::ImproveExpectedScore => [1, 0],
    });
    hash.update(context);
    hash.finalize().into()
}

pub fn puzzle_context(
    position: &Position,
    reversible: &std::collections::VecDeque<String>,
) -> RecordHash {
    let mut context = Sha256::new();
    context.update([u8::from(position.variant() == Variant::Chess960)]);
    context.update(position.halfmove_clock().to_be_bytes());
    let root = position.repetition_fen();
    for fen in reversible.iter().chain(std::iter::once(&root)) {
        context.update((fen.len() as u64).to_be_bytes());
        context.update(fen.as_bytes());
    }
    context.finalize().into()
}

pub fn advance_context(
    reversible: &mut std::collections::VecDeque<String>,
    previous: &Position,
    next: &Position,
) {
    let keep = next.halfmove_clock().min(150) as usize;
    if keep == 0 {
        reversible.clear();
    } else {
        while reversible.len() >= keep {
            reversible.pop_front();
        }
        reversible.push_back(previous.repetition_fen());
    }
}

impl Checkpoint {
    pub fn validates(&self, game: &crate::RecordedGame, path: &[(&str, Option<NodeId>)]) -> bool {
        // On a delayed poll the measured wall charge can exceed the deadline.
        // Preserve that charge so resumed Review exhausts the same budget.
        const MAX_SAFE_DURATION: u64 = (1 << 53) - 1;
        let key = &self.key;
        if key.game_id != game.id()
            || key.game_hash != game.hash()
            || key.path_hash != path_identity(path.iter().copied())
            || self.total != path.len()
            || self.start_side != game.initial_position().side_to_move()
            || self.reports.len() > self.total
            || self.puzzles.len() > self.reports.len()
            || key.limits != key.profile.limits()
            || self.interrupted_nodes > key.limits.nodes
            || self.interrupted_ms > MAX_SAFE_DURATION
            || (self.reports.len() == self.total
                && (self.interrupted_nodes != 0 || self.interrupted_ms != 0))
            || [
                key.policy_version,
                key.model_version,
                key.classifier_version,
                key.confidence_version,
                key.accuracy_version,
            ]
            .contains(&0)
            || [
                Some(key.versions.engine.as_str()),
                Some(key.versions.evaluator.as_str()),
                key.versions.book.as_deref(),
                key.versions.network.as_deref(),
            ]
            .into_iter()
            .flatten()
            .any(|version| version.is_empty() || version.len() > 128)
        {
            return false;
        }

        let mut position = game.initial_position().clone();
        let mut reversible = std::collections::VecDeque::new();
        let mut puzzles = self.puzzles.iter().peekable();
        for (index, (uci, node)) in path.iter().enumerate() {
            let Ok(played) = position.parse_uci(uci) else {
                return false;
            };
            if let Some(report) = self.reports.get(index) {
                if report.ply != index + 1
                    || report.node != *node
                    || report.mover != position.side_to_move()
                    || report.played_move != played
                    || report.total_nodes > key.limits.nodes
                    || report.total_wall_ms > MAX_SAFE_DURATION
                    || report.evidence_depth > key.limits.depth
                    || matches!(report.assessment, Assessment::Confident { loss, .. } if !(0.0..=1.0).contains(&loss))
                    || [report.best.as_ref(), report.played.as_ref()]
                        .into_iter()
                        .flatten()
                        .any(|line| !line.validates(&position))
                    || [report.initial_search, report.verification]
                        .into_iter()
                        .flatten()
                        .any(|search| {
                            search.depth > key.limits.depth
                                || search.nodes > report.total_nodes
                                || search.wall_ms > report.total_wall_ms
                                || search.memory_bytes > key.limits.memory_bytes
                        })
                {
                    return false;
                }
                if let Some(puzzle) = puzzles.peek()
                    && puzzle
                        .provenance
                        .first()
                        .is_some_and(|source| source.ply == report.ply)
                {
                    let [source] = puzzle.provenance.as_slice() else {
                        return false;
                    };
                    if !matches!(
                        report.class(),
                        Some(MoveClass::Mistake | MoveClass::Blunder)
                    ) || source.job != *key
                        || source.game != game.id()
                        || source.played != played
                        || source.root_fen != position.to_string()
                        || puzzle.variant != position.variant()
                        || puzzle.mover != report.mover
                        || report.best.as_ref() != Some(&source.best)
                        || puzzle.id
                            != puzzle_identity(puzzle.goal, puzzle_context(&position, &reversible))
                        || PuzzleChallenge::new(
                            puzzle.id,
                            position.clone(),
                            source.solutions.clone(),
                        )
                        .is_err()
                    {
                        return false;
                    }
                    puzzles.next();
                }
            }
            let Ok(next) = position.after(played) else {
                return false;
            };
            advance_context(&mut reversible, &position, &next);
            position = next;
        }
        puzzles.next().is_none()
    }
}

impl LineEvidence {
    fn validates(&self, position: &Position) -> bool {
        if self.pv.is_empty() || self.pv.len() > 256 {
            return false;
        }
        let white = match self.mover_score {
            Eval::Cp(cp) if !(-32_000..=32_000).contains(&cp) => return false,
            Eval::Cp(cp) if position.side_to_move() == Color::Black => Eval::Cp(-cp),
            score => score,
        };
        self.white_score == white
            && self
                .pv
                .iter()
                .try_fold(position.clone(), |p, &mv| p.after(mv))
                .is_ok()
    }
}
/// One bounded slice of a post-game review, carried separately from live search frames.
pub mod browser_job {
    use super::{Checkpoint, Profile};
    use crate::GameRecordDto;
    use serde::{Deserialize, Serialize};

    pub const PREFIX: &str = "post-game-review/1:";
    pub const MAX_BYTES: usize = 16 * 1024 * 1024;

    #[derive(Serialize, Deserialize)]
    #[serde(deny_unknown_fields)]
    pub struct Request {
        pub sequence: u64,
        pub game: GameRecordDto,
        pub profile: Profile,
        pub checkpoint: Option<Checkpoint>,
    }

    #[derive(Serialize, Deserialize)]
    #[serde(deny_unknown_fields)]
    pub struct Reply {
        pub sequence: u64,
        pub checkpoint: Option<Checkpoint>,
    }

    pub fn encode(value: &impl Serialize) -> Option<String> {
        let mut frame = PREFIX.as_bytes().to_vec();
        serde_json::to_writer(&mut frame, value).ok()?;
        (frame.len() <= MAX_BYTES)
            .then(|| String::from_utf8(frame).ok())
            .flatten()
    }

    pub fn decode<T: serde::de::DeserializeOwned>(value: &str) -> Option<T> {
        if value.len() > MAX_BYTES {
            return None;
        }
        serde_json::from_str(value.strip_prefix(PREFIX)?).ok()
    }
}
