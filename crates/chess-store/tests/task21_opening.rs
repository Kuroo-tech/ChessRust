use chess_core::{GameId, Position, ScharnaglIndex, import_pgn};
use chess_store::opening::{Counts, Filter, Index, IndexError, Source, Start};

fn game(pgn: &str, id: u128) -> chess_core::GameRecordDto {
    import_pgn(pgn.as_bytes(), |_| GameId(id)).unwrap().games()[0]
        .record()
        .dto()
        .clone()
}

#[test]
fn exact_counts_over_one_thousand_games_and_transpositions() {
    let first = game("1. Nf3 Nf6 2. Ng1 Ng8 3. Nf3 Nf6 4. g3 g6 5. Bg2 *", 0);
    let second = game("[Result \"1-0\"]\n\n1. g3 g6 2. Nf3 Nf6 3. Bg2 1-0", 0);
    let start = Start::Standard;
    let root = start.position();
    let mut index = Index::default();
    for id in 1..=1200 {
        let mut game = if id <= 700 {
            first.clone()
        } else {
            second.clone()
        };
        game.id = format!("{id:032x}");
        index.add(&game, Source::Hotseat).unwrap();
        index.add(&game, Source::Hotseat).unwrap();
    }
    let page = index.page(start, &root, Filter::Personal, None);
    assert_eq!(page.samples.total(), 1200);
    assert_eq!(page.samples.finished(), 500);
    assert_eq!(page.moves.len(), 2);
    assert_eq!(
        page.moves[0],
        (
            "g1f3".into(),
            Counts {
                unfinished: 700,
                ..Counts::default()
            }
        )
    );
    assert_eq!(
        page.moves[1],
        (
            "g2g3".into(),
            Counts {
                white: 500,
                ..Counts::default()
            }
        )
    );
    let mut transposed = root;
    for uci in ["g1f3", "g8f6"] {
        transposed = transposed
            .after(transposed.parse_uci(uci).unwrap())
            .unwrap();
    }
    let page = index.page(start, &transposed, Filter::Personal, None);
    assert_eq!(page.samples.total(), 700);
    assert_eq!(page.moves.len(), 2);
    for uci in ["g2g3", "g7g6"] {
        transposed = transposed
            .after(transposed.parse_uci(uci).unwrap())
            .unwrap();
    }
    let page = index.page(start, &transposed, Filter::Personal, None);
    assert_eq!(page.samples.total(), 1200);
    assert_eq!(page.moves[0].0, "f1g2");
}

#[test]
fn variants_sources_duplicates_and_rebuild_after_invalid_replay() {
    let root = Position::default();
    let start = Start::Standard;
    let imported = Filter::Only(Source::Imported);
    let exact_start = ScharnaglIndex::ORTHODOX_LAYOUT;
    let root960 = Position::chess960(exact_start);
    let start960 = Start::Chess960(exact_start);
    let mut index = Index::default();
    let good = game("[Result \"1/2-1/2\"]\n\n1. e4 e5 1/2-1/2", 1);
    index.add(&good, Source::Imported).unwrap();
    let mut copy = good.clone();
    copy.id = format!("{:032x}", 2);
    index.add(&copy, Source::Imported).unwrap();
    let custom = game(
        "[SetUp \"1\"]\n[FEN \"4k3/8/8/8/8/8/R7/4K3 w - - 0 1\"]\n\n1. Ra3 *",
        3,
    );
    index.add(&custom, Source::Imported).unwrap();
    let pgn = format!(
        "[Variant \"Chess960\"]\n[SetUp \"1\"]\n[FEN \"{root960}\"]\n[Chess960Index \"518\"]\n\n1. e4 *"
    );
    let indexed = game(&pgn, 4);
    index.add(&indexed, Source::Imported).unwrap();
    assert_eq!(index.page(start, &root, imported, None).samples.total(), 1);
    assert_eq!(
        index
            .page(start, &root, Filter::Personal, None)
            .samples
            .total(),
        0
    );
    assert_eq!(
        index
            .page(start960, &root960, imported, None)
            .samples
            .unfinished,
        1
    );
    assert_eq!(
        index.page(start, &root960, imported, None).samples.total(),
        0
    );
    let mut corrupt = game("1. d4 d5 *", 5);
    corrupt.moves[1].uci = "a1a8".into();
    assert_eq!(
        index.add(&corrupt, Source::Imported),
        Err(IndexError::InvalidReplay)
    );
    let mut rebuilt = Index::default();
    rebuilt.add(&good, Source::Imported).unwrap();
    assert_eq!(
        index.page(start, &root, imported, None).moves,
        rebuilt.page(start, &root, imported, None).moves
    );
}
