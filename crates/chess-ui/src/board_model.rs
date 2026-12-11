//! View geometry and legal-transition descriptions. No move is committed here.
use chess_core::{Color, Move, Piece, Position, Square};

pub(crate) fn at(index: usize, facing: Color) -> Square {
    Square::ALL[if facing == Color::White {
        index ^ 56
    } else {
        index ^ 7
    }]
}

pub(crate) fn index(square: Square, facing: Color) -> usize {
    square as usize ^ if facing == Color::White { 56 } else { 7 }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Travel {
    pub from: Square,
    pub to: Square,
    pub piece: Piece,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Transition {
    pub moving: [Option<Travel>; 2],
    pub capture: Option<(Square, Color, Piece)>,
    pub side: Color,
}

impl Transition {
    pub fn legal(before: &Position, mv: Move) -> Option<Self> {
        let side = before.side_to_move();
        let travel = |from, to| {
            Some(Travel {
                from,
                to,
                piece: before.piece_at(from)?.1,
            })
        };
        let (moving, capture) = match mv {
            Move::Castle { .. } => {
                let castle = before.castle_squares(mv).ok()?;
                (
                    [
                        travel(castle.king_from, castle.king_to),
                        travel(castle.rook_from, castle.rook_to),
                    ],
                    None,
                )
            }
            Move::Ordinary { from, to } | Move::Promotion { from, to, .. } => {
                before.after(mv).ok()?;
                let motion = travel(from, to)?;
                // A validated diagonal pawn move to an empty square is en passant.
                let victim = if motion.piece == Piece::Pawn
                    && from.file() != to.file()
                    && before.piece_at(to).is_none()
                {
                    Square::new(to.file(), from.rank())
                } else {
                    to
                };
                let captured = before
                    .piece_at(victim)
                    .map(|(color, piece)| (victim, color, piece));
                ([Some(motion), None], captured)
            }
        };
        Some(Self {
            moving,
            capture,
            side,
        })
    }

    pub fn target(self, from: Square, to: Square) -> bool {
        self.moving[0].is_some_and(|travel| travel.from == from && travel.to == to)
    }
}

pub(crate) fn material(position: &Position) -> i32 {
    Square::ALL
        .into_iter()
        .filter_map(|square| position.piece_at(square))
        .map(|(color, piece)| {
            let value = match piece {
                Piece::Pawn => 1,
                Piece::Knight | Piece::Bishop => 3,
                Piece::Rook => 5,
                Piece::Queen => 9,
                Piece::King => 0,
            };
            if color == Color::White { value } else { -value }
        })
        .sum()
}

pub(crate) fn record_transition(
    variant: chess_core::Variant,
    fen: &str,
    mv: Move,
) -> Option<Transition> {
    Transition::legal(&Position::from_variant_fen(variant, fen).ok()?, mv)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chess_core::Variant;

    #[test]
    fn orientation_round_trips_every_square() {
        for side in [Color::White, Color::Black] {
            for slot in 0..64 {
                assert_eq!(index(at(slot, side), side), slot);
            }
        }
        assert_eq!(at(0, Color::White), Square::A8);
        assert_eq!(at(0, Color::Black), Square::H1);
    }

    #[test]
    fn chess960_stationary_pieces_and_swap() {
        for (rank, uci, ends) in [
            (
                "6KR",
                "g1h1",
                [(Square::G1, Square::G1), (Square::H1, Square::F1)],
            ),
            (
                "4KR2",
                "e1f1",
                [(Square::E1, Square::G1), (Square::F1, Square::F1)],
            ),
            (
                "5KR1",
                "f1g1",
                [(Square::F1, Square::G1), (Square::G1, Square::F1)],
            ),
        ] {
            let rook = uci.as_bytes()[2].to_ascii_uppercase() as char;
            let before = Position::from_variant_fen(
                Variant::Chess960,
                &format!("k7/8/8/8/8/8/8/{rank} w {rook} - 0 1"),
            )
            .unwrap();
            let mv = before.parse_uci(uci).unwrap();
            let transition = Transition::legal(&before, mv).unwrap();
            let after = before.after(mv).unwrap();
            assert_eq!(transition.capture, None);
            for (travel, (from, to)) in transition.moving.into_iter().flatten().zip(ends) {
                assert_eq!((travel.from, travel.to), (from, to));
                assert_eq!(after.piece_at(to), Some((Color::White, travel.piece)));
            }
        }
    }

    #[test]
    fn captures_and_promotion_follow_the_canonical_position() {
        let before =
            Position::from_variant_fen(Variant::Standard, "k7/8/8/3pP3/8/8/8/7K w - d6 0 2")
                .unwrap();
        let ep = before.parse_uci("e5d6").unwrap();
        assert_eq!(
            Transition::legal(&before, ep).unwrap().capture,
            Some((Square::D5, Color::Black, Piece::Pawn))
        );
        assert_eq!(material(&before.after(ep).unwrap()), 1);
        let before =
            Position::from_variant_fen(Variant::Standard, "1r5k/P7/8/8/8/8/8/7K w - - 0 1")
                .unwrap();
        let promote = before.parse_uci("a7b8n").unwrap();
        let transition =
            record_transition(Variant::Standard, &before.to_string(), promote).unwrap();
        assert!(transition.target(Square::A7, Square::B8));
        assert_eq!(transition.moving[0].unwrap().piece, Piece::Pawn);
        assert_eq!(
            transition.capture,
            Some((Square::B8, Color::Black, Piece::Rook))
        );
        assert_eq!(
            before.after(promote).unwrap().piece_at(Square::B8),
            Some((Color::White, Piece::Knight))
        );
    }
}
