//! Development-only Standard rules probe for native/reference and browser parity.

use chess_core::*;

const ID: GameId = GameId(23);
const START: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
const KIWIPETE: &str = "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1";

#[cfg_attr(
    all(target_arch = "wasm32", feature = "web-worker"),
    wasm_bindgen::prelude::wasm_bindgen
)]
pub fn parity() -> String {
    use std::fmt::Write;

    let mut trace = String::new();
    for (fen, depth) in [(START, 4), (KIWIPETE, 3)] {
        let position = Position::from_fen(fen).unwrap();
        writeln!(
            trace,
            "{fen} | {} | {}",
            position.repetition_hash(),
            perft(&position, depth)
        )
        .unwrap();
    }
    for (fen, moves, action, base) in [
        (
            "r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1",
            &["e1g1", "e8c8"][..],
            Action::Abort,
            100,
        ),
        (
            "4k3/8/8/3pP3/8/8/8/4K3 w - d6 0 2",
            &["e5d6", "e8d7"][..],
            Action::Abort,
            100,
        ),
        (
            "1r2k3/P7/8/8/8/8/8/4K3 w - - 0 1",
            &["a7b8n"][..],
            Action::Abort,
            100,
        ),
        (
            START,
            &["g1f3", "g8f6", "f3g1", "f6g8", "g1f3", "g8f6", "f3g1"][..],
            Action::ClaimDraw {
                claim: DrawClaim::ThreefoldRepetition,
                proposed: Some(Move::Ordinary {
                    from: Square::F6,
                    to: Square::G8,
                }),
            },
            100,
        ),
        (
            "7k/8/5KQ1/8/8/8/8/8 w - - 149 1",
            &["g6g7"][..],
            Action::Abort,
            100,
        ),
        ("k7/8/K7/8/8/8/7b/6R1 w - - 0 1", &[][..], Action::Flag, 99),
        (
            "8/8/8/8/8/5n2/5K2/5B1k b - - 0 1",
            &[][..],
            Action::Flag,
            99,
        ),
        ("r3k3/8/8/8/8/8/8/4K3 b - - 0 1", &[][..], Action::Flag, 99),
        (START, &[][..], Action::Flag, 99),
    ] {
        let mut game = ChessGame::start(StartGame {
            game_id: ID,
            expected_revision: Revision(0),
            mode: GameMode::Casual,
            position: StartPosition::Custom(Position::from_fen(fen).unwrap()),
            time_control: Some(TimeControl {
                base_ms: base,
                increment_ms: 2,
            }),
            now: MonotonicMs(0),
        })
        .unwrap();
        for (ply, uci) in moves.iter().enumerate() {
            let mv = game.position().parse_uci(uci).unwrap();
            command(
                &mut game,
                Action::Play {
                    mv,
                    provenance: MoveProvenance::Human,
                },
                ply as u64 + 1,
            )
            .unwrap();
            let last = game.moves().last().unwrap();
            writeln!(
                trace,
                "{} | {} | {} | {} | {:?} | {}",
                last.uci,
                last.san,
                last.fen_after,
                game.position().repetition_hash(),
                last.clock_after_ms,
                game.repetition_count()
            )
            .unwrap();
        }
        let before = game.clone();
        let stale = game.apply(GameCommand {
            game_id: ID,
            expected_revision: Revision(u64::MAX),
            now: MonotonicMs(0),
            action,
        });
        assert_eq!(game, before);
        let result = command(&mut game, action, 99);
        writeln!(
            trace,
            "stale={stale:?} | result={result:?} | status={:?} | {}",
            game.status(),
            game.position()
        )
        .unwrap();
    }
    let mut seed = 0x36cc_8818_a10e_5c6d_u64;
    let mut checksum = 0_u64;
    let mut plies = 0;
    for _ in 0..8 {
        let mut position = Position::default();
        for _ in 0..64 {
            let moves = position.legal_moves();
            if moves.is_empty() {
                break;
            }
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            let mv = moves[(seed % moves.len() as u64) as usize];
            assert_eq!(position.parse_san(&position.san(mv).unwrap()), Ok(mv));
            position = position.after(mv).unwrap();
            assert_eq!(Position::from_fen(&position.to_string()).unwrap(), position);
            checksum = checksum.rotate_left(7) ^ position.repetition_hash();
            plies += 1;
        }
    }
    writeln!(trace, "{plies} seeded replay plies | hash {checksum:016x}").unwrap();
    for malformed in ["", "4k3/8/8/8/8/8/8/3K3R w K - 0 1", &"a".repeat(257)] {
        writeln!(trace, "{:?}", Position::from_fen(malformed)).unwrap();
    }
    trace
}

fn command(game: &mut ChessGame, action: Action, now: u64) -> Result<GameTransition, GameError> {
    game.apply(GameCommand {
        game_id: ID,
        expected_revision: game.revision(),
        now: MonotonicMs(now),
        action,
    })
}

fn perft(position: &Position, depth: u32) -> u64 {
    let moves = position.legal_moves();
    if depth == 1 {
        return moves.len() as u64;
    }
    moves
        .into_iter()
        .map(|mv| perft(&position.after(mv).unwrap(), depth - 1))
        .sum()
}

#[cfg(not(target_arch = "wasm32"))]
fn main() {
    match std::env::args().nth(1).as_deref() {
        Some("--positions") => compare_positions(),
        Some("--benchmark") => benchmark(),
        None => print!("{}", parity()),
        _ => panic!("expected --positions or --benchmark"),
    }
}

#[cfg(target_arch = "wasm32")]
fn main() {}

#[cfg(not(target_arch = "wasm32"))]
fn compare_positions() {
    use std::io::{self, Write};

    let mut output = io::BufWriter::new(io::stdout().lock());
    for line in io::stdin().lines() {
        let line = line.unwrap();
        let position = Position::from_fen(&line).unwrap();
        for mv in position.legal_moves() {
            writeln!(
                output,
                "{}\t{}\t{}",
                position.uci(mv).unwrap(),
                position.san(mv).unwrap(),
                position.after(mv).unwrap()
            )
            .unwrap();
        }
        writeln!(output).unwrap();
        output.flush().unwrap();
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn benchmark() {
    use std::time::Instant;

    println!("fixture,depth,sample,nodes,elapsed_ns");
    for (name, fen, depth, expected) in [
        ("start", START, 4, 197281),
        ("kiwipete", KIWIPETE, 3, 97862),
    ] {
        let position = Position::from_fen(fen).unwrap();
        // First run is reported separately as sample zero. Remaining 30 are warm.
        for sample in 0..=30 {
            let start = Instant::now();
            let nodes = perft(std::hint::black_box(&position), depth);
            let nanos = start.elapsed().as_nanos();
            assert_eq!(nodes, expected);
            println!("{name},{depth},{sample},{nodes},{nanos}");
        }
    }
}
