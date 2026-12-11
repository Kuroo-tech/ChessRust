//! Offline review on the canonical engine. Run one step at a time on a worker or
//! blocking executor so the caller can give Play priority between positions.

mod model;
mod puzzle;

use std::{collections::VecDeque, fmt};

use chess_core::review_data::{self, Versions};
pub use chess_core::review_data::{
    Assessment, Limits, LineEvidence, MateEvidence, MoveClass, PlyReport, Profile, Puzzle,
    PuzzleGoal, PuzzleSource, ReviewJobKey, SearchWork, Uncertainty,
};

use chess_core::{
    AnalysisTree, Color, MonotonicMs, Move, NodeId, Position, PositionError, RecordedGame,
    TreeError,
};

pub use model::{
    ACCURACY_VERSION, CLASSIFIER_VERSION, CONFIDENCE_VERSION, Coverage, WIN_MODEL_VERSION,
    expected_score_v1,
};
pub use puzzle::{PUZZLE_POLICY_VERSION, PuzzleCollection};

use crate::search::{ReviewSearch, prove_review_mate, search_review};
use crate::{
    Eval, Evaluator, ScoreBound, SearchBudget, SearchError, SearchHistory, SearchLine,
    SearchSignal, SearchStatus,
};
use model::{accuracy, classify, expected_score, near_boundary};

const REVIEW_POLICY_VERSION: u16 = 1;
const EQUIVALENCE: f64 = 0.01;
fn comparison_depth(profile: Profile) -> u8 {
    match profile {
        Profile::Quick => 2,
        Profile::Standard => 3,
        Profile::Deep => 4,
    }
}

fn portable_versions() -> Versions {
    let versions = Evaluator::default().versions();
    Versions {
        engine: versions.engine.into(),
        evaluator: versions.evaluator.into(),
        book: versions.book.map(str::to_owned),
        network: versions.network.map(str::to_owned),
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Capabilities {
    pub great_disabled_reason: &'static str,
    pub brilliant_disabled_reason: &'static str,
    pub wdl_v2_disabled_reason: &'static str,
    pub syzygy_disabled_reason: &'static str,
}

pub const CAPABILITIES: Capabilities = Capabilities {
    great_disabled_reason: "No qualified independent deeper comparison for the only-best gap",
    brilliant_disabled_reason: "No qualified sacrifice and compensation verifier",
    wdl_v2_disabled_reason: "No independently qualified grouped outcome calibration",
    syzygy_disabled_reason: "No compatible licensed local tablebase has been qualified",
};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
struct Charge {
    nodes: u64,
    wall_ms: u64,
}

#[derive(Clone, Debug)]
pub struct Checkpoint {
    key: ReviewJobKey,
    total: usize,
    start_side: Color,
    reports: Vec<PlyReport>,
    puzzles: Vec<Puzzle>,
    interrupted: Charge,
}

impl Checkpoint {
    pub fn to_portable(&self) -> review_data::Checkpoint {
        review_data::Checkpoint {
            key: self.key.clone(),
            total: self.total,
            start_side: self.start_side,
            reports: self.reports.clone(),
            puzzles: self.puzzles.clone(),
            interrupted_nodes: self.interrupted.nodes,
            interrupted_ms: self.interrupted.wall_ms,
        }
    }

    pub fn from_portable(data: review_data::Checkpoint) -> Result<Self, ReviewError> {
        if data.reports.len() > data.total || data.total > chess_core::MAX_GAME_NODES {
            return Err(ReviewError::CheckpointMismatch);
        }
        Ok(Self {
            key: data.key,
            total: data.total,
            start_side: data.start_side,
            reports: data.reports,
            puzzles: data.puzzles,
            interrupted: Charge {
                nodes: data.interrupted_nodes,
                wall_ms: data.interrupted_ms,
            },
        })
    }

    pub fn key(&self) -> &ReviewJobKey {
        &self.key
    }

    pub fn reports(&self) -> &[PlyReport] {
        &self.reports
    }

    pub fn puzzles(&self) -> &[Puzzle] {
        &self.puzzles
    }

    pub fn progress(&self) -> (usize, usize) {
        (self.reports.len(), self.total)
    }

    pub fn coverage(&self, side: Color) -> Coverage {
        let mut loss_sum = 0.0;
        let mut classified = 0;
        let mut eligible = 0;
        for report in self.reports.iter().filter(|report| report.mover == side) {
            eligible += 1;
            if let Assessment::Confident { loss, .. } = report.assessment {
                classified += 1;
                loss_sum += loss;
            }
        }
        let remaining = self.total - self.reports.len();
        let next_mover = if self.reports.len().is_multiple_of(2) {
            self.first_mover()
        } else {
            !self.first_mover()
        };
        eligible += remaining / 2 + usize::from(side == next_mover && !remaining.is_multiple_of(2));
        accuracy(loss_sum, classified, eligible)
    }

    fn first_mover(&self) -> Color {
        self.reports
            .first()
            .map_or(self.start_side, |report| report.mover)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReviewError {
    CheckpointMismatch,
    WrongTree,
    Tree(TreeError),
    Position(PositionError),
    Search(SearchError),
    TerminalPath,
}

impl fmt::Display for ReviewError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "review operation failed ({self:?})")
    }
}

impl std::error::Error for ReviewError {}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Step {
    Advanced,
    Cancelled,
    Complete,
}

struct PathMove {
    mv: Move,
    node: Option<NodeId>,
}

pub struct ReviewJob {
    checkpoint: Checkpoint,
    moves: Vec<PathMove>,
    position: Position,
    history: SearchHistory,
    reversible: VecDeque<String>,
}

impl ReviewJob {
    pub fn mainline(
        record: &RecordedGame,
        profile: Profile,
        checkpoint: Option<Checkpoint>,
    ) -> Result<Self, ReviewError> {
        Self::start(
            record,
            profile,
            record
                .dto()
                .moves
                .iter()
                .map(|item| (item.uci.as_str(), None)),
            checkpoint,
        )
    }

    pub fn variation(
        record: &RecordedGame,
        tree: &AnalysisTree,
        target: NodeId,
        profile: Profile,
        checkpoint: Option<Checkpoint>,
    ) -> Result<Self, ReviewError> {
        if !tree.belongs_to(record) {
            return Err(ReviewError::WrongTree);
        }
        let path = tree.path_to(target).map_err(ReviewError::Tree)?;
        let nodes = path
            .into_iter()
            .skip(1)
            .map(|id| {
                let uci = tree
                    .node(id)
                    .map_err(ReviewError::Tree)?
                    .dto()
                    .uci
                    .as_deref()
                    .ok_or(ReviewError::Tree(TreeError::InvalidLink))?;
                Ok((uci, Some(id)))
            })
            .collect::<Result<Vec<_>, _>>()?;
        Self::start(record, profile, nodes, checkpoint)
    }

    fn start<'a>(
        record: &RecordedGame,
        profile: Profile,
        input: impl IntoIterator<Item = (&'a str, Option<NodeId>)>,
        checkpoint: Option<Checkpoint>,
    ) -> Result<Self, ReviewError> {
        let mut position = record.initial_position().clone();
        let initial = position.clone();
        let mut moves = Vec::new();
        let path = input.into_iter().collect::<Vec<_>>();
        let mut replay = SearchHistory::new(&position);
        for &(uci, node) in &path {
            if replay.is_terminal() {
                return Err(ReviewError::TerminalPath);
            }
            let mv = position.parse_uci(uci).map_err(ReviewError::Position)?;
            position = position.after(mv).map_err(ReviewError::Position)?;
            replay.play(mv).map_err(ReviewError::Position)?;
            moves.push(PathMove { mv, node });
        }
        let key = ReviewJobKey {
            game_id: record.id(),
            game_hash: record.hash(),
            path_hash: review_data::path_identity(path.iter().copied()),
            versions: portable_versions(),
            profile,
            limits: profile.limits(),
            policy_version: REVIEW_POLICY_VERSION,
            model_version: WIN_MODEL_VERSION,
            classifier_version: CLASSIFIER_VERSION,
            confidence_version: CONFIDENCE_VERSION,
            accuracy_version: ACCURACY_VERSION,
        };
        let checkpoint = match checkpoint {
            Some(saved) if saved.key == key && saved.to_portable().validates(record, &path) => {
                saved
            }
            Some(_) => return Err(ReviewError::CheckpointMismatch),
            None => Checkpoint {
                key,
                total: moves.len(),
                start_side: initial.side_to_move(),
                reports: Vec::new(),
                puzzles: Vec::new(),
                interrupted: Charge::default(),
            },
        };
        let mut job = Self {
            checkpoint,
            moves,
            history: SearchHistory::new(&initial),
            position: initial,
            reversible: VecDeque::new(),
        };
        for index in 0..job.checkpoint.reports.len() {
            job.advance(job.moves[index].mv)?;
        }
        Ok(job)
    }

    pub fn checkpoint(&self) -> &Checkpoint {
        &self.checkpoint
    }

    pub fn into_checkpoint(self) -> Checkpoint {
        self.checkpoint
    }

    pub fn step(&mut self, mut sample: impl FnMut() -> SearchSignal) -> Result<Step, ReviewError> {
        let index = self.checkpoint.reports.len();
        let Some(entry) = self.moves.get(index) else {
            return Ok(Step::Complete);
        };
        let initial = sample();
        if initial.cancelled {
            return Ok(Step::Cancelled);
        }
        let mut budget = PositionBudget::new(
            self.checkpoint.key.limits,
            self.checkpoint.interrupted,
            initial.now,
            &mut sample,
        );
        let (mut report, candidates) = self.compare(entry, &mut budget)?;
        let puzzle = self.puzzle(&report, candidates, &mut budget);
        budget.poll();
        if budget.cancelled {
            self.checkpoint.interrupted = budget.charge();
            return Ok(Step::Cancelled);
        }
        let charge = budget.charge();
        report.total_nodes = charge.nodes;
        report.total_wall_ms = charge.wall_ms;
        let puzzle = if budget.clock_invalid || budget.last.0 >= budget.deadline.0 {
            report.assessment = Assessment::Unknown(Uncertainty::Budget);
            None
        } else {
            puzzle
        };
        self.advance(report.played_move)?;
        self.checkpoint.reports.push(report);
        self.checkpoint.puzzles.extend(puzzle);
        self.checkpoint.interrupted = Charge::default();
        Ok(Step::Advanced)
    }

    fn advance(&mut self, mv: Move) -> Result<(), ReviewError> {
        let next = self.position.after(mv).map_err(ReviewError::Position)?;
        self.history.play(mv).map_err(ReviewError::Position)?;
        review_data::advance_context(&mut self.reversible, &self.position, &next);
        self.position = next;
        Ok(())
    }

    fn compare(
        &self,
        entry: &PathMove,
        budget: &mut PositionBudget<'_, impl FnMut() -> SearchSignal>,
    ) -> Result<(PlyReport, Vec<(Move, Eval)>), ReviewError> {
        let depth = comparison_depth(self.checkpoint.key.profile);
        let discovery_limit = budget.limits.nodes * 3 / 5;
        let mut report = PlyReport {
            ply: self.checkpoint.reports.len() + 1,
            node: entry.node,
            mover: self.position.side_to_move(),
            played_move: entry.mv,
            best: None,
            played: None,
            initial_search: None,
            verification: None,
            verification_root_moves: None,
            evidence_depth: 0,
            total_nodes: 0,
            total_wall_ms: 0,
            outside_multi_pv: false,
            assessment: Assessment::Unknown(Uncertainty::Budget),
        };
        if budget.last.0 >= budget.deadline.0 || budget.nodes >= discovery_limit {
            return Ok((report, Vec::new()));
        }
        let mut measured = budget.run(&self.history, entry.mv, &[], discovery_limit, depth)?;
        report.initial_search = Some(search_work(&measured));
        let mut assessment = self.assess(&mut report, &measured, budget);
        let exact_best = measured.result.best_move == Some(entry.mv);
        let has_mate = report
            .best
            .as_ref()
            .is_some_and(|line| line.mate == MateEvidence::Verified);
        if let Assessment::Confident { loss, class } = assessment
            && ((!exact_best && near_boundary(loss)) || has_mate)
        {
            assessment = Assessment::Unknown(Uncertainty::Boundary);
            // Puzzle-capable comparisons must keep every legal solution in scope.
            let mut roots = Vec::new();
            if !has_mate && loss < 0.07 {
                roots.extend(
                    measured
                        .result
                        .lines
                        .iter()
                        .filter_map(|line| line.pv.first().copied()),
                );
                if !roots.contains(&entry.mv) {
                    roots.push(entry.mv);
                }
                report.verification_root_moves = Some(roots.len());
            }
            let deeper = budget.run(
                &self.history,
                entry.mv,
                &roots,
                budget.limits.nodes,
                depth + 1,
            )?;
            report.verification = Some(search_work(&deeper));
            if deeper.result.status == SearchStatus::Complete {
                let verified = self.assess(&mut report, &deeper, budget);
                if matches!(verified, Assessment::Confident { class: new_class, .. } if class == new_class)
                    && mate_consistent(&measured, &deeper)
                {
                    assessment = verified;
                }
                measured = deeper;
            }
        }
        report.assessment = assessment;
        Ok((report, measured.candidates))
    }

    fn line(
        &self,
        search_line: &SearchLine,
        budget: &mut PositionBudget<'_, impl FnMut() -> SearchSignal>,
    ) -> LineEvidence {
        let mate = budget.mate_evidence(
            &self.history,
            search_line.eval,
            search_line.pv.first().copied(),
        );
        let mover_score = search_line.eval;
        let white_score = match mover_score {
            Eval::Cp(cp) if self.position.side_to_move() == Color::Black => Eval::Cp(-cp),
            other => other,
        };
        LineEvidence {
            mover_score,
            white_score,
            bound: search_line.bound,
            mate,
            pv: search_line.pv.clone(),
        }
    }

    fn assess(
        &self,
        report: &mut PlyReport,
        search: &ReviewSearch,
        budget: &mut PositionBudget<'_, impl FnMut() -> SearchSignal>,
    ) -> Assessment {
        report.evidence_depth = search.result.completed_depth;
        report.best = search
            .result
            .lines
            .first()
            .map(|line| self.line(line, budget));
        report.played = search.played.as_ref().map(|line| {
            if search.result.lines.first() == Some(line)
                && let Some(best) = &report.best
            {
                return best.clone();
            }
            self.line(line, budget)
        });
        if report.verification_root_moves.is_none() {
            report.outside_multi_pv = report.played.is_some()
                && !search
                    .result
                    .lines
                    .iter()
                    .any(|line| line.pv.first() == Some(&report.played_move));
        }
        if search.result.status != SearchStatus::Complete || search.result.completed_depth == 0 {
            return Assessment::Unknown(Uncertainty::IncompleteSearch);
        }
        if search.result.draw_claim.is_some() {
            return Assessment::Unknown(Uncertainty::DrawClaim);
        }
        let (Some(best), Some(played)) = (&report.best, &report.played) else {
            return Assessment::Unknown(Uncertainty::IncompleteSearch);
        };
        let (Some(best_w), Some(played_w)) = (
            expected_score_v1(best, report.mover),
            expected_score_v1(played, report.mover),
        ) else {
            return Assessment::Unknown(Uncertainty::UnverifiedMate);
        };
        if played_w > best_w {
            return Assessment::Unknown(Uncertainty::ConflictingEvidence);
        }
        let loss = best_w - played_w;
        Assessment::Confident {
            class: classify(loss, best.pv.first() == Some(&report.played_move)),
            loss,
        }
    }

    fn puzzle(
        &self,
        report: &PlyReport,
        candidates: Vec<(Move, Eval)>,
        budget: &mut PositionBudget<'_, impl FnMut() -> SearchSignal>,
    ) -> Option<Puzzle> {
        if !matches!(
            report.class(),
            Some(MoveClass::Mistake | MoveClass::Blunder)
        ) {
            return None;
        }
        let best = report.best.as_ref()?;
        let best_w = expected_score_v1(best, report.mover)?;
        let goal = match best.mover_score {
            Eval::Mate { plies, .. } if best_w == 1.0 => PuzzleGoal::Checkmate {
                within_plies: plies,
            },
            _ => PuzzleGoal::ImproveExpectedScore,
        };
        let solutions = candidates
            .into_iter()
            .filter_map(|(mv, eval)| {
                let mate = match goal {
                    PuzzleGoal::Checkmate { within_plies } => {
                        if !matches!(eval, Eval::Mate { side, plies } if side == report.mover && plies <= within_plies) {
                            return None;
                        }
                        if best.pv.first() == Some(&mv) {
                            best.mate
                        } else {
                            budget.mate_evidence(&self.history, eval, Some(mv))
                        }
                    }
                    PuzzleGoal::ImproveExpectedScore => MateEvidence::None,
                };
                let w = expected_score(eval, ScoreBound::Exact, mate, report.mover)?;
                (best_w - w <= EQUIVALENCE && w <= best_w).then_some(mv)
            })
            .collect();
        let context = review_data::puzzle_context(&self.position, &self.reversible);
        puzzle::extract(
            &self.checkpoint.key,
            report,
            self.position.variant(),
            self.position.to_string(),
            context,
            goal,
            solutions,
        )
    }
}

struct PositionBudget<'a, F> {
    limits: Limits,
    nodes: u64,
    started: MonotonicMs,
    last: MonotonicMs,
    deadline: MonotonicMs,
    prior_ms: u64,
    cancelled: bool,
    clock_invalid: bool,
    sample: &'a mut F,
}

impl<'a, F: FnMut() -> SearchSignal> PositionBudget<'a, F> {
    fn new(limits: Limits, prior: Charge, started: MonotonicMs, sample: &'a mut F) -> Self {
        Self {
            limits,
            nodes: prior.nodes,
            started,
            last: started,
            deadline: MonotonicMs(
                started
                    .0
                    .saturating_add(limits.wall_ms.saturating_sub(prior.wall_ms)),
            ),
            prior_ms: prior.wall_ms,
            cancelled: false,
            clock_invalid: false,
            sample,
        }
    }

    fn poll(&mut self) -> SearchSignal {
        let signal = (self.sample)();
        self.clock_invalid |= signal.now.0 < self.last.0;
        self.last = MonotonicMs(self.last.0.max(signal.now.0));
        self.cancelled |= signal.cancelled;
        signal
    }

    fn charge(&self) -> Charge {
        Charge {
            nodes: self.nodes,
            wall_ms: self.prior_ms.saturating_add(self.last.0 - self.started.0),
        }
    }

    fn run(
        &mut self,
        history: &SearchHistory,
        played: Move,
        restricted: &[Move],
        node_limit: u64,
        depth: u8,
    ) -> Result<ReviewSearch, ReviewError> {
        let result = search_review(
            history,
            SearchBudget {
                max_nodes: node_limit.saturating_sub(self.nodes),
                max_depth: depth.min(self.limits.depth),
                deadline_ms: Some(self.deadline),
                multi_pv: 5,
                max_memory_bytes: self.limits.memory_bytes,
                thread_cap: 1,
            },
            played,
            restricted,
            || self.poll(),
        )
        .map_err(ReviewError::Search)?;
        self.nodes += result.result.nodes;
        Ok(result)
    }

    fn mate_evidence(
        &mut self,
        history: &SearchHistory,
        eval: Eval,
        first: Option<Move>,
    ) -> MateEvidence {
        let Eval::Mate { side, plies } = eval else {
            return MateEvidence::None;
        };
        let stop = self.nodes.saturating_add(2_000).min(self.limits.nodes);
        if first.is_some_and(|mv| {
            prove_review_mate(history, mv, side, plies, || {
                self.poll();
                if self.cancelled
                    || self.clock_invalid
                    || self.last.0 >= self.deadline.0
                    || self.nodes >= stop
                {
                    return false;
                }
                self.nodes += 1;
                true
            })
        }) {
            MateEvidence::Verified
        } else {
            MateEvidence::EngineReported
        }
    }
}

fn search_work(search: &ReviewSearch) -> SearchWork {
    let result = &search.result;
    SearchWork {
        depth: result.completed_depth,
        nodes: result.nodes,
        wall_ms: result.elapsed_ms,
        memory_bytes: result.memory_bytes,
        status: result.status,
    }
}

fn mate_consistent(first: &ReviewSearch, second: &ReviewSearch) -> bool {
    let mate_side = |line: Option<&SearchLine>| match line.map(|e| e.eval) {
        Some(Eval::Mate { side, .. }) => Some(side),
        _ => None,
    };
    mate_side(first.result.lines.first()) == mate_side(second.result.lines.first())
        && mate_side(first.played.as_ref()) == mate_side(second.played.as_ref())
}
