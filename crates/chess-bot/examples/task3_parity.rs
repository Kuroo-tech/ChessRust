//! Development-only probe for differential and browser checks of both variants.

use chess_core::*;

const ID: GameId = GameId(960);
const KIWIPETE: &str = "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1";
const FRC_333: &str = "1rqbkrbn/1ppppp1p/1n6/p1N3p1/8/2P4P/PP1PPPP1/1RQBKRBN w FBfb - 0 9";
#[cfg(not(target_arch = "wasm32"))]
const FRC_404: &str = "rbbqn1kr/pp2p1pp/6n1/2pp1p2/2P4P/P7/BP1PPPP1/R1BQNNKR w HAha - 0 9";

fn board(variant: Variant, fen: &str) -> Position {
    Position::from_variant_fen(variant, fen).unwrap()
}

fn index(value: u16) -> ScharnaglIndex {
    ScharnaglIndex::new(value).unwrap()
}

fn start(position: StartPosition) -> ChessGame {
    ChessGame::start(StartGame {
        game_id: ID,
        expected_revision: Revision(0),
        mode: GameMode::Casual,
        position,
        time_control: Some(TimeControl {
            base_ms: 10_000,
            increment_ms: 5,
        }),
        now: MonotonicMs(0),
    })
    .unwrap()
}

fn play(game: &mut ChessGame, mv: Move) {
    game.apply(GameCommand {
        game_id: ID,
        expected_revision: game.revision(),
        now: MonotonicMs(game.revision().0 * 20),
        action: Action::Play {
            mv,
            provenance: MoveProvenance::Human,
        },
    })
    .unwrap();
}

fn perft(position: &Position, depth: u8) -> u64 {
    if depth == 0 {
        return 1;
    }
    let moves = position.legal_moves();
    if depth == 1 {
        return moves.len() as u64;
    }
    moves
        .into_iter()
        .map(|mv| perft(&position.after(mv).unwrap(), depth - 1))
        .sum()
}

#[cfg_attr(
    all(target_arch = "wasm32", feature = "web-worker"),
    wasm_bindgen::prelude::wasm_bindgen
)]
pub fn parity() -> String {
    use std::fmt::Write;
    let mut trace = String::new();
    for number in 0..ScharnaglIndex::COUNT {
        let position = Position::chess960(index(number));
        assert_eq!(position.scharnagl_index(), Some(index(number)));
        writeln!(
            trace,
            "{number} | {position} | {} | {}",
            position.repetition_hash(),
            position.legal_moves().len()
        )
        .unwrap();
    }
    for (variant, fen, moves) in [
        (
            Variant::Standard,
            "4k3/8/8/8/8/8/8/4K2R w K - 0 1",
            &["e1g1"][..],
        ),
        (
            Variant::Chess960,
            "4k3/8/8/8/8/8/8/5KR1 w K - 0 1",
            &["f1g1"][..],
        ),
        (
            Variant::Chess960,
            "5kr1/8/8/8/8/8/8/4K3 b k - 0 1",
            &["f8g8"][..],
        ),
        (
            Variant::Chess960,
            "4k3/8/8/8/8/8/8/6KR w H - 0 1",
            &["g1h1"][..],
        ),
        (
            Variant::Chess960,
            "4k3/8/8/8/8/8/8/4KR2 w F - 0 1",
            &["e1f1"][..],
        ),
        (
            Variant::Chess960,
            "4k3/8/8/3pP3/8/8/8/4K3 w - d6 0 70000",
            &["e5d6"][..],
        ),
        (
            Variant::Chess960,
            "4k3/8/8/8/8/8/p7/1R2K3 b - - 149 1",
            &["a2b1n"][..],
        ),
    ] {
        let mut game = start(StartPosition::Custom(board(variant, fen)));
        for text in moves {
            let mv = game.position().parse_uci(text).unwrap();
            assert_eq!(
                game.position().parse_san(&game.position().san(mv).unwrap()),
                Ok(mv)
            );
            let geometry = game.position().castle_squares(mv);
            play(&mut game, mv);
            let record = game.moves().last().unwrap();
            writeln!(
                trace,
                "{variant:?} | {} | {} | {:?} | {} | {} | {:?}",
                record.uci,
                record.san,
                geometry,
                record.fen_after,
                game.history_hash(),
                game.status()
            )
            .unwrap();
        }
    }
    for (name, position, depth) in [
        ("Standard Start", Position::default(), 4),
        ("Standard Kiwipete", board(Variant::Standard, KIWIPETE), 3),
        ("Chess960 333", board(Variant::Chess960, FRC_333), 4),
    ] {
        writeln!(
            trace,
            "{name} | depth {depth} | {}",
            perft(&position, depth)
        )
        .unwrap();
    }
    let mut seed = 0x9acc_c18d_3048_610b_u64;
    let mut checksum = 0_u64;
    let mut plies = 0;
    for (variant, position) in [
        (Variant::Standard, StartPosition::Standard),
        (
            Variant::Chess960,
            StartPosition::Chess960(Chess960Start::indexed(index(518))),
        ),
        (
            Variant::Chess960,
            StartPosition::Chess960(Chess960Start::indexed(index(108))),
        ),
        (
            Variant::Chess960,
            StartPosition::Chess960(Chess960Start::indexed(index(952))),
        ),
    ] {
        let mut game = start(position);
        for _ in 0..80 {
            if game.status() != GameStatus::Ongoing {
                break;
            }
            let moves = game.position().legal_moves();
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            let mv = moves[(seed % moves.len() as u64) as usize];
            play(&mut game, mv);
            let last = game.moves().last().unwrap();
            assert_eq!(board(variant, &last.fen_after), *game.position());
            checksum = checksum.rotate_left(11) ^ game.history_hash();
            plies += 1;
        }
    }
    writeln!(trace, "{plies} replayed plies | {checksum:016x}").unwrap();
    let malformed =
        Position::from_variant_fen(Variant::Chess960, "4k3/8/8/8/8/8/8/4K2R w KH - 0 1");
    assert_eq!(malformed, Err(PositionError::InvalidFen));
    writeln!(trace, "malformed rights {malformed:?}").unwrap();
    trace
}

#[cfg(not(target_arch = "wasm32"))]
fn main() {
    match std::env::args().nth(1).as_deref() {
        Some("--positions") => positions(),
        Some("--benchmark") => benchmark(),
        None => print!("{}", parity()),
        _ => panic!("expected --positions or --benchmark"),
    }
}

#[cfg(target_arch = "wasm32")]
fn main() {}

#[cfg(not(target_arch = "wasm32"))]
fn positions() {
    use std::io::{self, Write};
    let mut output = io::BufWriter::new(io::stdout().lock());
    for line in io::stdin().lines() {
        let line = line.unwrap();
        let fields: Vec<_> = line.split('\t').collect();
        match fields.as_slice() {
            ["start", value] => {
                let position = Position::chess960(index(value.parse().unwrap()));
                writeln!(
                    output,
                    "{position}\t{}",
                    position.scharnagl_index().unwrap().get()
                )
                .unwrap();
            }
            [variant @ ("standard" | "chess960"), depth, fen] => {
                let variant = if *variant == "standard" {
                    Variant::Standard
                } else {
                    Variant::Chess960
                };
                let position = board(variant, fen);
                writeln!(
                    output,
                    "{}\t{position}",
                    perft(&position, depth.parse().unwrap())
                )
                .unwrap();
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
            }
            _ => panic!("unexpected probe input"),
        }
        writeln!(output).unwrap();
        output.flush().unwrap();
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn benchmark() {
    use std::time::Instant;
    println!("fixture,depth,sample,nodes,elapsed_ns");
    for (name, position, depth, expected) in [
        ("start", Position::default(), 4, 197281),
        ("kiwipete", board(Variant::Standard, KIWIPETE), 3, 97862),
        ("chess960-333", board(Variant::Chess960, FRC_333), 4, 287739),
        ("chess960-404", board(Variant::Chess960, FRC_404), 4, 890435),
    ] {
        for sample in 0..=30 {
            let start = Instant::now();
            let nodes = perft(std::hint::black_box(&position), depth);
            let nanos = start.elapsed().as_nanos();
            assert_eq!(nodes, expected);
            println!("{name},{depth},{sample},{nodes},{nanos}");
        }
    }
}
