//! Single-worker scalar search used by any caller supplying a position, history and clock.

mod tt;

use std::cmp::Reverse;
use std::collections::VecDeque;

use chess_core::{
    ChessGame, Color, CompactMove, DrawClaim, GameResult, GameStatus, MonotonicMs, Move, Outcome,
    Position, PositionError, SearchPosition, TerminationReason,
};

use crate::eval::{Evaluator, piece_value};
use tt::{Entry, Key, Table};

pub const SCALAR_ENGINE_VERSION: &str = chess_core::worker::ENGINE_VERSION;
pub const MAX_SEARCH_PLY: u8 = 128;
pub const MAX_MULTI_PV: u8 = 5;
pub const MIN_SEARCH_MEMORY_BYTES: usize = 1 << 20;
const MAX_MEMORY_BYTES: usize = 128 << 20;
const MAX_TT_BYTES: usize = 16 << 20;
const MATE: i32 = 32_000;
const MATE_THRESHOLD: i32 = MATE - MAX_SEARCH_PLY as i32;
const INF: i32 = MATE + 1;
// At most sixteen pieces, each with at most 27 destinations (or twelve promotion moves).
const MOVE_CAPACITY: usize = 16 * 27;
const HISTORY_SEED: u64 = 0x8647_8c32_118a_d5b9;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Eval {
    /// Centipawns relative to the root side to move.
    Cp(i32),
    /// Absolute mating side and distance in plies from the root.
    Mate { side: Color, plies: u8 },
}

impl Eval {
    pub fn centipawns_for(self, root_side: Color, perspective: Color) -> Option<i32> {
        match self {
            Self::Cp(cp) if root_side == perspective => Some(cp),
            Self::Cp(cp) => Some(-cp),
            Self::Mate { .. } => None,
        }
    }

    fn from_score(score: i32, side: Color) -> Self {
        if score.abs() >= MATE_THRESHOLD {
            Self::Mate {
                side: if score > 0 { side } else { !side },
                plies: (MATE - score.abs()) as u8,
            }
        } else {
            Self::Cp(score)
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ScoreBound {
    Exact,
    Lower,
    Upper,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SearchLine {
    pub eval: Eval,
    pub bound: ScoreBound,
    pub pv: Vec<Move>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SearchBudget {
    pub max_nodes: u64,
    pub max_depth: u8,
    pub deadline_ms: Option<MonotonicMs>,
    pub multi_pv: u8,
    pub max_memory_bytes: usize,
    pub thread_cap: u8,
}

impl Default for SearchBudget {
    fn default() -> Self {
        Self {
            max_nodes: 20_000,
            max_depth: 5,
            deadline_ms: None,
            multi_pv: 1,
            max_memory_bytes: MIN_SEARCH_MEMORY_BYTES + MAX_TT_BYTES,
            thread_cap: 1,
        }
    }
}

/// The adapter supplies the absolute monotonic clock and current cancellation state.
/// For native async use, sample a shared atomic flag from the blocking executor.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SearchSignal {
    pub now: MonotonicMs,
    pub cancelled: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StopReason {
    Nodes,
    Depth,
    Deadline,
    Ply,
    ClockRegressed,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SearchStatus {
    Complete,
    Partial(StopReason),
    Cancelled,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SearchError {
    InvalidBudget,
    Allocation,
    Position(PositionError),
}

impl std::fmt::Display for SearchError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidBudget => f.write_str("invalid scalar search budget"),
            Self::Allocation => f.write_str("could not allocate scalar search workspace"),
            Self::Position(error) => write!(f, "search position: {error}"),
        }
    }
}

impl std::error::Error for SearchError {}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RuntimeProfile {
    NativeScalar,
    CompatScalar,
}

/// Include this complete tuple in a shared Review cache key alongside position,
/// history and budget. Exact equality is required even when the model is absent.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct SearchVersions {
    pub engine: &'static str,
    pub evaluator: &'static str,
    pub book: Option<&'static str>,
    pub network: Option<&'static str>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SearchClaim {
    pub claim: DrawClaim,
    pub proposed: Option<Move>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SearchResult {
    /// Legal fallback or best move from the last fully completed iteration.
    pub best_move: Option<Move>,
    /// Optional legal claim preferred to a losing best line. The caller owns the action.
    pub draw_claim: Option<SearchClaim>,
    pub terminal: Option<Outcome>,
    pub terminal_eval: Option<Eval>,
    pub root_side: Color,
    pub lines: Vec<SearchLine>,
    pub completed_depth: u8,
    pub nodes: u64,
    pub elapsed_ms: u64,
    pub memory_bytes: usize,
    pub tt_bytes: usize,
    pub tt_hits: u64,
    pub tt_cutoffs: u64,
    pub runtime_profile: RuntimeProfile,
    pub versions: SearchVersions,
    pub status: SearchStatus,
}

/// A validated board and its bounded reversible predecessors, oldest first.
/// A standalone FEN supplies no earlier occurrences. For recorded variations, play
/// each typed move in order. For live games, take the authoritative snapshot.
#[derive(Clone, Debug)]
pub struct SearchHistory {
    root: SearchPosition,
    previous: VecDeque<SearchPosition>,
    finalized: Option<Outcome>,
}

impl SearchHistory {
    pub fn new(position: &Position) -> Self {
        Self {
            root: position.into(),
            previous: VecDeque::new(),
            finalized: None,
        }
    }

    pub fn from_game(game: &ChessGame) -> Self {
        let root = SearchPosition::from(game.position());
        let mut previous: VecDeque<_> = game
            .previous_positions()
            .take(usize::from(root.halfmove_clock()))
            .map(SearchPosition::from)
            .collect();
        previous.make_contiguous().reverse();
        let finalized = match game.status() {
            GameStatus::Finished(outcome) => Some(outcome),
            _ => None,
        };
        Self {
            root,
            previous,
            finalized,
        }
    }

    pub fn play(&mut self, mv: Move) -> Result<(), PositionError> {
        if self.finalized.is_some() {
            return Err(PositionError::IllegalMove);
        }
        let child = self.root.play(mv)?;
        let bound = usize::from(child.halfmove_clock());
        if bound == 0 {
            self.previous.clear();
            self.root = child;
        } else {
            while self.previous.len() >= bound {
                self.previous.pop_front();
            }
            self.previous
                .push_back(std::mem::replace(&mut self.root, child));
        }
        Ok(())
    }

    fn occurrences(&self, position: &SearchPosition, mut path: Option<&Path<'_>>) -> u8 {
        let mut remaining = usize::from(position.halfmove_clock());
        let mut count = 1;
        while let Some(node) = path {
            if remaining == 0 {
                return count;
            }
            count += u8::from(position.same_for_repetition(node.position));
            remaining -= 1;
            path = node.parent;
        }
        count
            + self
                .previous
                .iter()
                .rev()
                .take(remaining)
                .filter(|old| position.same_for_repetition(old))
                .count() as u8
    }

    pub(crate) fn is_terminal(&self) -> bool {
        let path = self.root_path();
        self.finalized.is_some()
            || path
                .terminal(path.position.visit_legal_moves(|_| true))
                .is_some()
    }

    fn root_path(&self) -> Path<'_> {
        let prefix = self.previous.iter().fold(HISTORY_SEED, |digest, position| {
            fold_history(digest, position.repetition_hash())
        });
        Path {
            position: &self.root,
            parent: None,
            ply: 0,
            history: fold_history(prefix, self.root.repetition_hash()),
            repetitions: self.occurrences(&self.root, None),
        }
    }
}

struct Path<'a> {
    position: &'a SearchPosition,
    parent: Option<&'a Path<'a>>,
    ply: u8,
    history: u64,
    repetitions: u8,
}

impl<'a> Path<'a> {
    fn child(&'a self, position: &'a SearchPosition, history: &SearchHistory) -> Self {
        let prefix = if position.halfmove_clock() == 0 {
            HISTORY_SEED
        } else {
            self.history
        };
        Self {
            position,
            parent: Some(self),
            ply: self.ply + 1,
            history: fold_history(prefix, position.repetition_hash()),
            repetitions: history.occurrences(position, Some(self)),
        }
    }

    fn key(&self) -> Key {
        Key {
            position: self.position.repetition_hash(),
            history: self.history,
            halfmoves: self.position.halfmove_clock(),
        }
    }

    fn claim(&self) -> Option<DrawClaim> {
        self.position
            .halfmove_clock()
            .ge(&100)
            .then_some(DrawClaim::FiftyMove)
            .or_else(|| (self.repetitions >= 3).then_some(DrawClaim::ThreefoldRepetition))
    }

    fn proposed_claim(&self) -> Option<DrawClaim> {
        self.claim()
            .filter(|_| !self.position.in_check() || self.position.visit_legal_moves(|_| true))
    }

    fn terminal(&self, legal: bool) -> Option<Outcome> {
        self.position.terminal(legal, self.repetitions)
    }
}

fn fold_history(history: u64, position: u64) -> u64 {
    let mut value = history.rotate_left(17) ^ position;
    value = (value ^ (value >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    value = (value ^ (value >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    value ^ (value >> 31)
}

#[derive(Clone, Copy)]
struct Window {
    alpha: i32,
    beta: i32,
}

impl Window {
    const FULL: Self = Self {
        alpha: -INF,
        beta: INF,
    };

    fn opponent(self) -> Self {
        Self {
            alpha: -self.beta,
            beta: -self.alpha,
        }
    }

    fn bound(self, score: i32) -> ScoreBound {
        if score <= self.alpha {
            ScoreBound::Upper
        } else if score >= self.beta {
            ScoreBound::Lower
        } else {
            ScoreBound::Exact
        }
    }
}

#[derive(Clone, Copy)]
struct Variation {
    moves: [Option<CompactMove>; MAX_SEARCH_PLY as usize],
    len: usize,
}

impl Variation {
    const EMPTY: Self = Self {
        moves: [None; MAX_SEARCH_PLY as usize],
        len: 0,
    };

    fn prepend(&mut self, mv: CompactMove, tail: &Self) {
        self.len = 1 + tail.len;
        self.moves[0] = Some(mv);
        self.moves[1..self.len].copy_from_slice(&tail.moves[..tail.len]);
    }

    fn canonical(self, root: &SearchPosition) -> Result<Vec<Move>, SearchError> {
        let mut position = root.clone();
        let mut pv = Vec::new();
        pv.try_reserve_exact(self.len)
            .map_err(|_| SearchError::Allocation)?;
        for mv in self.moves[..self.len].iter().flatten().copied() {
            pv.push(position.canonical_move(mv).map_err(SearchError::Position)?);
            position = position.after(mv).map_err(SearchError::Position)?;
        }
        Ok(pv)
    }
}

#[derive(Clone, Copy)]
struct RootLine {
    score: i32,
    pv: Variation,
}

struct Iteration {
    lines: [RootLine; MAX_MULTI_PV as usize],
    len: usize,
    claim: Option<(DrawClaim, Option<CompactMove>)>,
}

impl Iteration {
    fn new(claim: Option<DrawClaim>) -> Self {
        Self {
            lines: [RootLine {
                score: -INF,
                pv: Variation::EMPTY,
            }; MAX_MULTI_PV as usize],
            len: 0,
            claim: claim.map(|claim| (claim, None)),
        }
    }

    fn add(&mut self, candidate: RootLine, max: usize) {
        let key = |line: &RootLine| (Reverse(line.score), line.pv.moves[0]);
        let index = self.lines[..self.len].partition_point(|line| key(line) < key(&candidate));
        if index < max {
            self.len = (self.len + 1).min(max);
            self.lines.copy_within(index..self.len - 1, index + 1);
            self.lines[index] = candidate;
        }
    }
}

#[derive(Clone, Copy, Default)]
struct OrderedMove {
    mv: Option<CompactMove>,
    priority: i16,
}

struct Frame {
    moves: [OrderedMove; MOVE_CAPACITY],
    pv: Variation,
}

impl Frame {
    fn new() -> Self {
        Self {
            moves: [OrderedMove::default(); MOVE_CAPACITY],
            pv: Variation::EMPTY,
        }
    }

    fn fill(
        &mut self,
        position: &SearchPosition,
        tt_move: Option<CompactMove>,
        include_quiet: bool,
    ) -> (usize, bool) {
        let mut count = 0;
        let mut legal = false;
        position.visit_legal_moves(|mv| {
            legal = true;
            let victim = position.captured_piece(mv);
            let promotion = mv.promotion();
            if include_quiet || victim.is_some() || promotion.is_some() {
                let priority = if Some(mv) == tt_move {
                    i16::MAX
                } else {
                    (victim.map_or(0, piece_value) + promotion.map_or(0, piece_value)) as i16
                };
                self.moves[count] = OrderedMove {
                    mv: Some(mv),
                    priority,
                };
                count += 1;
            }
            false
        });
        self.pv.len = 0;
        (count, legal)
    }

    fn order(&mut self, count: usize) {
        self.moves[..count].sort_unstable_by_key(|entry| (Reverse(entry.priority), entry.mv));
    }
}

enum Abort {
    Status(SearchStatus),
    Error(SearchError),
}

impl From<PositionError> for Abort {
    fn from(error: PositionError) -> Self {
        Self::Error(SearchError::Position(error))
    }
}

struct Search<'a, F> {
    budget: SearchBudget,
    evaluator: Evaluator,
    history: &'a SearchHistory,
    sample: F,
    initial: MonotonicMs,
    last: MonotonicMs,
    nodes: u64,
    age: u8,
    frames: Vec<Frame>,
    table: Table,
    tt_hits: u64,
    tt_cutoffs: u64,
}

impl<F: FnMut() -> SearchSignal> Search<'_, F> {
    fn check_signal(&mut self, signal: SearchSignal) -> Result<(), Abort> {
        if signal.now.0 < self.last.0 {
            return Err(Abort::Status(SearchStatus::Partial(
                StopReason::ClockRegressed,
            )));
        }
        self.last = signal.now;
        if signal.cancelled {
            return Err(Abort::Status(SearchStatus::Cancelled));
        }
        if self
            .budget
            .deadline_ms
            .is_some_and(|deadline| self.last.0 >= deadline.0)
        {
            return Err(Abort::Status(SearchStatus::Partial(StopReason::Deadline)));
        }
        Ok(())
    }

    fn poll(&mut self) -> Result<(), Abort> {
        let signal = (self.sample)();
        self.check_signal(signal)
    }

    fn enter(&mut self) -> Result<(), Abort> {
        self.poll()?;
        if self.nodes == self.budget.max_nodes {
            return Err(Abort::Status(SearchStatus::Partial(StopReason::Nodes)));
        }
        self.nodes += 1;
        Ok(())
    }

    fn root_iteration(
        &mut self,
        path: &Path<'_>,
        depth: u8,
        count: usize,
        mut review: Option<&mut ReviewRoot>,
    ) -> Result<Iteration, Abort> {
        self.enter()?;
        self.age = depth;
        let mut iteration = Iteration::new(path.claim());
        for index in 0..count {
            let Some(mv) = self.frames[0].moves[index].mv else {
                continue;
            };
            if review.as_ref().is_some_and(|review| {
                !review.restricted.is_empty() && !review.restricted.contains(&mv)
            }) {
                continue;
            }
            let position = path.position.after(mv)?;
            let child = path.child(&position, self.history);
            let score = -self.visit(&child, depth - 1, Window::FULL)?;
            self.poll()?;
            let mut pv = Variation::EMPTY;
            pv.prepend(mv, &self.frames[1].pv);
            if let Some(review) = review.as_deref_mut() {
                review
                    .pending
                    .push((mv, Eval::from_score(score, path.position.side_to_move())));
                if mv == review.played {
                    review.pending_played = Some(RootLine { score, pv });
                }
            }
            iteration.add(RootLine { score, pv }, usize::from(self.budget.multi_pv));
            if iteration.claim.is_none()
                && let Some(claim) = child.proposed_claim()
            {
                iteration.claim = Some((claim, Some(mv)));
            }
        }
        Ok(iteration)
    }

    fn visit(&mut self, path: &Path<'_>, depth: u8, original: Window) -> Result<i32, Abort> {
        self.enter()?;
        let position = path.position;
        let ply = usize::from(path.ply);
        let in_check = position.in_check();
        let qsearch = depth == 0;
        // A third occurrence after a proposed move needs at least eight reversible plies.
        let quiet_claims = qsearch && position.halfmove_clock() >= 7 && path.claim().is_none();
        let key = path.key();
        let entry = if qsearch { None } else { self.table.get(key) };
        let tt_move = entry.and_then(|item| item.best);
        let (count, legal) =
            self.frames[ply].fill(position, tt_move, !qsearch || in_check || quiet_claims);
        if let Some(outcome) = path.terminal(legal) {
            return Ok(if outcome.reason == TerminationReason::Checkmate {
                -MATE + i32::from(path.ply)
            } else {
                0
            });
        }
        if path.ply == MAX_SEARCH_PLY {
            return Err(Abort::Status(SearchStatus::Partial(StopReason::Ply)));
        }
        if let Some(entry) = entry {
            self.tt_hits += 1;
            let score = entry.score(path.ply);
            // Preserve a searched PV for any score inside the requested window.
            let proves_cutoff = (entry.bound != ScoreBound::Lower && score <= original.alpha)
                || (entry.bound != ScoreBound::Upper && score >= original.beta);
            if entry.depth == depth && proves_cutoff {
                self.tt_cutoffs += 1;
                return Ok(score);
            }
        }

        let mut window = original;
        let mut best = if path.claim().is_some() { 0 } else { -INF };
        if qsearch && !in_check {
            best = best.max(self.evaluator.centipawns(position));
        }
        if best >= window.beta {
            if !qsearch {
                self.table.store(Entry::new(
                    key,
                    None,
                    ScoreBound::Lower,
                    depth,
                    self.age,
                    best,
                    path.ply,
                ));
            }
            return Ok(best);
        }
        window.alpha = window.alpha.max(best);
        self.frames[ply].order(count);
        let mut best_move = None;
        for index in 0..count {
            let Some(mv) = self.frames[ply].moves[index].mv else {
                continue;
            };
            let child_position = position.after(mv)?;
            let child = path.child(&child_position, self.history);
            if best < 0 && child.proposed_claim().is_some() {
                best = 0;
                best_move = None;
                self.frames[ply].pv.len = 0;
                window.alpha = window.alpha.max(best);
                if best >= window.beta {
                    break;
                }
            }
            if qsearch
                && !in_check
                && mv.promotion().is_none()
                && position.captured_piece(mv).is_none()
            {
                continue;
            }
            let score = -self.visit(&child, depth.saturating_sub(1), window.opponent())?;
            if score > best {
                best = score;
                best_move = Some(mv);
                let (current, next) = self.frames.split_at_mut(ply + 1);
                current[ply].pv.prepend(mv, &next[0].pv);
                if best >= window.beta {
                    break;
                }
                window.alpha = window.alpha.max(best);
            }
        }
        if !qsearch {
            self.table.store(Entry::new(
                key,
                best_move,
                original.bound(best),
                depth,
                self.age,
                best,
                path.ply,
            ));
        }
        Ok(best)
    }
}

/// Run one synchronous search with a total node/depth/deadline/memory budget.
/// Call from a worker or blocking executor. The engine never starts threads or reads a clock.
pub fn search(
    history: &SearchHistory,
    budget: SearchBudget,
    sample: impl FnMut() -> SearchSignal,
) -> Result<SearchResult, SearchError> {
    Evaluator::default().search(history, budget, sample)
}

impl Evaluator {
    pub fn versions(self) -> SearchVersions {
        SearchVersions {
            engine: SCALAR_ENGINE_VERSION,
            evaluator: self.version(),
            book: None,
            network: None,
        }
    }

    pub fn search(
        self,
        history: &SearchHistory,
        budget: SearchBudget,
        sample: impl FnMut() -> SearchSignal,
    ) -> Result<SearchResult, SearchError> {
        run_search(self, history, budget, sample, |_, _| {}, None)
    }
}

pub(crate) fn search_observed(
    history: &SearchHistory,
    budget: SearchBudget,
    sample: impl FnMut() -> SearchSignal,
    report: impl FnMut(u64, u8),
) -> Result<SearchResult, SearchError> {
    run_search(Evaluator::default(), history, budget, sample, report, None)
}

struct ReviewRoot {
    played: CompactMove,
    restricted: Vec<CompactMove>,
    pending_played: Option<RootLine>,
    completed_played: Option<RootLine>,
    pending: Vec<(CompactMove, Eval)>,
    completed: Vec<(CompactMove, Eval)>,
}

pub(crate) struct ReviewSearch {
    pub result: SearchResult,
    pub played: Option<SearchLine>,
    pub candidates: Vec<(Move, Eval)>,
}

pub(crate) fn search_review(
    history: &SearchHistory,
    budget: SearchBudget,
    played: Move,
    restricted: &[Move],
    sample: impl FnMut() -> SearchSignal,
) -> Result<ReviewSearch, SearchError> {
    let compact = history
        .root
        .compact_move(played)
        .map_err(SearchError::Position)?;
    let mut review = ReviewRoot {
        played: compact,
        restricted: restricted
            .iter()
            .map(|&mv| history.root.compact_move(mv).map_err(SearchError::Position))
            .collect::<Result<_, _>>()?,
        pending_played: None,
        completed_played: None,
        pending: Vec::new(),
        completed: Vec::new(),
    };
    let root = &history.root;
    let result = run_search(
        Evaluator::default(),
        history,
        budget,
        sample,
        |_, _| {},
        Some(&mut review),
    )?;
    let played = review
        .completed_played
        .map(|line| {
            Ok(SearchLine {
                eval: Eval::from_score(line.score, result.root_side),
                bound: ScoreBound::Exact,
                pv: line.pv.canonical(root)?,
            })
        })
        .transpose()?;
    let candidates = review
        .completed
        .into_iter()
        .map(|(mv, eval)| {
            Ok((
                root.canonical_move(mv).map_err(SearchError::Position)?,
                eval,
            ))
        })
        .collect::<Result<_, SearchError>>()?;
    Ok(ReviewSearch {
        result,
        played,
        candidates,
    })
}

/// Prove a mate outcome by visiting every defense, including legal draw claims.
/// The caller owns the work allowance. This verifier does not use TT or evaluation.
pub(crate) fn prove_review_mate(
    history: &SearchHistory,
    first: Move,
    winner: Color,
    plies: u8,
    mut enter: impl FnMut() -> bool,
) -> bool {
    fn forced(
        history: &SearchHistory,
        path: &Path<'_>,
        winner: Color,
        remaining: u8,
        enter: &mut impl FnMut() -> bool,
    ) -> Option<bool> {
        if !enter() {
            return None;
        }
        let position = path.position;
        if let Some(outcome) = path.terminal(position.visit_legal_moves(|_| true)) {
            return Some(
                outcome.reason == TerminationReason::Checkmate && position.side_to_move() != winner,
            );
        }
        let attacking = position.side_to_move() == winner;
        if remaining == 0 || (!attacking && path.claim().is_some()) {
            return Some(false);
        }
        let mut outcome = Some(!attacking);
        position.visit_legal_moves(|mv| {
            let Ok(next) = position.after(mv) else {
                outcome = None;
                return true;
            };
            let child = path.child(&next, history);
            let branch = if !attacking && child.proposed_claim().is_some() {
                Some(false)
            } else {
                forced(history, &child, winner, remaining - 1, enter)
            };
            if branch.is_none() || branch == Some(attacking) {
                outcome = branch;
                return true;
            }
            false
        });
        outcome
    }

    if !(1..=5).contains(&plies) || !enter() {
        return false;
    }
    let root = history.root_path();
    history.root.play(first).is_ok_and(|next| {
        let child = root.child(&next, history);
        // The selected root move is fixed, including when the mover is defending.
        // A defending mover with a legal claim could avoid this outcome.
        (history.root.side_to_move() == winner
            || (root.claim().is_none() && child.proposed_claim().is_none()))
            && forced(history, &child, winner, plies - 1, &mut enter) == Some(true)
    })
}

fn run_search(
    evaluator: Evaluator,
    history: &SearchHistory,
    budget: SearchBudget,
    mut sample: impl FnMut() -> SearchSignal,
    mut report: impl FnMut(u64, u8),
    mut review: Option<&mut ReviewRoot>,
) -> Result<SearchResult, SearchError> {
    if budget.max_depth > MAX_SEARCH_PLY
        || !(1..=MAX_MULTI_PV).contains(&budget.multi_pv)
        || !(MIN_SEARCH_MEMORY_BYTES..=MAX_MEMORY_BYTES).contains(&budget.max_memory_bytes)
        || budget.thread_cap == 0
    {
        return Err(SearchError::InvalidBudget);
    }

    let initial = sample();
    let path = history.root_path();
    let root = path.position;
    let root_side = root.side_to_move();
    let mut fallback = None;
    root.visit_legal_moves(|mv| {
        if fallback.is_none_or(|old| mv < old) {
            fallback = Some(mv);
        }
        false
    });
    let terminal = history
        .finalized
        .or_else(|| path.terminal(fallback.is_some()));
    let terminal_eval = terminal.and_then(|outcome| match outcome.reason {
        TerminationReason::Checkmate => Some(Eval::Mate {
            side: !root_side,
            plies: 0,
        }),
        _ if outcome.result == GameResult::Draw => Some(Eval::Cp(0)),
        _ => None,
    });
    let mut result = SearchResult {
        best_move: if terminal.is_none() {
            fallback
                .map(|mv| root.canonical_move(mv))
                .transpose()
                .map_err(SearchError::Position)?
        } else {
            None
        },
        draw_claim: None,
        terminal,
        terminal_eval,
        root_side,
        lines: Vec::new(),
        completed_depth: 0,
        nodes: 0,
        elapsed_ms: 0,
        memory_bytes: 0,
        tt_bytes: 0,
        tt_hits: 0,
        tt_cutoffs: 0,
        runtime_profile: if cfg!(target_arch = "wasm32") {
            RuntimeProfile::CompatScalar
        } else {
            RuntimeProfile::NativeScalar
        },
        versions: evaluator.versions(),
        status: SearchStatus::Complete,
    };
    if terminal.is_some() {
        let last = sample();
        result.elapsed_ms = last.now.0.saturating_sub(initial.now.0);
        return Ok(result);
    }

    let mut engine = Search {
        budget,
        evaluator,
        history,
        sample,
        initial: initial.now,
        last: initial.now,
        nodes: 0,
        age: 0,
        frames: Vec::new(),
        table: Table::new(0)?,
        tt_hits: 0,
        tt_cutoffs: 0,
    };
    let mut completed = None;
    let run = (|| {
        engine.check_signal(initial)?;
        engine.poll()?;
        if budget.max_nodes == 0 {
            return Err(Abort::Status(SearchStatus::Partial(StopReason::Nodes)));
        }
        if budget.max_depth == 0 {
            return Err(Abort::Status(SearchStatus::Partial(StopReason::Depth)));
        }
        let frames = usize::from(MAX_SEARCH_PLY) + 1;
        engine
            .frames
            .try_reserve_exact(frames)
            .map_err(|_| Abort::Error(SearchError::Allocation))?;
        engine.frames.resize_with(frames, Frame::new);
        let tt_budget = (budget.max_memory_bytes - MIN_SEARCH_MEMORY_BYTES).min(MAX_TT_BYTES);
        engine.table = Table::new(tt_budget).map_err(Abort::Error)?;
        let (count, _) = engine.frames[0].fill(root, None, true);
        engine.frames[0].order(count);
        for depth in 1..=budget.max_depth {
            let iteration = engine.root_iteration(&path, depth, count, review.as_deref_mut())?;
            if let Some(review) = review.as_deref_mut() {
                review.completed_played = review.pending_played.take();
                std::mem::swap(&mut review.completed, &mut review.pending);
                review.pending.clear();
            }
            completed = Some(iteration);
            result.completed_depth = depth;
            report(engine.nodes, depth);
        }
        Ok(())
    })();
    match run {
        Ok(()) => {}
        Err(Abort::Status(status)) => result.status = status,
        Err(Abort::Error(error)) => return Err(error),
    }
    if let Some(iteration) = completed {
        result
            .lines
            .try_reserve_exact(iteration.len)
            .map_err(|_| SearchError::Allocation)?;
        for line in &iteration.lines[..iteration.len] {
            result.lines.push(SearchLine {
                eval: Eval::from_score(line.score, root_side),
                bound: ScoreBound::Exact,
                pv: line.pv.canonical(root)?,
            });
        }
        result.best_move = result
            .lines
            .first()
            .and_then(|line| line.pv.first().copied());
        if iteration.lines[0].score < 0
            && let Some((claim, proposed)) = iteration.claim
        {
            result.draw_claim = Some(SearchClaim {
                claim,
                proposed: proposed
                    .map(|mv| root.canonical_move(mv))
                    .transpose()
                    .map_err(SearchError::Position)?,
            });
        }
    }
    let final_signal = (engine.sample)();
    if let Err(Abort::Status(status)) = engine.check_signal(final_signal)
        && (result.status == SearchStatus::Complete || status == SearchStatus::Cancelled)
    {
        result.status = status;
    }
    result.nodes = engine.nodes;
    result.elapsed_ms = engine.last.0 - engine.initial.0;
    result.tt_bytes = engine.table.bytes();
    result.memory_bytes = if engine.frames.is_empty() {
        0
    } else {
        MIN_SEARCH_MEMORY_BYTES + result.tt_bytes
    };
    result.tt_hits = engine.tt_hits;
    result.tt_cutoffs = engine.tt_cutoffs;
    Ok(result)
}

const _: () =
    assert!((MAX_SEARCH_PLY as usize + 1) * size_of::<Frame>() < MIN_SEARCH_MEMORY_BYTES / 2);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scalar_centipawns;

    fn test_search(history: &SearchHistory) -> Search<'_, impl FnMut() -> SearchSignal> {
        Search {
            budget: SearchBudget {
                max_nodes: 30_000,
                ..SearchBudget::default()
            },
            evaluator: Evaluator::default(),
            history,
            sample: || SearchSignal {
                now: MonotonicMs(0),
                cancelled: false,
            },
            initial: MonotonicMs(0),
            last: MonotonicMs(0),
            nodes: 0,
            age: 1,
            frames: (0..=MAX_SEARCH_PLY).map(|_| Frame::new()).collect(),
            table: Table::new(65_536).unwrap(),
            tt_hits: 0,
            tt_cutoffs: 0,
        }
    }

    #[test]
    fn search_stores_and_reuses_proven_tt_bounds() {
        let history = SearchHistory::new(&Position::default());
        let root = history.root_path();
        for (window, expected) in [
            (
                Window {
                    alpha: -INF,
                    beta: -20_000,
                },
                ScoreBound::Lower,
            ),
            (
                Window {
                    alpha: 20_000,
                    beta: INF,
                },
                ScoreBound::Upper,
            ),
            (Window::FULL, ScoreBound::Exact),
        ] {
            let mut engine = test_search(&history);
            let score = engine.visit(&root, 1, window).ok().unwrap();
            assert_eq!(engine.table.get(root.key()).unwrap().bound, expected);
            let nodes = engine.nodes;
            let outside = if expected == ScoreBound::Exact {
                Window {
                    alpha: score,
                    beta: score + 1,
                }
            } else {
                window
            };
            assert_eq!(engine.visit(&root, 1, outside).ok(), Some(score));
            assert_eq!(engine.nodes, nodes + 1);
            assert_eq!(engine.tt_cutoffs, 1);
        }
    }

    #[test]
    fn quiescence_searches_a_quiet_check_evasion_before_vetting_stand_pat() {
        let position = Position::from_fen("7k/8/6K1/8/8/8/8/7R b - - 0 1").unwrap();
        let history = SearchHistory::new(&position);
        let root = history.root_path();
        let mut engine = test_search(&history);
        assert!(root.position.in_check());
        let score = engine.visit(&root, 0, Window::FULL).ok().unwrap();
        let evasion = position.parse_uci("h8g8").unwrap();
        assert_eq!(
            engine.frames[0].pv.canonical(root.position).unwrap(),
            [evasion]
        );
        assert_eq!(engine.nodes, 2);
        assert_eq!(
            score,
            -scalar_centipawns(&SearchPosition::from(&position.after(evasion).unwrap()))
        );
        assert_ne!(score, scalar_centipawns(root.position));
    }

    #[test]
    fn tt_distinguishes_rule_context_and_resets_after_irreversible_moves() {
        let line = |moves: &[&str]| {
            let mut position = Position::default();
            let mut history = SearchHistory::new(&position);
            for text in moves {
                let mv = position.parse_uci(text).unwrap();
                history.play(mv).unwrap();
                position = position.after(mv).unwrap();
            }
            (position, history)
        };
        let (a, ah) = line(&["g1f3", "g8f6", "f3g1", "f6g8"]);
        let (b, bh) = line(&["b1c3", "b8c6", "c3b1", "c6b8"]);
        assert_eq!(a, b);
        let (ap, bp) = (ah.root_path(), bh.root_path());
        assert_ne!(ap.key(), bp.key());

        let mv = a.parse_uci("e2e4").unwrap();
        let (next_a, next_b) = (ap.position.play(mv).unwrap(), bp.position.play(mv).unwrap());
        assert_eq!(ap.child(&next_a, &ah).key(), bp.child(&next_b, &bh).key());

        let key = |fen| {
            SearchHistory::new(&Position::from_fen(fen).unwrap())
                .root_path()
                .key()
        };
        assert_ne!(
            key("4k3/8/8/8/8/8/8/R3K2R w KQ - 0 1"),
            key("4k3/8/8/8/8/8/8/R3K2R w - - 0 1")
        );
        assert_ne!(
            key("4k3/8/8/8/8/8/8/R3K2R w KQ - 1 1"),
            key("4k3/8/8/8/8/8/8/R3K2R w KQ - 0 1")
        );
        assert_ne!(
            key("4k3/8/8/3pP3/8/8/8/4K3 w - d6 0 1"),
            key("4k3/8/8/3pP3/8/8/8/4K3 w - - 0 1")
        );
        assert_eq!(
            key("k3r3/8/8/3pP3/8/8/8/4K3 w - d6 0 1"),
            key("k3r3/8/8/3pP3/8/8/8/4K3 w - - 0 1")
        );
        let chess960 = Position::chess960(chess_core::ScharnaglIndex::ORTHODOX_LAYOUT);
        assert_ne!(
            SearchHistory::new(&chess960).root_path().key(),
            SearchHistory::new(&Position::default()).root_path().key()
        );
    }
}
