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

use crate::ProfileUpdate;
use chess_core::universe::{OpponentProfiles, PROFILE_KEY};

pub async fn profiles(
    update: Option<ProfileUpdate<'_>>,
) -> Result<OpponentProfiles, Box<dyn std::error::Error>> {
    let database = Rexie::builder("chessrust-task1")
        .version(1)
        .add_object_store(ObjectStore::new(STORE))
        .build()
        .await?;
    let result = async {
        let mode = if update.is_some() {
            TransactionMode::ReadWrite
        } else {
            TransactionMode::ReadOnly
        };
        let transaction = database.transaction(&[STORE], mode)?;
        let store = transaction.store(STORE)?;
        let key = JsValue::from_str(PROFILE_KEY);
        let mut profiles = match store.get(key.clone()).await? {
            Some(value) => OpponentProfiles::decode(
                &value
                    .as_string()
                    .ok_or(chess_core::universe::ProfileError::Invalid)?,
            )?,
            None => OpponentProfiles::default(),
        };
        if let Some(update) = update {
            update.apply(&mut profiles)?;
            store
                .put(&JsValue::from_str(&profiles.encode()?), Some(&key))
                .await?;
        }
        transaction.done().await?;
        Ok(profiles)
    }
    .await;
    database.close();
    result
}
