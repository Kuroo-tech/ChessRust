use chess_core::*;
#[test]
fn intended_claim_clock_and_record() {
    let mut g = ChessGame::start(StartGame {
        game_id: GameId(42),
        expected_revision: Revision(0),
        mode: GameMode::Casual,
        position: StartPosition::Standard,
        time_control: Some(TimeControl {
            base_ms: 10000,
            increment_ms: 500,
        }),
        now: MonotonicMs(0),
    })
    .unwrap();
    for (i, u) in "g1f3 g8f6 f3g1 f6g8 g1f3 g8f6 f3g1"
        .split_whitespace()
        .enumerate()
    {
        let mv = g.position().parse_uci(u).unwrap();
        g.apply(GameCommand {
            game_id: g.id(),
            expected_revision: g.revision(),
            now: MonotonicMs((i as u64 + 1) * 100),
            action: Action::Play {
                mv,
                provenance: MoveProvenance::Human,
            },
        })
        .unwrap();
    }
    let before = g.clock().unwrap().remaining_ms(Color::Black);
    for delay in [200, before - 1, before] {
        let mut a = g.clone();
        let proposed = Some(a.position().parse_uci("f6g8").unwrap());
        a.apply(GameCommand {
            game_id: a.id(),
            expected_revision: a.revision(),
            now: MonotonicMs(700 + delay),
            action: Action::ClaimDraw {
                claim: DrawClaim::ThreefoldRepetition,
                proposed,
            },
        })
        .unwrap();
        let r = RecordedGame::from_finalized(
            &a.finalized_record().unwrap(),
            RecordSource::Local,
            GameMetadata::default(),
        )
        .unwrap();
        println!(
            "delay={delay} before={before} after={} plies={} {:?}",
            a.clock().unwrap().remaining_ms(Color::Black),
            a.moves().len(),
            a.status()
        );
        assert_eq!(
            a.clock().unwrap().remaining_ms(Color::Black),
            before - delay
        );
        assert_eq!(a.moves().len(), 7);
        if delay < before {
            let p = r.export_canonical_pgn().unwrap();
            println!("{p}");
            assert!(p.contains("[Result \"1/2-1/2\"]") && p.trim_end().ends_with("1/2-1/2"));
            let pg = import_pgn(p.as_bytes(), |_| GameId(43)).unwrap();
            assert_eq!(pg.games()[0].record().dto().moves.len(), 7);
            let mut dto = r.dto().clone();
            dto.outcome.reason = TerminationReason::Claimed(DrawClaim::FiftyMove);
            assert_eq!(
                RecordedGame::from_dto(dto).unwrap_err(),
                RecordError::ImpossibleClaim
            );
        } else {
            assert!(!matches!(
                r.dto().outcome.reason,
                TerminationReason::Claimed(_)
            ));
        }
    }
}
