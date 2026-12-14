use chess_core::*;

const ID: GameId = GameId(7);
const KIWIPETE: &str = "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1";

fn position(fen: &str) -> Position {
    Position::from_fen(fen).unwrap()
}

fn game(start: StartPosition, time_control: Option<TimeControl>) -> ChessGame {
    ChessGame::start(StartGame {
        game_id: ID,
        expected_revision: Revision(0),
        mode: GameMode::Casual,
        position: start,
        time_control,
        now: MonotonicMs(0),
    })
    .unwrap()
}

fn custom(fen: &str) -> ChessGame {
    game(StartPosition::Custom(position(fen)), None)
}

fn apply(game: &mut ChessGame, action: Action, now: u64) -> Result<GameTransition, GameError> {
    game.apply(GameCommand {
        game_id: ID,
        expected_revision: game.revision(),
        now: MonotonicMs(now),
        action,
    })
}

fn play(game: &mut ChessGame, uci: &str, now: u64) {
    let mv = game.position().parse_uci(uci).unwrap();
    apply(
        game,
        Action::Play {
            mv,
            provenance: MoveProvenance::Human,
        },
        now,
    )
    .unwrap();
}

fn claim(claim: DrawClaim, proposed: Option<Move>) -> Action {
    Action::ClaimDraw { claim, proposed }
}

fn ended(game: &ChessGame, result: GameResult, reason: TerminationReason) {
    let outcome = Outcome { result, reason };
    assert_eq!(game.status(), GameStatus::Finished(outcome));
    assert_eq!(game.finalized_record().unwrap().outcome, outcome);
}

fn rejected(game: &mut ChessGame, action: Action, now: u64, error: GameError) {
    let snapshot = game.clone();
    assert_eq!(apply(game, action, now), Err(error));
    assert_eq!(*game, snapshot);
}

fn perft(position: &Position, depth: u32) -> u64 {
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

#[test]
fn published_golden_perft() {
    // Chessprogramming Wiki, Perft Results positions 1, 2, 3 and 4.
    for (position, expected) in [
        (Position::default(), &[20, 400, 8902, 197281][..]),
        (position(KIWIPETE), &[48, 2039, 97862][..]),
        (
            position("8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1"),
            &[14, 191, 2812][..],
        ),
        (
            position("r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq - 0 1"),
            &[6, 264, 9467][..],
        ),
    ] {
        for (depth, &nodes) in expected.iter().enumerate() {
            assert_eq!(perft(&position, depth as u32 + 1), nodes, "{position}");
            println!("{position} depth {} = {nodes}", depth + 1);
        }
    }
}

#[test]
fn standard_castling_both_sides_and_invalid_rights() {
    for (side, king, short_rook, long_rook, short, long) in [
        ("w", Square::E1, Square::H1, Square::A1, "e1g1", "e1c1"),
        ("b", Square::E8, Square::H8, Square::A8, "e8g8", "e8c8"),
    ] {
        let board = position(&format!("r3k2r/8/8/8/8/8/8/R3K2R {side} KQkq - 42 1"));
        for (rook, uci, san) in [(short_rook, short, "O-O"), (long_rook, long, "O-O-O")] {
            let mv = Move::Castle { king, rook };
            assert_eq!(board.parse_uci(uci), Ok(mv));
            assert_eq!(board.parse_san(san), Ok(mv));
            assert_eq!(board.uci(mv).unwrap(), uci);
            assert_eq!(board.san(mv).unwrap(), san);
            assert!(board.parse_uci(&format!("{king}{rook}")).is_err());
            assert!(
                board
                    .after(Move::Ordinary {
                        from: king,
                        to: rook
                    })
                    .is_err()
            );
            let next = board.after(mv).unwrap();
            let rank = king.to_string().pop().unwrap();
            let (king_file, rook_file) = if rook == short_rook {
                ('g', 'f')
            } else {
                ('c', 'd')
            };
            assert_eq!(
                next.piece_at(format!("{king_file}{rank}").parse().unwrap()),
                Some((board.side_to_move(), Piece::King))
            );
            assert_eq!(
                next.piece_at(format!("{rook_file}{rank}").parse().unwrap()),
                Some((board.side_to_move(), Piece::Rook))
            );
            assert_eq!(next.halfmove_clock(), 43);
        }
    }
    for fen in [
        "4k3/8/8/8/8/8/8/4KB1R w K - 0 1",
        "k3r3/8/8/8/8/8/8/4K2R w K - 0 1",
        "k4r2/8/8/8/8/8/8/4K2R w K - 0 1",
        "k5r1/8/8/8/8/8/8/4K2R w K - 0 1",
        "4k3/8/8/8/8/8/8/4K2R w - - 0 1",
    ] {
        assert!(position(fen).parse_uci("e1g1").is_err(), "{fen}");
    }
    let capture = position("r3k3/8/8/8/8/8/8/R3K3 w Qq - 1 1");
    let next = capture.after(capture.parse_uci("a1a8").unwrap()).unwrap();
    assert_eq!(next.to_string(), "R3k3/8/8/8/8/8/8/4K3 b - - 0 1");
}

#[test]
fn promotion_ep_and_san_boundaries() {
    for (fen, stem, san) in [
        ("1r2k3/P7/8/8/8/8/8/4K3 w - - 0 1", "a7b8", "axb8"),
        ("4k3/8/8/8/8/8/p7/1R2K3 b - - 0 1", "a2b1", "axb1"),
    ] {
        let board = position(fen);
        for (suffix, kind) in [
            ('q', Piece::Queen),
            ('r', Piece::Rook),
            ('b', Piece::Bishop),
            ('n', Piece::Knight),
        ] {
            let mv = board.parse_uci(&format!("{stem}{suffix}")).unwrap();
            let notation = board.san(mv).unwrap();
            assert!(notation.starts_with(&format!("{san}={}", suffix.to_ascii_uppercase())));
            assert_eq!(board.parse_san(&notation), Ok(mv));
            let next = board.after(mv).unwrap();
            assert_eq!(
                next.piece_at(stem[2..].parse().unwrap()),
                Some((board.side_to_move(), kind))
            );
        }
        assert!(board.parse_uci(stem).is_err());
    }
    let board = position("4k3/8/8/3pP3/8/8/8/4K3 w - d6 0 2");
    let ep = board.parse_san("exd6").unwrap();
    assert_eq!(board.uci(ep).unwrap(), "e5d6");
    assert_eq!(
        board.after(ep).unwrap().to_string(),
        "4k3/8/3P4/8/8/8/8/4K3 b - - 0 2"
    );
    let black = position("4k3/8/8/8/3Pp3/8/8/4K3 b - d3 0 2");
    assert_eq!(black.uci(black.parse_san("exd3").unwrap()).unwrap(), "e4d3");

    let knights = position("4k3/8/8/8/8/8/8/1N2KN2 w - - 0 1");
    assert!(knights.parse_san("Nd2").is_err());
    assert_eq!(
        knights.uci(knights.parse_san("Nbd2").unwrap()).unwrap(),
        "b1d2"
    );
    for invalid in ["Nbd2+", "Nb1d2", "Nbxd2", "Nbd2#", " Nbd2", "Nbd2!"] {
        assert!(knights.parse_san(invalid).is_err(), "{invalid}");
    }
}

#[test]
fn repetition_uses_legal_ep_and_castling_rights() {
    for (with, without, equal) in [
        (
            "4k3/8/8/3pP3/8/8/8/4K3 w - d6 0 2",
            "4k3/8/8/3pP3/8/8/8/4K3 w - - 12 42",
            false,
        ),
        (
            "k3r3/8/8/3pP3/8/8/8/4K3 w - d6 0 2",
            "k3r3/8/8/3pP3/8/8/8/4K3 w - - 12 42",
            true,
        ),
        (
            "4k3/8/8/3p4/8/8/8/4K3 w - d6 0 2",
            "4k3/8/8/3p4/8/8/8/4K3 w - - 12 42",
            true,
        ),
        (
            "4k3/8/8/r4pPK/8/8/8/8 w - f6 0 2",
            "4k3/8/8/r4pPK/8/8/8/8 w - - 12 42",
            true,
        ),
        (
            "4k3/8/8/8/8/8/8/4K2R w K - 0 1",
            "4k3/8/8/8/8/8/8/4K2R w - - 4 3",
            false,
        ),
        (
            "4k3/8/8/8/8/8/8/4K2R w - - 4 3",
            "4k3/8/8/8/8/8/8/4K2R b - - 4 3",
            false,
        ),
    ] {
        let (a, b) = (position(with), position(without));
        assert_eq!(a.same_for_repetition(&b), equal, "{with}");
        assert_eq!(a.repetition_hash() == b.repetition_hash(), equal, "{with}");
    }
    let mut game = custom("4k3/8/8/8/8/8/8/4K2R w K - 0 1");
    for mv in ["h1h2", "e8e7", "h2h1", "e7e8"] {
        play(&mut game, mv, 0);
    }
    assert_eq!(game.repetition_count(), 1);
}

#[test]
fn current_proposed_and_automatic_repetition() {
    let mut game = game(StartPosition::Standard, None);
    let cycle = ["g1f3", "g8f6", "f3g1", "f6g8"];
    for mv in cycle.into_iter().cycle().take(7) {
        play(&mut game, mv, 0);
    }
    rejected(
        &mut game,
        claim(DrawClaim::ThreefoldRepetition, None),
        0,
        GameError::ClaimUnavailable,
    );
    let proposal = game.position().parse_uci("f6g8").unwrap();
    let mut copy = game.clone();
    apply(
        &mut copy,
        claim(DrawClaim::ThreefoldRepetition, Some(proposal)),
        0,
    )
    .unwrap();
    assert_eq!(copy.position(), game.position());
    assert_eq!(copy.moves().len(), 7);
    ended(
        &copy,
        GameResult::Draw,
        TerminationReason::Claimed(DrawClaim::ThreefoldRepetition),
    );

    play(&mut game, "f6g8", 0);
    assert_eq!(game.repetition_count(), 3);
    assert_eq!(game.status(), GameStatus::Ongoing);
    let mut copy = game.clone();
    apply(&mut copy, claim(DrawClaim::ThreefoldRepetition, None), 0).unwrap();
    ended(
        &copy,
        GameResult::Draw,
        TerminationReason::Claimed(DrawClaim::ThreefoldRepetition),
    );
    for mv in cycle.into_iter().cycle().take(8) {
        play(&mut game, mv, 0);
    }
    assert_eq!(game.repetition_count(), 5);
    ended(
        &game,
        GameResult::Draw,
        TerminationReason::FivefoldRepetition,
    );
    rejected(&mut game, Action::Undo, 0, GameError::Terminal);
}

#[test]
fn fifty_and_seventy_five_move_and_mate_precedence() {
    let mut game = custom("7k/8/8/8/8/8/P7/R3K3 w - - 99 70000");
    let pawn = game.position().parse_uci("a2a3").unwrap();
    rejected(
        &mut game,
        claim(DrawClaim::FiftyMove, Some(pawn)),
        0,
        GameError::ClaimUnavailable,
    );
    let rook = game.position().parse_uci("a1b1").unwrap();
    let mut copy = game.clone();
    apply(&mut copy, claim(DrawClaim::FiftyMove, Some(rook)), 0).unwrap();
    ended(
        &copy,
        GameResult::Draw,
        TerminationReason::Claimed(DrawClaim::FiftyMove),
    );
    let record = RecordedGame::from_finalized(
        &copy.finalized_record().unwrap(),
        RecordSource::Local,
        GameMetadata::default(),
    )
    .unwrap();
    assert_eq!(
        RecordedGame::from_dto(record.dto().clone()).unwrap(),
        record
    );
    assert_eq!(copy.moves().len(), 0);
    play(&mut game, "a1b1", 0);
    assert_eq!(game.status(), GameStatus::Ongoing);
    assert_eq!(game.position().halfmove_clock(), 100);
    apply(&mut game, claim(DrawClaim::FiftyMove, None), 0).unwrap();

    let mut game = custom("7k/8/8/8/8/8/P7/R3K3 b - - 149 70000");
    play(&mut game, "h8g8", 0);
    assert_eq!(game.position().halfmove_clock(), 150);
    assert_eq!(game.position().fullmove_number(), 70001);
    ended(&game, GameResult::Draw, TerminationReason::SeventyFiveMove);

    let mut game = custom("7k/8/5KQ1/8/8/8/8/8 w - - 149 1");
    let mate = game.position().parse_san("Qg7#").unwrap();
    rejected(
        &mut game,
        claim(DrawClaim::FiftyMove, Some(mate)),
        0,
        GameError::ClaimUnavailable,
    );
    play(&mut game, "g6g7", 0);
    ended(
        &game,
        GameResult::Win(Color::White),
        TerminationReason::Checkmate,
    );
    assert_eq!(game.position().halfmove_clock(), 150);
    rejected(&mut game, Action::Abort, 0, GameError::Terminal);
}

#[test]
fn terminal_and_dead_positions() {
    for (fen, reason) in [
        (
            "7k/5K2/6Q1/8/8/8/8/8 b - - 0 1",
            TerminationReason::Stalemate,
        ),
        (
            "4k3/8/8/8/8/8/8/4K3 w - - 0 1",
            TerminationReason::DeadPosition,
        ),
        (
            "4k3/8/8/8/8/8/8/4K3 b - - 0 1",
            TerminationReason::DeadPosition,
        ),
        (
            "4k3/8/8/8/8/8/8/2B1K3 w - - 0 1",
            TerminationReason::DeadPosition,
        ),
        (
            "4k3/8/8/8/8/8/8/2N1K3 b - - 0 1",
            TerminationReason::DeadPosition,
        ),
        (
            "2b1k3/8/8/8/8/8/8/4K3 b - - 0 1",
            TerminationReason::DeadPosition,
        ),
        (
            "2n1k3/8/8/8/8/8/8/4K3 w - - 0 1",
            TerminationReason::DeadPosition,
        ),
        (
            "4k3/8/8/8/7b/8/8/2B1K3 w - - 0 1",
            TerminationReason::DeadPosition,
        ),
        (
            "4k3/8/8/p1p1p1p1/PpPpPpPp/1P1P1P1P/8/4K3 w - - 0 1",
            TerminationReason::DeadPosition,
        ),
    ] {
        ended(&custom(fen), GameResult::Draw, reason);
    }
    assert_eq!(
        custom("4k3/8/8/8/8/8/8/1NN1K3 w - - 0 1").status(),
        GameStatus::Ongoing
    );
    assert_eq!(
        custom("4k3/8/8/8/8/8/8/4K2R w - - 0 1").status(),
        GameStatus::Ongoing
    );
}

#[test]
fn flag_no_mate_possible_mate_and_uncertainty_both_colors() {
    let timed = |fen: &str| {
        game(
            StartPosition::Custom(position(fen)),
            Some(TimeControl {
                base_ms: 100,
                increment_ms: 5,
            }),
        )
    };
    for (layout, side) in [
        ("4k3/8/8/8/8/8/8/4K3", "w"),
        ("4k3/8/8/8/8/8/8/4K3", "b"),
        ("4k3/8/8/8/8/8/8/2B1K3", "b"),
        ("2b1k3/8/8/8/8/8/8/4K3", "w"),
        ("4k3/8/8/8/8/8/8/2N1K3", "b"),
        ("2n1k3/8/8/8/8/8/8/4K3", "w"),
    ] {
        let mut already_dead = timed(&format!("{layout} {side} - - 0 1"));
        ended(
            &already_dead,
            GameResult::Draw,
            TerminationReason::DeadPosition,
        );
        rejected(&mut already_dead, Action::Flag, 100, GameError::Terminal);
    }
    for (fen, flagged, result, uncertain) in [
        (
            "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
            Color::White,
            GameResult::Win(Color::Black),
            false,
        ),
        (
            "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq e3 0 1",
            Color::Black,
            GameResult::Win(Color::White),
            false,
        ),
        (
            "4k3/8/8/8/8/8/8/R3K3 w - - 0 1",
            Color::White,
            GameResult::Draw,
            false,
        ),
        (
            "r3k3/8/8/8/8/8/8/4K3 b - - 0 1",
            Color::Black,
            GameResult::Draw,
            false,
        ),
        (
            "7k/5K2/6Q1/8/8/8/8/8 w - - 0 1",
            Color::White,
            GameResult::Draw,
            false,
        ),
        // A lone bishop can mate with a defending knight blocking an escape.
        (
            "8/8/8/8/8/5n2/5K2/5B1k b - - 0 1",
            Color::Black,
            GameResult::Win(Color::White),
            false,
        ),
        (
            "5b1K/5k2/5N2/8/8/8/8/8 w - - 0 1",
            Color::White,
            GameResult::Win(Color::Black),
            false,
        ),
        // The bounded witness search cannot establish bishop mate with this specific opposing rook.
        (
            "k7/8/K7/8/8/8/7b/6R1 w - - 0 1",
            Color::White,
            GameResult::Unfinished,
            true,
        ),
        (
            "6r1/7B/8/8/8/k7/8/K7 b - - 0 1",
            Color::Black,
            GameResult::Unfinished,
            true,
        ),
    ] {
        let mut game = timed(fen);
        assert_eq!(game.status(), GameStatus::Ongoing, "{fen}");
        rejected(&mut game, Action::Flag, 99, GameError::ClockNotExpired);
        apply(&mut game, Action::Flag, 100).unwrap();
        let reason = if uncertain {
            TerminationReason::AdjudicationUncertain { flagged }
        } else {
            TerminationReason::Timeout { flagged }
        };
        assert_eq!(
            game.status(),
            GameStatus::Finished(Outcome { result, reason }),
            "{fen}"
        );
        assert_eq!(game.clock().unwrap().remaining_ms(flagged), 0);
    }
}

#[test]
fn clock_command_failures_undo_and_recovery() {
    let mut game = game(
        StartPosition::Standard,
        Some(TimeControl {
            base_ms: 100,
            increment_ms: 5,
        }),
    );
    let mv = game.position().parse_uci("e2e4").unwrap();
    let action = Action::Play {
        mv,
        provenance: MoveProvenance::Bot,
    };
    let mut stale = GameCommand {
        game_id: ID,
        expected_revision: Revision(1),
        now: MonotonicMs(25),
        action,
    };
    let snapshot = game.clone();
    assert_eq!(game.apply(stale), Err(GameError::StaleRevision));
    stale.game_id = GameId(8);
    assert_eq!(game.apply(stale), Err(GameError::WrongGame));
    assert_eq!(game, snapshot);
    let transition = apply(&mut game, action, 25).unwrap();
    assert_eq!(transition.event, GameEvent::MovePlayed(PlyIndex(1)));
    assert_eq!(game.clock().unwrap().remaining_ms(Color::White), 80);
    assert_eq!(game.moves().next().unwrap().clock_after_ms, Some([80, 100]));
    rejected(&mut game, Action::Flag, 24, GameError::NonMonotonicTime);
    rejected(
        &mut game,
        action,
        150,
        GameError::Position(PositionError::IllegalMove),
    );
    apply(&mut game, Action::Undo, 30).unwrap();
    assert_eq!(game.position(), &Position::default());
    assert_eq!(game.clock().unwrap().remaining_ms(Color::White), 100);
    assert_eq!(game.revision(), Revision(2));
    play(&mut game, "d2d4", 40);
    apply(&mut game, Action::RecoverClock, 0).unwrap();
    assert_eq!(
        game.status(),
        GameStatus::Paused(PauseReason::ClockContinuityLost)
    );
    assert_eq!(game.clock().unwrap().remaining_ms(Color::Black), 100);
    assert_eq!(game.clock().unwrap().anchor(), None);
    rejected(&mut game, Action::Flag, 1, GameError::InvalidState);
    apply(&mut game, Action::Resume, 2).unwrap();
    apply(&mut game, Action::Pause, 7).unwrap();
    assert_eq!(game.clock().unwrap().remaining_ms(Color::Black), 95);
    assert_eq!(game.clock().unwrap().anchor(), None);
    rejected(&mut game, Action::Resume, 6, GameError::NonMonotonicTime);
    apply(&mut game, Action::Resume, 999).unwrap();
    assert_eq!(game.clock().unwrap().anchor(), Some(MonotonicMs(999)));
    let mut overflow = ChessGame::start(StartGame {
        game_id: ID,
        expected_revision: Revision(0),
        mode: GameMode::Casual,
        position: StartPosition::Standard,
        time_control: Some(TimeControl {
            base_ms: u64::MAX,
            increment_ms: 1,
        }),
        now: MonotonicMs(0),
    })
    .unwrap();
    rejected(&mut overflow, action, 0, GameError::Overflow);
    let mv = game.position().parse_uci("d7d5").unwrap();
    let transition = apply(
        &mut game,
        Action::Play {
            mv,
            provenance: MoveProvenance::Human,
        },
        1094,
    )
    .unwrap();
    assert!(matches!(transition.event, GameEvent::Finished(_)));
    assert_eq!(game.moves().len(), 1);
    assert_eq!(game.clock().unwrap().remaining_ms(Color::Black), 0);
}

#[test]
fn offer_accept_resign_abort_and_ranked_guards() {
    let mut game = game(StartPosition::Standard, None);
    rejected(
        &mut game,
        Action::AcceptDraw { side: Color::Black },
        0,
        GameError::InvalidDrawOffer,
    );
    apply(&mut game, Action::OfferDraw { side: Color::White }, 0).unwrap();
    play(&mut game, "e2e4", 0);
    let mut decline = game.clone();
    play(&mut decline, "e7e5", 0);
    rejected(
        &mut decline,
        Action::AcceptDraw { side: Color::Black },
        0,
        GameError::InvalidDrawOffer,
    );
    apply(&mut game, Action::AcceptDraw { side: Color::Black }, 0).unwrap();
    ended(&game, GameResult::Draw, TerminationReason::AgreedDraw);
    apply(&mut decline, Action::Resign { side: Color::White }, 0).unwrap();
    ended(
        &decline,
        GameResult::Win(Color::Black),
        TerminationReason::Resignation { side: Color::White },
    );

    let mut start = StartGame {
        game_id: ID,
        expected_revision: Revision(1),
        mode: GameMode::Casual,
        position: StartPosition::Standard,
        time_control: Some(TimeControl {
            base_ms: 0,
            increment_ms: 0,
        }),
        now: MonotonicMs(0),
    };
    assert_eq!(
        ChessGame::start(start.clone()),
        Err(GameError::StaleRevision)
    );
    start.expected_revision = Revision(0);
    assert_eq!(ChessGame::start(start), Err(GameError::InvalidTimeControl));

    let mut ranked = ChessGame::start(StartGame {
        game_id: ID,
        expected_revision: Revision(0),
        mode: GameMode::Ranked,
        position: StartPosition::Standard,
        time_control: None,
        now: MonotonicMs(0),
    })
    .unwrap();
    play(&mut ranked, "e2e4", 0);
    for action in [Action::Undo, Action::Pause, Action::RecoverClock] {
        rejected(&mut ranked, action, 0, GameError::CasualOnly);
    }
    assert_eq!(
        ChessGame::start(StartGame {
            game_id: ID,
            expected_revision: Revision(0),
            mode: GameMode::Ranked,
            position: StartPosition::Custom(Position::default()),
            time_control: None,
            now: MonotonicMs(0),
        }),
        Err(GameError::CasualOnly)
    );
    apply(&mut ranked, Action::Abort, 0).unwrap();
    ended(&ranked, GameResult::Unfinished, TerminationReason::Aborted);
}

#[test]
fn malformed_and_oversize_inputs_and_checked_counters() {
    for fen in [
        "",
        "8/8/8/8/8/8/8/8 w - - 0 1",
        "4k3/8/8/8/8/8/4K3 w - - 0 1",
        "8/8/8/8/8/8/4k3/4K3 w - - 0 1",
        "4k3/8/8/8/8/8/8/4K2R w KK - 0 1",
        "4k3/8/8/8/8/8/8/3K3R w K - 0 1",
        "4k3/8/8/8/8/8/8/4K2R w H - 0 1",
        "4k3/8/8/8/8/8/8/4K3 w - d6 0 1",
        "4k3/8/8/3pP3/8/8/8/4K3 w - d6 1 1",
        "4k3/8/8/8/8/8/8/4K3 w - - 00 0",
        "4k3/8/8/8/8/8/8/4K3 w - - +1 1",
        "4k3/8/8/8/8/8/8/4K3 w - - 0 1\n",
        "4k3/8/8/8/8/8/8/4K3 w - - 0 1 junk",
        "4k3/8/8/8/8/8/PPPPPPPP/3QKQ2 w - - 0 1",
        "4k3/8/8/8/8/8/8/4K03 w - - 0 1",
    ] {
        assert!(Position::from_fen(fen).is_err(), "{fen:?}");
    }
    let bomb = "é".repeat(4096);
    let start = Position::default();
    assert_eq!(Position::from_fen(&bomb), Err(PositionError::InputTooLong));
    assert_eq!(start.parse_san(&bomb), Err(PositionError::InputTooLong));
    assert_eq!(start.parse_uci(&bomb), Err(PositionError::InputTooLong));
    for uci in [
        "", "e2e9", "e2e4q", "e2e4Q", "E2E4", "e2e", "e7e5", "e2e2", "e2e5", "é2e4",
    ] {
        assert!(start.parse_uci(uci).is_err(), "{uci}");
    }
    let board = position("4k3/8/8/8/8/8/8/4K2R b - - 0 18446744073709551615");
    let mv = board.parse_uci("e8d8").unwrap();
    assert_eq!(board.after(mv), Err(PositionError::CounterOverflow));
    let mut game = game(StartPosition::Custom(board), None);
    rejected(
        &mut game,
        Action::Play {
            mv,
            provenance: MoveProvenance::Human,
        },
        0,
        GameError::Position(PositionError::CounterOverflow),
    );
    assert_eq!(
        Position::from_fen("4k3/8/8/8/8/8/8/4K3 w - - 18446744073709551616 1"),
        Err(PositionError::CounterOverflow)
    );
}

#[test]
fn seeded_legal_replay_notation_hash_history_and_counters() {
    let mut random = 0x8938_c6cb_f2d8_4db7_u64;
    let mut total = 0;
    for _ in 0..24 {
        let mut game = game(StartPosition::Standard, None);
        let mut visited = vec![Position::default()];
        while game.status() == GameStatus::Ongoing && game.moves().len() < 160 {
            let before = game.position().clone();
            let legal = before.legal_moves();
            random ^= random << 13;
            random ^= random >> 7;
            random ^= random << 17;
            let mv = legal[(random % legal.len() as u64) as usize];
            let uci = before.uci(mv).unwrap();
            assert_eq!(before.parse_uci(&uci), Ok(mv));
            assert_eq!(before.parse_san(&before.san(mv).unwrap()), Ok(mv));
            play(&mut game, &uci, 0);
            let last = game.moves().last().unwrap();
            let after = game.position();
            assert_eq!(last.ply.0 as usize, visited.len());
            assert_eq!(last.fen_before, before.to_string());
            assert_eq!(last.fen_after, after.to_string());
            assert_eq!(position(&last.fen_after), *after);
            assert_eq!(
                after.fullmove_number(),
                before.fullmove_number() + u64::from(before.side_to_move() == Color::Black)
            );
            let from: Square = uci[..2].parse().unwrap();
            let to: Square = uci[2..4].parse().unwrap();
            let resets_clock = before.piece_at(from).unwrap().1 == Piece::Pawn
                || before
                    .piece_at(to)
                    .is_some_and(|(color, _)| color != before.side_to_move());
            assert_eq!(
                after.halfmove_clock(),
                if resets_clock {
                    0
                } else {
                    before.halfmove_clock() + 1
                }
            );
            let seen = visited
                .iter()
                .filter(|p| p.same_for_repetition(after))
                .count();
            assert_eq!(seen + 1, game.repetition_count());
            visited.push(after.clone());
            total += 1;
        }
        let mut replay = game.initial_position().clone();
        for record in game.moves() {
            replay = replay
                .after(replay.parse_uci(&record.uci).unwrap())
                .unwrap();
        }
        assert_eq!(replay.repetition_hash(), game.position().repetition_hash());
        assert_eq!(replay, *game.position());
    }
    assert!(total > 3000);
    println!("seed 8938c6cbf2d84db7: {total} replayed plies");
}
