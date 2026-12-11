//! Development-only PGN, DTO and variation trace for native/browser comparison.

use chess_core::*;

const FIXTURE: &str = "[Event \"Café thử\"]\r\n[Date \"2024.03.??\"]\r\n[Result \"*\"]\r\n\r\n1.e4! (1.d4 {main branch} d5 (1... Nf6 $6)) e5 2.Nf3 *\r\n\r\n[Variant \"Chess960\"]\r\n[SetUp \"1\"]\r\n[FEN \"4k3/P7/8/8/8/8/8/5KR1 w G - 0 5\"]\r\n[Result \"*\"]\r\n\r\n5.O-O (5.a8=N $3) Kd7 6.a8=N *\r\n";

fn import(input: &[u8]) -> Result<ImportedPgn, PgnError> {
    import_pgn(input, |n| GameId(n as u128))
}

fn hex(hash: RecordHash) -> String {
    hash.into_iter().map(|byte| format!("{byte:02x}")).collect()
}

#[cfg_attr(
    all(target_arch = "wasm32", feature = "web-worker"),
    wasm_bindgen::prelude::wasm_bindgen
)]
pub fn parity() -> String {
    use std::fmt::Write as _;

    let document = import(FIXTURE.as_bytes()).unwrap();
    assert_eq!(document.original(), FIXTURE.as_bytes());
    let mut trace = String::new();
    for game in document.games() {
        let record = game.record();
        let tree = game.tree();
        let (encoded_record, encoded_tree) = (record.to_json().unwrap(), tree.to_json().unwrap());
        assert_eq!(RecordedGame::from_json(&encoded_record).unwrap(), *record);
        assert_eq!(
            AnalysisTree::from_json(record, &encoded_tree).unwrap(),
            *tree
        );
        writeln!(
            trace,
            "{:?} | {} | {} | {}",
            record.dto().variant,
            hex(record.hash()),
            record.final_position(),
            tree.len()
        )
        .unwrap();
        writeln!(trace, "{}", tree.export_annotated_pgn(record).unwrap()).unwrap();
        let mut study = tree.clone();
        let branch = study.node(ROOT_NODE).unwrap().dto().children[1];
        study.promote_branch(branch).unwrap();
        assert_eq!(study.to_dto().game_hash, record.hash());
        let pgn = study.export_annotated_pgn(record).unwrap();
        let restored = import(pgn.as_bytes()).unwrap();
        writeln!(
            trace,
            "promoted {} | record unchanged {}",
            restored.games()[0].record().dto().moves[0].uci,
            hex(record.hash())
        )
        .unwrap();
    }

    for bad in ["[Result \"1-0\"] 1.e4 *", "1.e4 (1.Nf9) *", "1.e4 $256 *"] {
        writeln!(trace, "{:?}", import(bad.as_bytes()).unwrap_err()).unwrap();
    }
    let deep = format!(
        "1.e4{}{} *",
        " (1.d4".repeat(MAX_RAV_DEPTH + 1),
        ")".repeat(MAX_RAV_DEPTH + 1)
    );
    writeln!(trace, "depth {:?}", import(deep.as_bytes()).unwrap_err()).unwrap();
    let mut seed = 0x1780_abb3_09fa_98cf_u64;
    let mut accepted = 0;
    let mut rejected = 0;
    for _ in 0..512 {
        let mut input = FIXTURE.as_bytes().to_vec();
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        let at = (seed % input.len() as u64) as usize;
        input[at] = (seed >> 31) as u8;
        match import(&input) {
            Ok(found) => {
                assert_eq!(found.original(), input);
                accepted += 1;
            }
            Err(e) => {
                rejected += 1;
                if rejected <= 12 {
                    writeln!(trace, "{e:?}").unwrap();
                }
            }
        }
    }
    writeln!(
        trace,
        "Mutation summary {accepted} accepted | {rejected} rejected"
    )
    .unwrap();
    trace
}

#[cfg(not(target_arch = "wasm32"))]
fn main() {
    match std::env::args().nth(1).as_deref() {
        Some("--original") => print!("{FIXTURE}"),
        Some("--export") => {
            for entry in import(FIXTURE.as_bytes()).unwrap().games() {
                println!(
                    "{}",
                    entry.tree().export_annotated_pgn(entry.record()).unwrap()
                );
            }
        }
        Some("--benchmark") => benchmark(),
        None => print!("{}", parity()),
        _ => panic!("expected --original, --export or --benchmark"),
    }
}

#[cfg(target_arch = "wasm32")]
fn main() {}

#[cfg(not(target_arch = "wasm32"))]
fn benchmark() {
    use std::time::Instant;
    let batch = FIXTURE.repeat(64);
    println!("sample,input_bytes,games,nodes,import_ns,export_ns,export_bytes");
    for sample in 0..=30 {
        let start = Instant::now();
        let document = import(std::hint::black_box(batch.as_bytes())).unwrap();
        let import_ns = start.elapsed().as_nanos();
        let start = Instant::now();
        let mut exported = 0;
        for entry in document.games() {
            exported += entry
                .tree()
                .export_annotated_pgn(entry.record())
                .unwrap()
                .len();
        }
        let export_ns = start.elapsed().as_nanos();
        let nodes: usize = document.games().iter().map(|game| game.tree().len()).sum();
        let games = document.games().len();
        assert_eq!(games, 128);
        println!(
            "{sample},{},{games},{nodes},{import_ns},{export_ns},{exported}",
            batch.len()
        );
    }
}
