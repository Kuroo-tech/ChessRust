#![cfg(all(feature = "native", not(target_arch = "wasm32")))]

use chess_core::{AnalysisTree, GameId, Position, RecordedGame};
use chess_store::{
    Key, Repository, StorageError,
    backup::{ConflictPolicy, ExportBundle},
    native::Redb,
    receipt::ReceiptTrust,
    records::{Data, Kind, Record, Study},
};

#[test]
fn named_study_is_atomic_portable_and_never_a_library_game() {
    futures_lite::future::block_on(async {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("studies.redb");
        let open = || Repository::new(Redb::open(&path).unwrap(), ReceiptTrust::default());
        let repo = open();
        let game = RecordedGame::study_position(GameId(42), &Position::default()).unwrap();
        let tree = AnalysisTree::from_record(&game).unwrap();
        let tree = Record {
            id: "study-example".into(),
            revision: 0,
            data: Data::AnalysisTree(tree.to_dto()),
        };
        let mut study = Record {
            id: "example".into(),
            revision: 0,
            data: Data::Study(Study {
                id: "example".into(),
                title: "Opening practice".into(),
                analysis_tree_id: tree.id.clone(),
                initial_fen: game.dto().initial_fen.clone(),
                tags: vec!["opening".into()],
                notes: "Private study notes".into(),
                created_at_ms: Some(10),
                updated_at_ms: Some(10),
            }),
        };
        let mut broken = study.clone();
        if let Data::Study(study) = &mut broken.data {
            study.initial_fen = "invalid".into();
        }
        assert_eq!(
            repo.create_study(game.dto(), &tree, &broken).await,
            Err(StorageError::Invalid)
        );
        assert!(repo.snapshot().await.unwrap().records.is_empty());
        repo.create_study(game.dto(), &tree, &study).await.unwrap();
        repo.persist(Some(0), &{
            study.revision = 1;
            if let Data::Study(study) = &mut study.data {
                study.notes.push_str(" updated");
                study.updated_at_ms = Some(11);
            }
            study.clone()
        })
        .await
        .unwrap();
        assert_eq!(
            repo.delete_study("example", 0).await,
            Err(StorageError::Conflict)
        );
        assert!(repo.library(None, 20).await.unwrap().records.is_empty());
        drop(repo);
        let repo = open();
        assert_eq!(repo.get(&study.key()).await.unwrap(), Some(study.clone()));
        assert_eq!(repo.get(&tree.key()).await.unwrap(), Some(tree.clone()));
        let exported = ExportBundle::build(
            &repo.snapshot().await.unwrap(),
            "example",
            "2026-12-12T00:00:00Z",
            20,
        )
        .unwrap();
        let restored = Repository::new(
            Redb::open(&directory.path().join("restored.redb")).unwrap(),
            ReceiptTrust::default(),
        );
        let preview = restored.preview_import(&exported).await.unwrap();
        restored
            .merge_import(preview, ConflictPolicy::Reject)
            .await
            .unwrap();
        assert_eq!(restored.get(&study.key()).await.unwrap(), Some(study));
        repo.delete_study("example", 1).await.unwrap();
        assert_eq!(repo.get(&tree.key()).await.unwrap(), None);
        let source = Key::new(Kind::Game, &game.dto().id);
        assert_eq!(
            repo.get(&source).await.unwrap().unwrap().data,
            Data::Game(game.dto().clone())
        );
        assert!(
            repo.snapshot()
                .await
                .unwrap()
                .records
                .iter()
                .all(|row| matches!(row.data, Data::Game(_)))
        );
    });
}
