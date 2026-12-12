use rexie::{ObjectStore, Rexie, TransactionMode};
use wasm_bindgen::JsValue;

const STORE: &str = "bootstrap";
const VALUE: &str = "retained-value";

pub async fn probe() -> Result<&'static str, rexie::Error> {
    if let Some((bridge, invoke)) = native_ipc() {
        let value =
            native_invoke(&bridge, &invoke, "read_task1_probe", &js_sys::Object::new()).await;
        return Ok(
            if value.ok().and_then(|value| value.as_string()).as_deref() == Some(VALUE) {
                "reopened"
            } else {
                "error"
            },
        );
    }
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
    let update = update.map(crate::PracticeUpdate::try_from).transpose()?;
    let state = if let Some((bridge, invoke)) = native_ipc() {
        native_practice(&bridge, &invoke, update).await?
    } else {
        let repo = crate::Repository::new(
            IndexedDb::open().await?,
            crate::receipt::ReceiptTrust::default(),
        );
        let current = repo.practice_history(None, None).await?;
        let legacy = if current.is_none() {
            legacy_practice().await?
        } else {
            None
        };
        if update.is_none() && legacy.is_none() {
            current
        } else {
            repo.practice_history(update, legacy).await?
        }
    };
    Ok(OpponentProfiles::from_practice_history(
        state.unwrap_or_default(),
    )?)
}

async fn legacy_practice() -> StoreResult<Option<chess_core::universe::PracticeHistory>> {
    let database = Rexie::builder("chessrust-task1")
        .version(1)
        .add_object_store(ObjectStore::new(STORE))
        .build()
        .await
        .map_err(|_| StorageError::Unavailable)?;
    let result = async {
        let txn = database.transaction(&[STORE], TransactionMode::ReadOnly)?;
        let value = txn
            .store(STORE)?
            .get(JsValue::from_str(PROFILE_KEY))
            .await?;
        txn.done().await?;
        Ok::<_, rexie::Error>(value)
    }
    .await;
    database.close();
    let value = result.map_err(|_| StorageError::Unavailable)?;
    value
        .map(|value| {
            let json = value.as_string().ok_or(StorageError::Invalid)?;
            OpponentProfiles::decode(&json)
                .and_then(|profiles| profiles.practice_history())
                .map_err(|_| StorageError::Invalid)
        })
        .transpose()
}

fn native_ipc() -> Option<(JsValue, Function)> {
    let window = web_sys::window()?;
    let bridge = Reflect::get(&window, &JsValue::from_str("__TAURI_INTERNALS__")).ok()?;
    let invoke = Reflect::get(&bridge, &JsValue::from_str("invoke"))
        .ok()?
        .dyn_into()
        .ok()?;
    Some((bridge, invoke))
}

async fn native_invoke(
    bridge: &JsValue,
    invoke: &Function,
    command: &str,
    args: &Object,
) -> StoreResult<JsValue> {
    let promise: Promise = invoke
        .call2(bridge, &JsValue::from_str(command), args)
        .and_then(JsValue::dyn_into)
        .map_err(js_error)?;
    JsFuture::from(promise)
        .await
        .map_err(|error| match error.as_string().as_deref() {
            Some("conflict") => StorageError::Conflict,
            Some("capacity") => StorageError::Capacity,
            Some("invalid") => StorageError::Invalid,
            _ => js_error(error),
        })
}

async fn native_repository(
    bridge: &JsValue,
    invoke: &Function,
    request: crate::ipc::Request,
) -> StoreResult<crate::ipc::Response> {
    let args = Object::new();
    let payload = serde_json::to_string(&request).map_err(|_| StorageError::Invalid)?;
    Reflect::set(
        &args,
        &JsValue::from_str("payload"),
        &JsValue::from_str(&payload),
    )
    .map_err(js_error)?;
    let encoded = native_invoke(bridge, invoke, "local_repository", &args)
        .await?
        .as_string()
        .ok_or(StorageError::Invalid)?;
    serde_json::from_str(&encoded).map_err(|_| StorageError::Invalid)
}

pub async fn load_study_tree(id: &str) -> StoreResult<Option<crate::records::Record>> {
    use crate::{
        Key, Repository,
        ipc::{Request, Response},
        records::Kind,
    };
    let key = Key::new(Kind::AnalysisTree, id);
    if let Some((bridge, invoke)) = native_ipc() {
        match native_repository(&bridge, &invoke, Request::Read { key }).await? {
            Response::Record(record) => Ok(record.map(|record| *record)),
            _ => Err(StorageError::Invalid),
        }
    } else {
        let repo = Repository::new(
            IndexedDb::open().await?,
            crate::receipt::ReceiptTrust::default(),
        );
        repo.get(&key).await
    }
}

pub async fn save_study_tree(
    source: &chess_core::GameRecordDto,
    tree: crate::records::Record,
    expected_revision: Option<u64>,
) -> StoreResult<()> {
    use crate::{
        Repository,
        ipc::{Request, Response},
    };
    if let Some((bridge, invoke)) = native_ipc() {
        let request = Request::SaveStudyTree {
            source: Box::new(source.clone()),
            tree: Box::new(tree),
            expected_revision,
        };
        match native_repository(&bridge, &invoke, request).await? {
            Response::Committed => Ok(()),
            _ => Err(StorageError::Invalid),
        }
    } else {
        let repo = Repository::new(
            IndexedDb::open().await?,
            crate::receipt::ReceiptTrust::default(),
        );
        repo.save_study_tree(source, &tree, expected_revision).await
    }
}

pub async fn display_preferences(
    update: Option<crate::records::DisplayPreferences>,
) -> StoreResult<crate::records::DisplayPreferences> {
    use crate::{
        Key, Repository,
        ipc::{Request, Response},
        records::{Data, DisplayPreferences, Kind, Record, Setting},
    };

    enum Adapter {
        Native(JsValue, Function),
        Browser(Repository<IndexedDb>),
    }

    impl Adapter {
        async fn read(&self, id: &str) -> StoreResult<Option<Record>> {
            let key = Key::new(Kind::Setting, id);
            match self {
                Self::Native(bridge, invoke) => {
                    match native_repository(bridge, invoke, Request::Read { key }).await? {
                        Response::Record(record) => Ok(record.map(|record| *record)),
                        _ => Err(StorageError::Invalid),
                    }
                }
                Self::Browser(repo) => repo.get(&key).await,
            }
        }

        async fn persist(&self, expected_revision: Option<u64>, record: Record) -> StoreResult<()> {
            match self {
                Self::Native(bridge, invoke) => match native_repository(
                    bridge,
                    invoke,
                    Request::Persist {
                        expected_revision,
                        record: Box::new(record),
                    },
                )
                .await?
                {
                    Response::Committed => Ok(()),
                    _ => Err(StorageError::Invalid),
                },
                Self::Browser(repo) => repo.persist(expected_revision, &record).await,
            }
        }
    }

    let adapter = match native_ipc() {
        Some((bridge, invoke)) => Adapter::Native(bridge, invoke),
        None => Adapter::Browser(Repository::new(
            IndexedDb::open().await?,
            crate::receipt::ReceiptTrust::default(),
        )),
    };
    let id = DisplayPreferences::ID;
    if let Some(preferences) = update {
        // A different repository transaction can advance the shared generation.
        for _ in 0..3 {
            let revision = adapter.read(id).await?.map(|record| record.revision);
            let record = Record {
                id: id.into(),
                revision: revision.map_or(0, |revision| revision.saturating_add(1)),
                data: Data::Setting(Setting::DisplayPreferences(preferences)),
            };
            match adapter.persist(revision, record).await {
                Err(StorageError::Conflict) => {}
                result => return result.map(|()| preferences),
            }
        }
        return Err(StorageError::Conflict);
    }

    if let Some(Record {
        data: Data::Setting(Setting::DisplayPreferences(preferences)),
        ..
    }) = adapter.read(id).await?
    {
        return Ok(preferences);
    }
    let flipped = matches!(
        adapter.read("board_flipped").await?,
        Some(Record {
            data: Data::Setting(Setting::BoardFlipped(true)),
            ..
        })
    );
    Ok(DisplayPreferences {
        flipped,
        ..DisplayPreferences::default()
    })
}

async fn native_practice(
    bridge: &JsValue,
    invoke: &Function,
    update: Option<crate::PracticeUpdate>,
) -> StoreResult<Option<chess_core::universe::PracticeHistory>> {
    let crate::ipc::Response::PracticeProfiles(current) = native_repository(
        bridge,
        invoke,
        crate::ipc::Request::PracticeProfiles {
            update: None,
            legacy: None,
        },
    )
    .await?
    else {
        return Err(StorageError::Invalid);
    };
    let legacy = if current.is_none() {
        legacy_practice().await?
    } else {
        None
    };
    if update.is_none() && legacy.is_none() {
        return Ok(current);
    }
    let crate::ipc::Response::PracticeProfiles(profiles) = native_repository(
        bridge,
        invoke,
        crate::ipc::Request::PracticeProfiles { update, legacy },
    )
    .await?
    else {
        return Err(StorageError::Invalid);
    };
    Ok(profiles)
}

use std::{cell::Cell, rc::Rc};

use js_sys::{Array, Function, Object, Promise, Reflect};
use wasm_bindgen::{JsCast, closure::Closure};
use wasm_bindgen_futures::JsFuture;
use web_sys::{
    DomException, Event, IdbDatabase, IdbKeyRange, IdbObjectStore, IdbRequest, IdbTransaction,
    IdbTransactionMode,
};

use crate::repository::{
    Backend, Capability, GENERATION, Result as StoreResult, Rows, StorageError, Writes,
    compare_generation, sealed,
};

pub const DATABASE_NAME: &str = "chess_rust_db";
const RECORDS: &str = "repository";
const SENTINEL: &str = "meta/sentinel";

pub struct IndexedDb {
    database: IdbDatabase,
    capability: Capability,
    strict: Cell<bool>,
    _version_change: Closure<dyn FnMut(Event)>,
}

impl IndexedDb {
    pub async fn open() -> StoreResult<Self> {
        let window = web_sys::window().ok_or(StorageError::Unavailable)?;
        let factory = window
            .indexed_db()
            .map_err(js_error)?
            .ok_or(StorageError::Unavailable)?;
        let open = factory.open_with_u32(DATABASE_NAME, 1).map_err(js_error)?;
        let pending = open.clone();
        let upgrade = Closure::<dyn FnMut(Event)>::new(move |_| {
            let result = pending
                .result()
                .and_then(|value| value.dyn_into::<IdbDatabase>())
                .and_then(|database| database.create_object_store(RECORDS));
            if result.is_err()
                && let Some(txn) = pending.transaction()
            {
                let _ = txn.abort();
            }
        });
        open.set_onupgradeneeded(Some(upgrade.as_ref().unchecked_ref()));
        let result = PendingRequest::new(open.clone().unchecked_into())
            .result()
            .await;
        open.set_onupgradeneeded(None);
        let database: IdbDatabase = result.map_err(js_error)?.dyn_into().map_err(js_error)?;
        let closing = database.clone();
        let version_change = Closure::<dyn FnMut(Event)>::new(move |_| closing.close());
        database.set_onversionchange(Some(version_change.as_ref().unchecked_ref()));
        let mut adapter = Self {
            database,
            capability: Capability::AtRisk,
            strict: Cell::new(false),
            _version_change: version_change,
        };
        adapter.probe_write().await?;
        if adapter.read(SENTINEL).await?.as_deref() != Some("available") {
            return Err(StorageError::Unavailable);
        }
        // Leave a stable sentinel so simultaneous open probes cannot erase each
        // other's observation. The write/delete probe uses a separate key.
        adapter.probe_delete().await?;
        let persistent = window.navigator().storage().persisted().ok();
        if let Some(persistent) = persistent
            && JsFuture::from(persistent)
                .await
                .ok()
                .and_then(|value| value.as_bool())
                == Some(true)
        {
            adapter.capability = Capability::Durable;
        }
        Ok(adapter)
    }

    pub async fn request_persistence(&mut self) -> Capability {
        if let Some(window) = web_sys::window()
            && let Ok(pending) = window.navigator().storage().persist()
            && JsFuture::from(pending)
                .await
                .ok()
                .and_then(|value| value.as_bool())
                == Some(true)
        {
            self.capability = Capability::Durable;
        }
        self.capability
    }

    pub fn strict_durability_requested(&self) -> bool {
        self.strict.get()
    }

    fn transaction(&self, write: bool) -> StoreResult<IdbTransaction> {
        let mode = if write {
            IdbTransactionMode::Readwrite
        } else {
            IdbTransactionMode::Readonly
        };
        if write {
            let method: Function = Reflect::get(&self.database, &JsValue::from_str("transaction"))
                .and_then(JsValue::dyn_into)
                .map_err(js_error)?;
            let options = Object::new();
            Reflect::set(
                &options,
                &JsValue::from_str("durability"),
                &JsValue::from_str("strict"),
            )
            .map_err(js_error)?;
            match method.call3(
                &self.database,
                &JsValue::from_str(RECORDS),
                &JsValue::from_str("readwrite"),
                &options,
            ) {
                Ok(value) => {
                    self.strict.set(true);
                    return value.dyn_into().map_err(js_error);
                }
                Err(error) if !error.is_instance_of::<js_sys::TypeError>() => {
                    return Err(js_error(error));
                }
                Err(_) => self.strict.set(false),
            }
        }
        self.database
            .transaction_with_str_and_mode(RECORDS, mode)
            .map_err(js_error)
    }

    async fn probe_write(&self) -> StoreResult<()> {
        let txn = self.transaction(true)?;
        let store = txn.object_store(RECORDS).map_err(js_error)?;
        let key = JsValue::from_str(SENTINEL);
        store
            .put_with_key(&JsValue::from_str("available"), &key)
            .map_err(js_error)?;
        complete(&txn).await
    }

    async fn probe_delete(&self) -> StoreResult<()> {
        let txn = self.transaction(true)?;
        let store = txn.object_store(RECORDS).map_err(js_error)?;
        let key = JsValue::from_str("meta/sentinel-delete");
        store.put_with_key(&JsValue::TRUE, &key).map_err(js_error)?;
        store.delete(&key).map_err(js_error)?;
        complete(&txn).await
    }
}

impl Drop for IndexedDb {
    fn drop(&mut self) {
        self.database.set_onversionchange(None);
        self.database.close();
    }
}

fn js_error(error: JsValue) -> StorageError {
    error
        .dyn_into::<DomException>()
        .map_or(StorageError::Unavailable, |error| {
            match error.name().as_str() {
                "QuotaExceededError" => StorageError::Capacity,
                "SecurityError" | "NotAllowedError" => StorageError::Permission,
                "VersionError" => StorageError::Version,
                "AbortError" => StorageError::Aborted,
                _ => StorageError::Unavailable,
            }
        })
}

type EventHandler = Closure<dyn FnMut(Event)>;

struct EventWait {
    future: JsFuture,
    success: EventHandler,
    failure: EventHandler,
}

impl EventWait {
    fn new(
        ok: impl Fn() -> std::result::Result<JsValue, JsValue> + 'static,
        err: impl Fn() -> JsValue + 'static,
    ) -> Self {
        let ok = Rc::new(ok);
        let err = Rc::new(err);
        let mut handlers = None;
        let promise = Promise::new(&mut |resolve, reject| {
            let failed = reject.clone();
            let ok = Rc::clone(&ok);
            let success = EventHandler::new(move |_| {
                let _ = match ok() {
                    Ok(value) => resolve.call1(&JsValue::UNDEFINED, &value),
                    Err(error) => failed.call1(&JsValue::UNDEFINED, &error),
                };
            });
            let err = Rc::clone(&err);
            let failure = EventHandler::new(move |_| {
                let _ = reject.call1(&JsValue::UNDEFINED, &err());
            });
            handlers = Some((success, failure));
        });
        let (success, failure) =
            handlers.expect("the Promise constructor invokes its executor synchronously");
        Self {
            future: JsFuture::from(promise),
            success,
            failure,
        }
    }
}

struct PendingRequest {
    request: IdbRequest,
    events: EventWait,
}

impl PendingRequest {
    fn new(request: IdbRequest) -> Self {
        let success = request.clone();
        let failed = request.clone();
        let events = EventWait::new(
            move || success.result(),
            move || {
                failed
                    .error()
                    .ok()
                    .flatten()
                    .map_or(JsValue::UNDEFINED, Into::into)
            },
        );
        request.set_onsuccess(Some(events.success.as_ref().unchecked_ref()));
        request.set_onerror(Some(events.failure.as_ref().unchecked_ref()));
        Self { request, events }
    }

    async fn result(mut self) -> std::result::Result<JsValue, JsValue> {
        (&mut self.events.future).await
    }
}

impl Drop for PendingRequest {
    fn drop(&mut self) {
        self.request.set_onsuccess(None);
        self.request.set_onerror(None);
    }
}

async fn complete(txn: &IdbTransaction) -> StoreResult<()> {
    let transaction = txn.clone();
    let mut events = EventWait::new(
        || Ok(JsValue::UNDEFINED),
        move || transaction.error().map_or(JsValue::UNDEFINED, Into::into),
    );
    txn.set_oncomplete(Some(events.success.as_ref().unchecked_ref()));
    txn.set_onabort(Some(events.failure.as_ref().unchecked_ref()));
    let result = (&mut events.future).await;
    txn.set_oncomplete(None);
    txn.set_onabort(None);
    result.map(|_| ()).map_err(|error| {
        if error.is_undefined() {
            StorageError::Aborted
        } else {
            js_error(error)
        }
    })
}

fn text(value: JsValue) -> StoreResult<Option<String>> {
    if value.is_undefined() {
        Ok(None)
    } else {
        value.as_string().map(Some).ok_or(StorageError::Invalid)
    }
}

fn schedule_writes(
    store: &IdbObjectStore,
    guard: &IdbRequest,
    expected: u64,
    writes: Writes,
) -> StoreResult<()> {
    let current = text(guard.result().map_err(js_error)?)?;
    let next = compare_generation(current.as_deref(), expected)?;
    for (key, value) in writes {
        let key = JsValue::from_str(&key);
        match value {
            Some(value) => store.put_with_key(&JsValue::from_str(&value), &key),
            None => store.delete(&key),
        }
        .map_err(js_error)?;
    }
    store
        .put_with_key(&JsValue::from_str(&next), &JsValue::from_str(GENERATION))
        .map_err(js_error)?;
    Ok(())
}

impl sealed::Sealed for IndexedDb {}

impl Backend for IndexedDb {
    async fn read(&self, key: &str) -> StoreResult<Option<String>> {
        let txn = self.transaction(false)?;
        let store = txn.object_store(RECORDS).map_err(js_error)?;
        text(
            PendingRequest::new(store.get(&JsValue::from_str(key)).map_err(js_error)?)
                .result()
                .await
                .map_err(js_error)?,
        )
    }

    async fn scan(&self, prefix: &str, after: &str, limit: usize) -> StoreResult<Rows> {
        let txn = self.transaction(false)?;
        let store = txn.object_store(RECORDS).map_err(js_error)?;
        let range = IdbKeyRange::bound_with_lower_open(
            &JsValue::from_str(after),
            &JsValue::from_str(&format!("{prefix}\u{ffff}")),
            true,
        )
        .map_err(js_error)?;
        let limit = u32::try_from(limit).map_err(|_| StorageError::Capacity)?;
        let keys = PendingRequest::new(
            store
                .get_all_keys_with_key_and_limit(&range, limit)
                .map_err(js_error)?,
        );
        let values = PendingRequest::new(
            store
                .get_all_with_key_and_limit(&range, limit)
                .map_err(js_error)?,
        );
        let keys = Array::from(&keys.result().await.map_err(js_error)?);
        let values = Array::from(&values.result().await.map_err(js_error)?);
        if keys.length() != values.length() {
            return Err(StorageError::Invalid);
        }
        keys.iter()
            .zip(values.iter())
            .map(|(key, value)| {
                Ok((
                    text(key)?.ok_or(StorageError::Invalid)?,
                    text(value)?.ok_or(StorageError::Invalid)?,
                ))
            })
            .collect()
    }

    async fn commit(&self, generation: u64, writes: Writes) -> StoreResult<()> {
        let txn = self.transaction(true)?;
        let store = txn.object_store(RECORDS).map_err(js_error)?;
        let guard = store
            .get(&JsValue::from_str(GENERATION))
            .map_err(js_error)?;
        let failure = Rc::new(Cell::new(None));
        let failure_at_request = failure.clone();
        let pending = guard.clone();
        let abort = txn.clone();
        let mut writes = Some(writes);
        // Queue writes inside the IDB request event while the transaction is active.
        let stage = Closure::<dyn FnMut(Event)>::new(move |_| {
            if let Some(writes) = writes.take()
                && let Err(error) = schedule_writes(&store, &pending, generation, writes)
            {
                failure_at_request.set(Some(error));
                let _ = abort.abort();
            }
        });
        guard.set_onsuccess(Some(stage.as_ref().unchecked_ref()));
        let result = complete(&txn).await;
        guard.set_onsuccess(None);
        failure.get().map_or(result, Err)
    }

    fn capability(&self) -> Capability {
        self.capability
    }
}

/// The browser can continue in memory if its durable backend is inaccessible.
/// A future database version always rejects, so it cannot look like an empty
/// repository on an older client.
pub enum BrowserStorage {
    IndexedDb(IndexedDb),
    Memory(crate::Memory),
}

impl BrowserStorage {
    pub async fn open() -> StoreResult<Self> {
        match IndexedDb::open().await {
            Ok(mut adapter) => {
                adapter.request_persistence().await;
                Ok(Self::IndexedDb(adapter))
            }
            Err(StorageError::Unavailable | StorageError::Permission) => {
                Ok(Self::Memory(crate::Memory::default()))
            }
            Err(error) => Err(error),
        }
    }
}

impl sealed::Sealed for BrowserStorage {}

impl Backend for BrowserStorage {
    async fn read(&self, key: &str) -> StoreResult<Option<String>> {
        match self {
            Self::IndexedDb(adapter) => adapter.read(key).await,
            Self::Memory(adapter) => adapter.read(key).await,
        }
    }

    async fn scan(&self, prefix: &str, after: &str, limit: usize) -> StoreResult<Rows> {
        match self {
            Self::IndexedDb(adapter) => adapter.scan(prefix, after, limit).await,
            Self::Memory(adapter) => adapter.scan(prefix, after, limit).await,
        }
    }

    async fn commit(&self, generation: u64, writes: Writes) -> StoreResult<()> {
        match self {
            Self::IndexedDb(adapter) => adapter.commit(generation, writes).await,
            Self::Memory(adapter) => adapter.commit(generation, writes).await,
        }
    }

    fn capability(&self) -> Capability {
        match self {
            Self::IndexedDb(adapter) => adapter.capability(),
            Self::Memory(adapter) => adapter.capability(),
        }
    }
}

/// The same local game operations are dispatched to Rust IPC in the native wrapper.
pub async fn local_game(
    request: crate::ipc::Request,
) -> StoreResult<Option<crate::records::Record>> {
    match local_game_request(request).await? {
        crate::ipc::Response::Record(record) => Ok(record.map(|record| *record)),
        crate::ipc::Response::Committed => Ok(None),
        _ => Err(StorageError::Invalid),
    }
}

pub async fn active_games(after: Option<String>) -> StoreResult<crate::Page> {
    match local_game_request(crate::ipc::Request::ActiveGames { after }).await? {
        crate::ipc::Response::Library(page) => Ok(page),
        _ => Err(StorageError::Invalid),
    }
}

async fn local_game_request(request: crate::ipc::Request) -> StoreResult<crate::ipc::Response> {
    use crate::{
        Repository,
        ipc::{Request, Response},
        records::Kind,
    };
    if let Some((bridge, invoke)) = native_ipc() {
        return native_repository(&bridge, &invoke, request).await;
    }
    let repo = Repository::new(
        IndexedDb::open().await?,
        crate::receipt::ReceiptTrust::default(),
    );
    match request {
        Request::Read { key } => Ok(Response::Record(repo.get(&key).await?.map(Box::new))),
        Request::HistoryVersion {} => Ok(Response::HistoryVersion(repo.history_version().await?)),
        Request::TrainingCounts { now } => {
            Ok(Response::TrainingCounts(repo.training_counts(now).await?))
        }
        Request::HistoryIndex {} => Ok(Response::HistoryIndex(repo.history_index_step().await?)),
        Request::HistoryPage {
            bot,
            variant,
            time,
            after,
        } => Ok(Response::HistoryPage(
            repo.history_page(bot, variant, time, after.as_deref())
                .await?,
        )),
        Request::HistoryReplay { id } => Ok(Response::HistoryReplay(
            repo.history_replay(&id).await?.map(Box::new),
        )),
        Request::ActiveGames { after } => Ok(Response::Library(
            repo.page(Kind::ActiveGame, after.as_deref(), 10).await?,
        )),
        Request::Persist {
            expected_revision,
            record,
        } => {
            repo.persist(expected_revision, &record).await?;
            Ok(Response::Committed)
        }
        Request::FinalizeLocal {
            expected_revision,
            record,
        } => {
            repo.finalize_local(expected_revision, &record).await?;
            Ok(Response::Committed)
        }
        _ => Err(StorageError::Invalid),
    }
}

pub async fn history_index_step() -> StoreResult<bool> {
    match local_game_request(crate::ipc::Request::HistoryIndex {}).await? {
        crate::ipc::Response::HistoryIndex(done) => Ok(done),
        _ => Err(StorageError::Invalid),
    }
}

pub async fn history_page(
    bot: Option<chess_core::BotId>,
    variant: Option<chess_core::Variant>,
    time: crate::history::TimeFilter,
    after: Option<String>,
) -> StoreResult<crate::history::Page> {
    match local_game_request(crate::ipc::Request::HistoryPage {
        bot,
        variant,
        time,
        after,
    })
    .await?
    {
        crate::ipc::Response::HistoryPage(page) => Ok(page),
        _ => Err(StorageError::Invalid),
    }
}

pub async fn history_replay(id: String) -> StoreResult<Option<crate::history::Replay>> {
    match local_game_request(crate::ipc::Request::HistoryReplay { id }).await? {
        crate::ipc::Response::HistoryReplay(game) => Ok(game.map(|game| *game)),
        _ => Err(StorageError::Invalid),
    }
}

pub async fn tracked_rivals(
    update: Option<(chess_core::BotId, bool)>,
) -> StoreResult<Vec<chess_core::BotId>> {
    use crate::{
        Key,
        ipc::Request,
        records::{Data, Kind, Record, Setting},
    };
    let key = || Key::new(Kind::Setting, "rival_bots");
    for _ in 0..3 {
        let (revision, mut bots) = match local_game(Request::Read { key: key() }).await? {
            None => (None, Vec::new()),
            Some(Record {
                revision,
                data: Data::Setting(Setting::RivalBots(bots)),
                ..
            }) => (Some(revision), bots),
            Some(_) => return Err(StorageError::Invalid),
        };
        let Some((id, selected)) = update else {
            return Ok(bots);
        };
        match (bots.binary_search(&id), selected) {
            (Ok(index), false) => {
                bots.remove(index);
            }
            (Err(index), true) => bots.insert(index, id),
            _ => return Ok(bots),
        }
        let record = Record {
            id: key().id,
            revision: revision.map_or(0, |revision| revision.saturating_add(1)),
            data: Data::Setting(Setting::RivalBots(bots.clone())),
        };
        match local_game(Request::Persist {
            expected_revision: revision,
            record: Box::new(record),
        })
        .await
        {
            Err(StorageError::Conflict) => (),
            result => return result.map(|_| bots),
        }
    }
    Err(StorageError::Conflict)
}

pub async fn history_version() -> StoreResult<u64> {
    match local_game_request(crate::ipc::Request::HistoryVersion {}).await? {
        crate::ipc::Response::HistoryVersion(version) => Ok(version),
        _ => Err(StorageError::Invalid),
    }
}

pub async fn training_counts(
    now: chess_core::trainer::UtcSeconds,
) -> StoreResult<crate::history::TrainingCounts> {
    match local_game_request(crate::ipc::Request::TrainingCounts { now }).await? {
        crate::ipc::Response::TrainingCounts(counts) => Ok(counts),
        _ => Err(StorageError::Invalid),
    }
}
