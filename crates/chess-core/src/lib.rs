//! Canonical chess rules and the preserved Task 1 feasibility probes.

mod adjudication;
mod clock;
pub mod corpus;
mod game;
mod pgn;
mod position;
mod queue;
mod rating;
mod record;
pub mod review_data;
mod search_position;
pub mod trainer;
mod tree;
pub mod universe;
mod variant;
pub mod worker;

pub use clock::*;
use cozy_chess::{Board, Move as ProbeMove, util};
pub use game::*;
pub use pgn::*;
pub use position::*;
pub use queue::*;
pub use rating::*;
pub use record::*;
pub use search_position::*;
pub use tree::*;
pub use variant::*;

pub const PROBE_KEY: &str = "task-1";

pub fn probe_rules() -> Result<&'static str, &'static str> {
    let mut standard = Board::default();
    let pawn = util::parse_uci_move(&standard, "e2e4").map_err(|_| "Standard UCI")?;
    if standard.is_legal("e2e5".parse().map_err(|_| "negative fixture")?)
        || util::display_san_move(&standard, pawn).to_string() != "e4"
    {
        return Err("Standard legality or SAN");
    }
    standard.try_play(pawn).map_err(|_| "Standard move")?;
    if standard.piece_on(Square::E4) != Some(Piece::Pawn) {
        return Err("Standard board transition");
    }

    let mut orthodox_castle =
        Board::from_fen("4k3/8/8/8/8/8/8/4K2R w K - 0 1", false).map_err(|_| "Standard FEN")?;
    let castle =
        util::parse_uci_move(&orthodox_castle, "e1g1").map_err(|_| "Standard castle UCI")?;
    if castle.to != Square::H1
        || util::display_uci_move(&orthodox_castle, castle).to_string() != "e1g1"
    {
        return Err("Standard castling encoding");
    }
    orthodox_castle
        .try_play(castle)
        .map_err(|_| "Standard castle")?;

    let start = Board::chess960_startpos(0);
    if start == Board::default() || Board::chess960_startpos(518) != Board::default() {
        return Err("Chess960 index");
    }
    let fen = "4k3/8/8/8/8/8/8/5KR1 w G - 0 1";
    let mut exchange = Board::from_fen(fen, true).map_err(|_| "Chess960 FEN")?;
    let mv: ProbeMove = "f1g1".parse().map_err(|_| "Chess960 UCI")?;
    if format!("{exchange:#}") != fen
        || util::display_san_move(&exchange, mv).to_string() != "O-O"
        || mv.to_string() != "f1g1"
    {
        return Err("Chess960 notation");
    }
    exchange
        .try_play(mv)
        .map_err(|_| "Chess960 exchange castle")?;
    if exchange.piece_on(Square::G1) != Some(Piece::King)
        || exchange.piece_on(Square::F1) != Some(Piece::Rook)
    {
        return Err("Chess960 exchange transition");
    }

    let under_attack = Board::from_fen("4k1r1/8/8/8/8/8/8/5KR1 w G - 0 1", true)
        .map_err(|_| "Chess960 negative FEN")?;
    if under_attack.is_legal(mv) {
        return Err("Chess960 castle into attack");
    }
    Ok("standard+chess960")
}

#[cfg(feature = "pgn-spike")]
pub fn probe_pgn() -> Result<&'static str, &'static str> {
    use rusty_chess_notation::{Game, Notation};

    // Fixed input only. Task 4 owns bounds and replay against cozy-chess.
    let pgn = "[Result \"*\"]\n\n1. e4 (1. d4 d5 (1... Nf6)) e5 2. Nf3 *";
    let game = Game::from_pgn(Some(Notation::San), pgn).map_err(|_| "PGN parse")?;
    let written = game.to_pgn(Notation::San).map_err(|_| "PGN write")?;
    let reparsed = Game::from_pgn(Some(Notation::San), &written).map_err(|_| "PGN reparse")?;
    if game.moves().len() != 3
        || reparsed.moves().len() != 3
        || written.matches('(').count() != 2
        || !written.contains("Nf6")
        || reparsed.to_pgn(Notation::San).map_err(|_| "PGN rewrite")? != written
    {
        return Err("PGN nested RAV round trip");
    }
    Ok("pgn+rav")
}

#[cfg(test)]
mod tests {
    #[test]
    fn variants_and_castling() {
        assert_eq!(super::probe_rules(), Ok("standard+chess960"));
    }

    #[cfg(feature = "pgn-spike")]
    #[test]
    fn pgn_nested_variation() {
        assert_eq!(super::probe_pgn(), Ok("pgn+rav"));
    }
}
