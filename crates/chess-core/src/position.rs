//! The canonical board and its variant-specific notation boundaries.

use std::fmt;

use serde::{Deserialize, Serialize};

pub use cozy_chess::{BitBoard, Color, Piece, Square};
use cozy_chess::{Board, File, Move as BackendMove, Rank, get_pawn_attacks, util};

use crate::{CastleRooks, CastleSquares, ScharnaglIndex, Variant};

const MAX_FEN_BYTES: usize = 256;
const MAX_SAN_BYTES: usize = 8;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Promotion {
    Knight,
    Bishop,
    Rook,
    Queen,
}

impl From<Promotion> for Piece {
    fn from(promotion: Promotion) -> Self {
        match promotion {
            Promotion::Knight => Self::Knight,
            Promotion::Bishop => Self::Bishop,
            Promotion::Rook => Self::Rook,
            Promotion::Queen => Self::Queen,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Move {
    Ordinary {
        #[serde(with = "square_name")]
        from: Square,
        #[serde(with = "square_name")]
        to: Square,
    },
    Promotion {
        #[serde(with = "square_name")]
        from: Square,
        #[serde(with = "square_name")]
        to: Square,
        piece: Promotion,
    },
    Castle {
        #[serde(with = "square_name")]
        king: Square,
        #[serde(with = "square_name")]
        rook: Square,
    },
}

mod square_name {
    use super::*;

    pub(super) fn serialize<S: serde::Serializer>(
        square: &Square,
        ser: S,
    ) -> Result<S::Ok, S::Error> {
        ser.collect_str(square)
    }

    pub(super) fn deserialize<'de, D: serde::Deserializer<'de>>(de: D) -> Result<Square, D::Error> {
        String::deserialize(de)?
            .parse()
            .map_err(|_| serde::de::Error::custom("invalid square"))
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PositionError {
    InputTooLong,
    InvalidFen,
    InvalidIndex,
    RandomSourceExhausted,
    InvalidUci,
    InvalidSan,
    IllegalMove,
    CounterOverflow,
}

impl fmt::Display for PositionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::InputTooLong => "notation exceeds its byte limit",
            Self::InvalidFen => "invalid FEN for the selected variant",
            Self::InvalidIndex => "Scharnagl index must be in 0..960",
            Self::RandomSourceExhausted => "random source did not produce a usable sample",
            Self::InvalidUci => "invalid UCI move for the selected variant",
            Self::InvalidSan => "invalid or noncanonical SAN move",
            Self::IllegalMove => "move is illegal in this position",
            Self::CounterOverflow => "FEN counter exceeds its supported range",
        })
    }
}

impl std::error::Error for PositionError {}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Position {
    pub(crate) board: Board,
    variant: Variant,
    // The backend caps its halfmove and fullmove counters at 100 and u16::MAX.
    halfmoves: u64,
    fullmove: u64,
}

impl Default for Position {
    fn default() -> Self {
        Self {
            board: Board::default(),
            variant: Variant::Standard,
            halfmoves: 0,
            fullmove: 1,
        }
    }
}

impl Position {
    pub fn chess960(index: ScharnaglIndex) -> Self {
        Self {
            board: Board::chess960_startpos(u32::from(index.get())),
            variant: Variant::Chess960,
            halfmoves: 0,
            fullmove: 1,
        }
    }

    pub fn scharnagl_index(&self) -> Option<ScharnaglIndex> {
        ScharnaglIndex::from_start(self)
    }

    pub fn variant(&self) -> Variant {
        self.variant
    }

    pub fn from_fen(fen: &str) -> Result<Self, PositionError> {
        Self::from_variant_fen(Variant::Standard, fen)
    }

    /// Standard FEN or Chess960 Shredder-FEN/X-FEN, selected by the caller.
    pub fn from_variant_fen(variant: Variant, fen: &str) -> Result<Self, PositionError> {
        use PositionError::InvalidFen;
        if fen.len() > MAX_FEN_BYTES {
            return Err(PositionError::InputTooLong);
        }
        let mut fields = fen.split(' ');
        let [layout, side, castling, ep, halfmoves, fullmove] =
            std::array::from_fn(|_| fields.next().unwrap_or_default());
        if fields.next().is_some()
            || layout.split('/').count() != 8
            || !layout
                .bytes()
                .all(|c| b"pnbrqkPNBRQK12345678/".contains(&c))
            || layout
                .as_bytes()
                .windows(2)
                .any(|pair| pair.iter().all(u8::is_ascii_digit))
            || !matches!(side, "w" | "b")
            || castling.is_empty()
            || castling.len() > 4
        {
            return Err(InvalidFen);
        }
        let number = |field: &str| {
            if field.is_empty() || !field.bytes().all(|b| b.is_ascii_digit()) {
                return Err(InvalidFen);
            }
            field
                .parse::<u64>()
                .map_err(|_| PositionError::CounterOverflow)
        };
        let halfmoves = number(halfmoves)?;
        let fullmove = number(fullmove)?;
        if fullmove == 0 || (ep != "-" && halfmoves != 0) {
            return Err(InvalidFen);
        }
        let parse = |rights: &str, shredder| {
            Board::from_fen(&format!("{layout} {side} {rights} {ep} 0 1"), shredder)
                .map_err(|_| InvalidFen)
        };
        let board = match variant {
            Variant::Standard => {
                if castling != "-" && !castling.bytes().all(|c| b"KQkq".contains(&c)) {
                    return Err(InvalidFen);
                }
                parse(castling, false)?
            }
            Variant::Chess960 if castling.bytes().any(|c| b"KQkq".contains(&c)) => {
                let bare = parse("-", true)?;
                parse(&xfen_castling_files(&bare, castling)?, true)?
            }
            Variant::Chess960 => parse(castling, true)?,
        };
        for color in [Color::White, Color::Black] {
            let rights = board.castle_rights(color);
            if variant == Variant::Standard
                && (rights.short.is_some() || rights.long.is_some())
                && board.king(color).file() != File::E
            {
                return Err(InvalidFen);
            }
            if minimum_promotions(&board, color) + board.colored_pieces(color, Piece::Pawn).len()
                > 8
            {
                return Err(InvalidFen);
            }
        }
        if cozy_chess::get_king_moves(board.king(Color::White)).has(board.king(Color::Black)) {
            return Err(InvalidFen);
        }
        Ok(Self {
            board,
            variant,
            halfmoves,
            fullmove,
        })
    }

    pub fn side_to_move(&self) -> Color {
        self.board.side_to_move()
    }

    pub fn piece_at(&self, square: Square) -> Option<(Color, Piece)> {
        Some((self.board.color_on(square)?, self.board.piece_on(square)?))
    }

    pub fn castle_rooks(&self, color: Color) -> CastleRooks {
        castle_rooks(&self.board, color)
    }

    /// Both pieces move atomically. Either pair of endpoints may be identical.
    pub fn castle_squares(&self, mv: Move) -> Result<CastleSquares, PositionError> {
        let Move::Castle { king, rook } = mv else {
            return Err(PositionError::IllegalMove);
        };
        self.validate(mv)?;
        let (king_to, rook_to) = if rook.file() > king.file() {
            (File::G, File::F)
        } else {
            (File::C, File::D)
        };
        Ok(CastleSquares {
            king_from: king,
            rook_from: rook,
            king_to: Square::new(king_to, king.rank()),
            rook_to: Square::new(rook_to, king.rank()),
        })
    }

    pub fn halfmove_clock(&self) -> u64 {
        self.halfmoves
    }

    pub fn fullmove_number(&self) -> u64 {
        self.fullmove
    }

    pub fn in_check(&self) -> bool {
        !self.board.checkers().is_empty()
    }

    pub fn legal_moves(&self) -> Vec<Move> {
        let mut moves = Vec::new();
        self.board.generate_moves(|batch| {
            moves.extend(batch.into_iter().map(|mv| self.decode(mv)));
            false
        });
        moves
    }

    /// Parse Standard UCI (king destination) or UCI_Chess960 (rook origin).
    pub fn parse_uci(&self, text: &str) -> Result<Move, PositionError> {
        self.parse_uci_raw(text).map(|(mv, _)| mv)
    }

    pub(crate) fn parse_uci_raw(&self, text: &str) -> Result<(Move, BackendMove), PositionError> {
        if text.len() > 5 {
            return Err(PositionError::InputTooLong);
        }
        if !is_uci_syntax(text) {
            return Err(PositionError::InvalidUci);
        }
        let raw = match self.variant {
            Variant::Standard => util::parse_uci_move(&self.board, text),
            Variant::Chess960 => text.parse::<BackendMove>(),
        }
        .map_err(|_| PositionError::InvalidUci)?;
        if !self.board.is_legal(raw) {
            return Err(PositionError::IllegalMove);
        }
        if self.format_uci(raw) != text {
            return Err(PositionError::InvalidUci);
        }
        Ok((self.decode(raw), raw))
    }

    pub fn parse_san(&self, text: &str) -> Result<Move, PositionError> {
        if text.len() > MAX_SAN_BYTES {
            return Err(PositionError::InputTooLong);
        }
        let raw = util::parse_san_move(&self.board, text).map_err(|_| PositionError::InvalidSan)?;
        if self.format_san(raw) != text {
            return Err(PositionError::InvalidSan);
        }
        Ok(self.decode(raw))
    }

    pub fn uci(&self, mv: Move) -> Result<String, PositionError> {
        let raw = self.validate(mv)?;
        Ok(self.format_uci(raw))
    }

    pub(crate) fn format_uci(&self, raw: BackendMove) -> String {
        match self.variant {
            Variant::Standard => util::display_uci_move(&self.board, raw).to_string(),
            Variant::Chess960 => raw.to_string(),
        }
    }

    pub fn san(&self, mv: Move) -> Result<String, PositionError> {
        let raw = self.validate(mv)?;
        Ok(self.format_san(raw))
    }

    pub(crate) fn format_san(&self, raw: BackendMove) -> String {
        util::display_san_move(&self.board, raw).to_string()
    }

    pub fn after(&self, mv: Move) -> Result<Self, PositionError> {
        self.after_generated(self.validate(mv)?)
    }

    pub(crate) fn after_generated(&self, raw: BackendMove) -> Result<Self, PositionError> {
        let mut next = self.clone();
        next.halfmoves = if self.board.piece_on(raw.from) == Some(Piece::Pawn)
            || self.board.color_on(raw.to) == Some(!self.side_to_move())
        {
            0
        } else {
            self.halfmoves
                .checked_add(1)
                .ok_or(PositionError::CounterOverflow)?
        };
        if self.side_to_move() == Color::Black {
            next.fullmove = self
                .fullmove
                .checked_add(1)
                .ok_or(PositionError::CounterOverflow)?;
        }
        next.board.play_unchecked(raw);
        // Normalize unused backend counters so FEN round trips preserve equality.
        next.board.set_halfmove_clock(0);
        next.board.set_fullmove_number(1);
        Ok(next)
    }

    /// A deterministic accelerator for repetition lookup. Compare positions on a hash hit.
    pub fn repetition_hash(&self) -> u64 {
        repetition_hash(&self.board, self.variant)
    }

    pub fn same_for_repetition(&self, other: &Self) -> bool {
        self.variant == other.variant
            && self.repetition_hash() == other.repetition_hash()
            && self.board.same_position(&other.board)
    }

    /// FEN position fields for repetition, excluding counters and unusable en passant.
    /// The caller must include the variant when using these fields as an identity.
    pub fn repetition_fen(&self) -> String {
        let fen = self.to_string();
        let fields = fen.rsplitn(3, ' ').nth(2).unwrap_or(&fen);
        if !has_legal_ep(&self.board)
            && let Some((position, ep)) = fields.rsplit_once(' ')
            && ep != "-"
        {
            return format!("{position} -");
        }
        fields.to_owned()
    }

    fn decode(&self, mv: BackendMove) -> Move {
        decode_move(&self.board, mv)
    }

    pub(crate) fn validate(&self, mv: Move) -> Result<BackendMove, PositionError> {
        let raw = encode_move(mv);
        if !self.board.is_legal(raw) || self.decode(raw) != mv {
            return Err(PositionError::IllegalMove);
        }
        Ok(raw)
    }
}

pub(crate) fn castle_rooks(board: &Board, color: Color) -> CastleRooks {
    let rights = board.castle_rights(color);
    let square = |file| Square::new(file, Rank::First.relative_to(color));
    CastleRooks {
        king_side: rights.short.map(square),
        queen_side: rights.long.map(square),
    }
}

pub(crate) fn en_passant_square(board: &Board) -> Option<Square> {
    let rank = Rank::Sixth.relative_to(board.side_to_move());
    board.en_passant().map(|file| Square::new(file, rank))
}

pub(crate) fn repetition_hash(board: &Board, variant: Variant) -> u64 {
    let board_hash = if has_legal_ep(board) {
        board.hash()
    } else {
        board.hash_without_ep()
    };
    match variant {
        Variant::Standard => board_hash,
        Variant::Chess960 => board_hash ^ 0xeac0_3c62_76e7_5a8d,
    }
}

fn has_legal_ep(board: &Board) -> bool {
    let side = board.side_to_move();
    en_passant_square(board).is_some_and(|to| {
        let attackers = get_pawn_attacks(to, !side) & board.colored_pieces(side, Piece::Pawn);
        attackers.into_iter().any(|from| {
            board.is_legal(BackendMove {
                from,
                to,
                promotion: None,
            })
        })
    })
}

pub(crate) fn encode_move(mv: Move) -> BackendMove {
    let (from, to, promotion) = match mv {
        Move::Ordinary { from, to } => (from, to, None),
        Move::Promotion { from, to, piece } => (from, to, Some(piece.into())),
        Move::Castle { king, rook } => (king, rook, None),
    };
    BackendMove {
        from,
        to,
        promotion,
    }
}

impl Promotion {
    fn from_piece(piece: Piece) -> Option<Self> {
        match piece {
            Piece::Knight => Some(Self::Knight),
            Piece::Bishop => Some(Self::Bishop),
            Piece::Rook => Some(Self::Rook),
            Piece::Queen => Some(Self::Queen),
            _ => None,
        }
    }
}

pub(crate) fn is_uci_syntax(text: &str) -> bool {
    matches!(
        text.as_bytes(),
        [b'a'..=b'h', b'1'..=b'8', b'a'..=b'h', b'1'..=b'8']
            | [
                b'a'..=b'h',
                b'1'..=b'8',
                b'a'..=b'h',
                b'1'..=b'8',
                b'n' | b'b' | b'r' | b'q'
            ]
    )
}

pub(crate) fn decode_move(board: &Board, mv: BackendMove) -> Move {
    let BackendMove {
        from,
        to,
        promotion,
    } = mv;
    if let Some(piece) = promotion.and_then(Promotion::from_piece) {
        Move::Promotion { from, to, piece }
    } else if board.color_on(to) == Some(board.side_to_move()) {
        Move::Castle {
            king: from,
            rook: to,
        }
    } else {
        Move::Ordinary { from, to }
    }
}

// X-FEN side symbols identify the outermost rook on the specified side.
// An inner rights-bearing rook must be named by file. The Shredder parser
// subsequently validates rook identity and rejects more than one right per side.
fn xfen_castling_files(board: &Board, rights: &str) -> Result<String, PositionError> {
    rights
        .chars()
        .map(|token| {
            let color = if token.is_ascii_uppercase() {
                Color::White
            } else {
                Color::Black
            };
            let king = board.king(color).file();
            let back_rank = Rank::First.relative_to(color);
            let rooks = board.colored_pieces(color, Piece::Rook) & back_rank.bitboard();
            let files = rooks.into_iter().map(Square::file);
            let file = match token.to_ascii_lowercase() {
                'k' => files.filter(|&file| file > king).max(),
                'q' => files.filter(|&file| file < king).min(),
                'a'..='h' => token.to_ascii_lowercase().try_into().ok(),
                _ => None,
            }
            .ok_or(PositionError::InvalidFen)?;
            let letter = char::from(file);
            Ok(if color == Color::White {
                letter.to_ascii_uppercase()
            } else {
                letter
            })
        })
        .collect()
}

fn minimum_promotions(board: &Board, color: Color) -> u32 {
    let excess = |piece, starting: u32| {
        board
            .colored_pieces(color, piece)
            .len()
            .saturating_sub(starting)
    };
    let bishops = board.colored_pieces(color, Piece::Bishop);
    excess(Piece::Queen, 1)
        + excess(Piece::Rook, 2)
        + excess(Piece::Knight, 2)
        + (bishops & BitBoard::LIGHT_SQUARES).len().saturating_sub(1)
        + (bishops & BitBoard::DARK_SQUARES).len().saturating_sub(1)
}

impl fmt::Display for Position {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let fen = match self.variant {
            Variant::Standard => self.board.to_string(),
            Variant::Chess960 => format!("{:#}", self.board),
        };
        let (fields, _) = fen.rsplit_once(" 0 1").ok_or(fmt::Error)?;
        write!(
            f,
            "{fields} {} {}",
            self.halfmove_clock(),
            self.fullmove_number()
        )
    }
}
