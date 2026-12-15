use std::{cell::Cell, future::Future, pin::Pin, rc::Rc};

use chess_core::universe::{OpponentProfiles, PROFILE_KEY};
use js_sys::{Array, Function, Object, Promise, Reflect};
use wasm_bindgen::{JsCast, JsValue, closure::Closure};
use wasm_bindgen_futures::JsFuture;
use web_sys::{
    DomException, Event, IdbDatabase, IdbKeyRange, IdbObjectStore, IdbRequest, IdbTransaction,
    IdbTransactionMode,
};

use crate::{
    ProfileUpdate, Repository,
    ipc::{Request, Response, dispatch},
    receipt::ReceiptTrust,
    records::{Data, DisplayPreferences, Kind, Record, Setting},
    repository::{
        Backend, Capability, GENERATION, Result as StoreResult, Rows, StorageError, Writes,
        compare_generation, sealed,
    },
};

const STORE: &str = "bootstrap";

enum Transport {
    Native(JsValue, Function),
    Browser(Repository<IndexedDb>),
}

impl Transport {
    #[inline(never)]
    fn open() -> Pin<Box<dyn Future<Output = StoreResult<Self>>>> {
        Box::pin(async move {
            match native_ipc() {
                Some((bridge, invoke)) => Ok(Self::Native(bridge, invoke)),
                None => Ok(Self::Browser(Repository::new(
                    IndexedDb::open().await?,
                    ReceiptTrust::default(),
                ))),
            }
        })
    }

    #[inline(never)]
    fn send(&self, request: Request) -> Pin<Box<dyn Future<Output = StoreResult<Response>> + '_>> {
        Box::pin(async move {
            match self {
                Self::Native(bridge, invoke) => native_repository(bridge, invoke, request).await,
                Self::Browser(repo) => dispatch(repo, request).await,
            }
        })
    }
}

pub async fn profiles(
    update: Option<ProfileUpdate<'_>>,
) -> Result<OpponentProfiles, Box<dyn std::error::Error>> {
    let update = update.map(crate::PracticeUpdate::try_from).transpose()?;
    let transport = Transport::open().await?;
    let Response::PracticeProfiles(current) = transport
        .send(Request::PracticeProfiles {
            update: None,
            legacy: None,
        })
        .await?
    else {
        return Err(StorageError::Invalid.into());
    };
    let legacy = if current.is_none() {
        legacy_practice().await?
    } else {
        None
    };
    let state = if update.is_none() && legacy.is_none() {
        current
    } else {
        let Response::PracticeProfiles(profiles) = transport
            .send(Request::PracticeProfiles { update, legacy })
            .await?
        else {
            return Err(StorageError::Invalid.into());
        };
        profiles
    };
    Ok(OpponentProfiles::from_practice_history(
        state.unwrap_or_default(),
    )?)
}

#[inline(never)]
async fn legacy_practice() -> StoreResult<Option<chess_core::universe::PracticeHistory>> {
    let window = web_sys::window().ok_or(StorageError::Unavailable)?;
    let factory = window
        .indexed_db()
        .map_err(|_| StorageError::Unavailable)?
        .ok_or(StorageError::Unavailable)?;
    let open = factory
        .open_with_u32("chessrust-task1", 1)
        .map_err(|_| StorageError::Unavailable)?;
    let pending = open.clone();
    let upgrade = Closure::<dyn FnMut(Event)>::new(move |_| {
        let result = pending
            .result()
            .and_then(|value| value.dyn_into::<IdbDatabase>())
            .and_then(|database| database.create_object_store(STORE));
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
    let database: IdbDatabase = result
        .and_then(JsValue::dyn_into)
        .map_err(|_| StorageError::Unavailable)?;
    let value = async {
        let txn = database
            .transaction_with_str_and_mode(STORE, IdbTransactionMode::Readonly)
            .map_err(|_| StorageError::Unavailable)?;
        let store = txn
            .object_store(STORE)
            .map_err(|_| StorageError::Unavailable)?;
        let req = store
            .get(&JsValue::from_str(PROFILE_KEY))
            .map_err(|_| StorageError::Unavailable)?;
        let value = PendingRequest::new(req)
            .result()
            .await
            .map_err(|_| StorageError::Unavailable)?;
        Ok::<_, StorageError>(value)
    }
    .await;
    database.close();
    let value = value?;
    if value.is_undefined() || value.is_null() {
        return Ok(None);
    }
    let json = value.as_string().ok_or(StorageError::Invalid)?;
    OpponentProfiles::decode(&json)
        .and_then(|profiles| profiles.practice_history())
        .map(Some)
        .map_err(|_| StorageError::Invalid)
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
            Some("invalid") => StorageError::Invalid,
            Some("version") => StorageError::Version,
            Some("conflict") => StorageError::Conflict,
            Some("missing") => StorageError::Missing,
            Some("capacity") => StorageError::Capacity,
            Some("permission") => StorageError::Permission,
            Some("unavailable") => StorageError::Unavailable,
            Some("aborted") => StorageError::Aborted,
            Some("untrusted") => StorageError::Untrusted,
            _ => js_error(error),
        })
}

#[inline(never)]
async fn native_repository(
    bridge: &JsValue,
    invoke: &Function,
    request: Request,
) -> StoreResult<Response> {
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
    serde_json::from_slice(encoded.as_bytes()).map_err(|_| StorageError::Invalid)
}

pub async fn load_study_tree(id: &str) -> StoreResult<Option<Record>> {
    let key = crate::Key::new(Kind::AnalysisTree, id);
    match Transport::open().await?.send(Request::Read { key }).await? {
        Response::Record(record) => Ok(record.map(|record| *record)),
        _ => Err(StorageError::Invalid),
    }
}

pub async fn save_study_tree(
    source: &chess_core::GameRecordDto,
    tree: Record,
    expected_revision: Option<u64>,
) -> StoreResult<()> {
    let request = Request::SaveStudyTree {
        source: Box::new(source.clone()),
        tree: Box::new(tree),
        expected_revision,
    };
    match Transport::open().await?.send(request).await? {
        Response::Committed => Ok(()),
        _ => Err(StorageError::Invalid),
    }
}

pub async fn display_preferences(
    update: Option<DisplayPreferences>,
) -> StoreResult<DisplayPreferences> {
    let transport = Transport::open().await?;
    let read_setting = |id: &str| {
        let key = crate::Key::new(Kind::Setting, id);
        transport.send(Request::Read { key })
    };
    let id = DisplayPreferences::ID;
    if let Some(preferences) = update {
        // A different repository transaction can advance the shared generation.
        for _ in 0..3 {
            let revision = match read_setting(id).await? {
                Response::Record(record) => record.map(|record| record.revision),
                _ => return Err(StorageError::Invalid),
            };
            let record = Record {
                id: id.into(),
                revision: revision.map_or(0, |revision| revision.saturating_add(1)),
                data: Data::Setting(Setting::DisplayPreferences(preferences)),
            };
            match transport
                .send(Request::Persist {
                    expected_revision: revision,
                    record: Box::new(record),
                })
                .await
            {
                Err(StorageError::Conflict) => {}
                Ok(Response::Committed) => return Ok(preferences),
                Ok(_) => return Err(StorageError::Invalid),
                Err(error) => return Err(error),
            }
        }
        return Err(StorageError::Conflict);
    }

    if let Response::Record(Some(record)) = read_setting(id).await?
        && let Data::Setting(Setting::DisplayPreferences(preferences)) = record.data
    {
        return Ok(preferences);
    }
    let flipped = matches!(
        read_setting("board_flipped").await?,
        Response::Record(Some(record))
            if matches!(record.data, Data::Setting(Setting::BoardFlipped(true)))
    );
    Ok(DisplayPreferences {
        flipped,
        ..DisplayPreferences::default()
    })
}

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
                // A synchronous abort can surface on the following generation write.
                "AbortError" | "TransactionInactiveError" => StorageError::Aborted,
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
    let reading = matches!(request, crate::ipc::Request::Read { .. });
    match local_game_request(request).await? {
        crate::ipc::Response::Record(record) if reading => Ok(record.map(|record| *record)),
        crate::ipc::Response::Committed if !reading => Ok(None),
        _ => Err(StorageError::Invalid),
    }
}

pub async fn active_games(after: Option<String>) -> StoreResult<crate::Page> {
    match local_game_request(crate::ipc::Request::ActiveGames { after }).await? {
        crate::ipc::Response::Library(page) => Ok(page),
        _ => Err(StorageError::Invalid),
    }
}

pub async fn local_page(request: crate::ipc::Request) -> StoreResult<crate::Page> {
    match local_game_request(request).await? {
        crate::ipc::Response::Library(page) => Ok(page),
        _ => Err(StorageError::Invalid),
    }
}

pub async fn library_generation() -> StoreResult<u64> {
    match local_game_request(crate::ipc::Request::LibraryGeneration {}).await? {
        crate::ipc::Response::Generation(generation) => Ok(generation),
        _ => Err(StorageError::Invalid),
    }
}

pub async fn export_local(id: String, created_at: String) -> StoreResult<Vec<String>> {
    match local_game_request(crate::ipc::Request::ExportLocal { id, created_at }).await? {
        crate::ipc::Response::Export(files) => Ok(files),
        _ => Err(StorageError::Invalid),
    }
}

pub async fn import_local(
    request: crate::ipc::Request,
) -> StoreResult<Option<crate::ipc::ImportPreview>> {
    if !matches!(
        request,
        crate::ipc::Request::ImportLocal { .. } | crate::ipc::Request::ImportPgn { .. }
    ) {
        return Err(StorageError::Invalid);
    }
    match local_game_request(request).await? {
        crate::ipc::Response::ImportPreview(preview) => Ok(Some(preview)),
        crate::ipc::Response::Committed => Ok(None),
        _ => Err(StorageError::Invalid),
    }
}

#[inline(never)]
fn local_game_request(request: Request) -> Pin<Box<dyn Future<Output = StoreResult<Response>>>> {
    Box::pin(async move { Transport::open().await?.send(request).await })
}
