use chess_core::*;

const RAW: &str = "\u{feff}% escaped line\r\n[Event \"Café \\\"mở\\\" \\\\ Club\"]\r\n[White \"An\"]\r\n[WhiteElo \"1780\"]\r\n[Date \"2025.06.??\"]\r\n[TimeControl \"300+2\"]\r\n[OfficialMatch \"inert\"]\r\n[Result \"*\"]\r\n\r\n1.e4! (1.d4 {dòng chính} d5 (1... {English} Nf6 $6)) e5 ;note } text\r\n2.Nf3 *\r\n{tail}\r\n\r\n[Variant \"Chess960\"]\r\n[SetUp \"1\"]\r\n[FEN \"4k3/P7/8/8/8/8/8/5KR1 w K - 0 5\"]\r\n[Result \"*\"]\r\n\r\n5.O-O (5.a8=N $3) Kd7 6.a8=N *\r\n";

fn import(input: &str) -> ImportedPgn {
    import_pgn(input.as_bytes(), |i| GameId(i as u128)).unwrap()
}

fn id() -> GameId {
    GameId(0x8e21c7a700a7ddeffdeba5f4604ad53d)
}

fn played(game: &mut ChessGame, action: Action) {
    game.apply(GameCommand {
        game_id: id(),
        expected_revision: game.revision(),
        now: MonotonicMs(100),
        action,
    })
    .unwrap();
}

fn choose(tree: &mut AnalysisTree, san: &str) -> NodeId {
    let at = tree.node(tree.cursor()).unwrap().position();
    let mv = at.parse_san(san).unwrap();
    tree.add_move(mv).unwrap()
}

#[test]
fn raw_multigame_utf8_escapes_nested_rav_and_canonical_exports() {
    let document = import(RAW);
    assert_eq!(document.original(), RAW.as_bytes());
    assert_eq!(document.games().len(), 2);
    let raw_parts: Vec<_> = document
        .games()
        .iter()
        .flat_map(|game| game.record().original_pgn().unwrap().iter().copied())
        .collect();
    assert_eq!(raw_parts, RAW.as_bytes());
    let first = &document.games()[0];
    let tags = &first.record().dto().tags;
    assert_eq!(tags[0].value, "Café \"mở\" \\ Club");
    assert!(
        tags.iter()
            .any(|t| t.name == "TimeControl" && t.value == "300+2")
    );
    assert!(
        tags.iter()
            .any(|t| t.name == "WhiteElo" && t.value == "1780")
    );
    assert!(
        tags.iter()
            .any(|t| t.name == "Date" && t.value == "2025.06.??")
    );
    assert_eq!(first.record().dto().source, RecordSource::ImportedPgn);
    assert_eq!(first.record().dto().mode, GameMode::Casual);
    assert_eq!(
        first.record().dto().metadata.participants.as_ref().unwrap()[0].kind,
        ParticipantKind::Imported
    );
    assert_eq!(
        first.tree().node(ROOT_NODE).unwrap().dto().notes.after,
        [NodeNote::Comment("tail".into())]
    );

    for entry in document.games() {
        let record = entry.record();
        let tree = entry.tree();
        assert_eq!(
            RecordedGame::from_json(&record.to_json().unwrap()).unwrap(),
            *record
        );
        assert_eq!(
            AnalysisTree::from_json(record, &tree.to_json().unwrap()).unwrap(),
            *tree
        );
        let exported = tree.export_annotated_pgn(record).unwrap();
        let parsed = import(&exported);
        let replayed = &parsed.games()[0];
        assert_eq!(replayed.record().dto().moves, record.dto().moves);
        assert_eq!(
            replayed.record().initial_position(),
            record.initial_position()
        );
        assert_eq!(replayed.record().final_position(), record.final_position());
        assert_eq!(replayed.tree().to_dto().nodes, tree.to_dto().nodes);
        let principal = record.export_canonical_pgn().unwrap();
        assert_eq!(
            import(&principal).games()[0].record().dto().moves,
            record.dto().moves
        );
        assert!(!principal.contains('('));
    }
    assert_eq!(
        document.games()[1].record().dto().variant,
        Variant::Chess960
    );
    assert_eq!(document.games()[1].record().dto().moves[0].uci, "f1g1");
    assert_eq!(document.games()[1].record().dto().moves[2].uci, "a7a8n");
}

#[test]
fn indexed_chess960_and_en_passant_round_trip() {
    let input = "[Variant \"Chess960\"] [SetUp \"1\"] [Chess960Index \"518\"] [FEN \"rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1\"] 1.e4 a6 2.e5 d5 3.exd6 *";
    let games = import(input);
    let game = &games.games()[0];
    assert_eq!(game.record().dto().indexed_start.unwrap().index, 518);
    assert!(game.record().dto().initial_fen.contains(" HAha "));
    assert_eq!(game.record().dto().moves[4].uci, "e5d6");
    assert!(
        game.record()
            .final_position()
            .piece_at(Square::D5)
            .is_none()
    );
    let canonical = game.record().export_canonical_pgn().unwrap();
    assert_eq!(
        import(&canonical).games()[0]
            .record()
            .dto()
            .indexed_start
            .unwrap()
            .index,
        518
    );
    assert!(import_pgn(input.replace("518", "0").as_bytes(), |_| id()).is_err());
}

#[test]
fn malformed_pgn_has_game_ply_and_byte_context() {
    for (text, kind, game, ply) in [
        ("1.e4 *\n1.d4 d9 *", PgnErrorKind::InvalidSan, 2, 2),
        (
            "[FEN \"invalid\"] [SetUp \"1\"] *",
            PgnErrorKind::InitialPosition,
            1,
            0,
        ),
        (
            "[FEN \"4k3/8/8/8/8/8/8/4K3 w - - 0 1\"] *",
            PgnErrorKind::InitialPosition,
            1,
            0,
        ),
        (
            "[Result \"1-0\"] 1.e4 *",
            PgnErrorKind::ResultMismatch,
            1,
            2,
        ),
        (
            "[Event \"one\"] [Event \"two\"] *",
            PgnErrorKind::DuplicateTag,
            1,
            0,
        ),
        ("[Event \"bad\\q\"] *", PgnErrorKind::InvalidTag, 1, 0),
        ("1.e4 (1.d4 *", PgnErrorKind::InvalidVariation, 1, 2),
        ("1.e4 (1.d4) (1.Bh7) *", PgnErrorKind::InvalidSan, 1, 1),
        ("1.e4 () *", PgnErrorKind::InvalidVariation, 1, 1),
        ("1.e4 $256 *", PgnErrorKind::InvalidNag, 1, 2),
        ("1.e4 2...e5 *", PgnErrorKind::MoveNumber, 1, 2),
        ("1.e4 {missing", PgnErrorKind::UnexpectedEnd, 1, 2),
        ("1.f3 e5 2.g4 Qh4# 1-0", PgnErrorKind::ResultMismatch, 1, 5),
        (
            "1.f3 e5 2.g4 Qh4# 3.Kf2 0-1",
            PgnErrorKind::InvalidSan,
            1,
            5,
        ),
    ] {
        let error = import_pgn(text.as_bytes(), |index| GameId(index as u128)).unwrap_err();
        assert_eq!(
            (error.kind, error.game, error.ply),
            (kind, game, ply),
            "{text}: {error}"
        );
        assert!(error.offset <= text.len());
    }
    let duplicated = import_pgn(b"* *", |_| id()).unwrap_err();
    assert_eq!(
        (duplicated.kind, duplicated.game),
        (PgnErrorKind::DuplicateGameId, 2)
    );
    assert_eq!(
        import_pgn(b"\xff", |_| id()).unwrap_err().kind,
        PgnErrorKind::Utf8
    );
    assert_eq!(
        import_pgn(b" ", |_| id()).unwrap_err().kind,
        PgnErrorKind::Empty
    );
    let legal = import("1.f3 e5 2.g4 Qh4# 0-1");
    assert_eq!(
        legal.games()[0].record().dto().outcome.reason,
        TerminationReason::Checkmate
    );
}

#[test]
fn path_identity_dedup_delete_and_promote() {
    let imported = import("1.Nf3 Nf6 2.Nc3 Nc6 *").into_games().pop().unwrap();
    let (record, mut tree) = imported.into_parts();
    let original = tree.node(ROOT_NODE).unwrap().dto().children[0];
    let original_final = tree.to_dto().nodes.last().unwrap().id;
    let hash = record.hash();
    let saved = record.to_json().unwrap();

    let alternate = choose(&mut tree, "Nc3");
    tree.select(ROOT_NODE).unwrap();
    assert_eq!(choose(&mut tree, "Nc3"), alternate);
    choose(&mut tree, "Nc6");
    choose(&mut tree, "Nf3");
    let final_node = choose(&mut tree, "Nf6");
    assert_eq!(
        tree.node(final_node).unwrap().position(),
        tree.node(original_final).unwrap().position()
    );
    assert_ne!(
        tree.path_to(final_node).unwrap(),
        tree.path_to(original_final).unwrap()
    );
    let snapshot = tree.clone();
    assert_eq!(
        tree.delete_branch(alternate, false),
        Err(TreeError::ConfirmationRequired)
    );
    assert_eq!(tree.delete_branch(original, true), Err(TreeError::Mainline));
    assert_eq!(tree, snapshot);
    tree.promote_branch(final_node).unwrap();
    assert_eq!(
        tree.node(ROOT_NODE).unwrap().dto().children,
        [alternate, original]
    );
    let annotated = tree.export_annotated_pgn(&record).unwrap();
    assert_eq!(
        import(&annotated).games()[0].record().dto().moves[0].uci,
        "b1c3"
    );
    assert_eq!(record.hash(), hash);
    assert_eq!(record.to_json().unwrap(), saved);
    tree.delete_branch(alternate, true).unwrap();
    assert_eq!(tree.cursor(), ROOT_NODE);
    assert_eq!(tree.node(final_node), Err(TreeError::MissingNode));
    assert_eq!(tree.node(ROOT_NODE).unwrap().dto().children, [original]);
}

#[test]
fn invalid_tree_payloads_and_notes_leave_existing_tree_untouched() {
    let input = import("1.e4 (1.d4 d5) e5 *");
    let entry = &input.games()[0];
    let record = entry.record();
    let mut tree = entry.tree().clone();
    let snapshot = tree.clone();
    let mut dto = tree.to_dto();
    dto.nodes[1].children.push(ROOT_NODE);
    assert!(matches!(
        AnalysisTree::from_dto(record, dto),
        Err(TreeError::InvalidLink)
    ));
    let mut dto = tree.to_dto();
    dto.nodes.push(dto.nodes[0].clone());
    assert_eq!(
        AnalysisTree::from_dto(record, dto),
        Err(TreeError::DuplicateNode)
    );
    let mut dto = tree.to_dto();
    dto.nodes[0].children.pop();
    assert_eq!(
        AnalysisTree::from_dto(record, dto),
        Err(TreeError::InvalidLink)
    );
    let mut dto = tree.to_dto();
    dto.nodes[1].san = Some("e5".into());
    assert_eq!(
        AnalysisTree::from_dto(record, dto),
        Err(TreeError::IllegalMove)
    );
    let mut dto = tree.to_dto();
    dto.nodes[2].uci = Some("e2e4".into());
    dto.nodes[2].san = Some("e4".into());
    assert_eq!(
        AnalysisTree::from_dto(record, dto),
        Err(TreeError::DuplicateMove)
    );
    let mut dto = tree.to_dto();
    dto.game_hash[0] ^= 1;
    assert_eq!(
        AnalysisTree::from_dto(record, dto),
        Err(TreeError::WrongGame)
    );
    let oversized = NodeNotes {
        before: vec!["a".repeat(MAX_TEXT_BYTES + 1)],
        after: Vec::new(),
    };
    assert_eq!(tree.set_notes(ROOT_NODE, oversized), Err(TreeError::Limit));
    assert_eq!(
        tree.set_notes(
            ROOT_NODE,
            NodeNotes {
                before: vec![],
                after: vec![NodeNote::Nag(1)]
            }
        ),
        Err(TreeError::InvalidComment)
    );
    assert_eq!(tree.select(NodeId(u32::MAX)), Err(TreeError::MissingNode));
    assert_eq!(tree, snapshot);
}

#[test]
fn official_provenance_is_preserved_without_rating_authority() {
    let mut game = ChessGame::start(StartGame {
        game_id: id(),
        expected_revision: Revision(0),
        mode: GameMode::Ranked,
        position: StartPosition::Standard,
        time_control: Some(TimeControl {
            base_ms: 300_000,
            increment_ms: 2000,
        }),
        now: MonotonicMs(0),
    })
    .unwrap();
    let mv = game.position().parse_uci("e2e4").unwrap();
    played(
        &mut game,
        Action::Play {
            mv,
            provenance: MoveProvenance::Human,
        },
    );
    played(&mut game, Action::Resign { side: Color::Black });
    let mut view = game.finalized_record().unwrap();
    view.outcome = Outcome {
        result: GameResult::Draw,
        reason: TerminationReason::AgreedDraw,
    };
    let metadata = GameMetadata {
        started_at_ms: Some(1),
        finished_at_ms: Some(3),
        participants: None,
    };
    let source = RecordSource::OfficialMatch {
        match_id: "match-1".into(),
        rating_event_id: Some("event-1".into()),
        receipt: Some(SignedReceiptRef {
            id: "receipt-2".into(),
            sha256: "a".repeat(64),
        }),
    };
    let record = RecordedGame::from_finalized(&view, source.clone(), metadata).unwrap();
    assert_eq!(record.dto().source, source);
    assert_eq!(record.dto().outcome.result, GameResult::Win(Color::White));
    assert_eq!(
        record.dto().moves[0].clock_after_ms,
        Some([301_900, 300_000])
    );
    assert_eq!(
        RecordedGame::from_json(&record.to_json().unwrap()).unwrap(),
        record
    );
    let mut tree = AnalysisTree::from_record(&record).unwrap();
    let alternate = choose(&mut tree, "d4");
    tree.promote_branch(alternate).unwrap();
    let analysis = tree.export_annotated_pgn(&record).unwrap();
    let reimport = import(&analysis);
    assert_eq!(
        reimport.games()[0].record().dto().outcome.result,
        GameResult::Unfinished
    );
    assert_eq!(
        reimport.games()[0].record().dto().source,
        RecordSource::ImportedPgn
    );
    assert_eq!(record.dto().source, source);
    assert_eq!(record.dto().moves[0].uci, "e2e4");
    assert_eq!(tree.to_dto().game_hash, record.hash());
}

#[test]
fn dto_negative_metadata_unknown_keys_and_tampered_raw() {
    let input = import("1.e4 *");
    let record = input.games()[0].record();
    let mut dto = record.dto().clone();
    dto.moves[0].uci = "e2e5".into();
    assert_eq!(
        RecordedGame::from_dto(dto),
        Err(RecordError::IllegalMove { ply: 1 })
    );
    let mut dto = record.dto().clone();
    dto.original_pgn = Some("1.d4 *".into());
    assert_eq!(RecordedGame::from_dto(dto), Err(RecordError::OriginalPgn));
    let mut dto = record.dto().clone();
    dto.record_version = 2;
    assert_eq!(RecordedGame::from_dto(dto), Err(RecordError::Version));
    let serialized = String::from_utf8(record.to_json().unwrap()).unwrap();
    let duplicate = format!("{{\"record_version\":1,{}", &serialized[1..]);
    assert_eq!(
        RecordedGame::from_json(duplicate.as_bytes()),
        Err(RecordError::Json)
    );
    let forbidden = format!("{{\"rating_delta\":999,{}", &serialized[1..]);
    assert_eq!(
        RecordedGame::from_json(forbidden.as_bytes()),
        Err(RecordError::Json)
    );
}

#[test]
fn bounded_input_depth_count_and_seeded_mutation_fuzz() {
    let oversize = vec![b' '; MAX_PORTABLE_BYTES + 1];
    assert_eq!(
        import_pgn(&oversize, |_| id()).unwrap_err().kind,
        PgnErrorKind::Limit
    );
    let huge_comment = format!("1.e4 {{{}}} *", "x".repeat(MAX_TEXT_BYTES + 1));
    assert_eq!(
        import_pgn(huge_comment.as_bytes(), |_| id())
            .unwrap_err()
            .kind,
        PgnErrorKind::Limit
    );
    let depth = format!(
        "1.e4{}{} *",
        " (1.d4".repeat(MAX_RAV_DEPTH + 1),
        ")".repeat(MAX_RAV_DEPTH + 1)
    );
    assert_eq!(
        import_pgn(depth.as_bytes(), |_| id()).unwrap_err().kind,
        PgnErrorKind::Limit
    );
    let input = import("*");
    let entry = &input.games()[0];
    let mut dto = entry.tree().to_dto();
    dto.nodes.resize(MAX_GAME_NODES + 1, dto.nodes[0].clone());
    assert_eq!(
        AnalysisTree::from_dto(entry.record(), dto),
        Err(TreeError::Limit)
    );

    let mut seed = 0xd845_2f3f_01a4_9bb2_u64;
    let mut accepted = 0;
    for iteration in 0..4096 {
        let mut bytes = if iteration % 2 == 0 {
            RAW.as_bytes().to_vec()
        } else {
            b"1.e4 (1.d4 d5) e5 *".to_vec()
        };
        for _ in 0..=iteration % 5 {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            let index = (seed % bytes.len() as u64) as usize;
            bytes[index] = (seed >> 24) as u8;
        }
        if let Ok(parsed) = import_pgn(&bytes, |n| GameId(n as u128)) {
            assert_eq!(parsed.original(), bytes);
            accepted += 1;
        }
    }
    println!("seed d8452f3f01a49bb2: 4096 mutations, {accepted} valid imports");
    assert!((1..4096).contains(&accepted));
}
