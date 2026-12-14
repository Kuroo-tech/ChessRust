#![cfg(all(feature = "native", any(unix, windows)))]

use std::{
    io::{BufRead, BufReader},
    path::Path,
    process::{Command, Stdio},
    sync::mpsc,
    thread,
    time::Duration,
};

use chess_store::native::{read_probe, write_probe, write_with_boundary};

#[test]
fn writer_process_entry() {
    let Some(database) = std::env::var_os("CHESSRUST_TEST_REDB_PATH") else {
        return;
    };
    let stop = std::env::var("CHESSRUST_TEST_REDB_STOP").unwrap();
    write_with_boundary(Path::new(&database), "replacement", |boundary| {
        if stop == boundary {
            println!("ready:{boundary}");
            loop {
                thread::park();
            }
        }
    })
    .unwrap();
}

#[test]
fn killed_before_and_after_commit() {
    for (boundary, expected) in [
        ("before-commit", "baseline"),
        ("after-commit", "replacement"),
    ] {
        let folder = tempfile::tempdir().unwrap();
        let database = folder.path().join("probe.redb");
        write_probe(&database, "baseline").unwrap();
        assert_eq!(read_probe(&database).unwrap().as_deref(), Some("baseline"));

        let mut child = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "writer_process_entry", "--nocapture"])
            .env("CHESSRUST_TEST_REDB_PATH", &database)
            .env("CHESSRUST_TEST_REDB_STOP", boundary)
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let stdout = child.stdout.take().unwrap();
        let (send, receive) = mpsc::channel();
        let reader = thread::spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                if line.starts_with("ready:") {
                    let _ = send.send(line);
                    break;
                }
            }
        });

        let marker = receive.recv_timeout(Duration::from_secs(20));
        child.kill().unwrap();
        let status = child.wait().unwrap();
        reader.join().unwrap();
        assert_eq!(marker.unwrap(), format!("ready:{boundary}"));
        #[cfg(unix)]
        assert_eq!(
            std::os::unix::process::ExitStatusExt::signal(&status),
            Some(9)
        );
        #[cfg(windows)]
        assert!(!status.success());
        let reopened = read_probe(&database).unwrap();
        assert_eq!(reopened.as_deref(), Some(expected));
        println!("{boundary}: {status}; reopened {}", reopened.unwrap());
    }
}
