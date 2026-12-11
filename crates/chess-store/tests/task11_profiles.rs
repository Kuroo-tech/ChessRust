#![cfg(all(feature = "native", not(target_arch = "wasm32")))]

use chess_core::universe::{PROFILE_KEY, ROSTER};
use chess_store::{ProfileUpdate, native};
use redb::{Database, ReadableTable, TableDefinition};

#[test]
fn redb_profile_updates_reopen_and_reject_corruption_without_replacing_it() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("private.redb");
    let bot = ROSTER[4].id;
    native::write_probe(&path, "task-1 probe").unwrap();
    let db = Database::open(&path).unwrap();
    native::profiles(
        &db,
        Some(ProfileUpdate::Favorite {
            bot,
            selected: true,
        }),
    )
    .unwrap();
    drop(db);

    let db = Database::open(&path).unwrap();
    let restored = native::profiles(&db, None).unwrap();
    assert!(restored.favorites().contains(&bot));
    assert!(restored.rivals().is_empty());
    let tx = db.begin_write().unwrap();
    let table = TableDefinition::<&str, &str>::new("bootstrap");
    tx.open_table(table)
        .unwrap()
        .insert(PROFILE_KEY, "damaged")
        .unwrap();
    tx.commit().unwrap();
    assert!(
        native::profiles(
            &db,
            Some(ProfileUpdate::Favorite {
                bot,
                selected: false
            })
        )
        .is_err()
    );
    let tx = db.begin_write().unwrap();
    assert_eq!(
        tx.open_table(table)
            .unwrap()
            .get(PROFILE_KEY)
            .unwrap()
            .unwrap()
            .value(),
        "damaged"
    );
    drop(tx);
    drop(db);
    assert_eq!(
        native::read_probe(&path).unwrap().as_deref(),
        Some("task-1 probe")
    );
}
