//! Development-only evaluator calibration and reference-engine adapter.

use chess_bot::{MIN_SEARCH_MEMORY_BYTES, SearchBudget, SearchHistory, SearchSignal, search};
use chess_core::{MonotonicMs, Piece, Position, SearchPosition, Variant};
use std::io::{self, BufRead, Write};
use std::time::Instant;

fn score(position: &Position) -> String {
    let state = SearchPosition::from(position);
    // Square ordering is file + 8 * rank. Each of the two masks contains one color.
    let light = 0x55aa_55aa_55aa_55aa;
    let pair = |color| {
        let bishops = state.pieces(color, Piece::Bishop).0;
        i32::from(bishops & light != 0 && bishops & !light != 0)
    };
    format!(
        "{}\t{}",
        chess_bot::scalar_centipawns(&state),
        pair(position.side_to_move()) - pair(!position.side_to_move())
    )
}

fn play(position: &Position, fields: &[&str]) -> String {
    let mut history = SearchHistory::new(position);
    let mut board = position.clone();
    let nodes: u64 = fields[0].parse().unwrap();
    let time: u64 = fields[1].parse().unwrap();
    for notation in &fields[2..] {
        let mv = board.parse_uci(notation).unwrap();
        history.play(mv).unwrap();
        board = board.after(mv).unwrap();
    }
    let budget = SearchBudget {
        max_nodes: nodes,
        max_depth: 64,
        deadline_ms: (time != 0).then_some(MonotonicMs(time)),
        max_memory_bytes: MIN_SEARCH_MEMORY_BYTES + (1 << 18),
        ..SearchBudget::default()
    };
    let start = Instant::now();
    let result = search(&history, budget, || SearchSignal {
        now: MonotonicMs(start.elapsed().as_millis().try_into().unwrap()),
        cancelled: false,
    })
    .unwrap();
    format!(
        "{}\t{}\t{}\t{}\t{:?}\t{}",
        board.uci(result.best_move.unwrap()).unwrap(),
        result.nodes,
        result.completed_depth,
        result.elapsed_ms,
        result.lines.first().map(|line| line.eval),
        result.draw_claim.is_some()
    )
}

fn main() -> io::Result<()> {
    let mut output = io::stdout().lock();
    for line in io::stdin().lock().lines() {
        let line = line?;
        let fields: Vec<_> = line.split('\t').collect();
        let variant = match fields[1] {
            "standard" => Variant::Standard,
            "chess960" => Variant::Chess960,
            _ => panic!("unknown fixture variant"),
        };
        let position = Position::from_variant_fen(variant, fields[2]).unwrap();
        let reply = match fields[0] {
            "score" => score(&position),
            "play" => play(&position, &fields[3..]),
            _ => panic!("unknown fixture operation"),
        };
        writeln!(output, "{reply}")?;
        output.flush()?;
    }
    Ok(())
}
