//! Development-only scalar parity, reference and performance entry points.
#[cfg(target_arch = "wasm32")]
use wasm_bindgen::prelude::*;

use std::fmt::Write;

use chess_bot::{MIN_SEARCH_MEMORY_BYTES, SearchBudget, SearchHistory, SearchSignal, search};
use chess_core::{MonotonicMs, Position, ScharnaglIndex, Variant};

const MATE: &str = "7k/5Q2/6K1/8/8/8/8/8 w - - 0 1";
const QUEEN_CAPTURE: &str = "4k3/8/8/3q4/3R4/8/8/4K3 w - - 0 1";
const KIWIPETE: &str = "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1";

fn budget(nodes: u64, depth: u8, multi_pv: u8) -> SearchBudget {
    SearchBudget {
        max_nodes: nodes,
        max_depth: depth,
        multi_pv,
        max_memory_bytes: MIN_SEARCH_MEMORY_BYTES + (1 << 18),
        ..SearchBudget::default()
    }
}

fn fixed() -> SearchSignal {
    SearchSignal {
        now: MonotonicMs(0),
        cancelled: false,
    }
}

fn trace(
    output: &mut String,
    label: &str,
    root: &Position,
    history: &SearchHistory,
    budget: SearchBudget,
    sample: impl FnMut() -> SearchSignal,
) {
    let result = search(history, budget, sample).unwrap();
    let best = result
        .best_move
        .map_or_else(|| "-".into(), |mv| root.uci(mv).unwrap());
    writeln!(
        output,
        "{label}\t{best}\t{}\t{}\t{:?}\t{:?}\t{:?}\t{:?}",
        result.completed_depth,
        result.nodes,
        result.status,
        result.terminal,
        result.terminal_eval,
        result.draw_claim
    )
    .unwrap();
    for line in result.lines {
        let mut position = root.clone();
        let mut path = Vec::new();
        for mv in line.pv {
            path.push(position.uci(mv).unwrap());
            position = position.after(mv).unwrap();
        }
        writeln!(
            output,
            "line\t{:?}\t{:?}\t{}",
            line.bound,
            line.eval,
            path.join(" ")
        )
        .unwrap();
    }
}

fn positions() -> [(&'static str, Position); 3] {
    [
        ("standard", Position::default()),
        ("kiwipete", Position::from_fen(KIWIPETE).unwrap()),
        (
            "chess960-333",
            Position::chess960(ScharnaglIndex::new(333).unwrap()),
        ),
    ]
}

#[cfg_attr(target_arch = "wasm32", wasm_bindgen)]
pub fn parity() -> String {
    let mut output = String::new();
    for (label, fen, variant) in [
        ("mate", MATE, Variant::Standard),
        ("hanging-queen", QUEEN_CAPTURE, Variant::Standard),
        (
            "quiet-evasion",
            "7k/8/6K1/8/8/8/8/7R b - - 0 1",
            Variant::Standard,
        ),
        (
            "stalemate",
            "7k/5Q2/6K1/8/8/8/8/8 b - - 0 1",
            Variant::Standard,
        ),
        ("dead", "4k3/8/8/8/8/8/6B1/4K3 w - - 0 1", Variant::Standard),
        (
            "castle-exchange",
            "4k3/8/8/8/8/8/8/5KR1 w G - 0 1",
            Variant::Chess960,
        ),
        ("ep", "4k3/8/8/3pP3/8/8/8/4K3 w - d6 0 1", Variant::Standard),
        (
            "promotion",
            "1r2k3/P7/8/8/8/8/8/4K3 w - - 0 1",
            Variant::Standard,
        ),
    ] {
        let root = Position::from_variant_fen(variant, fen).unwrap();
        trace(
            &mut output,
            label,
            &root,
            &SearchHistory::new(&root),
            budget(3_000, 3, 5),
            fixed,
        );
    }
    for (label, fen, variant, text) in [
        (
            "delta-castle",
            "4k3/8/8/8/8/8/8/5KR1 w G - 0 1",
            Variant::Chess960,
            "f1g1",
        ),
        (
            "delta-ep",
            "4k3/8/8/3pP3/8/8/8/4K3 w - d6 0 1",
            Variant::Standard,
            "e5d6",
        ),
        (
            "delta-promotion",
            "1r2k3/P7/8/8/8/8/8/4K3 w - - 0 1",
            Variant::Standard,
            "a7b8n",
        ),
    ] {
        let root = Position::from_variant_fen(variant, fen).unwrap();
        let before = chess_core::SearchPosition::from(&root);
        let target = root.parse_uci(text).unwrap();
        before.visit_legal_moves(|mv| {
            if before.canonical_move(mv) != Ok(target) {
                return false;
            }
            let (after, delta) = before.after_with_delta(mv).unwrap();
            let original = chess_bot::HceAccumulator::from_position(&before);
            let mut state = original;
            state.apply(&delta);
            assert_eq!(state, chess_bot::HceAccumulator::from_position(&after));
            writeln!(
                output,
                "{label}\t{}\t{}\t{}\t{}\t{}",
                delta.removed().count(),
                delta.added().count(),
                delta.before.repetition_hash,
                delta.after.repetition_hash,
                state.centipawns(&after)
            )
            .unwrap();
            state.rollback(&delta);
            assert_eq!(state, original);
            true
        });
    }
    let mut position = Position::default();
    let mut history = SearchHistory::new(&position);
    for cycle in 1..=4 {
        for move_text in ["g1f3", "g8f6", "f3g1", "f6g8"] {
            let mv = position.parse_uci(move_text).unwrap();
            history.play(mv).unwrap();
            position = position.after(mv).unwrap();
        }
        if cycle >= 2 {
            trace(
                &mut output,
                &format!("repetition-{cycle}"),
                &position,
                &history,
                budget(800, 2, 3),
                fixed,
            );
        }
    }
    for (label, root) in positions() {
        trace(
            &mut output,
            label,
            &root,
            &SearchHistory::new(&root),
            budget(2_000, 7, 3),
            fixed,
        );
    }
    let root = Position::default();
    let history = SearchHistory::new(&root);
    let mut samples = 0;
    trace(
        &mut output,
        "cancel",
        &root,
        &history,
        budget(2_000, 7, 3),
        || {
            samples += 1;
            SearchSignal {
                cancelled: samples == 100,
                ..fixed()
            }
        },
    );
    let mut samples = 0;
    trace(
        &mut output,
        "deadline",
        &root,
        &history,
        SearchBudget {
            deadline_ms: Some(MonotonicMs(110)),
            ..budget(2_000, 7, 3)
        },
        || {
            samples += 1;
            SearchSignal {
                now: MonotonicMs(samples),
                ..fixed()
            }
        },
    );
    output
}

#[cfg(target_arch = "wasm32")]
fn clock() -> impl Fn() -> f64 {
    use wasm_bindgen::JsCast;
    let performance = js_sys::Reflect::get(&js_sys::global(), &"performance".into()).unwrap();
    let now = js_sys::Reflect::get(&performance, &"now".into())
        .unwrap()
        .dyn_into::<js_sys::Function>()
        .unwrap();
    move || now.call0(&performance).unwrap().as_f64().unwrap()
}

#[cfg(not(target_arch = "wasm32"))]
fn clock() -> impl Fn() -> f64 {
    let start = std::time::Instant::now();
    move || start.elapsed().as_secs_f64() * 1_000.0
}

#[cfg_attr(target_arch = "wasm32", wasm_bindgen)]
pub fn benchmark(samples: u32) -> String {
    let now = clock();
    let mut output = String::from(
        "fixture,mode,sample,depth,nodes,elapsed_ms,nps,memory_bytes,tt_bytes,tt_hits,tt_cutoffs,status\n",
    );
    for (label, position) in positions() {
        let history = SearchHistory::new(&position);
        for timed in [false, true] {
            let mode = if timed { "fixed-time" } else { "fixed-node" };
            for sample in 0..=samples {
                let start = now();
                let deadline_ms = timed.then(|| MonotonicMs(start as u64 + 35));
                let result = search(
                    &history,
                    SearchBudget {
                        deadline_ms,
                        ..budget(if timed { 500_000 } else { 12_000 }, 9, 1)
                    },
                    || SearchSignal {
                        now: MonotonicMs(now() as u64),
                        cancelled: false,
                    },
                )
                .unwrap();
                let elapsed = now() - start;
                let nps = result.nodes as f64 * 1_000.0 / elapsed;
                writeln!(
                    output,
                    "{label},{mode},{sample},{},{},{elapsed:.6},{nps:.0},{},{},{},{},{:?}",
                    result.completed_depth,
                    result.nodes,
                    result.memory_bytes,
                    result.tt_bytes,
                    result.tt_hits,
                    result.tt_cutoffs,
                    result.status
                )
                .unwrap();
            }
        }
    }
    output
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen]
pub fn linear_memory_bytes() -> u32 {
    use wasm_bindgen::JsCast;
    let memory = wasm_bindgen::memory()
        .dyn_into::<js_sys::WebAssembly::Memory>()
        .unwrap();
    memory
        .buffer()
        .dyn_into::<js_sys::ArrayBuffer>()
        .unwrap()
        .byte_length()
}

#[cfg(not(target_arch = "wasm32"))]
fn probe(args: &[String]) {
    let [variant, fen, nodes, depth, prior @ ..] = args else {
        panic!("probe requires variant, FEN, nodes, depth and optional UCI history");
    };
    let variant = if variant == "960" {
        Variant::Chess960
    } else {
        Variant::Standard
    };
    let mut position = Position::from_variant_fen(variant, fen).unwrap();
    let mut history = SearchHistory::new(&position);
    for text in prior {
        let mv = position.parse_uci(text).unwrap();
        history.play(mv).unwrap();
        position = position.after(mv).unwrap();
    }
    let mut moves: Vec<_> = position
        .legal_moves()
        .into_iter()
        .map(|mv| position.uci(mv).unwrap())
        .collect();
    moves.sort_unstable();
    println!("legal\t{}", moves.join(" "));
    let mut output = String::new();
    trace(
        &mut output,
        "result",
        &position,
        &history,
        budget(nodes.parse().unwrap(), depth.parse().unwrap(), 3),
        fixed,
    );
    print!("{output}");
}

#[cfg(not(target_arch = "wasm32"))]
fn main() {
    let args: Vec<_> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("benchmark") => print!("{}", benchmark(args[1].parse().unwrap())),
        Some("probe") => probe(&args[1..]),
        _ => print!("{}", parity()),
    }
}

#[cfg(target_arch = "wasm32")]
fn main() {}
