//! Versioned, local bot policy. Callers own clocks, scheduling and game transitions.

use chess_core::{
    Action, ChessGame, Color, GameCommand, GameId, GameStatus, MonotonicMs, Move, MoveProvenance,
    Piece, Position, Rating, Revision, Square, worker::BOT_POLICY_VERSION,
};
use rand_chacha::{
    ChaCha8Rng,
    rand_core::{RngCore, SeedableRng},
};

use crate::{
    Eval, MIN_SEARCH_MEMORY_BYTES, ScoreBound, SearchBudget, SearchClaim, SearchError,
    SearchHistory, SearchResult, SearchSignal, SearchStatus, search::search_observed,
};

const SCRAMBLE_MS: u64 = 10_000;
const PRACTICAL_FLAG_MS: u64 = 15_000;
const LOSS_CP: i32 = -850;
const BOT_MEMORY_BYTES: usize = MIN_SEARCH_MEMORY_BYTES + (1 << 18);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TierSeed {
    pub min_target: u16,
    pub depth: u8,
    pub nodes: u64,
    pub multi_pv: u8,
    pub temperature: f64,
    pub max_drop_cp: i32,
}

pub const TIER_SEEDS: [TierSeed; 5] = [
    TierSeed {
        min_target: 100,
        depth: 2,
        nodes: 1_500,
        multi_pv: 5,
        temperature: 1.60,
        max_drop_cp: 450,
    },
    TierSeed {
        min_target: 800,
        depth: 3,
        nodes: 6_000,
        multi_pv: 4,
        temperature: 1.10,
        max_drop_cp: 280,
    },
    TierSeed {
        min_target: 1200,
        depth: 5,
        nodes: 20_000,
        multi_pv: 3,
        temperature: 0.70,
        max_drop_cp: 160,
    },
    TierSeed {
        min_target: 1600,
        depth: 7,
        nodes: 80_000,
        multi_pv: 3,
        temperature: 0.35,
        max_drop_cp: 80,
    },
    TierSeed {
        min_target: 2000,
        depth: 10,
        nodes: 250_000,
        multi_pv: 2,
        temperature: 0.10,
        max_drop_cp: 25,
    },
];

pub use chess_core::worker::PlayStyle as BotStyle;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BotAction {
    Play(Move),
    ClaimDraw(SearchClaim),
    AcceptDraw,
    Resign,
    Terminal,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BotDecision {
    pub policy_version: u16,
    pub action: BotAction,
    pub play_at: MonotonicMs,
    pub deadline: MonotonicMs,
    pub nodes: u64,
    pub completed_depth: u8,
    pub search_ms: u64,
    pub partial_fallback: bool,
    pub losing_streak: u8,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BotError {
    Cancelled,
    Deadline,
    InvalidTurn,
    Search(SearchError),
}

/// Capture per-game inputs once. There are no qualified ranked configurations in this policy.
#[derive(Clone, Copy, Debug)]
pub struct BotPolicy {
    target: Rating,
    style: BotStyle,
    seed: u64,
}

#[derive(Clone, Copy, Debug)]
pub struct BotGameDecision {
    decision: BotDecision,
    game: GameId,
    revision: Revision,
    side: Color,
    ply: usize,
    policy: BotPolicy,
}

impl BotGameDecision {
    pub fn decision(&self) -> BotDecision {
        self.decision
    }

    /// Gate every application on the live game and a fresh clock sample.
    pub fn command(&self, game: &ChessGame, now: MonotonicMs) -> Option<GameCommand> {
        if game.id() != self.game
            || game.revision() != self.revision
            || game.status() != GameStatus::Ongoing
            || now.0 < self.decision.play_at.0
            || now.0 >= self.decision.deadline.0
        {
            return None;
        }
        let action = match self.decision.action {
            BotAction::Play(mv) => Action::Play {
                mv,
                provenance: MoveProvenance::Bot,
            },
            BotAction::ClaimDraw(claim) => Action::ClaimDraw {
                claim: claim.claim,
                proposed: claim.proposed,
            },
            BotAction::AcceptDraw => Action::AcceptDraw { side: self.side },
            BotAction::Resign => Action::Resign { side: self.side },
            BotAction::Terminal => return None,
        };
        Some(GameCommand {
            game_id: self.game,
            expected_revision: self.revision,
            now,
            action,
        })
    }
}

pub(crate) struct BotTurn<'a> {
    pub position: &'a Position,
    pub history: &'a SearchHistory,
    pub ply: usize,
    pub started: MonotonicMs,
    pub flag_at: Option<MonotonicMs>,
    pub opponent_ms: Option<u64>,
    pub offered_draw: bool,
    pub prior_streak: u8,
}

impl BotPolicy {
    pub fn practice(target: Rating, style: BotStyle, seed: u64) -> Self {
        Self {
            target,
            style,
            seed,
        }
    }

    pub fn tier(self) -> TierSeed {
        TIER_SEEDS
            .into_iter()
            .rfind(|tier| tier.min_target <= self.target.get())
            .unwrap_or(TIER_SEEDS[0])
    }

    /// The previous decision must have been committed, and is optional after recovery.
    pub fn decide(
        self,
        game: &ChessGame,
        previous: Option<&BotGameDecision>,
        sample: impl FnMut() -> SearchSignal,
    ) -> Result<BotGameDecision, BotError> {
        self.decide_bounded(game, previous, u64::MAX, sample)
    }

    /// Apply an additional deterministic node cap while keeping the pinned policy.
    pub fn decide_bounded(
        self,
        game: &ChessGame,
        previous: Option<&BotGameDecision>,
        max_nodes: u64,
        sample: impl FnMut() -> SearchSignal,
    ) -> Result<BotGameDecision, BotError> {
        if game.is_ranked() {
            return Err(BotError::InvalidTurn);
        }
        self.decide_game(game, previous, max_nodes, sample)
    }

    /// Reuse the native policy only for the pinned, supported ranked configuration.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn ranked_turn(
        game: &ChessGame,
        anchor: chess_core::BotAnchor,
        preset: chess_core::RealtimePreset,
        seed: u64,
        previous: Option<&BotGameDecision>,
        sample: impl FnMut() -> SearchSignal,
    ) -> Result<BotGameDecision, BotError> {
        let chess_core::AnchorQualification::Qualified(v) = anchor.qualification() else {
            return Err(BotError::InvalidTurn);
        };
        if !game.is_ranked()
            || !anchor.qualifies_for(game.variant(), preset)
            || v.runtime != chess_core::BotRuntime::Native
            || v.strength.get() != u32::from(BOT_POLICY_VERSION)
            || v.time.get() != 1
            || v.evaluator.get() != 1
            || v.model.is_some()
            || v.book.is_some()
            || game.clock().map(|c| c.time_control()) != Some(preset.time_control())
        {
            return Err(BotError::InvalidTurn);
        }
        let style = chess_core::universe::BotProfile::by_id(anchor.id())
            .ok_or(BotError::InvalidTurn)?
            .style;
        Self {
            target: anchor.rating(),
            style,
            seed,
        }
        .decide_game(game, previous, u64::MAX, sample)
    }

    fn decide_game(
        self,
        game: &ChessGame,
        previous: Option<&BotGameDecision>,
        max_nodes: u64,
        mut sample: impl FnMut() -> SearchSignal,
    ) -> Result<BotGameDecision, BotError> {
        let observed = sample();
        if observed.cancelled {
            return Err(BotError::Cancelled);
        }
        let now = observed.now;
        let side = game.position().side_to_move();
        let ply = game.moves().len();
        if game.status() != GameStatus::Ongoing {
            return Err(BotError::InvalidTurn);
        }
        let clock = game.clock_view(now).map_err(|_| BotError::InvalidTurn)?;
        let started = game.clock().and_then(|clock| clock.anchor()).unwrap_or(now);
        let prior_streak = previous
            .filter(|old| {
                old.game == game.id()
                    && old.side == side
                    && old.ply.checked_add(2) == Some(ply)
                    && old.revision.0.checked_add(2) == Some(game.revision().0)
                    && old.policy.target == self.target
                    && old.policy.style == self.style
                    && old.policy.seed == self.seed
                    && matches!(old.decision.action, BotAction::Play(mv)
                    if game.moves().nth(old.ply).is_some_and(|record| record.mv == mv
                        && record.provenance == MoveProvenance::Bot))
            })
            .map_or(0, |old| old.decision.losing_streak);
        let decision = self.decide_turn(
            BotTurn {
                position: game.position(),
                history: &SearchHistory::from_game(game),
                ply,
                started,
                flag_at: clock.and_then(|view| view.deadline),
                opponent_ms: clock.map(|view| view.remaining_ms[!side as usize]),
                offered_draw: game.draw_offer() == Some(!side),
                prior_streak,
            },
            SearchBudget {
                max_nodes,
                max_depth: u8::MAX,
                multi_pv: u8::MAX,
                max_memory_bytes: BOT_MEMORY_BYTES,
                deadline_ms: None,
                thread_cap: 1,
            },
            now,
            sample,
            |_, _| {},
        )?;
        Ok(BotGameDecision {
            decision,
            game: game.id(),
            revision: game.revision(),
            side,
            ply,
            policy: self,
        })
    }

    pub(crate) fn decide_turn(
        self,
        turn: BotTurn<'_>,
        limits: SearchBudget,
        received: MonotonicMs,
        mut sample: impl FnMut() -> SearchSignal,
        report: impl FnMut(u64, u8),
    ) -> Result<BotDecision, BotError> {
        let first = sample();
        if first.cancelled {
            return Err(BotError::Cancelled);
        }
        if first.now.0 < received.0 || received.0 < turn.started.0 {
            return Err(BotError::InvalidTurn);
        }
        let now = first.now.0;
        let watchdog = received.0.saturating_add(chess_core::worker::JOB_LIMIT_MS);
        let mut deadline = limits
            .deadline_ms
            .map_or(watchdog, |limit| limit.0.min(watchdog));
        if let Some(flag) = turn.flag_at {
            deadline = deadline.min(flag.0);
        }
        if now >= deadline {
            return Err(BotError::Deadline);
        }
        let scramble = turn.flag_at.is_some_and(|flag| flag.0 - now < SCRAMBLE_MS);
        let tier = self.tier();
        let legal_count = turn.position.legal_moves().len();
        // Leave time for transport and reducer dispatch. The hard cutoff is checked again.
        let reserve = ((deadline - now) / 4).min(25);
        let search_deadline = deadline - reserve;
        let budget = SearchBudget {
            max_nodes: tier.nodes.min(limits.max_nodes),
            max_depth: tier
                .depth
                .min(if scramble { 2 } else { limits.max_depth })
                .min(limits.max_depth),
            multi_pv: tier
                .multi_pv
                .min(limits.multi_pv)
                .min(legal_count.clamp(1, 5) as u8),
            deadline_ms: Some(MonotonicMs(search_deadline)),
            max_memory_bytes: limits.max_memory_bytes.min(BOT_MEMORY_BYTES),
            thread_cap: 1,
        };
        let mut latest = now;
        let mut regressed = false;
        let result = search_observed(
            turn.history,
            budget,
            || {
                let signal = sample();
                regressed |= signal.now.0 < latest;
                latest = latest.max(signal.now.0);
                signal
            },
            report,
        )
        .map_err(BotError::Search)?;
        let mut rng = ChaCha8Rng::seed_from_u64(
            self.seed ^ turn.position.repetition_hash() ^ (turn.ply as u64).rotate_left(29),
        );
        let best = select(
            turn.position,
            &result,
            tier,
            0.5 * f64::from(scramble),
            self.style,
            &mut rng,
        );
        let (action, losing_streak) = self.action(&turn, &result, best)?;
        let finished = sample();
        if finished.cancelled || result.status == SearchStatus::Cancelled {
            return Err(BotError::Cancelled);
        }
        if regressed || finished.now.0 < latest {
            return Err(BotError::InvalidTurn);
        }
        if finished.now.0 >= deadline {
            return Err(BotError::Deadline);
        }

        let legal = (legal_count as u64).min(40);
        let pressure = u64::from(turn.position.in_check());
        let delay = if scramble {
            150 + (rng.next_u64() % 151) + legal + pressure * 40
        } else {
            300 + (rng.next_u64() % 251)
                + legal * 15
                + pressure * 350
                + u64::from(result.completed_depth) * 65
        };
        let play_at = turn
            .started
            .0
            .saturating_add(delay)
            .min(search_deadline.saturating_sub(1))
            .max(finished.now.0);
        Ok(BotDecision {
            policy_version: BOT_POLICY_VERSION,
            action,
            play_at: MonotonicMs(play_at),
            deadline: MonotonicMs(deadline),
            nodes: result.nodes,
            completed_depth: result.completed_depth,
            search_ms: result.elapsed_ms,
            partial_fallback: result.completed_depth == 0 && result.terminal.is_none(),
            losing_streak,
        })
    }

    fn action(
        self,
        turn: &BotTurn<'_>,
        result: &SearchResult,
        move_choice: Option<Move>,
    ) -> Result<(BotAction, u8), BotError> {
        if result.terminal.is_some() {
            return Ok((BotAction::Terminal, 0));
        }
        if let Some(claim) = result.draw_claim {
            return Ok((BotAction::ClaimDraw(claim), 0));
        }
        let practical_flag = turn.opponent_ms.is_some_and(|ms| ms <= PRACTICAL_FLAG_MS);
        let best = result
            .lines
            .first()
            .filter(|line| line.bound == ScoreBound::Exact)
            .map(|line| line.eval);
        let losing_cp = matches!(best, Some(Eval::Cp(cp)) if cp <= LOSS_CP);
        let no_advantage = matches!(best, Some(Eval::Cp(cp)) if cp <= 0)
            || matches!(best, Some(Eval::Mate { side, .. }) if side != result.root_side);
        if turn.offered_draw && no_advantage && !practical_flag {
            return Ok((BotAction::AcceptDraw, 0));
        }
        // Treat an opposing queen or rook as the conservative material threshold.
        let mating_material = || {
            Square::ALL.into_iter().any(|square| {
                matches!(turn.position.piece_at(square), Some((color, Piece::Queen | Piece::Rook))
                if color != result.root_side)
            })
        };
        let streak = if self.target.get() >= 1_000
            && turn.ply >= 40
            && losing_cp
            && !practical_flag
            && mating_material()
        {
            turn.prior_streak.saturating_add(1).min(3)
        } else {
            0
        };
        if streak >= 3 {
            return Ok((BotAction::Resign, streak));
        }
        move_choice
            .or_else(|| {
                (result.completed_depth == 0)
                    .then_some(result.best_move)
                    .flatten()
            })
            .map(|mv| (BotAction::Play(mv), streak))
            .ok_or(BotError::InvalidTurn)
    }
}

fn tactical(position: &Position, mv: Move) -> bool {
    match mv {
        Move::Promotion { .. } => true,
        Move::Ordinary { from, to } => {
            position.piece_at(to).is_some()
                || (from.file() != to.file()
                    && matches!(position.piece_at(from), Some((_, Piece::Pawn))))
        }
        Move::Castle { .. } => false,
    }
}

fn select(
    position: &Position,
    result: &SearchResult,
    tier: TierSeed,
    scramble_bonus: f64,
    style: BotStyle,
    rng: &mut ChaCha8Rng,
) -> Option<Move> {
    // Canonical move ordering resolves equal scores across engine ordering changes.
    let mut candidates: Vec<_> = result
        .lines
        .iter()
        .filter(|line| line.bound == ScoreBound::Exact)
        .filter_map(|line| {
            let mv = *line.pv.first()?;
            Some((line.eval, position.uci(mv).ok()?, mv))
        })
        .collect();
    candidates.sort_by(|(a, a_uci, _), (b, b_uci, _)| {
        order(*b, result.root_side)
            .cmp(&order(*a, result.root_side))
            .then(a_uci.cmp(b_uci))
    });
    let mut seen = Vec::with_capacity(candidates.len());
    candidates.retain(|(_, _, mv)| {
        if seen.contains(mv) {
            return false;
        }
        seen.push(*mv);
        true
    });
    let (best, _, best_move) = *candidates.first()?;
    let temperature = tier.temperature + scramble_bonus;
    let Eval::Cp(best_cp) = best else {
        return Some(best_move);
    };
    if temperature == 0.0 {
        return Some(best_move);
    }

    let sparse = Square::ALL
        .iter()
        .filter(|&&sq| position.piece_at(sq).is_some())
        .count()
        <= 12;
    let mut weights = [0.0; crate::MAX_MULTI_PV as usize];
    for ((eval, _, mv), weight) in candidates.iter().zip(&mut weights) {
        if let Eval::Cp(cp) = eval
            && best_cp.saturating_sub(*cp) <= tier.max_drop_cp
        {
            let bias = style_bias(position, *mv, style, sparse);
            *weight = (f64::from(*cp - best_cp) / (100.0 * temperature)).exp() * bias;
        }
    }
    let uniform = (rng.next_u64() >> 11) as f64 / (1_u64 << 53) as f64;
    let mut sample = uniform * weights.iter().sum::<f64>();
    for ((_, _, mv), weight) in candidates.into_iter().zip(weights) {
        if sample < weight {
            return Some(mv);
        }
        sample -= weight;
    }
    Some(best_move)
}

fn style_bias(position: &Position, mv: Move, style: BotStyle, sparse: bool) -> f64 {
    if position.in_check() {
        return 1.0;
    }
    let forcing = tactical(position, mv);
    let (file, rank, piece, capture) = match mv {
        Move::Ordinary { from, to } | Move::Promotion { from, to, .. } => (
            to.file() as u8,
            to.rank() as u8,
            position.piece_at(from).map(|(_, piece)| piece),
            position.piece_at(to).is_some(),
        ),
        Move::Castle { .. } => {
            return match style {
                BotStyle::Defensive => 1.24,
                BotStyle::Quiet if sparse => 1.1,
                BotStyle::Quiet => 1.2,
                _ => 1.0,
            };
        }
    };
    let relative_rank = if position.side_to_move() == Color::White {
        rank
    } else {
        7 - rank
    };
    let preferred = match style {
        BotStyle::Tactical if forcing => return if sparse { 1.1 } else { 1.2 },
        BotStyle::Quiet if !forcing => return if sparse { 1.1 } else { 1.2 },
        BotStyle::Aggressive => {
            relative_rank >= 4 || position.after(mv).is_ok_and(|next| next.in_check())
        }
        BotStyle::Defensive => !forcing && relative_rank <= 2,
        BotStyle::Positional => !forcing && (2..=5).contains(&file) && (2..=5).contains(&rank),
        BotStyle::Endgame => capture || (sparse && piece == Some(Piece::King)),
        BotStyle::Unorthodox => matches!(file, 0 | 1 | 6 | 7),
        _ => false,
    };
    if preferred { 1.24 } else { 1.0 }
}

fn order(eval: Eval, mover: Color) -> (i8, i32) {
    match eval {
        Eval::Mate { side, plies } if side == mover => (1, -i32::from(plies)),
        Eval::Mate { plies, .. } => (-1, i32::from(plies)),
        Eval::Cp(cp) => (0, cp),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::SearchLine;
    use chess_core::{DrawClaim, Variant};

    fn policy(target: u16) -> BotPolicy {
        BotPolicy::practice(Rating::new(target).unwrap(), BotStyle::Balanced, 11)
    }

    fn signal(ms: u64) -> SearchSignal {
        SearchSignal {
            now: MonotonicMs(ms),
            cancelled: false,
        }
    }

    fn turn<'a>(position: &'a Position, history: &'a SearchHistory) -> BotTurn<'a> {
        BotTurn {
            position,
            history,
            ply: 0,
            started: MonotonicMs(0),
            flag_at: None,
            opponent_ms: None,
            offered_draw: false,
            prior_streak: 0,
        }
    }

    fn line(position: &Position, mv: &str, eval: Eval, bound: ScoreBound) -> SearchLine {
        SearchLine {
            eval,
            bound,
            pv: vec![position.parse_uci(mv).unwrap()],
        }
    }

    #[test]
    fn tier_seed_boundaries_and_scramble_budget_are_exact() {
        for (target, tier) in [
            (100, 0),
            (799, 0),
            (800, 1),
            (1199, 1),
            (1200, 2),
            (1599, 2),
            (1600, 3),
            (1999, 3),
            (2000, 4),
            (4000, 4),
        ] {
            assert_eq!(policy(target).tier(), TIER_SEEDS[tier]);
        }
        let position = Position::default();
        let history = SearchHistory::new(&position);
        let decide = |flag| {
            let mut turn = turn(&position, &history);
            turn.flag_at = Some(MonotonicMs(flag));
            policy(2000)
                .decide_turn(
                    turn,
                    SearchBudget {
                        max_depth: 3,
                        multi_pv: 2,
                        ..SearchBudget::default()
                    },
                    MonotonicMs(0),
                    || signal(0),
                    |_, _| {},
                )
                .unwrap()
        };
        let scramble = decide(9_999);
        assert_eq!(scramble.completed_depth, 2);
        assert!((150..=400).contains(&scramble.play_at.0));
        let regular = decide(10_000);
        assert_eq!(regular.completed_depth, 3);
        assert!((300..=2200).contains(&regular.play_at.0));
        assert!(decide(80).play_at.0 < 80);
    }

    #[test]
    fn selection_respects_exactness_legality_drop_and_typed_mates() {
        let position = Position::default();
        let mut search = crate::search(
            &SearchHistory::new(&position),
            SearchBudget::default(),
            || signal(0),
        )
        .unwrap();
        let mv = |notation| position.parse_uci(notation).unwrap();
        search.lines = vec![
            line(&position, "g1f3", Eval::Cp(10), ScoreBound::Exact),
            line(&position, "e2e4", Eval::Cp(10), ScoreBound::Exact),
            line(&position, "g2g3", Eval::Cp(9), ScoreBound::Exact),
            line(&position, "a2a4", Eval::Cp(-500), ScoreBound::Exact),
            line(&position, "b2b4", Eval::Cp(900), ScoreBound::Lower),
            line(
                &position,
                "d2d4",
                Eval::Mate {
                    side: Color::Black,
                    plies: 8,
                },
                ScoreBound::Exact,
            ),
        ];
        let mut rng = ChaCha8Rng::seed_from_u64(42);
        let select_with = |search: &SearchResult, tier: TierSeed, rng: &mut ChaCha8Rng| {
            select(&position, search, tier, 0.0, BotStyle::Tactical, rng).unwrap()
        };
        let tier = TIER_SEEDS[2];
        let choices = (0..200)
            .map(|_| select_with(&search, tier, &mut rng))
            .collect::<Vec<_>>();
        assert!(
            choices
                .iter()
                .all(|choice| [mv("e2e4"), mv("g1f3"), mv("g2g3")].contains(choice))
        );
        assert!(choices.contains(&mv("g2g3")));
        assert_eq!(
            select_with(
                &search,
                TierSeed {
                    temperature: 0.0,
                    ..tier
                },
                &mut rng
            ),
            mv("e2e4")
        );

        let mate =
            |mv, side, plies| line(&position, mv, Eval::Mate { side, plies }, ScoreBound::Exact);
        search.lines.push(mate("a2a3", Color::White, 3));
        search.lines.push(mate("b2b3", Color::White, 5));
        assert_eq!(select_with(&search, tier, &mut rng), mv("a2a3"));
        search.lines = vec![mate("a2a3", Color::Black, 3), mate("b2b3", Color::Black, 5)];
        assert_eq!(select_with(&search, tier, &mut rng), mv("b2b3"));
        search.lines[1].pv[0] = Move::Ordinary {
            from: Square::A1,
            to: Square::A8,
        };
        assert_eq!(select_with(&search, tier, &mut rng), mv("a2a3"));
    }

    #[test]
    fn roster_styles_shift_only_eligible_probabilities() {
        let families = [
            BotStyle::Aggressive,
            BotStyle::Defensive,
            BotStyle::Tactical,
            BotStyle::Positional,
            BotStyle::Endgame,
            BotStyle::Unorthodox,
        ];
        let fen = "6k1/8/8/1p3p2/4P3/8/P7/4K2R w - - 0 1";
        let reference = ["e4e5", "a2a3", "e4f5", "e1d2", "h1h8"];
        let samples = 12_000;
        for variant in [Variant::Standard, Variant::Chess960] {
            let position = Position::from_variant_fen(variant, fen).unwrap();
            let mut search = crate::search(
                &SearchHistory::new(&position),
                SearchBudget::default(),
                || signal(0),
            )
            .unwrap();
            search.lines = reference
                .into_iter()
                .enumerate()
                .map(|(i, mv)| line(&position, mv, Eval::Cp(-12 * i as i32), ScoreBound::Exact))
                .collect();
            search.lines.extend([
                line(&position, "a2a4", Eval::Cp(-300), ScoreBound::Exact),
                line(&position, "h1h7", Eval::Cp(1000), ScoreBound::Lower),
            ]);
            let candidates = reference.map(|uci| position.parse_uci(uci).unwrap());
            let distribution = |style| {
                let mut rng = ChaCha8Rng::seed_from_u64(9611);
                let mut counts = [0; 5];
                for _ in 0..samples {
                    let choice =
                        select(&position, &search, TIER_SEEDS[2], 0.0, style, &mut rng).unwrap();
                    let index = candidates
                        .iter()
                        .position(|mv| *mv == choice)
                        .expect("eligible move");
                    counts[index] += 1;
                }
                counts
            };
            let baseline = distribution(BotStyle::Balanced);
            println!("{variant:?}, neutral | {baseline:?}");
            for family in families {
                let actual = distribution(family);
                assert_ne!(actual, baseline);
                let favored = candidates.map(|mv| style_bias(&position, mv, family, true) > 1.0);
                let favored_count = |counts: [u32; 5]| {
                    counts
                        .iter()
                        .zip(favored)
                        .filter_map(|(&count, preferred)| preferred.then_some(count))
                        .sum::<u32>()
                };
                assert!(favored_count(actual) > favored_count(baseline) + 100);
                let mean_drop = actual
                    .iter()
                    .enumerate()
                    .map(|(i, &count)| i as f64 * 12.0 * f64::from(count))
                    .sum::<f64>()
                    / f64::from(samples);
                println!(
                    "{variant:?}, {family:?} | {actual:?} | mean selected score drop {mean_drop:.2} cp"
                );
            }
        }
    }

    #[test]
    fn resign_and_draw_require_fresh_exact_evidence_and_respect_timeout() {
        let pos = Position::from_variant_fen(Variant::Standard, "7k/8/6q1/8/8/8/7P/6K1 w - - 0 21")
            .unwrap();
        let history = SearchHistory::new(&pos);
        let mut result = crate::search(&history, SearchBudget::default(), || signal(0)).unwrap();
        let mv = pos.legal_moves()[0];
        result.lines[0].eval = Eval::Cp(-850);
        let mut turn = turn(&pos, &history);
        assert_eq!(
            policy(1000).action(&turn, &result, Some(mv)).unwrap(),
            (BotAction::Play(mv), 0)
        );
        turn.ply = 40;
        for streak in 0..3 {
            turn.prior_streak = streak;
            let (action, next) = policy(1000).action(&turn, &result, Some(mv)).unwrap();
            assert_eq!(next, streak + 1);
            assert_eq!(
                action,
                if streak == 2 {
                    BotAction::Resign
                } else {
                    BotAction::Play(mv)
                }
            );
        }
        assert_eq!(
            policy(999).action(&turn, &result, Some(mv)).unwrap(),
            (BotAction::Play(mv), 0)
        );
        turn.opponent_ms = Some(15_000);
        turn.offered_draw = true;
        assert_eq!(
            policy(2000).action(&turn, &result, Some(mv)).unwrap(),
            (BotAction::Play(mv), 0)
        );
        turn.opponent_ms = Some(15_001);
        assert_eq!(
            policy(2000).action(&turn, &result, Some(mv)).unwrap(),
            (BotAction::AcceptDraw, 0)
        );
        result.lines[0].bound = ScoreBound::Upper;
        assert_eq!(
            policy(2000).action(&turn, &result, Some(mv)).unwrap(),
            (BotAction::Play(mv), 0)
        );
        let claim = SearchClaim {
            claim: DrawClaim::ThreefoldRepetition,
            proposed: Some(mv),
        };
        result.draw_claim = Some(claim);
        assert_eq!(
            policy(2000).action(&turn, &result, Some(mv)).unwrap(),
            (BotAction::ClaimDraw(claim), 0)
        );
    }

    #[test]
    fn both_variants_use_search_fallback_and_reject_deadline_or_cancellation() {
        for position in [
            Position::default(),
            Position::from_variant_fen(Variant::Chess960, "4k3/8/8/8/8/8/8/5KR1 w G - 0 1")
                .unwrap(),
        ] {
            let history = SearchHistory::new(&position);
            let decide = |nodes, sample: fn() -> SearchSignal| {
                let mut turn = turn(&position, &history);
                turn.flag_at = Some(MonotonicMs(500));
                policy(1200).decide_turn(
                    turn,
                    SearchBudget {
                        max_nodes: nodes,
                        multi_pv: 3,
                        ..SearchBudget::default()
                    },
                    MonotonicMs(0),
                    sample,
                    |_, _| {},
                )
            };
            let fallback = decide(1, || signal(0)).unwrap();
            let BotAction::Play(mv) = fallback.action else {
                panic!("expected a move")
            };
            assert!(position.legal_moves().contains(&mv));
            assert!(fallback.partial_fallback);
            assert_eq!(fallback.nodes, 1);
            let search = decide(20_000, || signal(0)).unwrap();
            assert!(search.completed_depth > 0);
            assert_eq!(decide(20_000, || signal(500)), Err(BotError::Deadline));
            assert_eq!(
                decide(20_000, || SearchSignal {
                    cancelled: true,
                    ..signal(0)
                }),
                Err(BotError::Cancelled)
            );
            let mut samples = 0;
            let mut turn = turn(&position, &history);
            turn.flag_at = Some(MonotonicMs(500));
            let result = policy(2000).decide_turn(
                turn,
                SearchBudget::default(),
                MonotonicMs(0),
                || {
                    samples += 1;
                    signal(if samples < 5 { 0 } else { 510 })
                },
                |_, _| {},
            );
            assert_eq!(result, Err(BotError::Deadline));
        }
    }
}
