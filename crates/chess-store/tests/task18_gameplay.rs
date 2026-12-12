#![cfg(all(feature = "native", not(target_arch = "wasm32")))]

use chess_core::{
    Action, ChessGame, Color, GameCommand, GameId, GameStatus, LiveTimeControl, LocalPractice,
    LocalSnapshot, MonotonicMs, MoveProvenance, RealtimePreset, Side, StartGame, StartPosition,
    universe::{OpponentProfiles, PracticeOpponent, ROSTER},
};
use chess_store::{
    Repository, StorageError, ipc,
    native::Redb,
    receipt::ReceiptTrust,
    records::{Data, Record},
};

fn apply(game: &mut ChessGame, at: u64, action: Action) {
    game.apply(GameCommand {
        game_id: game.id(),
        expected_revision: game.revision(),
        now: MonotonicMs(at),
        action,
    })
    .unwrap();
}

#[test]
fn recovered_practice_finalization_is_atomic_and_idempotent_in_redb() {
    futures_lite::future::block_on(async {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("arena.redb");
        let open = || Repository::new(Redb::open(&path).unwrap(), ReceiptTrust::default());
        let repository = open();
        let id = GameId(18);
        let opponent = PracticeOpponent::pin(&ROSTER[0], id, 9);
        let mut game = ChessGame::start(StartGame::casual(
            id,
            StartPosition::Standard,
            Some(LiveTimeControl::Preset(RealtimePreset::ALL[2])),
            MonotonicMs(100),
        ))
        .unwrap();
        let mv = game.position().parse_uci("e2e4").unwrap();
        apply(
            &mut game,
            167,
            Action::Play {
                mv,
                provenance: MoveProvenance::Bot,
            },
        );
        let captured = LocalSnapshot::capture(&game, MonotonicMs(207)).unwrap();
        let mut active = Record {
            id: captured.game_id.clone(),
            revision: 0,
            data: Data::ActiveGame(captured.clone()),
        };
        let mut wrong = captured.clone();
        wrong.practice = Some(LocalPractice {
            opponent: opponent.clone(),
            human: Side::White,
        });
        active.data = Data::ActiveGame(wrong);
        assert_eq!(
            repository.persist(None, &active).await,
            Err(StorageError::Invalid)
        );
        let mut captured = captured;
        captured.practice = Some(LocalPractice {
            opponent: opponent.clone(),
            human: Side::Black,
        });
        active.data = Data::ActiveGame(captured);
        repository.persist(None, &active).await.unwrap();
        drop(repository);

        let repository = open();
        let (_, mut recovered) = repository.load_active(id).await.unwrap().unwrap();
        assert!(matches!(recovered.status(), GameStatus::Paused(_)));
        assert_eq!(recovered.moves().len(), 1);
        let listing = ipc::execute(&repository, r#"{"action":"active_games","after":null}"#)
            .await
            .unwrap();
        assert!(listing.contains(&active.id));
        apply(&mut recovered, 300, Action::Abort);
        let aborted = recovered.finalized_record().unwrap();
        assert_eq!(aborted.outcome().result, chess_core::GameResult::Unfinished);
        apply(&mut game, 240, Action::Resign { side: Color::Black });
        let completed = OpponentProfiles::practice_record(&game, opponent, Color::Black).unwrap();
        let final_row = Record {
            id: active.id.clone(),
            revision: completed.game.revision,
            data: Data::Game(completed.game),
        };
        assert_eq!(
            repository.finalize_local(1, &final_row).await,
            Err(StorageError::Conflict)
        );
        assert_eq!(
            repository.get(&active.key()).await.unwrap(),
            Some(active.clone())
        );
        assert_eq!(repository.get(&final_row.key()).await.unwrap(), None);
        repository.finalize_local(0, &final_row).await.unwrap();
        repository.finalize_local(0, &final_row).await.unwrap();
        drop(repository);

        let repository = open();
        assert_eq!(repository.get(&active.key()).await.unwrap(), None);
        assert_eq!(
            repository.get(&final_row.key()).await.unwrap(),
            Some(final_row)
        );
        assert_eq!(repository.library(None, 10).await.unwrap().records.len(), 1);
        assert_eq!(
            repository
                .practice_history(None, None)
                .await
                .unwrap()
                .unwrap()
                .encounters
                .len(),
            1
        );
    });
}
