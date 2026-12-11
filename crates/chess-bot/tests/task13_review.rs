use chess_bot::review::{
    ACCURACY_VERSION, Assessment, CAPABILITIES, MateEvidence, MoveClass, Profile, PuzzleCollection,
    PuzzleGoal, ReviewError, ReviewJob, Step, Uncertainty, expected_score_v1,
};
use chess_bot::{Eval, ScoreBound, SearchSignal};
use chess_core::{Color, GameId, ImportedGame, MonotonicMs, Variant, import_pgn};

fn fixed() -> SearchSignal {
    SearchSignal {
        now: MonotonicMs(0),
        cancelled: false,
    }
}

fn game(id: u128, variant: Variant, fen: &str, moves: &str) -> ImportedGame {
    let variant_tag = if variant == Variant::Chess960 {
        "[Variant \"Chess960\"]\n"
    } else {
        ""
    };
    let pgn = format!("{variant_tag}[SetUp \"1\"]\n[FEN \"{fen}\"]\n\n{moves}");
    import_pgn(pgn.as_bytes(), |_| GameId(id))
        .unwrap()
        .games()
        .first()
        .unwrap()
        .clone()
}

const MATE: &str = "7k/5Q2/6K1/8/8/8/8/8 w - - 0 1";
const BLACK_MATE: &str = "8/8/8/8/8/6k1/5q2/7K b - - 0 1";
const CAPTURE: &str = "4k3/8/8/3q4/3R4/8/8/4K3 w - - 0 1";

#[test]
fn missed_mate_is_typed_and_stalemate_yields_equivalent_mates() {
    for variant in [Variant::Standard, Variant::Chess960] {
        let game = game(1, variant, MATE, "1. Qe6 1/2-1/2");
        let record = game.record();
        let before = record.to_json().unwrap();
        let mut job = ReviewJob::mainline(record, Profile::Quick, None).unwrap();
        assert_eq!(job.step(fixed).unwrap(), Step::Advanced);
        assert_eq!(job.step(fixed).unwrap(), Step::Complete);
        let report = &job.checkpoint().reports()[0];
        let best = report.best.as_ref().unwrap();
        assert_eq!(
            best.mover_score,
            Eval::Mate {
                side: Color::White,
                plies: 1
            }
        );
        assert_eq!(best.mate, MateEvidence::Verified);
        assert_eq!(best.bound, ScoreBound::Exact);
        assert_eq!(expected_score_v1(best, Color::White), Some(1.0));
        assert_eq!(report.played.as_ref().unwrap().mover_score, Eval::Cp(0));
        assert_eq!(report.class(), Some(MoveClass::Blunder));
        assert!(report.outside_multi_pv);
        assert_eq!(report.delta_cp(), None);
        let puzzle = &job.checkpoint().puzzles()[0];
        assert_eq!(puzzle.goal(), PuzzleGoal::Checkmate { within_plies: 1 });
        let source = &puzzle.provenance()[0];
        assert_eq!(source.game, record.id());
        assert_eq!(source.ply, 1);
        assert_eq!(source.played, report.played_move);
        let root = record.initial_position();
        let mut count = 0;
        for mv in root.legal_moves() {
            let child = root.after(mv).unwrap();
            let mates = child.in_check() && child.legal_moves().is_empty();
            assert_eq!(puzzle.accepts(job.checkpoint().key(), 1, mv), mates);
            count += usize::from(mates);
        }
        assert!(count > 1);
        assert_eq!(before, record.to_json().unwrap());
        assert!(matches!(
            record.dto().source,
            chess_core::RecordSource::ImportedPgn
        ));
        assert_eq!(record.dto().mode, chess_core::GameMode::Casual);
    }
}

#[test]
fn both_sides_and_same_root_for_quiet_tactical_and_black_mate() {
    for variant in [Variant::Standard, Variant::Chess960] {
        let position = game(2, variant, CAPTURE, "1. Rd2 Qxd2+ 2. Kxd2 1/2-1/2");
        let mut job = ReviewJob::mainline(position.record(), Profile::Standard, None).unwrap();
        while job.step(fixed).unwrap() != Step::Complete {}
        for (i, report) in job.checkpoint().reports().iter().enumerate() {
            assert_eq!(report.ply, i + 1);
            assert!(report.total_nodes <= Profile::Standard.limits().nodes);
            assert_eq!(
                report.mover,
                if i % 2 == 0 {
                    Color::White
                } else {
                    Color::Black
                }
            );
            if let Some(line) = &report.best
                && let Eval::Cp(cp) = line.mover_score
            {
                assert_eq!(
                    line.white_score,
                    Eval::Cp(if report.mover == Color::Black {
                        -cp
                    } else {
                        cp
                    })
                );
            }
        }
        let first = &job.checkpoint().reports()[0];
        assert!(matches!(
            first.class(),
            Some(MoveClass::Mistake | MoveClass::Blunder)
        ));
        assert!(first.delta_cp().is_some_and(|x| x > 0));
        assert_eq!(job.checkpoint().coverage(Color::White).eligible, 2);
        assert_eq!(job.checkpoint().coverage(Color::Black).eligible, 1);
        assert_eq!(job.checkpoint().key().accuracy_version, ACCURACY_VERSION);

        let black = game(3, variant, BLACK_MATE, "1... Qe3 1/2-1/2");
        let mut job = ReviewJob::mainline(black.record(), Profile::Quick, None).unwrap();
        assert_eq!(job.step(fixed).unwrap(), Step::Advanced);
        let report = &job.checkpoint().reports()[0];
        assert_eq!(report.mover, Color::Black);
        assert_eq!(
            report.best.as_ref().unwrap().white_score,
            Eval::Mate {
                side: Color::Black,
                plies: 1
            }
        );
    }
}

#[test]
fn cancellation_resume_rejects_incompatible_paths_profiles_and_content() {
    let fen = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w - - 0 1";
    let game = game(4, Variant::Standard, fen, "1. e4 (1. d4 d5) e5 2. Nf3 *");
    let record = game.record();
    let tree = game.tree();
    let alternative = tree.node(tree.root()).unwrap().dto().children[1];
    let target = tree.node(alternative).unwrap().dto().children[0];
    let mut job = ReviewJob::mainline(record, Profile::Quick, None).unwrap();
    assert_eq!(job.step(fixed).unwrap(), Step::Advanced);
    let original = job.checkpoint().reports()[0].clone();
    let mut polls = 0;
    assert_eq!(
        job.step(|| {
            polls += 1;
            SearchSignal {
                cancelled: polls >= 50,
                ..fixed()
            }
        })
        .unwrap(),
        Step::Cancelled
    );
    assert_eq!(job.checkpoint().progress(), (1, 3));
    let checkpoint = job.into_checkpoint();
    assert_eq!(checkpoint.coverage(Color::White).eligible, 2);
    assert_eq!(checkpoint.coverage(Color::Black).eligible, 1);
    assert!(matches!(
        ReviewJob::mainline(record, Profile::Deep, Some(checkpoint.clone())),
        Err(ReviewError::CheckpointMismatch)
    ));
    assert!(matches!(
        ReviewJob::variation(
            record,
            tree,
            target,
            Profile::Quick,
            Some(checkpoint.clone())
        ),
        Err(ReviewError::CheckpointMismatch)
    ));
    let mut branch = ReviewJob::variation(record, tree, target, Profile::Quick, None).unwrap();
    assert_eq!(branch.step(fixed).unwrap(), Step::Advanced);
    assert_eq!(branch.checkpoint().reports()[0].node, Some(alternative));

    let mut resumed =
        ReviewJob::mainline(record, Profile::Quick, Some(checkpoint.clone())).unwrap();
    while resumed.step(fixed).unwrap() != Step::Complete {}
    assert_eq!(resumed.checkpoint().progress(), (3, 3));
    assert_eq!(resumed.checkpoint().reports()[0], original);
    assert_eq!(checkpoint.progress(), (1, 3));
    assert!(
        resumed.checkpoint().reports()[1].total_nodes
            > resumed.checkpoint().reports()[1]
                .initial_search
                .unwrap()
                .nodes
    );
}

#[test]
fn deadline_unknown_and_stable_puzzle_merge() {
    let mut collection = PuzzleCollection::default();
    let mut ids = Vec::new();
    for (game_id, fen) in [(5, MATE), (6, "7k/5Q2/6K1/8/8/8/8/8 w - - 0 38")] {
        let text = if game_id == 5 {
            "1. Qe6 1/2-1/2"
        } else {
            "38. Qe6 1/2-1/2"
        };
        let game = game(game_id, Variant::Chess960, fen, text);
        let record = game.record();
        let mut stopped = ReviewJob::mainline(record, Profile::Quick, None).unwrap();
        let mut now = 0;
        stopped
            .step(|| {
                now += 100;
                SearchSignal {
                    now: MonotonicMs(now),
                    ..fixed()
                }
            })
            .unwrap();
        assert_eq!(
            stopped.checkpoint().reports()[0].assessment,
            Assessment::Unknown(Uncertainty::Budget)
        );
        assert_eq!(stopped.checkpoint().coverage(Color::White).accuracy, None);
        assert!(stopped.checkpoint().puzzles().is_empty());
        let mut good = ReviewJob::mainline(record, Profile::Quick, None).unwrap();
        good.step(fixed).unwrap();
        let puzzle = &good.checkpoint().puzzles()[0];
        ids.push(puzzle.id());
        collection.merge(puzzle.clone());
        collection.merge(puzzle.clone());
    }
    assert_eq!(ids[0], ids[1]);
    assert_eq!(collection.get(&ids[0]).unwrap().provenance().len(), 2);
    assert!(!CAPABILITIES.great_disabled_reason.is_empty());
    assert!(!CAPABILITIES.brilliant_disabled_reason.is_empty());
    assert!(!CAPABILITIES.wdl_v2_disabled_reason.is_empty());
    assert!(!CAPABILITIES.syzygy_disabled_reason.is_empty());
}

#[test]
fn canonical_puzzle_context_keeps_only_legal_en_passant_and_castling() {
    let without = chess_core::Position::from_fen("4k3/8/8/3p4/8/8/8/4K3 w - - 0 1").unwrap();
    let unusable = chess_core::Position::from_fen("4k3/8/8/3p4/8/8/8/4K3 w - d6 0 1").unwrap();
    assert_eq!(without.repetition_fen(), unusable.repetition_fen());
    let legal = chess_core::Position::from_fen("4k3/8/8/3pP3/8/8/8/4K3 w - d6 0 1").unwrap();
    assert!(legal.repetition_fen().ends_with(" d6"));
    let castle = chess_core::Position::from_variant_fen(
        Variant::Chess960,
        "4k3/8/8/8/8/8/8/R4KR1 w AG - 0 1",
    )
    .unwrap();
    assert!(castle.repetition_fen().contains(" GA "));
}

#[test]
fn bounded_mate_verification_and_badge_fallback_across_variants() {
    let sacrifice = "8/8/8/Q7/2n2K1k/8/2R3r1/8 w - - 0 1";
    for variant in [Variant::Standard, Variant::Chess960] {
        let position = game(7, variant, sacrifice, "1. Qg5+ *");
        let mut job = ReviewJob::mainline(position.record(), Profile::Standard, None).unwrap();
        assert_eq!(job.step(fixed).unwrap(), Step::Advanced);
        let report = &job.checkpoint().reports()[0];
        assert_eq!(report.class(), Some(MoveClass::Best));
        assert_eq!(report.played.as_ref().unwrap().mate, MateEvidence::Verified);
        assert!(report.verification.is_some());
        assert!(job.checkpoint().puzzles().is_empty());

        let position = game(8, variant, MATE, "1. Qf6+ *");
        let mut job = ReviewJob::mainline(position.record(), Profile::Quick, None).unwrap();
        assert_eq!(job.step(fixed).unwrap(), Step::Advanced);
        let report = &job.checkpoint().reports()[0];
        assert_ne!(report.class(), Some(MoveClass::Blunder));
        assert!(job.checkpoint().puzzles().is_empty());
    }
}

#[test]
fn typed_castling_and_content_hash_invalidation() {
    for (variant, fen) in [
        (Variant::Standard, "4k3/8/8/8/8/8/8/R3K2R w KQ - 0 1"),
        (Variant::Chess960, "4k3/8/8/8/8/8/8/R4KR1 w AG - 0 1"),
    ] {
        let original = game(9, variant, fen, "1. O-O *");
        let changed = game(9, variant, fen, "1. O-O-O *");
        let mut job = ReviewJob::mainline(original.record(), Profile::Quick, None).unwrap();
        assert_eq!(job.step(fixed).unwrap(), Step::Advanced);
        let report = &job.checkpoint().reports()[0];
        assert!(matches!(
            report.played_move,
            chess_core::Move::Castle { .. }
        ));
        let played = report.played.as_ref().unwrap();
        assert_eq!(played.pv.first(), Some(&report.played_move));
        assert_eq!(played.bound, ScoreBound::Exact);
        assert!(matches!(
            ReviewJob::mainline(
                changed.record(),
                Profile::Quick,
                Some(job.into_checkpoint())
            ),
            Err(ReviewError::CheckpointMismatch)
        ));
    }
}
