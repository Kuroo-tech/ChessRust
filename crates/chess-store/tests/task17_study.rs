#![cfg(all(feature = "native", not(target_arch = "wasm32")))]

use chess_core::{GameId, NodeNote};
use chess_store::{
    Key, Repository, StorageError, ipc,
    native::Redb,
    receipt::ReceiptTrust,
    records::{Data, Kind, Record},
};

#[test]
fn study_node_save_is_atomic_revisioned_and_reopenable_through_native_ipc() {
    futures_lite::future::block_on(async {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("study.redb");
        let open = || Repository::new(Redb::open(&path).unwrap(), ReceiptTrust::default());
        let repository = open();
        let pgn = "[Event \"Study\"]\n[Result \"*\"]\n\n1. e4 e5 *";
        let document = chess_core::import_pgn(pgn.as_bytes(), |_| GameId(41)).unwrap();
        let game = document.games()[0].record().dto();
        let mut tree = document.games()[0].tree().clone();
        let node = tree.root();
        let mut notes = tree.node(node).unwrap().dto().notes.clone();
        notes
            .after
            .push(NodeNote::Comment("[%chessrust-marks Ge2e4 ]".into()));
        tree.set_notes(node, notes).unwrap();
        let record = Record {
            id: "local-study".into(),
            revision: 0,
            data: Data::AnalysisTree(tree.to_dto()),
        };
        let mut invalid = record.clone();
        if let Data::AnalysisTree(tree) = &mut invalid.data {
            tree.game_hash[0] ^= 1;
        }
        let source_key = Key::new(Kind::Game, &game.id);
        assert_eq!(
            repository.save_study_tree(game, &invalid, None).await,
            Err(StorageError::Invalid)
        );
        assert_eq!(repository.get(&source_key).await.unwrap(), None);
        assert_eq!(repository.get(&record.key()).await.unwrap(), None);
        let payload = serde_json::to_string(&ipc::Request::SaveStudyTree {
            source: Box::new(game.clone()),
            tree: Box::new(record.clone()),
            expected_revision: None,
        })
        .unwrap();
        assert_eq!(
            ipc::execute(&repository, &payload).await.unwrap(),
            r#"{"result":"committed"}"#
        );
        assert_eq!(
            ipc::execute(&repository, &payload).await,
            Err(StorageError::Conflict)
        );
        drop(repository);
        let repository = open();
        assert_eq!(repository.get(&record.key()).await.unwrap(), Some(record));
        assert_eq!(
            repository.get(&source_key).await.unwrap().unwrap().data,
            Data::Game(game.clone())
        );
    });
}
