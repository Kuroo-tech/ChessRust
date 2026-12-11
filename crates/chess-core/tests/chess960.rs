use std::collections::HashSet;

use chess_core::*;

const ID: GameId = GameId(960);

fn frc(layout: &str, rights: &str, mirrored: bool) -> Position {
    let (layout, rights, side) = if mirrored {
        (
            layout
                .split('/')
                .rev()
                .map(swap_case)
                .collect::<Vec<_>>()
                .join("/"),
            swap_case(rights),
            'b',
        )
    } else {
        (layout.into(), rights.into(), 'w')
    };
    Position::from_variant_fen(
        Variant::Chess960,
        &format!("{layout} {side} {rights} - 0 1"),
    )
    .unwrap()
}

fn swap_case(s: &str) -> String {
    s.chars()
        .map(|ch| {
            if ch.is_ascii_lowercase() {
                ch.to_ascii_uppercase()
            } else {
                ch.to_ascii_lowercase()
            }
        })
        .collect()
}

fn start(position: StartPosition, mode: GameMode) -> Result<ChessGame, GameError> {
    ChessGame::start(StartGame {
        game_id: ID,
        expected_revision: Revision(0),
        mode,
        position,
        time_control: None,
        now: MonotonicMs(0),
    })
}

fn action(game: &mut ChessGame, action: Action) {
    game.apply(GameCommand {
        game_id: ID,
        expected_revision: game.revision(),
        now: MonotonicMs(0),
        action,
    })
    .unwrap();
}

fn play(game: &mut ChessGame, mv: Move) {
    action(
        game,
        Action::Play {
            mv,
            provenance: MoveProvenance::Human,
        },
    );
}

#[test]
fn all_starts_bijective_legal_and_index_roundtrip() {
    let mut arrangements = HashSet::new();
    for number in 0..ScharnaglIndex::COUNT {
        let index = ScharnaglIndex::new(number).unwrap();
        let position = Position::chess960(index);
        assert_eq!(position.variant(), Variant::Chess960);
        assert_eq!(position.scharnagl_index(), Some(index));
        let fen = position.to_string();
        let [black, _, _, _, _, _, _, white]: [&str; 8] = fen
            .split(' ')
            .next()
            .unwrap()
            .split('/')
            .collect::<Vec<_>>()
            .try_into()
            .unwrap();
        assert!(arrangements.insert(white.to_owned()), "{number}");
        assert_eq!(white.to_ascii_lowercase(), black);
        let mut pieces = white.as_bytes().to_vec();
        pieces.sort_unstable();
        assert_eq!(pieces, b"BBKNNQRR");
        assert_eq!(
            white.find('B').unwrap() % 2 + white.rfind('B').unwrap() % 2,
            1
        );
        assert!(white.find('R').unwrap() < white.find('K').unwrap());
        assert!(white.find('K').unwrap() < white.rfind('R').unwrap());
        for (color, rank) in [(Color::White, 2), (Color::Black, 7)] {
            for file in 'a'..='h' {
                let pawn = format!("{file}{rank}").parse().unwrap();
                assert_eq!(position.piece_at(pawn), Some((color, Piece::Pawn)));
            }
            let rooks = position.castle_rooks(color);
            assert!(rooks.king_side.is_some() && rooks.queen_side.is_some());
        }
        assert_eq!(
            position,
            Position::from_variant_fen(Variant::Chess960, &fen).unwrap()
        );
        assert!(!position.in_check());
        assert!(!position.legal_moves().is_empty());
    }
    assert_eq!(arrangements.len(), 960);
    let orthodox = Position::chess960(ScharnaglIndex::ORTHODOX_LAYOUT);
    assert_eq!(
        orthodox.to_string(),
        "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w HAha - 0 1"
    );
    assert_eq!(Position::default().scharnagl_index(), None);
    assert_eq!(ScharnaglIndex::new(960), Err(PositionError::InvalidIndex));
    assert_eq!(
        ScharnaglIndex::new(u16::MAX),
        Err(PositionError::InvalidIndex)
    );
}

#[test]
fn unbiased_injected_random_selection_and_record_provenance() {
    let mut words = [0, 255, u32::MAX].into_iter();
    let selected = Chess960Start::random(826, || words.next().unwrap()).unwrap();
    assert_eq!(selected.selection(), StartSelection::Random { seed: 826 });
    assert_eq!(u32::from(selected.index().get()), u32::MAX % 960);
    let all: HashSet<_> = (960..1920)
        .map(|word| Chess960Start::random(17, || word).unwrap().index())
        .collect();
    assert_eq!(all.len(), 960);
    assert_eq!(
        Chess960Start::random(1, || 0),
        Err(PositionError::RandomSourceExhausted)
    );
    let mut game = start(StartPosition::Chess960(selected), GameMode::Ranked).unwrap();
    assert_eq!(game.variant(), Variant::Chess960);
    assert_eq!(game.rules_version(), RULES_VERSION);
    assert_eq!(game.chess960_start(), Some(selected));
    assert_eq!(
        game.initial_position().scharnagl_index(),
        Some(selected.index())
    );
    let first = game.position().legal_moves()[0];
    play(&mut game, first);
    assert_eq!(game.position().scharnagl_index(), None);
    action(&mut game, Action::Abort);
    let record = game.finalized_record().unwrap();
    assert_eq!(record.chess960_start(), Some(selected));
    assert_eq!(record.variant(), Variant::Chess960);
    assert_eq!(record.rules_version(), RULES_VERSION);
    assert!(
        record
            .initial_position()
            .castle_rooks(Color::White)
            .king_side
            .is_some()
    );
    assert_eq!(record.history_hash(), game.history_hash());

    let initial = game.initial_position().clone();
    assert_eq!(
        start(StartPosition::Custom(initial.clone()), GameMode::Ranked),
        Err(GameError::CasualOnly)
    );
    let practice = start(StartPosition::Custom(initial), GameMode::Casual).unwrap();
    assert_eq!(practice.variant(), Variant::Chess960);
    assert_eq!(practice.chess960_start(), None);
}

#[test]
fn atomic_castles_cover_both_wings_and_both_colors() {
    // Each tuple gives the back rank, rights-bearing rook and both placements.
    let cases = [
        ("4KR2", "F", "ef", "gf"),
        ("3RK3", "D", "ed", "cd"), // King only.
        ("6KR", "H", "gh", "gf"),
        ("R1K5", "A", "ca", "cd"), // Rook only.
        ("5KR1", "G", "fg", "gf"),
        ("2RK4", "C", "dc", "cd"), // Exchange.
        ("1K5R", "H", "bh", "gf"),
        ("R4K2", "A", "fa", "cd"), // Crossing.
        ("4K1R1", "G", "eg", "gf"),
        ("2R1K3", "C", "ec", "cd"), // Rook on king target.
        ("5K1R", "H", "fh", "gf"),
        ("R2K4", "A", "da", "cd"), // King on rook target.
    ];
    for (rank, rights, source, target) in cases {
        for (mirror, side, row) in [(false, Color::White, 1), (true, Color::Black, 8)] {
            let position = frc(&format!("4k3/8/8/8/8/8/8/{rank}"), rights, mirror);
            let sq = |file| format!("{file}{row}").parse::<Square>().unwrap();
            let from: Vec<_> = source.chars().map(sq).collect();
            let to: Vec<_> = target.chars().map(sq).collect();
            let mv = Move::Castle {
                king: from[0],
                rook: from[1],
            };
            let uci = format!("{}{}", from[0], from[1]);
            let san = if target == "gf" { "O-O" } else { "O-O-O" };
            assert!(position.legal_moves().contains(&mv), "{position}");
            assert_eq!(position.parse_uci(&uci), Ok(mv));
            assert_eq!(position.parse_san(san), Ok(mv));
            assert_eq!(position.uci(mv).unwrap(), uci);
            assert_eq!(position.san(mv).unwrap(), san);
            assert_eq!(
                position.castle_squares(mv).unwrap(),
                CastleSquares {
                    king_from: from[0],
                    rook_from: from[1],
                    king_to: to[0],
                    rook_to: to[1],
                }
            );
            let after = position.after(mv).unwrap();
            assert_eq!(after.variant(), Variant::Chess960);
            assert_eq!(after.piece_at(to[0]), Some((side, Piece::King)));
            assert_eq!(after.piece_at(to[1]), Some((side, Piece::Rook)));
            for source in from.into_iter().filter(|square| !to.contains(square)) {
                assert_eq!(after.piece_at(source), None);
            }
            assert_eq!(
                after.castle_rooks(side),
                CastleRooks {
                    king_side: None,
                    queen_side: None
                }
            );
            assert_eq!(after.halfmove_clock(), 1);
            assert_eq!(after.fullmove_number(), if mirror { 2 } else { 1 });
        }
    }
    // The rook may be attacked, and squares crossed only by the rook need not be safe.
    for mirrored in [false, true] {
        let position = frc("4k2r/8/8/8/8/8/8/4K2R", "H", mirrored);
        assert!(position.parse_san("O-O").is_ok());
        let position = frc("1r2k3/8/8/8/8/8/8/R3K3", "A", mirrored);
        assert!(position.parse_san("O-O-O").is_ok());
    }
}

#[test]
fn castles_with_blockers_check_and_rook_pins_and_lost_rights() {
    for (layout, rights, long) in [
        ("4k3/8/8/8/8/8/8/1K2N2R", "H", false),
        ("4k3/8/8/8/8/8/8/5NKR", "H", false),
        ("k3r3/8/8/8/8/8/8/4K2R", "H", false),
        ("k4r2/8/8/8/8/8/8/4K2R", "H", false),
        ("k5r1/8/8/8/8/8/8/4K2R", "H", false),
        ("4k3/8/8/8/8/8/8/rRK5", "B", true),
        ("4k3/8/8/8/8/8/8/4K2R", "-", false),
    ] {
        for mirrored in [false, true] {
            let position = frc(layout, rights, mirrored);
            assert!(
                position
                    .parse_san(if long { "O-O-O" } else { "O-O" })
                    .is_err(),
                "{position}"
            );
            assert!(
                !position
                    .legal_moves()
                    .iter()
                    .any(|mv| matches!(mv, Move::Castle { .. }))
            );
        }
    }
    for mirrored in [false, true] {
        let row = if mirrored { 8 } else { 1 };
        let opponent_row = 9 - row;
        let side = if mirrored { Color::Black } else { Color::White };
        let initial = frc("1r2k2r/8/8/8/8/8/8/1R2K2R", "HBhb", mirrored);
        let mv = initial
            .parse_uci(&format!("b{row}b{opponent_row}"))
            .unwrap();
        let capture = initial.after(mv).unwrap();
        assert_eq!(capture.castle_rooks(side).queen_side, None);
        assert_eq!(capture.castle_rooks(!side).queen_side, None);
        assert!(capture.castle_rooks(side).king_side.is_some());
        assert!(capture.castle_rooks(!side).king_side.is_some());
        let mv = initial
            .parse_uci(&format!("e{row}e{}", if mirrored { 7 } else { 2 }))
            .unwrap();
        let king_moved = initial.after(mv).unwrap();
        assert_eq!(
            king_moved.castle_rooks(side),
            CastleRooks {
                king_side: None,
                queen_side: None
            }
        );
    }
}

#[test]
fn uci_san_and_xfen_boundaries_resolve_intent() {
    let basic = "4k3/8/8/8/8/8/8/4K2R w";
    let standard = Position::from_fen(&format!("{basic} K - 0 1")).unwrap();
    let chess960 =
        Position::from_variant_fen(Variant::Chess960, &format!("{basic} H - 0 1")).unwrap();
    let castle = standard.parse_uci("e1g1").unwrap();
    assert_eq!(chess960.parse_uci("e1h1"), Ok(castle));
    assert!(standard.parse_uci("e1h1").is_err());
    assert!(chess960.parse_uci("e1g1").is_err());

    for (rank, right, destination, source, rook, san) in [
        ("5K1R", "H", "g1", "f1", "h1", "O-O"),
        ("R2K4", "A", "c1", "d1", "a1", "O-O-O"),
    ] {
        let position = frc(&format!("4k3/8/8/8/8/8/8/{rank}"), right, false);
        let normal = position
            .parse_uci(&format!("{source}{destination}"))
            .unwrap();
        let castle = position.parse_uci(&format!("{source}{rook}")).unwrap();
        assert!(matches!(normal, Move::Ordinary { .. }));
        assert!(matches!(castle, Move::Castle { .. }));
        assert_eq!(position.parse_san(san), Ok(castle));
        assert_eq!(position.parse_san(&format!("K{destination}")), Ok(normal));
        assert_ne!(
            position.after(normal).unwrap(),
            position.after(castle).unwrap()
        );
    }
    let layout = "r1r1kr1r/8/8/8/8/8/8/R1R1KR1R";
    let parse = |rights| {
        Position::from_variant_fen(Variant::Chess960, &format!("{layout} w {rights} - 0 1"))
    };
    let outer = parse("KQkq").unwrap();
    assert_eq!(outer.to_string(), format!("{layout} w HAha - 0 1"));
    let inner = parse("FCfc").unwrap();
    assert_eq!(inner.to_string(), format!("{layout} w FCfc - 0 1"));
    assert_eq!(
        parse("FQkc").unwrap().to_string(),
        format!("{layout} w FAhc - 0 1")
    );
    assert_ne!(inner.repetition_hash(), outer.repetition_hash());
    assert!(!inner.same_for_repetition(&outer));
    for rights in [
        "KH", "KAQ", "HF", "AC", "KkqQH", "GG", "B", "Z", "-A", "", "Ｋ",
    ] {
        assert!(parse(rights).is_err(), "{rights}");
    }
    for fen in [
        "4k3/8/8/8/8/8/8/3K4 w K - 0 1",
        "4k3/8/8/8/8/4K3/8/7R w H - 0 1",
        "4k3/8/8/8/8/8/8/3K22 w - - 0 1",
        "4k3/8/8/8/8/8/8/3K4 w - f6 0 1",
    ] {
        assert!(
            Position::from_variant_fen(Variant::Chess960, fen).is_err(),
            "{fen}"
        );
    }
    assert_eq!(
        Position::from_variant_fen(Variant::Chess960, &"x".repeat(257)),
        Err(PositionError::InputTooLong)
    );
}

#[test]
fn variant_keys_history_and_random_legal_replay() {
    let choice = Chess960Start::indexed(ScharnaglIndex::ORTHODOX_LAYOUT);
    let standard = start(StartPosition::Standard, GameMode::Casual).unwrap();
    let orthodox = start(StartPosition::Chess960(choice), GameMode::Casual).unwrap();
    assert_ne!(
        standard.position().repetition_hash(),
        orthodox.position().repetition_hash()
    );
    assert!(!standard.position().same_for_repetition(orthodox.position()));
    assert_ne!(standard.history_hash(), orthodox.history_hash());
    let mut a = orthodox.clone();
    let mut b = orthodox.clone();
    for (game, moves) in [
        (&mut a, ["g1f3", "g8f6", "b1c3", "b8c6"]),
        (&mut b, ["b1c3", "b8c6", "g1f3", "g8f6"]),
    ] {
        for text in moves {
            let mv = game.position().parse_uci(text).unwrap();
            play(game, mv);
        }
    }
    assert_eq!(a.position(), b.position());
    assert_ne!(a.history_hash(), b.history_hash());
    let mut ephemeral = a.clone();
    let mv = ephemeral.position().parse_uci("h2h3").unwrap();
    play(&mut ephemeral, mv);
    action(&mut ephemeral, Action::Undo);
    assert_eq!(ephemeral.history_hash(), a.history_hash());

    let mut seed = 0xd415_e0bb_786a_40c3_u64;
    let mut plies = [0; 2];
    for (variant, total) in [Variant::Standard, Variant::Chess960]
        .into_iter()
        .zip(&mut plies)
    {
        for n in 0..12 {
            let initial = match variant {
                Variant::Standard => StartPosition::Standard,
                Variant::Chess960 => StartPosition::Chess960(Chess960Start::indexed(
                    ScharnaglIndex::new(n * 83).unwrap(),
                )),
            };
            let mut game = start(initial.clone(), GameMode::Casual).unwrap();
            while game.status() == GameStatus::Ongoing && game.moves().len() < 96 {
                seed ^= seed << 13;
                seed ^= seed >> 7;
                seed ^= seed << 17;
                let legal = game.position().legal_moves();
                let mv = legal[(seed % legal.len() as u64) as usize];
                assert_eq!(
                    game.position().parse_san(&game.position().san(mv).unwrap()),
                    Ok(mv)
                );
                play(&mut game, mv);
                *total += 1;
            }
            let mut replay = start(initial, GameMode::Casual).unwrap();
            for record in game.moves() {
                let mv = replay.position().parse_uci(&record.uci).unwrap();
                play(&mut replay, mv);
                assert_eq!(
                    replay.position(),
                    &Position::from_variant_fen(variant, &record.fen_after).unwrap()
                );
            }
            assert_eq!(game, replay);
        }
    }
    assert!(plies.into_iter().all(|n| n > 800));
    println!("seed d415e0bb786a40c3: Standard and Chess960 replayed {plies:?} plies");
}

#[test]
fn chess960_ep_underpromotion_and_long_counters() {
    for (fen, uci, san, after) in [
        (
            "4k3/8/8/3pP3/8/8/8/4K3 w - d6 0 70000",
            "e5d6",
            "exd6",
            "4k3/8/3P4/8/8/8/8/4K3 b - - 0 70000",
        ),
        (
            "4k3/8/8/8/3Pp3/8/8/4K3 b - d3 0 70000",
            "e4d3",
            "exd3",
            "4k3/8/8/8/8/3p4/8/4K3 w - - 0 70001",
        ),
        (
            "1r2k3/P7/8/8/8/8/8/4K3 w - - 149 1",
            "a7b8n",
            "axb8=N",
            "1N2k3/8/8/8/8/8/8/4K3 b - - 0 1",
        ),
        (
            "4k3/8/8/8/8/8/p7/1R2K3 b - - 149 1",
            "a2b1n",
            "axb1=N",
            "4k3/8/8/8/8/8/8/1n2K3 w - - 0 2",
        ),
    ] {
        let board = Position::from_variant_fen(Variant::Chess960, fen).unwrap();
        let mv = board.parse_uci(uci).unwrap();
        assert_eq!(board.parse_san(san), Ok(mv));
        assert_eq!(board.after(mv).unwrap().to_string(), after);
    }
    let board =
        Position::from_variant_fen(Variant::Chess960, "4k3/8/8/8/8/8/8/6KR w H - 149 1").unwrap();
    let castle = board.parse_san("O-O").unwrap();
    let mut game = start(StartPosition::Custom(board), GameMode::Casual).unwrap();
    play(&mut game, castle);
    assert_eq!(
        game.finalized_record().unwrap().outcome.reason,
        TerminationReason::SeventyFiveMove
    );
}

#[test]
fn published_chess960_perft() {
    fn perft(position: &Position, depth: u8) -> u64 {
        let moves = position.legal_moves();
        if depth == 1 {
            return moves.len() as u64;
        }
        moves
            .into_iter()
            .map(|mv| perft(&position.after(mv).unwrap(), depth - 1))
            .sum()
    }

    // Public cozy-chess 0.3.4 Perft fixtures. Independently checked by python-chess.
    for (fen, counts) in [
        (
            "1rqbkrbn/1ppppp1p/1n6/p1N3p1/8/2P4P/PP1PPPP1/1RQBKRBN w FBfb - 0 9",
            [29, 502, 14569],
        ),
        (
            "rbbqn1kr/pp2p1pp/6n1/2pp1p2/2P4P/P7/BP1PPPP1/R1BQNNKR w HAha - 0 9",
            [27, 916, 25798],
        ),
        (
            "rqbbknr1/1ppp2pp/p5n1/4pp2/P7/1PP5/1Q1PPPPP/R1BBKNRN w GAga - 0 9",
            [24, 600, 15347],
        ),
        (
            "rkb2bnr/pp2pppp/2p1n3/3p4/q2P4/5NP1/PPP1PP1P/RKBNQBR1 w Aha - 0 9",
            [29, 861, 24504],
        ),
    ] {
        let position = Position::from_variant_fen(Variant::Chess960, fen).unwrap();
        for (i, &nodes) in counts.iter().enumerate() {
            let depth = i as u8 + 1;
            assert_eq!(perft(&position, depth), nodes, "{fen}");
            println!("{fen} | depth {depth} | {nodes}");
        }
    }
}
