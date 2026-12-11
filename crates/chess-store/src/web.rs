use rexie::{ObjectStore, Rexie, TransactionMode};
use wasm_bindgen::JsValue;

const STORE: &str = "bootstrap";
const VALUE: &str = "retained-value";

pub async fn probe() -> Result<&'static str, rexie::Error> {
    let database = Rexie::builder("chessrust-task1")
        .version(1)
        .add_object_store(ObjectStore::new(STORE))
        .build()
        .await?;
    let key = JsValue::from_str(chess_core::PROBE_KEY);
    let transaction = database.transaction(&[STORE], TransactionMode::ReadOnly)?;
    let existing = transaction.store(STORE)?.get(key.clone()).await?;
    transaction.done().await?;

    let status = match existing {
        Some(value) if value.as_string().as_deref() == Some(VALUE) => "reopened",
        Some(_) => "unexpected-value",
        None => {
            let transaction = database.transaction(&[STORE], TransactionMode::ReadWrite)?;
            transaction
                .store(STORE)?
                .put(&JsValue::from_str(VALUE), Some(&key))
                .await?;
            transaction.done().await?;
            "committed"
        }
    };
    database.close();
    Ok(status)
}
