use std::collections::BTreeSet;

use chess_bot::*;
use chess_core::*;

fn fixed() -> SearchSignal {
    SearchSignal {
        now: MonotonicMs(0),
        cancelled: false,
    }
}

fn budget(depth: u8, nodes: u64, multi_pv: u8) -> SearchBudget {
    SearchBudget {
        max_depth: depth,
        max_nodes: nodes,
        multi_pv,
        max_memory_bytes: MIN_SEARCH_MEMORY_BYTES + 65_536,
        ..SearchBudget::default()
    }
}

fn fixture(fen: &str) -> Position {
    Position::from_fen(fen).unwrap()
}

fn assert_lines(position: &Position, result: &SearchResult, count: usize) {
    assert_eq!(result.lines.len(), count);
    assert_eq!(result.best_move, result.lines[0].pv.first().copied());
    let mut roots = BTreeSet::new();
    for line in &result.lines {
        assert_eq!(line.bound, ScoreBound::Exact);
        assert!(roots.insert(position.uci(line.pv[0]).unwrap()));
        let mut replay = position.clone();
        for &mv in &line.pv {
            assert!(replay.legal_moves().contains(&mv));
            replay = replay.after(mv).unwrap();
        }
    }
}

#[test]
fn tactics_mate_distance_and_legal_unique_multipv() {
    for (fen, side) in [
        ("7k/5Q2/6K1/8/8/8/8/8 w - - 0 1", Color::White),
        ("8/8/8/8/8/6k1/5q2/7K b - - 0 1", Color::Black),
    ] {
        let position = fixture(fen);
        let result = search(&SearchHistory::new(&position), budget(3, 25_000, 5), fixed).unwrap();
        assert_eq!(result.status, SearchStatus::Complete);
        assert_lines(&position, &result, 5);
        assert_eq!(result.lines[0].eval, Eval::Mate { side, plies: 1 });
        let next = position.after(result.best_move.unwrap()).unwrap();
        assert!(next.in_check() && next.legal_moves().is_empty());
    }
    let position = fixture("4k3/8/8/3q4/3R4/8/8/4K3 w - - 0 1");
    let result = search(&SearchHistory::new(&position), budget(3, 20_000, 5), fixed).unwrap();
    assert_lines(&position, &result, 5);
    assert_eq!(position.uci(result.best_move.unwrap()).unwrap(), "d4d5");
    assert!(matches!(result.lines[0].eval, Eval::Cp(cp) if cp > 300));
    let one_move = fixture("7k/8/6K1/8/8/8/8/7R b - - 0 1");
    assert_eq!(one_move.legal_moves().len(), 1);
    let result = search(&SearchHistory::new(&one_move), budget(2, 10_000, 5), fixed).unwrap();
    assert_lines(&one_move, &result, 1);
}

#[test]
fn board_terminals_precede_scores_claims_and_cancellation() {
    for (fen, reason, expected) in [
        (
            "7k/6Q1/6K1/8/8/8/8/8 b - - 150 1",
            TerminationReason::Checkmate,
            Eval::Mate {
                side: Color::White,
                plies: 0,
            },
        ),
        (
            "7k/5Q2/6K1/8/8/8/8/8 b - - 150 1",
            TerminationReason::Stalemate,
            Eval::Cp(0),
        ),
        (
            "4k3/8/8/8/8/8/6B1/4K3 w - - 0 1",
            TerminationReason::DeadPosition,
            Eval::Cp(0),
        ),
        (
            "4k3/8/8/8/8/8/6R1/4K3 w - - 150 1",
            TerminationReason::SeventyFiveMove,
            Eval::Cp(0),
        ),
    ] {
        let result = search(&SearchHistory::new(&fixture(fen)), budget(4, 0, 5), || {
            SearchSignal {
                cancelled: true,
                ..fixed()
            }
        })
        .unwrap();
        assert_eq!(result.terminal.unwrap().reason, reason);
        assert_eq!(result.terminal_eval, Some(expected));
        assert_eq!(result.best_move, None);
        assert_eq!(result.draw_claim, None);
        assert_eq!(result.nodes, 0);
    }
    let position = fixture("7k/8/8/8/8/8/q7/6K1 w - - 99 1");
    let result = search(&SearchHistory::new(&position), budget(1, 5_000, 1), fixed).unwrap();
    let claim = result.draw_claim.unwrap();
    assert_eq!(claim.claim, DrawClaim::FiftyMove);
    assert!(
        position
            .after(claim.proposed.unwrap())
            .unwrap()
            .halfmove_clock()
            >= 100
    );
    assert!(result.terminal.is_none());
}

#[test]
fn repetition_history_is_ordered_and_automatic_draw_is_distinct_from_claim() {
    let mut position = fixture("7k/8/8/8/8/8/q7/6K1 w - - 0 1");
    let mut history = SearchHistory::new(&position);
    for cycle in 1..=4 {
        for uci in ["g1h1", "h8g8", "h1g1", "g8h8"] {
            let mv = position.parse_uci(uci).unwrap();
            history.play(mv).unwrap();
            position = position.after(mv).unwrap();
        }
        let result = search(&history, budget(1, 1_000, 1), fixed).unwrap();
        if cycle == 4 {
            assert_eq!(
                result.terminal.unwrap().reason,
                TerminationReason::FivefoldRepetition
            );
        } else if cycle >= 2 {
            assert_eq!(
                result.draw_claim,
                Some(SearchClaim {
                    claim: DrawClaim::ThreefoldRepetition,
                    proposed: None
                })
            );
        } else {
            assert_eq!(result.draw_claim, None);
        }
        let isolated = search(&SearchHistory::new(&position), budget(1, 1_000, 1), fixed).unwrap();
        assert!(isolated.terminal.is_none() && isolated.draw_claim.is_none());
    }
}

#[test]
fn exact_node_depth_memory_and_cancellation_caps_with_stable_fallback() {
    let position = Position::default();
    let history = SearchHistory::new(&position);
    let d1 = search(&history, budget(1, 500, 3), fixed).unwrap();
    assert_eq!(d1.completed_depth, 1);
    assert_eq!(d1.nodes, 21); // Root and one quiet-leaf entry per legal move.
    let interrupted = search(&history, budget(4, d1.nodes + 3, 3), fixed).unwrap();
    assert_eq!(interrupted.nodes, d1.nodes + 3);
    assert_eq!(interrupted.status, SearchStatus::Partial(StopReason::Nodes));
    assert_eq!(interrupted.completed_depth, 1);
    assert_eq!(interrupted.lines, d1.lines);
    let zero = search(&history, budget(4, 0, 3), fixed).unwrap();
    let mut samples = 0;
    let cancelled = search(&history, budget(4, 500, 3), || {
        samples += 1;
        SearchSignal {
            cancelled: samples >= 10,
            ..fixed()
        }
    })
    .unwrap();
    assert_eq!(cancelled.status, SearchStatus::Cancelled);
    assert!(cancelled.nodes > 0 && cancelled.nodes < d1.nodes);
    assert_eq!(cancelled.completed_depth, 0);
    assert_eq!(cancelled.best_move, zero.best_move);
    assert!(cancelled.lines.is_empty());
    assert!(position.legal_moves().contains(&zero.best_move.unwrap()));
    let mut now = 0;
    let timed = search(
        &history,
        SearchBudget {
            deadline_ms: Some(MonotonicMs(8)),
            ..budget(4, 500, 3)
        },
        || {
            now += 1;
            SearchSignal {
                now: MonotonicMs(now),
                ..fixed()
            }
        },
    )
    .unwrap();
    assert_eq!(timed.status, SearchStatus::Partial(StopReason::Deadline));
    assert_eq!(timed.completed_depth, 0);
    assert_eq!(timed.best_move, zero.best_move);
    let low_memory = SearchBudget {
        max_memory_bytes: MIN_SEARCH_MEMORY_BYTES,
        ..budget(3, 10_000, 3)
    };
    let reference = search(&history, low_memory, fixed).unwrap();
    let with_tt = search(&history, budget(3, 10_000, 3), fixed).unwrap();
    assert_eq!(reference.lines, with_tt.lines);
    assert_eq!(reference.tt_bytes, 0);
    assert_eq!(reference.memory_bytes, low_memory.max_memory_bytes);
    assert!(with_tt.tt_bytes > 0 && with_tt.memory_bytes <= budget(3, 10_000, 3).max_memory_bytes);
    assert!(with_tt.tt_hits > 0);
    for bad in [
        SearchBudget {
            max_depth: 129,
            ..low_memory
        },
        SearchBudget {
            multi_pv: 6,
            ..low_memory
        },
        SearchBudget {
            max_memory_bytes: MIN_SEARCH_MEMORY_BYTES - 1,
            ..low_memory
        },
        SearchBudget {
            thread_cap: 0,
            ..low_memory
        },
    ] {
        assert_eq!(
            search(&history, bad, fixed),
            Err(SearchError::InvalidBudget)
        );
    }
    let no_depth = search(&history, budget(0, 200, 3), fixed).unwrap();
    assert_eq!(no_depth.status, SearchStatus::Partial(StopReason::Depth));
    assert_eq!(no_depth.best_move, zero.best_move);
}

fn check_delta(
    position: &Position,
    before: &SearchPosition,
    mv: Move,
    accumulator: &mut HceAccumulator,
) -> (Position, SearchPosition, PositionDelta) {
    let mut compact = None;
    before.visit_legal_moves(|candidate| {
        if before.canonical_move(candidate) == Ok(mv) {
            compact = Some(candidate);
        }
        compact.is_some()
    });
    let (after, delta) = before.after_with_delta(compact.unwrap()).unwrap();
    let canonical = position.after(mv).unwrap();
    assert!(after.same_for_repetition(&SearchPosition::from(&canonical)));
    assert_eq!(after.repetition_hash(), canonical.repetition_hash());
    assert_eq!(
        after.halfmove_clock(),
        canonical.halfmove_clock().min(150) as u8
    );
    assert_eq!(delta.before, PositionContext::from(before));
    assert_eq!(delta.after, PositionContext::from(&after));
    for color in Color::ALL {
        for piece in Piece::ALL {
            let mut bits = before.pieces(color, piece);
            for feature in delta
                .removed()
                .filter(|f| f.color == color && f.piece == piece)
            {
                bits -= feature.square.bitboard();
            }
            for feature in delta
                .added()
                .filter(|f| f.color == color && f.piece == piece)
            {
                bits |= feature.square.bitboard();
            }
            assert_eq!(bits, after.pieces(color, piece));
        }
    }
    let original = *accumulator;
    accumulator.apply(&delta);
    assert_eq!(*accumulator, HceAccumulator::from_position(&after));
    assert_eq!(accumulator.centipawns(&after), scalar_centipawns(&after));
    let mut reverse = *accumulator;
    reverse.rollback(&delta);
    assert_eq!(reverse, original);
    assert_eq!(reverse.centipawns(before), scalar_centipawns(before));
    (canonical, after, delta)
}

#[test]
fn delta_special_moves_overlapping_castles_and_king_context() {
    for (rank, right, uci, pieces) in [
        ("4KR2", "F", "e1f1", 1),
        ("R1K5", "A", "c1a1", 1),
        ("5KR1", "G", "f1g1", 2),
        ("R4K2", "A", "f1a1", 2),
        ("2R1K3", "C", "e1c1", 2),
        ("R2K4", "A", "d1a1", 2),
    ] {
        for black in [false, true] {
            let (fen, uci, side) = if black {
                (
                    format!(
                        "{}/8/8/8/8/8/8/4K3 b {} - 0 1",
                        rank.to_lowercase(),
                        right.to_lowercase()
                    ),
                    uci.replace('1', "8"),
                    Color::Black,
                )
            } else {
                (
                    format!("4k3/8/8/8/8/8/8/{rank} w {right} - 0 1"),
                    uci.to_owned(),
                    Color::White,
                )
            };
            let position = Position::from_variant_fen(Variant::Chess960, &fen).unwrap();
            let mv = position.parse_uci(&uci).unwrap();
            let board = SearchPosition::from(&position);
            let mut acc = HceAccumulator::from_position(&board);
            let (_, _, delta) = check_delta(&position, &board, mv, &mut acc);
            assert_eq!(delta.removed().count(), pieces);
            assert_eq!(delta.added().count(), pieces);
            assert!(delta.captured().is_none() && delta.promotion().is_none());
            assert_ne!(delta.before.castling, delta.after.castling);
            let geometry = position.castle_squares(mv).unwrap();
            assert_eq!(delta.before.kings[side as usize], geometry.king_from);
            assert_eq!(delta.after.kings[side as usize], geometry.king_to);
        }
    }

    for (fen, uci, capture) in [
        ("4k3/8/8/3pP3/8/8/8/4K3 w - d6 0 1", "e5d6", Square::D5),
        ("4k3/8/8/8/3Pp3/8/8/4K3 b - d3 0 1", "e4d3", Square::D4),
    ] {
        let position = fixture(fen);
        let board = SearchPosition::from(&position);
        let mut acc = HceAccumulator::from_position(&board);
        let (_, _, delta) = check_delta(
            &position,
            &board,
            position.parse_uci(uci).unwrap(),
            &mut acc,
        );
        assert_eq!(delta.captured().unwrap().square, capture);
        assert!(delta.before.en_passant.is_some() && delta.after.en_passant.is_none());
    }
    for (fen, base) in [
        ("1r2k3/P7/8/8/8/8/8/4K3 w - - 0 1", "a7b8"),
        ("4k3/8/8/8/8/8/p7/1R2K3 b - - 0 1", "a2b1"),
    ] {
        let position = fixture(fen);
        let board = SearchPosition::from(&position);
        for (suffix, piece) in [
            ('n', Piece::Knight),
            ('b', Piece::Bishop),
            ('r', Piece::Rook),
            ('q', Piece::Queen),
        ] {
            let mut acc = HceAccumulator::from_position(&board);
            let mv = position.parse_uci(&format!("{base}{suffix}")).unwrap();
            let (_, _, delta) = check_delta(&position, &board, mv, &mut acc);
            assert_eq!(delta.promotion().unwrap().piece, piece);
            assert_eq!(delta.captured().unwrap().piece, Piece::Rook);
        }
    }
}

#[test]
fn seeded_bitboard_recompute_and_full_rollback_in_both_variants() {
    let mut seed = 0xc47e_8bcf_5192_7d31_u64;
    let mut plies = 0;
    for index in [None, Some(0), Some(333), Some(518), Some(959)] {
        let mut position = index.map_or_else(Position::default, |index| {
            Position::chess960(ScharnaglIndex::new(index).unwrap())
        });
        let mut snapshot = SearchPosition::from(&position);
        let mut acc = HceAccumulator::from_position(&snapshot);
        let initial = acc;
        let mut trail = Vec::new();
        for _ in 0..140 {
            let legal = position.legal_moves();
            if legal.is_empty() {
                break;
            }
            let (mut generated, mut expected) = (Vec::new(), Vec::new());
            snapshot.visit_legal_moves(|mv| {
                generated.push(position.uci(snapshot.canonical_move(mv).unwrap()).unwrap());
                false
            });
            expected.extend(legal.iter().map(|&mv| position.uci(mv).unwrap()));
            generated.sort_unstable();
            expected.sort_unstable();
            assert_eq!(generated, expected);
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            let mv = legal[(seed % legal.len() as u64) as usize];
            let (next, after, delta) = check_delta(&position, &snapshot, mv, &mut acc);
            trail.push(delta);
            position = next;
            snapshot = after;
            plies += 1;
        }
        for delta in trail.iter().rev() {
            acc.rollback(delta);
        }
        assert_eq!(acc, initial);
    }
    assert!(plies >= 600, "only {plies} seeded plies");
}

#[test]
fn scalar_scores_invert_with_side_and_color() {
    let white = fixture("4k3/8/7p/8/3N4/5P2/8/4K3 w - - 0 1");
    let black = fixture("4k3/8/7p/8/3N4/5P2/8/4K3 b - - 0 1");
    let reflected = fixture("4k3/8/5p2/3n4/8/7P/8/4K3 b - - 0 1");
    let cp = |pos: &Position| scalar_centipawns(&SearchPosition::from(pos));
    assert_eq!(cp(&white), -cp(&black));
    assert_eq!(cp(&white), cp(&reflected));
    assert_eq!(
        Eval::Cp(15).centipawns_for(Color::Black, Color::White),
        Some(-15)
    );
    assert_eq!(
        Eval::Mate {
            side: Color::Black,
            plies: 5
        }
        .centipawns_for(Color::Black, Color::White),
        None
    );
}

#[test]
fn authoritative_snapshot_and_review_replay_share_results() {
    let root = Position::default();
    let mut game = ChessGame::start(StartGame::casual(
        GameId(6),
        StartPosition::Standard,
        None,
        MonotonicMs(0),
    ))
    .unwrap();
    let mut review = SearchHistory::new(&root);
    for (ply, text) in ["g1f3", "g8f6", "f3g1", "f6g8", "e2e4", "d7d5"]
        .into_iter()
        .enumerate()
    {
        let mv = game.position().parse_uci(text).unwrap();
        review.play(mv).unwrap();
        game.apply(GameCommand {
            game_id: game.id(),
            expected_revision: game.revision(),
            now: MonotonicMs(ply as u64),
            action: Action::Play {
                mv,
                provenance: MoveProvenance::Human,
            },
        })
        .unwrap();
    }
    let authoritative = SearchHistory::from_game(&game);
    let policy = budget(3, 3_000, 3);
    assert_eq!(
        search(&authoritative, policy, fixed),
        search(&review, policy, fixed)
    );
    game.apply(GameCommand {
        game_id: game.id(),
        expected_revision: game.revision(),
        now: MonotonicMs(6),
        action: Action::Resign {
            side: game.position().side_to_move(),
        },
    })
    .unwrap();
    let finished = search(&SearchHistory::from_game(&game), policy, fixed).unwrap();
    assert!(matches!(
        finished.terminal.unwrap().reason,
        TerminationReason::Resignation { .. }
    ));
    assert_eq!(finished.best_move, None);
}
