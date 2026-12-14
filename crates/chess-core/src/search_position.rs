//! Bounded search snapshots over the canonical bitboards.

use cozy_chess::{
    Board, Move as BackendMove, get_bishop_moves, get_king_moves, get_knight_moves,
    get_pawn_attacks, get_rook_moves,
};

use crate::game::board_terminal;
use crate::position::{castle_rooks, decode_move, en_passant_square, encode_move, repetition_hash};
use crate::{
    BitBoard, CastleRooks, Color, Move, Outcome, Piece, Position, PositionError, Square, Variant,
};

/// Bit layout is from-square, to-square, promotion. Castling targets the rook origin.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct CompactMove(u16);

impl CompactMove {
    fn new(mv: BackendMove) -> Self {
        let promotion = mv.promotion.map_or(0, |piece| piece as u16);
        Self(mv.from as u16 | (mv.to as u16) << 6 | promotion << 12)
    }

    fn raw(self) -> BackendMove {
        BackendMove {
            from: Square::index((self.0 & 63) as usize),
            to: Square::index(((self.0 >> 6) & 63) as usize),
            promotion: match self.0 >> 12 {
                1 => Some(Piece::Knight),
                2 => Some(Piece::Bishop),
                3 => Some(Piece::Rook),
                4 => Some(Piece::Queen),
                _ => None,
            },
        }
    }

    pub fn promotion(self) -> Option<Piece> {
        self.raw().promotion
    }
}

/// A copy-make search position. Only the halfmove counter affects board outcomes.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SearchPosition {
    board: Board,
    variant: Variant,
    halfmoves: u8,
    key: u64,
}

impl From<&Position> for SearchPosition {
    fn from(position: &Position) -> Self {
        Self {
            board: position.board.clone(),
            halfmoves: position.halfmove_clock().min(150) as u8,
            variant: position.variant(),
            key: position.repetition_hash(),
        }
    }
}

impl SearchPosition {
    pub fn variant(&self) -> Variant {
        self.variant
    }

    pub fn side_to_move(&self) -> Color {
        self.board.side_to_move()
    }

    pub fn halfmove_clock(&self) -> u8 {
        self.halfmoves
    }

    pub fn repetition_hash(&self) -> u64 {
        self.key
    }

    pub fn same_for_repetition(&self, other: &Self) -> bool {
        self.key == other.key
            && self.variant == other.variant
            && self.board.same_position(&other.board)
    }

    pub fn in_check(&self) -> bool {
        !self.board.checkers().is_empty()
    }

    /// Adjudicate the board using the legal-move probe and exact history count.
    pub fn terminal(&self, has_legal_moves: bool, repetitions: u8) -> Option<Outcome> {
        board_terminal(
            &self.board,
            u64::from(self.halfmoves),
            usize::from(repetitions),
            has_legal_moves,
        )
    }

    /// Visits each legal move once. Return true to stop generation.
    pub fn visit_legal_moves(&self, mut visit: impl FnMut(CompactMove) -> bool) -> bool {
        self.board
            .generate_moves(|batch| batch.into_iter().any(|mv| visit(CompactMove::new(mv))))
    }

    pub fn canonical_move(&self, mv: CompactMove) -> Result<Move, PositionError> {
        let raw = mv.raw();
        if !self.board.is_legal(raw) {
            return Err(PositionError::IllegalMove);
        }
        Ok(decode_move(&self.board, raw))
    }

    pub fn play(&self, mv: Move) -> Result<Self, PositionError> {
        let compact = CompactMove::new(encode_move(mv));
        if decode_move(&self.board, compact.raw()) != mv {
            return Err(PositionError::IllegalMove);
        }
        self.after(compact)
    }

    pub fn compact_move(&self, mv: Move) -> Result<CompactMove, PositionError> {
        let compact = CompactMove::new(encode_move(mv));
        if self.canonical_move(compact)? != mv {
            return Err(PositionError::IllegalMove);
        }
        Ok(compact)
    }

    pub fn after(&self, mv: CompactMove) -> Result<Self, PositionError> {
        let raw = mv.raw();
        let mut board = self.board.clone();
        board
            .try_play(raw)
            .map_err(|_| PositionError::IllegalMove)?;
        let halfmoves = if self.board.piece_on(raw.from) == Some(Piece::Pawn)
            || self.board.color_on(raw.to) == Some(!self.side_to_move())
        {
            0
        } else {
            (self.halfmoves + 1).min(150)
        };
        let key = repetition_hash(&board, self.variant);
        Ok(Self {
            board,
            variant: self.variant,
            halfmoves,
            key,
        })
    }

    pub fn captured_piece(&self, mv: CompactMove) -> Option<Piece> {
        let raw = mv.raw();
        if self.board.color_on(raw.to) == Some(!self.side_to_move()) {
            self.board.piece_on(raw.to)
        } else if en_passant_square(&self.board) == Some(raw.to)
            && self.board.piece_on(raw.from) == Some(Piece::Pawn)
        {
            Some(Piece::Pawn)
        } else {
            None
        }
    }

    pub fn pieces(&self, color: Color, piece: Piece) -> BitBoard {
        self.board.colored_pieces(color, piece)
    }

    pub fn occupied_by(&self, color: Color) -> BitBoard {
        self.board.colors(color)
    }

    pub fn king(&self, color: Color) -> Square {
        self.board.king(color)
    }

    pub fn attacks_from(&self, from: Square, color: Color, piece: Piece) -> BitBoard {
        let occupied = self.board.occupied();
        match piece {
            Piece::Pawn => get_pawn_attacks(from, color),
            Piece::Knight => get_knight_moves(from),
            Piece::Bishop => get_bishop_moves(from, occupied),
            Piece::Rook => get_rook_moves(from, occupied),
            Piece::Queen => get_bishop_moves(from, occupied) | get_rook_moves(from, occupied),
            Piece::King => get_king_moves(from),
        }
    }

    /// Construct a delta for consumers that maintain incremental features.
    pub fn after_with_delta(
        &self,
        mv: CompactMove,
    ) -> Result<(Self, PositionDelta), PositionError> {
        let next = self.after(mv)?;
        let delta = PositionDelta::from_transition(self, &next);
        Ok((next, delta))
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PieceSquare {
    pub color: Color,
    pub piece: Piece,
    pub square: Square,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PositionContext {
    pub side: Color,
    /// Squares for white and black, respectively. Consumers choose their king buckets.
    pub kings: [Square; 2],
    pub castling: [CastleRooks; 2],
    pub en_passant: Option<Square>,
    pub halfmoves: u8,
    pub repetition_hash: u64,
}

impl From<&SearchPosition> for PositionContext {
    fn from(position: &SearchPosition) -> Self {
        Self {
            side: position.side_to_move(),
            kings: Color::ALL.map(|color| position.king(color)),
            castling: Color::ALL.map(|color| castle_rooks(&position.board, color)),
            en_passant: en_passant_square(&position.board),
            halfmoves: position.halfmove_clock(),
            repetition_hash: position.repetition_hash(),
        }
    }
}

/// The bitboard feature differences of one legal move. Unchanged pieces, such as a
/// rook already on its Chess960 castling destination, have no delta entries.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PositionDelta {
    removed: [Option<PieceSquare>; 2],
    added: [Option<PieceSquare>; 2],
    pub before: PositionContext,
    pub after: PositionContext,
}

impl PositionDelta {
    fn from_transition(from: &SearchPosition, to: &SearchPosition) -> Self {
        let mut removed = [None; 2];
        let mut added = [None; 2];
        let mut remove = removed.iter_mut();
        let mut add = added.iter_mut();
        for color in Color::ALL {
            for piece in Piece::ALL {
                let before = from.pieces(color, piece);
                let after = to.pieces(color, piece);
                for (square, slot) in (before - after).into_iter().zip(remove.by_ref()) {
                    *slot = Some(PieceSquare {
                        color,
                        piece,
                        square,
                    });
                }
                for (square, slot) in (after - before).into_iter().zip(add.by_ref()) {
                    *slot = Some(PieceSquare {
                        color,
                        piece,
                        square,
                    });
                }
            }
        }
        Self {
            removed,
            added,
            before: from.into(),
            after: to.into(),
        }
    }

    pub fn removed(&self) -> impl Iterator<Item = PieceSquare> + '_ {
        self.removed.iter().copied().flatten()
    }

    pub fn added(&self) -> impl Iterator<Item = PieceSquare> + '_ {
        self.added.iter().copied().flatten()
    }

    pub fn captured(&self) -> Option<PieceSquare> {
        self.removed()
            .find(|feature| feature.color == self.after.side)
    }

    pub fn promotion(&self) -> Option<PieceSquare> {
        let pawn_removed = self
            .removed()
            .any(|f| f.color == self.before.side && f.piece == Piece::Pawn);
        if pawn_removed {
            self.added()
                .find(|f| f.color == self.before.side && f.piece != Piece::Pawn)
        } else {
            None
        }
    }
}
