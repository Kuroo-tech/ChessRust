//! Development-only review parity and paired search measurements.

use std::fmt::Write;

use chess_bot::review::{Profile, ReviewJob, Step};
use chess_bot::{SearchBudget, SearchHistory, SearchSignal, search};
use chess_core::{Color, GameId, MonotonicMs, Variant, import_pgn};
#[cfg(target_arch = "wasm32")]
use wasm_bindgen::prelude::*;

const FIXTURES: [(&str, &str, &str); 4] = [
    (
        "missed-mate",
        "7k/5Q2/6K1/8/8/8/8/8 w - - 0 1",
        "1. Qe6 1/2-1/2",
    ),
    (
        "tactic",
        "4k3/8/8/3q4/3R4/8/8/4K3 w - - 0 1",
        "1. Rd2 Qxd2+ 2. Kxd2 1/2-1/2",
    ),
    (
        "sacrifice",
        "8/8/8/Q7/2n2K1k/8/2R3r1/8 w - - 0 1",
        "1. Qg5+ *",
    ),
    (
        "quiet",
        "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w - - 0 1",
        "1. e4 e5 2. Nf3 Nc6 3. Bb5 a6 *",
    ),
];

fn fixed() -> SearchSignal {
    SearchSignal {
        now: MonotonicMs(0),
        cancelled: false,
    }
}

#[cfg_attr(target_arch = "wasm32", wasm_bindgen)]
pub fn parity() -> String {
    let mut output = String::new();
    for variant in [Variant::Standard, Variant::Chess960] {
        for (case, (name, fen, moves)) in FIXTURES.iter().enumerate() {
            let tag = if variant == Variant::Chess960 {
                "[Variant \"Chess960\"]\n"
            } else {
                ""
            };
            let pgn = format!("{tag}[SetUp \"1\"]\n[FEN \"{fen}\"]\n\n{moves}");
            let imported = import_pgn(pgn.as_bytes(), |_| GameId(case as u128)).unwrap();
            let record = imported.games()[0].record();
            for profile in [Profile::Quick, Profile::Standard, Profile::Deep] {
                let mut job = ReviewJob::mainline(record, profile, None).unwrap();
                let mut polls = 0;
                assert_eq!(
                    job.step(|| {
                        polls += 1;
                        SearchSignal {
                            cancelled: polls == 50,
                            ..fixed()
                        }
                    })
                    .unwrap(),
                    Step::Cancelled
                );
                let checkpoint = job.into_checkpoint();
                assert_eq!(checkpoint.progress().0, 0);
                let mut job = ReviewJob::mainline(record, profile, Some(checkpoint)).unwrap();
                while job.step(fixed).unwrap() != Step::Complete {}
                let report = job.checkpoint();
                assert_eq!(report.progress().0, report.progress().1);
                writeln!(
                    output,
                    "{variant:?}\t{name}\t{profile:?}\t{:?}\t{}",
                    report.progress(),
                    report.puzzles().len()
                )
                .unwrap();
                for ply in report.reports() {
                    let best = ply
                        .best
                        .as_ref()
                        .map(|line| (line.mover_score, line.white_score, line.bound, line.mate));
                    let played = ply
                        .played
                        .as_ref()
                        .map(|line| (line.mover_score, line.bound, line.mate));
                    writeln!(
                        output,
                        "{}\t{:?}\t{:?}\t{:?}\t{:?}\t{}\t{}\t{}",
                        ply.ply,
                        ply.mover,
                        ply.class(),
                        best,
                        played,
                        ply.evidence_depth,
                        ply.total_nodes,
                        ply.outside_multi_pv
                    )
                    .unwrap();
                }
                for mover in [Color::White, Color::Black] {
                    let coverage = report.coverage(mover);
                    writeln!(
                        output,
                        "coverage\t{mover:?}\t{}\t{}\t{:?}",
                        coverage.classified,
                        coverage.eligible,
                        coverage.accuracy.map(|x| (x * 1e6).round() as u64)
                    )
                    .unwrap();
                }
            }
        }
    }
    output
}

#[cfg_attr(target_arch = "wasm32", wasm_bindgen)]
pub fn benchmark() -> String {
    use chess_core::corpus::Corpus;
    let corpus = Corpus::load_verified(
        include_bytes!("../../../assets/bot-corpus/v1/manifest.json"),
        include_bytes!("../../../assets/bot-corpus/v1/games.jsonl"),
        include_str!("../../../assets/bot-corpus/v1/manifest.sha256"),
    )
    .unwrap();
    let clock = clock();
    let signal = || SearchSignal {
        now: MonotonicMs(clock()),
        cancelled: false,
    };
    let mut output = String::from(
        "variant\tprofile\tply\tnodes\tsearch_ms\tstep_ms\tdepth\tresult\tbaseline_nodes\tbaseline_ms\tbaseline_depth\tdiscovery_best_agrees\treference_nodes\treference_ms\treference_depth\treference_best_agrees\tmemory_bytes\n",
    );
    for variant in [Variant::Standard, Variant::Chess960] {
        let game = corpus
            .page(None, Some(variant), 0)
            .into_iter()
            .min_by_key(|x| x.plies.abs_diff(60))
            .unwrap();
        let game = corpus.game(&game.id).unwrap();
        let record = game.record();
        for profile in [Profile::Quick, Profile::Standard, Profile::Deep] {
            let limits = profile.limits();
            let depth = match profile {
                Profile::Quick => 2,
                Profile::Standard => 3,
                Profile::Deep => 4,
            };
            let mut job = ReviewJob::mainline(record, profile, None).unwrap();
            let mut history = SearchHistory::new(record.initial_position());
            let mut position = record.initial_position().clone();
            for (index, entry) in record.dto().moves.iter().enumerate() {
                let start = clock();
                assert_eq!(job.step(signal).unwrap(), Step::Advanced);
                let elapsed = clock() - start;
                let ply = &job.checkpoint().reports()[index];
                let mut baseline = None;
                let mut reference = None;
                if index < 30 {
                    for (deeper, slot) in [(false, &mut baseline), (true, &mut reference)] {
                        let now = clock();
                        *slot = Some(
                            search(
                                &history,
                                SearchBudget {
                                    max_nodes: if deeper {
                                        limits.nodes
                                    } else {
                                        limits.nodes * 3 / 5
                                    },
                                    max_depth: depth + u8::from(deeper),
                                    deadline_ms: Some(MonotonicMs(now + limits.wall_ms)),
                                    multi_pv: 5,
                                    max_memory_bytes: limits.memory_bytes,
                                    thread_cap: 1,
                                },
                                signal,
                            )
                            .unwrap(),
                        );
                    }
                }
                let best = ply.best.as_ref().and_then(|line| line.pv.first()).copied();
                let label = ply.class().map_or_else(
                    || format!("{:?}", ply.assessment),
                    |class| format!("{class:?}"),
                );
                let stats = |data: &Option<chess_bot::SearchResult>| {
                    data.as_ref().map_or_else(
                        || "-\t-\t-\t-".to_owned(),
                        |result| {
                            let agreement = if result.completed_depth == 0 || best.is_none() {
                                "-"
                            } else if best == result.best_move {
                                "yes"
                            } else {
                                "no"
                            };
                            format!(
                                "{}\t{}\t{}\t{agreement}",
                                result.nodes, result.elapsed_ms, result.completed_depth
                            )
                        },
                    )
                };
                writeln!(
                    output,
                    "{variant:?}\t{profile:?}\t{}\t{}\t{}\t{elapsed}\t{}\t{label}\t{}\t{}\t{}",
                    ply.ply,
                    ply.total_nodes,
                    ply.total_wall_ms,
                    ply.evidence_depth,
                    stats(&baseline),
                    stats(&reference),
                    ply.initial_search.map_or(0, |work| work.memory_bytes)
                )
                .unwrap();
                let mv = position.parse_uci(&entry.uci).unwrap();
                position = position.after(mv).unwrap();
                history.play(mv).unwrap();
            }
        }
    }
    output
}

#[cfg(not(target_arch = "wasm32"))]
fn clock() -> impl Fn() -> u64 {
    let start = std::time::Instant::now();
    move || start.elapsed().as_millis() as u64
}

#[cfg(target_arch = "wasm32")]
fn clock() -> impl Fn() -> u64 {
    use wasm_bindgen::JsCast;
    let worker: web_sys::DedicatedWorkerGlobalScope = js_sys::global().unchecked_into();
    let performance = worker.performance().unwrap();
    move || performance.now() as u64
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen]
pub fn linear_memory_bytes() -> u32 {
    use wasm_bindgen::JsCast;
    let memory: js_sys::WebAssembly::Memory = wasm_bindgen::memory().unchecked_into();
    let buffer: js_sys::ArrayBuffer = memory.buffer().unchecked_into();
    buffer.byte_length()
}

fn main() {
    if std::env::args().nth(1).as_deref() == Some("bench") {
        print!("{}", benchmark());
    } else {
        print!("{}", parity());
    }
}
