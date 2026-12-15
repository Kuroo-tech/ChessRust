//! Conservative certificates for dead positions and flag-fall adjudication.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

use cozy_chess::{
    BitBoard, Board, Color, Piece, get_bishop_moves, get_king_moves, get_knight_moves,
    get_pawn_attacks, get_rook_moves,
};

use crate::Position;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum MatePossibility {
    Impossible,
    Possible,
    Uncertain,
}

pub(crate) fn dead_position(board: &Board) -> bool {
    (material_precludes_mate(board, Color::White) && material_precludes_mate(board, Color::Black))
        || sealed_pawn_position(board)
}

fn material_precludes_mate(board: &Board, side: Color) -> bool {
    let attackers = board.colors(side) - board.pieces(Piece::King);
    if attackers.is_empty() {
        return true;
    }
    let opposing = board.colors(!side) - board.pieces(Piece::King);
    let bishops = board.pieces(Piece::Bishop);
    if opposing.is_empty()
        && attackers.len() == 1
        && !(attackers & (bishops | board.pieces(Piece::Knight))).is_empty()
    {
        return true;
    }
    let non_kings = attackers | opposing;
    (non_kings - bishops).is_empty()
        && ((bishops & BitBoard::LIGHT_SQUARES).is_empty()
            || (bishops & BitBoard::DARK_SQUARES).is_empty())
}

fn sealed_pawn_position(board: &Board) -> bool {
    let pawns = board.pieces(Piece::Pawn);
    if board.en_passant().is_some()
        || !board.checkers().is_empty()
        || board.occupied().len() != pawns.len() + 2
    {
        return false;
    }

    let pawn_attacks = |side| {
        board
            .colored_pieces(side, Piece::Pawn)
            .into_iter()
            .fold(BitBoard::EMPTY, |squares, pawn| {
                squares | get_pawn_attacks(pawn, side)
            })
    };
    let attacks = [pawn_attacks(Color::White), pawn_attacks(Color::Black)];
    for side in [Color::White, Color::Black] {
        let own = board.colored_pieces(side, Piece::Pawn);
        let enemy = pawns - own;
        let pushes = match side {
            Color::White => BitBoard(own.0 << 8),
            Color::Black => BitBoard(own.0 >> 8),
        };
        if !(pushes - pawns).is_empty() || !(attacks[side as usize] & enemy).is_empty() {
            return false;
        }

        // Ignore the enemy king to overestimate reach. If there is still no pawn
        // capture, no first pawn change or new check (by pawn or king) is possible.
        let inaccessible = own | attacks[!side as usize];
        let mut reachable = board.king(side).bitboard();
        loop {
            let neighbors = reachable
                .into_iter()
                .fold(reachable, |squares, king| squares | get_king_moves(king));
            let next = neighbors - inaccessible;
            if !(next & enemy).is_empty() {
                return false;
            }
            if next == reachable {
                break;
            }
            reachable = next;
        }
    }
    true
}

pub(crate) fn mate_possibility(
    position: &Position,
    attacker: Color,
    would_repeat_fivefold: impl Fn(&Position) -> bool,
) -> MatePossibility {
    let board = &position.board;
    if material_precludes_mate(board, attacker) || sealed_pawn_position(board) {
        return MatePossibility::Impossible;
    }

    // One verified cooperative line suffices to prove possibility. An incomplete
    // search proves nothing about impossibility. Bounds apply to every flag.
    const WIDTH: usize = 96;
    const PLIES: usize = 12;
    let mut frontier = vec![position.clone()];
    let mut visited = BTreeSet::from([position.repetition_hash()]);
    for _ in 0..PLIES {
        let mut next = BTreeMap::new();
        for parent in frontier {
            let found = parent.board.generate_moves(|batch| {
                for mv in batch {
                    let Ok(child) = parent.after_generated(mv) else {
                        continue;
                    };
                    let legal = child.board.generate_moves(|_| true);
                    if !legal {
                        if child.side_to_move() != attacker && child.in_check() {
                            return true;
                        }
                        continue;
                    }
                    let key = child.repetition_hash();
                    if child.halfmove_clock() < 150
                        && !visited.contains(&key)
                        && !would_repeat_fivefold(&child)
                        && !dead_position(&child.board)
                        && !material_precludes_mate(&child.board, attacker)
                    {
                        next.entry(key).or_insert(child);
                    }
                }
                false
            });
            if found {
                return MatePossibility::Possible;
            }
        }
        if next.is_empty() {
            break;
        }
        let mut candidates: Vec<_> = next
            .into_iter()
            .map(|(key, board)| (Reverse(mate_priority(&board.board, attacker)), key, board))
            .collect();
        let mut gap = 1usize;
        while gap < candidates.len() / 3 {
            gap = gap * 3 + 1;
        }
        while gap >= 1 {
            for i in gap..candidates.len() {
                let mut j = i;
                while j >= gap
                    && (candidates[j - gap].0, candidates[j - gap].1)
                        > (candidates[j].0, candidates[j].1)
                {
                    candidates.swap(j - gap, j);
                    j -= gap;
                }
            }
            gap /= 3;
        }
        candidates.truncate(WIDTH);
        visited.extend(candidates.iter().map(|(_, key, _)| *key));
        frontier = candidates.into_iter().map(|(_, _, board)| board).collect();
    }
    MatePossibility::Uncertain
}

fn mate_priority(board: &Board, attacker: Color) -> i32 {
    let target = board.king(!attacker);
    let king = board.king(attacker);
    let distance = (target.file() as i32 - king.file() as i32)
        .abs()
        .max((target.rank() as i32 - king.rank() as i32).abs());
    let neighborhood = get_king_moves(target);
    let blocked = (neighborhood & board.colors(!attacker)).len() as i32;
    let edge = 8 - neighborhood.len() as i32;
    let checks = if board.side_to_move() == attacker {
        0
    } else {
        board.checkers().len() as i32
    };
    let heavy = (board.colors(attacker) & (board.pieces(Piece::Rook) | board.pieces(Piece::Queen)))
        .len() as i32;
    let attacks = |kind, moves: fn(_, _) -> _| {
        board
            .colored_pieces(attacker, kind)
            .into_iter()
            .fold(BitBoard::EMPTY, |squares, from| {
                squares | moves(from, board.occupied())
            })
    };
    let queens = attacks(Piece::Queen, |from, occupied| {
        get_rook_moves(from, occupied) | get_bishop_moves(from, occupied)
    });
    let sliders =
        attacks(Piece::Rook, get_rook_moves) | attacks(Piece::Bishop, get_bishop_moves) | queens;
    let knights = attacks(Piece::Knight, |from, _| get_knight_moves(from));
    let open_cover = (neighborhood & (sliders | knights)).len() as i32;
    let protected_exits = (neighborhood & get_king_moves(king)).len() as i32;
    let shield: i32 = board
        .colored_pieces(!attacker, Piece::Pawn)
        .into_iter()
        .filter(|pawn| (pawn.rank() as i32 - target.rank() as i32).abs() == 1)
        .map(|pawn| {
            let offset = pawn.file() as i32 - target.file() as i32;
            let toward_edge = if (target.file() as i32) >= 4 {
                offset
            } else {
                -offset
            };
            match toward_edge {
                1 | 2 => 5,
                -1 | 0 => 2,
                _ => 0,
            }
        })
        .sum();
    let queen_paths = queens - board.colors(attacker);
    10 * checks + 3 * (blocked + edge + open_cover + protected_exits) - 2 * distance
        + 2 * heavy
        + queen_paths.len() as i32
        - shield
}
