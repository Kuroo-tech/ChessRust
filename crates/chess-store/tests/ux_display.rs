#![cfg(all(feature = "native", not(target_arch = "wasm32")))]

use chess_store::{
    Repository, StorageError,
    backup::{ConflictPolicy, ExportBundle},
    ipc::{self, Request},
    native::Redb,
    receipt::ReceiptTrust,
    records::{BoardPalette, Data, DisplayPreferences, PieceSet, Record, Setting, Theme},
};

#[test]
fn display_settings_survive_ipc_reopen_and_portable_restore() {
    futures_lite::future::block_on(async {
        let dir = tempfile::tempdir().unwrap();
        let open = |name: &str| {
            Repository::new(
                Redb::open(&dir.path().join(name)).unwrap(),
                ReceiptTrust::default(),
            )
        };
        let repo = open("original");
        let prefs = Record {
            id: DisplayPreferences::ID.into(),
            revision: 0,
            data: Data::Setting(Setting::DisplayPreferences(DisplayPreferences {
                theme: Theme::Dark,
                palette: BoardPalette::Clay,
                pieces: PieceSet::Geometric,
                animation: false,
                flipped: true,
                ..Default::default()
            })),
        };
        let payload = serde_json::to_string(&Request::Persist {
            expected_revision: None,
            record: Box::new(prefs.clone()),
        })
        .unwrap();
        ipc::execute(&repo, &payload).await.unwrap();
        let generation = repo.snapshot().await.unwrap().generation;
        ipc::execute(&repo, &payload).await.unwrap();
        assert_eq!(repo.snapshot().await.unwrap().generation, generation);
        let stale = serde_json::to_string(&Request::Persist {
            expected_revision: None,
            record: Box::new(Record {
                data: Data::Setting(Setting::DisplayPreferences(DisplayPreferences::default())),
                ..prefs.clone()
            }),
        })
        .unwrap();
        assert_eq!(
            ipc::execute(&repo, &stale).await,
            Err(StorageError::Conflict)
        );
        drop(repo);
        let reopened = open("original");
        assert_eq!(
            reopened.get(&prefs.key()).await.unwrap(),
            Some(prefs.clone())
        );
        let bundle = ExportBundle::build(
            &reopened.snapshot().await.unwrap(),
            "display",
            "2026-12-13T00:00:00Z",
            20,
        )
        .unwrap();
        let restored = open("restored");
        let preview = restored.preview_import(&bundle).await.unwrap();
        restored
            .merge_import(preview, ConflictPolicy::Reject)
            .await
            .unwrap();
        assert_eq!(restored.get(&prefs.key()).await.unwrap(), Some(prefs));
    });
}
