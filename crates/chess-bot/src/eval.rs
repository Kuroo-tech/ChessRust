//! Scalar, integer-only evaluation. Positional terms are in centipawns.

use chess_core::{
    AnchorQualification, BitBoard, BotAnchor, Color, Piece, PieceSquare, PositionDelta,
    RankedSnapshot, SearchPosition,
};
use std::num::NonZeroU32;

pub const SCALAR_EVAL_VERSION: &str = chess_core::worker::EVAL_VERSION;
// This is the scalar-hce-1 revision in the authoritative BotPolicyVersions.
const SCALAR_POLICY_REVISION: NonZeroU32 = NonZeroU32::MIN;
const PHASE_MAX: i32 = 24;
const PHASE: [i32; 6] = [0, 1, 1, 2, 4, 0];
const MIDGAME: [i32; 6] = [100, 320, 335, 500, 950, 0];
const ENDGAME: [i32; 6] = [120, 305, 330, 520, 940, 0];
const MOBILITY: [i32; 6] = [0, 4, 4, 2, 1, 0];
const FILE_A: u64 = 0x0101_0101_0101_0101;

/// An evaluator selected before allocating a search job.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Evaluator {
    #[default]
    ScalarHce,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EvaluationFallback {
    UnqualifiedModel,
    UnavailableEvaluator,
}

impl Evaluator {
    /// Resolve a local preference before searching. Only registered, qualified
    /// versions may consume model bytes. Scalar HCE has no asset to load.
    pub fn for_practice(
        version: Option<&str>,
        model: Option<&[u8]>,
    ) -> (Self, Option<EvaluationFallback>) {
        let fallback = match (version, model) {
            (_, Some(_)) => Some(EvaluationFallback::UnqualifiedModel),
            (None | Some(SCALAR_EVAL_VERSION), None) => None,
            (Some(_), None) => Some(EvaluationFallback::UnavailableEvaluator),
        };
        (Self::ScalarHce, fallback)
    }

    /// Recover the same evaluator from the immutable server match snapshot on
    /// every turn. A ranked match with an unavailable pin cannot fall back.
    pub fn for_ranked(snapshot: &RankedSnapshot) -> Option<Self> {
        snapshot.bot_anchor().and_then(Self::for_anchor)
    }

    pub(super) fn for_anchor(anchor: BotAnchor) -> Option<Self> {
        match anchor.qualification() {
            AnchorQualification::Qualified(versions)
                if versions.evaluator == SCALAR_POLICY_REVISION && versions.model.is_none() =>
            {
                Some(Self::ScalarHce)
            }
            _ => None,
        }
    }

    pub fn version(self) -> &'static str {
        match self {
            Self::ScalarHce => SCALAR_EVAL_VERSION,
        }
    }

    pub(super) fn centipawns(self, position: &SearchPosition) -> i32 {
        match self {
            Self::ScalarHce => scalar_centipawns(position),
        }
    }
}

/// Additive material, piece-square and phase terms, maintained with a delta when needed.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct HceAccumulator {
    midgame: i32,
    endgame: i32,
    phase: i32,
}

impl HceAccumulator {
    pub fn from_position(position: &SearchPosition) -> Self {
        let mut accumulator = Self::default();
        for color in Color::ALL {
            for piece in Piece::ALL {
                for square in position.pieces(color, piece) {
                    accumulator.add(
                        PieceSquare {
                            color,
                            piece,
                            square,
                        },
                        1,
                    );
                }
            }
        }
        accumulator
    }

    pub fn apply(&mut self, delta: &PositionDelta) {
        self.update(delta, 1);
    }

    pub fn rollback(&mut self, delta: &PositionDelta) {
        self.update(delta, -1);
    }

    fn update(&mut self, delta: &PositionDelta, direction: i32) {
        for feature in delta.removed() {
            self.add(feature, -direction);
        }
        for feature in delta.added() {
            self.add(feature, direction);
        }
    }

    fn add(&mut self, feature: PieceSquare, direction: i32) {
        let PieceSquare {
            color,
            piece,
            square,
        } = feature;
        let file = square.file() as i32;
        let rank = square.rank().relative_to(color) as i32;
        let center = 14 - (2 * file - 7).abs() - (2 * rank - 7).abs();
        let (mid, end) = match piece {
            Piece::Pawn => (3 * rank + center, 6 * rank),
            Piece::Knight => (4 * center, 3 * center),
            Piece::Bishop => (2 * center, 2 * center),
            Piece::Rook => (2 * rank, center),
            Piece::Queen => (center, 2 * center),
            Piece::King => (-3 * center - 4 * rank, 4 * center),
        };
        let index = piece as usize;
        let sign = if color == Color::White {
            direction
        } else {
            -direction
        };
        self.midgame += sign * (MIDGAME[index] + mid);
        self.endgame += sign * (ENDGAME[index] + end);
        self.phase += direction * PHASE[index];
    }

    /// Evaluate from the side to move. Supply the position corresponding to this accumulator.
    pub fn centipawns(self, position: &SearchPosition) -> i32 {
        let (white_mid, white_end) = structure(position, Color::White);
        let (black_mid, black_end) = structure(position, Color::Black);
        let mid = self.midgame + white_mid - black_mid;
        let end = self.endgame + white_end - black_end;
        let phase = self.phase.clamp(0, PHASE_MAX);
        let white = (mid * phase + end * (PHASE_MAX - phase)) / PHASE_MAX;
        let relative = if position.side_to_move() == Color::White {
            white
        } else {
            -white
        };
        relative.clamp(-20_000, 20_000)
    }
}

/// Full scalar recomputation used by the baseline search at quiet leaves.
pub fn scalar_centipawns(position: &SearchPosition) -> i32 {
    HceAccumulator::from_position(position).centipawns(position)
}

pub(super) fn piece_value(piece: Piece) -> i32 {
    MIDGAME[piece as usize]
}

fn structure(position: &SearchPosition, color: Color) -> (i32, i32) {
    let own = position.occupied_by(color);
    let pawns = position.pieces(color, Piece::Pawn);
    let enemies = position.pieces(!color, Piece::Pawn);
    let king = position.king(color);
    let shelter = position.attacks_from(king, color, Piece::King) & pawns;
    let mut pawns_mid = 0;
    let mut pawns_end = 0;
    for file in 0..8 {
        let mask = BitBoard(FILE_A << file);
        let neighbors = BitBoard((mask.0 << 1) & !FILE_A | (mask.0 >> 1) & !(FILE_A << 7));
        let own_file = pawns & mask;
        if own_file.is_empty() {
            continue;
        }
        let doubled = own_file.len() as i32 - 1;
        let isolated = i32::from((pawns & neighbors).is_empty());
        pawns_mid -= 12 * doubled + 10 * isolated;
        pawns_end -= 16 * doubled + 8 * isolated;
        for square in own_file {
            let rank = square.rank() as u32;
            let ahead = if color == Color::White {
                u64::MAX << ((rank + 1) * 8)
            } else {
                u64::MAX >> ((8 - rank) * 8)
            };
            if (enemies & (mask | neighbors) & BitBoard(ahead)).is_empty() {
                let advance = square.rank().relative_to(color) as i32;
                pawns_mid += 2 * advance;
                pawns_end += 2 * advance * advance;
            }
        }
    }
    let mobility = [Piece::Knight, Piece::Bishop, Piece::Rook, Piece::Queen]
        .into_iter()
        .map(|piece| {
            position
                .pieces(color, piece)
                .into_iter()
                .map(|square| {
                    let targets = position.attacks_from(square, color, piece) - own;
                    targets.len() as i32 * MOBILITY[piece as usize]
                })
                .sum::<i32>()
        })
        .sum::<i32>();
    (
        pawns_mid + mobility + 9 * shelter.len() as i32,
        pawns_end + mobility / 2,
    )
}
