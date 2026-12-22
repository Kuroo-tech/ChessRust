#![cfg(all(feature = "native", not(target_arch = "wasm32")))]

use chess_store::{Repository, StorageError, ipc, native::Redb, receipt::ReceiptTrust};
use serde_json::{Value, json};

async fn query(repo: &Repository<Redb>, payload: Value) -> Value {
    let response = ipc::execute(repo, &payload.to_string()).await.unwrap();
    serde_json::from_str::<Value>(&response).unwrap()["data"].clone()
}

#[test]
fn archive_search_is_bounded_paginated_and_read_only() {
    futures_lite::future::block_on(async {
        let dir = tempfile::tempdir().unwrap();
        let repo = Repository::new(
            Redb::open(&dir.path().join("archive.redb")).unwrap(),
            ReceiptTrust::default(),
        );
        let text = r#"[White "Minh"]
[Black "Hà"]
[Result "1-0"]

1. e4 1-0

[White "Hà"]
[Black "Minh"]
[Result "0-1"]

1. d4 0-1

[White "?"]
[Black "Hà"]

1. c4 *"#;
        let mut import = json!({"action":"import_pgn","text":text,"generation":null});
        import["generation"] = query(&repo, import.clone()).await["generation"].clone();
        query(&repo, import).await;
        let generation = json!({"action":"library_generation"});
        let before = query(&repo, generation.clone()).await;
        let request = |filter: Value| json!({"action":"filtered_games","limit":10,"after":null,"filter":filter});
        let count = |page: Value| page["records"].as_array().unwrap().len();
        assert_eq!(
            count(
                query(
                    &repo,
                    request(json!({"variant":null,"source":null,"timed":null}))
                )
                .await
            ),
            3
        );
        let mut filter =
            json!({"variant":null,"player":"  HÀ ","side":"black","source":"pgn","timed":false});
        let mut req = request(filter.clone());
        req["limit"] = json!(1);
        let first = query(&repo, req.clone()).await;
        assert!(first["next"].is_string());
        req["after"] = first["next"].clone();
        let second = query(&repo, req).await;
        assert_eq!(count(first.clone()), 1);
        assert_eq!(count(second.clone()), 1);
        assert_ne!(first["records"][0]["id"], second["records"][0]["id"]);
        filter["result"] = json!(chess_core::GameResult::Unfinished);
        assert_eq!(count(query(&repo, request(filter.clone())).await), 1);
        filter["side"] = json!("white");
        assert_eq!(count(query(&repo, request(filter)).await), 0);
        assert_eq!(
            count(
                query(
                    &repo,
                    request(json!({"variant":null,"source":null,"timed":null,"player":"?"}))
                )
                .await
            ),
            0
        );
        let oversized =
            request(json!({"variant":null,"source":null,"timed":null,"player":"a".repeat(513)}));
        assert_eq!(
            ipc::execute(&repo, &oversized.to_string()).await,
            Err(StorageError::Capacity)
        );
        assert_eq!(query(&repo, generation).await, before);
    });
}
