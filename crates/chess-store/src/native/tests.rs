use std::{
    io::{BufRead, BufReader, Write},
    path::Path,
    process::{Command, Stdio},
    sync::mpsc,
    thread,
    time::Duration,
};

use super::*;
use crate::{
    Key, Recovery, Repository, SaveState,
    receipt::ReceiptTrust,
    records::{Data, Kind, Profile, Record},
};
use futures_lite::future::block_on;

fn profile(revision: u64, name: String) -> Record {
    Record {
        id: "me".into(),
        revision,
        data: Data::Profile(Profile {
            id: "me".into(),
            display_name: name,
            practice: None,
        }),
    }
}

#[test]
fn writer_process() {
    let Some(path) = std::env::var_os("TASK15_REDB_CHILD") else {
        return;
    };
    let adapter = Redb::open(Path::new(&path)).unwrap();
    let stop = std::env::var("TASK15_REDB_BOUNDARY").unwrap();
    let record = profile(1, "changed".into());
    let writes = Writes::from([(
        record.key().storage().unwrap(),
        Some(serde_json::to_string(&record).unwrap()),
    )]);
    adapter
        .commit_at(1, writes, |boundary| {
            if boundary == stop {
                println!("commit-boundary");
                std::io::stdout().flush().unwrap();
                loop {
                    thread::park();
                }
            }
        })
        .unwrap();
}

#[test]
fn repository_process_death() {
    for (boundary, revision) in [("before-commit", 0), ("after-commit", 1)] {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("test.redb");
        let repository = Repository::new(Redb::open(&path).unwrap(), ReceiptTrust::default());
        block_on(repository.persist(None, &profile(0, "previous".into()))).unwrap();
        drop(repository);
        let mut child = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "native::tests::writer_process", "--nocapture"])
            .env("TASK15_REDB_CHILD", &path)
            .env("TASK15_REDB_BOUNDARY", boundary)
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let (send, receive) = mpsc::channel();
        let stdout = child.stdout.take().unwrap();
        let reader = thread::spawn(move || {
            for line in BufReader::new(stdout)
                .lines()
                .map_while(std::result::Result::ok)
            {
                if line == "commit-boundary" {
                    let _ = send.send(());
                    break;
                }
            }
        });
        let marker = receive.recv_timeout(Duration::from_secs(15));
        // The writer still owns the file on both sides of the commit.
        let competing = Redb::open(&path);
        child.kill().unwrap();
        let status = child.wait().unwrap();
        #[cfg(unix)]
        assert_eq!(
            std::os::unix::process::ExitStatusExt::signal(&status),
            Some(9)
        );
        #[cfg(windows)]
        assert!(!status.success());
        reader.join().unwrap();
        marker.unwrap();
        assert!(matches!(competing, Err(StorageError::Unavailable)));
        let recovered = Repository::new(Redb::open(&path).unwrap(), ReceiptTrust::default());
        assert_eq!(
            block_on(recovered.get(&Key::new(Kind::Profile, "me")))
                .unwrap()
                .unwrap()
                .revision,
            revision
        );
        println!("{boundary}: {status} left revision {revision}");
    }
}

#[test]
fn future_redb_schema_and_upgrade_rollback() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("test.redb");
    let repo = Repository::new(Redb::open(&path).unwrap(), ReceiptTrust::default());
    block_on(repo.persist(None, &profile(0, "before".into()))).unwrap();
    drop(repo);
    let database = Database::open(&path).unwrap();
    let txn = database.begin_write().unwrap();
    txn.open_table(RECORDS)
        .unwrap()
        .insert(SCHEMA, "2")
        .unwrap();
    txn.abort().unwrap();
    drop(database);
    let adapter = Redb::open(&path).unwrap();
    assert_eq!(
        block_on(adapter.read(GENERATION)).unwrap().as_deref(),
        Some("1")
    );
    let txn = adapter.database.begin_write().unwrap();
    txn.open_table(RECORDS)
        .unwrap()
        .insert(SCHEMA, "2")
        .unwrap();
    txn.commit().unwrap();
    drop(adapter);
    assert!(matches!(Redb::open(&path), Err(StorageError::Version)));
    let database = Database::open(&path).unwrap();
    let txn = database.begin_read().unwrap();
    let table = txn.open_table(RECORDS).unwrap();
    assert_eq!(table.get(SCHEMA).unwrap().unwrap().value(), "2");
    assert_eq!(table.get(GENERATION).unwrap().unwrap().value(), "1");
}

#[cfg(unix)]
#[test]
fn application_directory_permissions() {
    use std::os::unix::fs::PermissionsExt;
    let temp = tempfile::tempdir().unwrap();
    let directory = temp.path().join("read-only");
    std::fs::create_dir(&directory).unwrap();
    std::fs::set_permissions(&directory, std::fs::Permissions::from_mode(0o500)).unwrap();
    let result = Redb::open(&directory.join("store.redb"));
    std::fs::set_permissions(&directory, std::fs::Permissions::from_mode(0o700)).unwrap();
    assert!(matches!(result, Err(StorageError::Permission)));
}

#[test]
#[ignore = "requires an isolated, size-limited filesystem supplied by task15-disk-full.sh"]
fn disk_full_preserves_generation_and_retry() {
    let directory = std::env::var_os("TASK15_LIMITED_FILESYSTEM").unwrap();
    let directory = Path::new(&directory);
    let path = directory.join("store.redb");
    let baseline = profile(0, "before".into());
    let repository = Repository::new(Redb::open(&path).unwrap(), ReceiptTrust::default());
    block_on(repository.persist(None, &baseline)).unwrap();
    let filler = directory.join("fill");
    let mut file = std::fs::File::create(&filler).unwrap();
    loop {
        match file.write_all(&[1; 16 * 1024]) {
            Ok(()) => (),
            Err(error) if error.kind() == std::io::ErrorKind::StorageFull => break,
            Err(error) => panic!("{error}"),
        }
    }
    drop(file);
    let mut recovery = Recovery::pending(vec![77; 256 * 1024]);
    let mut capacity_failure = false;
    for counter in 0..32 {
        let mut proposal = recovery.proposal().unwrap().clone();
        proposal[0] = counter;
        let result = block_on(repository.cache_put(&proposal));
        if result == Err(StorageError::Capacity) {
            recovery = Recovery::pending(proposal);
            recovery.acknowledge(repository.capability(), result.map(|_| ()));
            capacity_failure = true;
            break;
        }
        result.unwrap();
    }
    assert!(capacity_failure);
    assert_eq!(recovery.state(), SaveState::Paused(StorageError::Capacity));
    drop(repository);
    std::fs::remove_file(filler).unwrap();
    let reopened = Repository::new(Redb::open(&path).unwrap(), ReceiptTrust::default());
    assert_eq!(
        block_on(reopened.get(&baseline.key())).unwrap(),
        Some(baseline)
    );
    let result = block_on(reopened.cache_put(recovery.proposal().unwrap()));
    recovery.acknowledge(reopened.capability(), result.map(|_| ()));
    assert_eq!(recovery.state(), SaveState::Saved);
    println!(
        "isolated tmpfs ENOSPC: reopened baseline, same payload committed after space recovery"
    );
}
