//! Variant and initial-position identity for the canonical rules.

use serde::{Deserialize, Serialize};

use cozy_chess::{Color, File, Piece, Rank, Square};

use crate::{Position, PositionError};

pub const RULES_VERSION: u16 = 1;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum Variant {
    Standard,
    Chess960,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct ScharnaglIndex(u16);

impl ScharnaglIndex {
    pub const COUNT: u16 = 960;
    pub const ORTHODOX_LAYOUT: Self = Self(518);

    pub fn new(index: u16) -> Result<Self, PositionError> {
        if index < Self::COUNT {
            Ok(Self(index))
        } else {
            Err(PositionError::InvalidIndex)
        }
    }

    pub fn get(self) -> u16 {
        self.0
    }

    pub(crate) fn from_start(position: &Position) -> Option<Self> {
        if position.variant() != Variant::Chess960 {
            return None;
        }
        // Invert the mixed-radix numbering of the White back rank. Confirm the
        // complete starting position afterwards, including counters and rights.
        let at = |file| position.piece_at(Square::new(file, Rank::First));
        let is = |file, piece| at(file) == Some((Color::White, piece));
        let light = (1..8)
            .step_by(2)
            .find(|&i| is(File::ALL[i], Piece::Bishop))?;
        let dark = (0..8)
            .step_by(2)
            .find(|&i| is(File::ALL[i], Piece::Bishop))?;
        let rest = File::ALL
            .into_iter()
            .filter(|f| *f as usize != light && *f as usize != dark);
        let queen = rest.clone().position(|f| is(f, Piece::Queen))?;
        let files = rest
            .enumerate()
            .filter_map(|(i, f)| (i != queen).then_some(f));
        let mut knights = files
            .enumerate()
            .filter_map(|(i, f)| is(f, Piece::Knight).then_some(i));
        let left = knights.next()?;
        let right = knights.next()?;
        let pair = (0..5)
            .flat_map(|a| (a + 1..5).map(move |b| (a, b)))
            .position(|p| p == (left, right))?;
        let index = Self((light / 2 + 4 * (dark / 2) + 16 * queen + 96 * pair) as u16);
        (Position::chess960(index) == *position).then_some(index)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum StartSelection {
    Explicit,
    /// The adapter owns the PRNG and supplies the seed used by that PRNG.
    Random {
        seed: u64,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Chess960Start {
    index: ScharnaglIndex,
    selection: StartSelection,
}

impl Chess960Start {
    pub(crate) fn restored(index: ScharnaglIndex, selection: StartSelection) -> Self {
        Self { index, selection }
    }

    pub fn indexed(index: ScharnaglIndex) -> Self {
        Self {
            index,
            selection: StartSelection::Explicit,
        }
    }

    /// Uniform rejection sampling over a stream of uniform 32-bit words.
    pub fn random(seed: u64, mut next_word: impl FnMut() -> u32) -> Result<Self, PositionError> {
        const COUNT: u32 = ScharnaglIndex::COUNT as u32;
        const REJECT_BELOW: u32 = COUNT.wrapping_neg() % COUNT;
        for _ in 0..32 {
            let word = next_word();
            if word >= REJECT_BELOW {
                return Ok(Self {
                    index: ScharnaglIndex((word % COUNT) as u16),
                    selection: StartSelection::Random { seed },
                });
            }
        }
        Err(PositionError::RandomSourceExhausted)
    }

    pub fn index(self) -> ScharnaglIndex {
        self.index
    }

    pub fn selection(self) -> StartSelection {
        self.selection
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CastleRooks {
    pub king_side: Option<Square>,
    pub queen_side: Option<Square>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CastleSquares {
    pub king_from: Square,
    pub rook_from: Square,
    pub king_to: Square,
    pub rook_to: Square,
}
