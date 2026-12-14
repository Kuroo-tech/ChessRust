use std::{cell::RefCell, collections::BTreeMap};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{
    receipt::ReceiptTrust,
    records::{Data, Record, validate_set},
};

pub(crate) const SAFE_INTEGER: u64 = (1 << 53) - 1;
pub(crate) const GENERATION: &str = "meta/generation";
pub(crate) const RECORD_PREFIX: &str = "record/";
const CACHE_PREFIX: &str = "cache/";
const MAX_CACHE_ITEM: usize = 256 * 1024;
const MAX_CACHE_ITEMS: usize = 32;
const MAX_STAGE_BYTES: usize = 128 * 1024 * 1024;
const MAX_PAGE: usize = 128;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize, thiserror::Error)]
#[serde(rename_all = "snake_case")]
pub enum StorageError {
    #[error("invalid storage data")]
    Invalid,
    #[error("unsupported storage or record version")]
    Version,
    #[error("revision conflict")]
    Conflict,
    #[error("record not found")]
    Missing,
    #[error("storage capacity exceeded")]
    Capacity,
    #[error("storage permission denied")]
    Permission,
    #[error("storage unavailable")]
    Unavailable,
    #[error("transaction aborted")]
    Aborted,
    #[error("receipt is untrusted")]
    Untrusted,
}

pub(crate) type Result<T> = std::result::Result<T, StorageError>;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Capability {
    Durable,
    AtRisk,
    RamOnly,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SaveState {
    Saved,
    SavedAtRisk,
    RamOnly,
    Paused(StorageError),
}

/// Keep the exact proposal across transient failures and ACK loss. A caller can
/// export it or explicitly discard it while the game is paused.
pub struct Recovery<T> {
    pending: Option<T>,
    state: SaveState,
}

impl<T> Recovery<T> {
    pub fn pending(proposal: T) -> Self {
        Self {
            pending: Some(proposal),
            state: SaveState::Paused(StorageError::Aborted),
        }
    }

    pub fn proposal(&self) -> Option<&T> {
        self.pending.as_ref()
    }

    pub fn state(&self) -> SaveState {
        self.state
    }

    pub fn acknowledge(&mut self, capability: Capability, result: Result<()>) {
        self.state = match result {
            Ok(()) => {
                self.pending = None;
                match capability {
                    Capability::Durable => SaveState::Saved,
                    Capability::AtRisk => SaveState::SavedAtRisk,
                    Capability::RamOnly => SaveState::RamOnly,
                }
            }
            Err(error) => SaveState::Paused(error),
        };
    }
}

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Key {
    pub kind: crate::records::Kind,
    pub id: String,
}

impl Key {
    pub fn new(kind: crate::records::Kind, id: impl Into<String>) -> Self {
        Self {
            kind,
            id: id.into(),
        }
    }

    pub(crate) fn storage(&self) -> Result<String> {
        if !valid_id(&self.id) {
            return Err(StorageError::Invalid);
        }
        Ok(format!("{RECORD_PREFIX}{}/{}", self.kind.name(), self.id))
    }
}

pub(crate) fn valid_id(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 128
        && s.bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"_.:-".contains(&c))
        && s != "."
        && s != ".."
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Snapshot {
    pub generation: u64,
    pub records: Vec<Record>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Page {
    pub records: Vec<Record>,
    pub next: Option<String>,
}

pub(crate) type Rows = Vec<(String, String)>;
pub(crate) type Writes = BTreeMap<String, Option<String>>;

#[doc(hidden)]
#[allow(async_fn_in_trait)]
pub trait Backend: sealed::Sealed {
    async fn read(&self, key: &str) -> Result<Option<String>>;
    async fn scan(&self, prefix: &str, after: &str, limit: usize) -> Result<Rows>;
    async fn commit(&self, generation: u64, writes: Writes) -> Result<()>;
    fn capability(&self) -> Capability;
}

pub(crate) mod sealed {
    pub trait Sealed {}
}

pub struct Repository<B> {
    backend: B,
    trust: ReceiptTrust,
}

impl<B: Backend> Repository<B> {
    pub fn new(backend: B, trust: ReceiptTrust) -> Self {
        Self { backend, trust }
    }

    pub fn capability(&self) -> Capability {
        self.backend.capability()
    }

    pub async fn get(&self, key: &Key) -> Result<Option<Record>> {
        self.backend
            .read(&key.storage()?)
            .await?
            .map(|value| decode(&value))
            .transpose()
    }

    pub async fn page(
        &self,
        kind: crate::records::Kind,
        after: Option<&str>,
        limit: usize,
    ) -> Result<Page> {
        let prefix = format!("{RECORD_PREFIX}{}/", kind.name());
        let key = after.map(|id| Key::new(kind, id).storage()).transpose()?;
        self.read_page(&prefix, key.as_deref().unwrap_or(&prefix), limit)
            .await
    }

    /// Newest first, with game ID as a stable tie-breaker.
    pub async fn library(&self, after: Option<&str>, limit: usize) -> Result<Page> {
        let prefix = "library/";
        let after = match after {
            None => prefix.to_owned(),
            Some(cursor) => {
                let (order, id) = cursor.split_once('/').ok_or(StorageError::Invalid)?;
                if order.len() != 16 || !order.bytes().all(|c| c.is_ascii_digit()) || !valid_id(id)
                {
                    return Err(StorageError::Invalid);
                }
                format!("{prefix}{cursor}")
            }
        };
        self.read_page(prefix, &after, limit).await
    }

    pub(crate) async fn filtered_games(
        &self,
        after: Option<&str>,
        limit: usize,
        filter: crate::ipc::GameFilter,
    ) -> Result<Page> {
        if !(1..=MAX_PAGE).contains(&limit) {
            return Err(StorageError::Capacity);
        }
        let mut next = after.map(str::to_owned);
        let mut records = Vec::new();
        // Limit each UI request even when there are no matches in a large library.
        for _ in 0..8 {
            let page = self.library(next.as_deref(), MAX_PAGE).await?;
            for (offset, row) in page.records.iter().enumerate() {
                if matches!(&row.data, Data::Game(game) if filter.matches(game)) {
                    records.push(row.clone());
                    if records.len() == limit {
                        let next = if offset + 1 < page.records.len() || page.next.is_some() {
                            library_key(row)
                                .and_then(|key| key.strip_prefix("library/").map(str::to_owned))
                        } else {
                            None
                        };
                        return Ok(Page { records, next });
                    }
                }
            }
            next = page.next;
            if next.is_none() {
                break;
            }
        }
        Ok(Page { records, next })
    }

    async fn read_page(&self, prefix: &str, after: &str, limit: usize) -> Result<Page> {
        if !(1..=MAX_PAGE).contains(&limit) {
            return Err(StorageError::Capacity);
        }
        let mut rows = self.backend.scan(prefix, after, limit + 1).await?;
        let next = if rows.len() > limit {
            rows.pop();
            rows.last().map(|(key, _)| key[prefix.len()..].to_owned())
        } else {
            None
        };
        // Library index values carry the corresponding record, so pagination
        // observes the same committed data even while a different tab writes.
        let records = rows
            .into_iter()
            .map(|(_, value)| decode(&value))
            .collect::<Result<Vec<_>>>()?;
        Ok(Page { records, next })
    }

    pub(crate) async fn generation(&self) -> Result<u64> {
        match self.backend.read(GENERATION).await? {
            None => Ok(0),
            Some(value) => value
                .parse::<u64>()
                .ok()
                .filter(|value| *value <= SAFE_INTEGER)
                .ok_or(StorageError::Version),
        }
    }

    pub(crate) async fn next_portable_record(
        &self,
        after: &str,
    ) -> Result<Option<(String, Record)>> {
        self.backend
            .scan(RECORD_PREFIX, after, 1)
            .await?
            .pop()
            .map(|(key, value)| {
                if value.len() > 64 * 1024 * 1024 {
                    return Err(StorageError::Capacity);
                }
                Ok((key, decode(&value)?))
            })
            .transpose()
    }

    pub async fn snapshot(&self) -> Result<Snapshot> {
        let generation = self.generation().await?;
        let mut records = Vec::new();
        let mut bytes = 0usize;
        let mut after = RECORD_PREFIX.to_owned();
        loop {
            let rows = self.backend.scan(RECORD_PREFIX, &after, MAX_PAGE).await?;
            let done = rows.len() < MAX_PAGE;
            for (key, value) in rows {
                bytes = bytes
                    .checked_add(value.len())
                    .filter(|bytes| *bytes <= MAX_STAGE_BYTES)
                    .ok_or(StorageError::Capacity)?;
                records.push(decode(&value)?);
                after = key;
            }
            if done {
                break;
            }
        }
        if self.generation().await? != generation {
            return Err(StorageError::Conflict);
        }
        Ok(Snapshot {
            generation,
            records,
        })
    }

    pub async fn load_active(
        &self,
        id: chess_core::GameId,
    ) -> Result<Option<(u64, chess_core::ChessGame)>> {
        use crate::records::Kind;
        let key = Key::new(Kind::ActiveGame, format!("{:032x}", id.0));
        self.get(&key)
            .await?
            .map(|record| match record.data {
                Data::ActiveGame(snapshot) => snapshot
                    .restore_paused()
                    .map(|game| (record.revision, game))
                    .map_err(|_| StorageError::Invalid),
                _ => Err(StorageError::Invalid),
            })
            .transpose()
    }

    pub async fn persist_transition(
        &self,
        expected: Option<u64>,
        game: &chess_core::ChessGame,
        now: chess_core::MonotonicMs,
    ) -> Result<()> {
        let snapshot =
            crate::records::ActiveGame::capture(game, now).map_err(|_| StorageError::Invalid)?;
        self.persist(
            expected,
            &Record {
                id: snapshot.game_id.clone(),
                revision: expected.map_or(0, |value| value.saturating_add(1)),
                data: Data::ActiveGame(snapshot),
            },
        )
        .await
    }

    pub async fn persist(&self, expected: Option<u64>, record: &Record) -> Result<()> {
        use crate::records::Kind;
        if matches!(
            record.key().kind,
            Kind::Game | Kind::ServerReceipt | Kind::FsrsEvent | Kind::FsrsSchedule
        ) {
            return Err(StorageError::Invalid);
        }
        if matches!(&record.data, Data::Profile(profile) if profile.practice.is_some()) {
            return Err(StorageError::Invalid);
        }
        let generation = self.generation().await?;
        let current = self.get(&record.key()).await?;
        if current.as_ref() == Some(record) {
            return Ok(());
        }
        if current.as_ref().map(|record| record.revision) != expected {
            return Err(StorageError::Conflict);
        }
        self.validate_revision(record, expected)?;
        if let Data::ActiveGame(active) = &record.data {
            if self
                .get(&Key::new(Kind::Game, &active.game_id))
                .await?
                .is_some()
            {
                return Err(StorageError::Conflict);
            }
            if let Some(Record {
                data: Data::ActiveGame(old),
                ..
            }) = current
                && !crate::records::continues(active, &old)
            {
                return Err(StorageError::Conflict);
            }
        }
        let mut writes = Writes::new();
        add_record(&mut writes, record)?;
        if record.requires_references() {
            let snapshot = self.snapshot().await?;
            if snapshot.generation != generation {
                return Err(StorageError::Conflict);
            }
            let mut records = by_key(snapshot.records);
            records.insert(record.key(), record.clone());
            validate_set(&records, &self.trust)?;
        }
        self.backend.commit(generation, writes).await
    }

    fn validate_revision(&self, record: &Record, expected: Option<u64>) -> Result<()> {
        record.validate(&self.trust)?;
        let minimum = expected.map_or(0, |revision| revision.saturating_add(1));
        if record.revision != minimum {
            return Err(StorageError::Conflict);
        }
        Ok(())
    }

    /// Save a local variation tree and its immutable replay source in one commit.
    pub async fn save_study_tree(
        &self,
        source: &chess_core::GameRecordDto,
        tree: &Record,
        expected: Option<u64>,
    ) -> Result<()> {
        self.commit_study(source, tree, expected, None).await
    }

    pub async fn create_study(
        &self,
        source: &chess_core::GameRecordDto,
        tree: &Record,
        study: &Record,
    ) -> Result<()> {
        let Data::Study(meta) = &study.data else {
            return Err(StorageError::Invalid);
        };
        if meta.analysis_tree_id != tree.id || meta.title.trim().is_empty() {
            return Err(StorageError::Invalid);
        }
        self.validate_revision(study, None)?;
        self.commit_study(source, tree, None, Some(study)).await
    }

    pub async fn delete_study(&self, id: &str, expected_revision: u64) -> Result<()> {
        use crate::records::Kind;
        let snapshot = self.snapshot().await?;
        let mut records = by_key(snapshot.records);
        let key = Key::new(Kind::Study, id);
        let Some(Record {
            revision,
            data: Data::Study(study),
            ..
        }) = records.remove(&key)
        else {
            return Err(StorageError::Missing);
        };
        if revision != expected_revision {
            return Err(StorageError::Conflict);
        }
        let mut writes = Writes::new();
        writes.insert(key.storage()?, None);
        // Named-study trees have their own identity. Keep archived and shared replay sources.
        if study.analysis_tree_id == format!("study-{id}") {
            let tree = Key::new(Kind::AnalysisTree, study.analysis_tree_id);
            if !records.values().any(|row| {
                matches!(&row.data,
                Data::Study(other) if other.analysis_tree_id == tree.id)
            }) {
                records.remove(&tree);
                writes.insert(tree.storage()?, None);
            }
        }
        validate_set(&records, &self.trust)?;
        self.backend.commit(snapshot.generation, writes).await
    }

    async fn commit_study(
        &self,
        source: &chess_core::GameRecordDto,
        tree: &Record,
        expected: Option<u64>,
        study: Option<&Record>,
    ) -> Result<()> {
        use crate::records::Kind;
        let Data::AnalysisTree(dto) = &tree.data else {
            return Err(StorageError::Invalid);
        };
        if dto.game_id != source.id {
            return Err(StorageError::Invalid);
        }
        self.validate_revision(tree, expected)?;
        let snapshot = self.snapshot().await?;
        let mut records = by_key(snapshot.records);
        let source = Record {
            id: source.id.clone(),
            revision: source.revision,
            data: Data::Game(source.clone()),
        };
        if records.contains_key(&Key::new(Kind::ActiveGame, &source.id))
            || records.get(&tree.key()).map(|record| record.revision) != expected
            || study.is_some_and(|study| records.contains_key(&study.key()))
        {
            return Err(StorageError::Conflict);
        }
        let mut writes = Writes::new();
        match records.get(&source.key()) {
            Some(current) if current != &source => return Err(StorageError::Conflict),
            Some(_) => (),
            None => {
                if !matches!(&source.data, Data::Game(game) if game.mode == chess_core::GameMode::Casual)
                {
                    return Err(StorageError::Invalid);
                }
                source.validate(&self.trust)?;
                add_record(&mut writes, &source)?;
                records.insert(source.key(), source);
            }
        }
        add_record(&mut writes, tree)?;
        records.insert(tree.key(), tree.clone());
        if let Some(study) = study {
            add_record(&mut writes, study)?;
            records.insert(study.key(), study.clone());
        }
        validate_set(&records, &self.trust)?;
        self.backend.commit(snapshot.generation, writes).await
    }

    pub async fn finalize_local(&self, expected: u64, record: &Record) -> Result<()> {
        use crate::records::Kind;
        use chess_core::RecordSource;
        let Data::Game(game) = &record.data else {
            return Err(StorageError::Invalid);
        };
        if !matches!(game.source, RecordSource::Local) || game.mode != chess_core::GameMode::Casual
        {
            return Err(StorageError::Invalid);
        }
        let generation = self.generation().await?;
        let active_key = Key::new(Kind::ActiveGame, &record.id);
        let active = self.get(&active_key).await?;
        if let Some(existing) = self.get(&record.key()).await? {
            return if &existing == record && active.is_none() {
                Ok(())
            } else {
                Err(StorageError::Conflict)
            };
        }
        let Some(Record {
            revision,
            data: Data::ActiveGame(active),
            ..
        }) = active
        else {
            return Err(StorageError::Conflict);
        };
        if revision != expected || !crate::records::matches_final(&active, game) {
            return Err(StorageError::Conflict);
        }
        self.validate_revision(record, Some(active.game_revision))?;
        let mut writes = Writes::new();
        add_record(&mut writes, record)?;
        writes.insert(active_key.storage()?, None);
        if let Some(practice) = active.practice
            && game.outcome.result != chess_core::GameResult::Unfinished
        {
            use chess_core::universe::{OpponentProfiles, PracticeRecord};

            let key = Key::new(Kind::Profile, "opponent-profiles-v1");
            let existing = self.get(&key).await?;
            let mut profile = match existing.as_ref().map(|row| &row.data) {
                Some(Data::Profile(profile)) => profile.clone(),
                _ => crate::records::Profile {
                    id: key.id.clone(),
                    display_name: String::new(),
                    practice: None,
                },
            };
            let mut projection = OpponentProfiles::from_practice_history(
                profile.practice.take().unwrap_or_default(),
            )
            .map_err(|_| StorageError::Invalid)?;
            projection
                .append_record(PracticeRecord {
                    opponent: practice.opponent,
                    human: practice.human,
                    game: game.clone(),
                })
                .map_err(|_| StorageError::Invalid)?;
            profile.practice = Some(
                projection
                    .practice_history()
                    .map_err(|_| StorageError::Invalid)?,
            );
            let record = Record {
                id: key.id,
                revision: existing.map_or(0, |row| row.revision.saturating_add(1)),
                data: Data::Profile(profile),
            };
            record.validate(&self.trust)?;
            add_record(&mut writes, &record)?;
        }
        self.backend.commit(generation, writes).await
    }

    pub async fn cache_receipt(&self, game: &Record, receipt: &Record) -> Result<()> {
        let (Data::Game(game_data), Data::ServerReceipt(attestation)) = (&game.data, &receipt.data)
        else {
            return Err(StorageError::Invalid);
        };
        game.validate(&self.trust)?;
        receipt.validate(&self.trust)?;
        attestation.verify_game(game_data, &self.trust)?;
        let generation = self.generation().await?;
        let mut writes = Writes::new();
        for record in [game, receipt] {
            match self.get(&record.key()).await? {
                Some(existing) if existing == *record => (),
                Some(_) => return Err(StorageError::Conflict),
                None => add_record(&mut writes, record)?,
            }
        }
        if self
            .get(&Key::new(crate::records::Kind::ActiveGame, &game.id))
            .await?
            .is_some()
        {
            return Err(StorageError::Conflict);
        }
        if writes.is_empty() {
            return Ok(());
        }
        self.backend.commit(generation, writes).await
    }

    pub async fn append_fsrs(
        &self,
        expected: Option<u64>,
        event: &Record,
        schedule: &Record,
    ) -> Result<()> {
        let (Data::FsrsEvent(entry), Data::FsrsSchedule(state)) = (&event.data, &schedule.data)
        else {
            return Err(StorageError::Invalid);
        };
        if state.puzzle_id != entry.puzzle_id() {
            return Err(StorageError::Invalid);
        }
        let snapshot = self.snapshot().await?;
        let mut records = by_key(snapshot.records);
        if let Some(existing) = records.get(&event.key()) {
            return if existing == event {
                Ok(())
            } else {
                Err(StorageError::Conflict)
            };
        }
        if records.get(&schedule.key()).map(|rec| rec.revision) != expected {
            return Err(StorageError::Conflict);
        }
        self.validate_revision(schedule, expected)?;
        records.insert(event.key(), event.clone());
        records.insert(schedule.key(), schedule.clone());
        validate_set(&records, &self.trust)?;
        let mut writes = Writes::new();
        add_record(&mut writes, event)?;
        add_record(&mut writes, schedule)?;
        self.backend.commit(snapshot.generation, writes).await
    }

    pub(crate) async fn activate(&self, before: Snapshot, after: Vec<Record>) -> Result<()> {
        let old = by_key(before.records);
        let new = by_key(after);
        validate_set(&new, &self.trust)?;
        let mut writes = Writes::new();
        for (key, record) in &old {
            if new.get(key) != Some(record) {
                writes.insert(key.storage()?, None);
                if let Some(index) = library_key(record) {
                    writes.insert(index, None);
                }
            }
        }
        for (key, record) in &new {
            if old.get(key) != Some(record) {
                if matches!(record.data, Data::Game(_)) {
                    record.validate(&self.trust)?;
                }
                add_record(&mut writes, record)?;
            }
        }
        if writes.is_empty() {
            return if self.generation().await? == before.generation {
                Ok(())
            } else {
                Err(StorageError::Conflict)
            };
        }
        self.backend.commit(before.generation, writes).await
    }

    pub(crate) fn trust(&self) -> &ReceiptTrust {
        &self.trust
    }

    /// Projection for the pre-library practice screen. The same transaction adds
    /// canonical game rows, so the library and the opponent history agree.
    pub async fn practice_history(
        &self,
        change: Option<crate::PracticeUpdate>,
        legacy: Option<chess_core::universe::PracticeHistory>,
    ) -> Result<Option<chess_core::universe::PracticeHistory>> {
        use chess_core::universe::OpponentProfiles;
        let key = Key::new(crate::records::Kind::Profile, "opponent-profiles-v1");
        let generation = self.generation().await?;
        let existing = self.get(&key).await?;
        let prior = match &existing {
            Some(Record {
                data: Data::Profile(profile),
                ..
            }) => profile.practice.clone(),
            _ => None,
        };
        if change.is_none() && (prior.is_some() || legacy.is_none()) {
            return Ok(prior);
        }
        // Read-only legacy migration is consumed once, including across an
        // explicit later backup replacement.
        const MIGRATED: &str = "meta/practice-v1";
        let migration = self.backend.read(MIGRATED).await?.is_none() && prior.is_none();
        let mut projection = OpponentProfiles::from_practice_history(
            prior
                .clone()
                .or(if migration { legacy } else { None })
                .unwrap_or_default(),
        )
        .map_err(|_| StorageError::Invalid)?;
        match change {
            Some(crate::PracticeUpdate::Rival { bot, selected }) => projection
                .set_rival(bot, selected)
                .map_err(|_| StorageError::Invalid)?,
            Some(crate::PracticeUpdate::Favorite { bot, selected }) => projection
                .set_favorite(bot, selected)
                .map_err(|_| StorageError::Invalid)?,
            Some(crate::PracticeUpdate::Completed { record }) => projection
                .append_record(*record)
                .map_err(|_| StorageError::Conflict)?,
            None => (),
        }
        let state = projection
            .practice_history()
            .map_err(|_| StorageError::Invalid)?;
        if prior.as_ref() == Some(&state) {
            return Ok(Some(state));
        }
        let mut writes = Writes::new();
        if migration {
            writes.insert(MIGRATED.to_owned(), Some("1".to_owned()));
        }
        for entry in &state.encounters {
            let game = &entry.game;
            if self
                .get(&Key::new(crate::records::Kind::ActiveGame, &game.id))
                .await?
                .is_some()
            {
                return Err(StorageError::Conflict);
            }
            let key = Key::new(crate::records::Kind::Game, &game.id);
            match self.get(&key).await? {
                None => add_record(
                    &mut writes,
                    &Record {
                        id: game.id.clone(),
                        revision: game.revision,
                        data: Data::Game(game.clone()),
                    },
                )?,
                Some(Record {
                    data: Data::Game(existing),
                    ..
                }) if existing == *game => (),
                Some(_) => return Err(StorageError::Conflict),
            }
        }
        let record = Record {
            id: key.id.clone(),
            revision: existing.map_or(0, |record| record.revision.saturating_add(1)),
            data: Data::Profile(crate::records::Profile {
                id: key.id,
                display_name: String::new(),
                practice: Some(state.clone()),
            }),
        };
        record.validate(&self.trust)?;
        add_record(&mut writes, &record)?;
        self.backend.commit(generation, writes).await?;
        Ok(Some(state))
    }

    pub async fn cache_put(&self, value: &[u8]) -> Result<String> {
        use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
        if value.len() > MAX_CACHE_ITEM {
            return Err(StorageError::Capacity);
        }
        let generation = self.generation().await?;
        let hash = format!("{:x}", Sha256::digest(value));
        let key = format!("{CACHE_PREFIX}{hash}");
        let mut writes = Writes::new();
        let rows = self
            .backend
            .scan(CACHE_PREFIX, CACHE_PREFIX, MAX_CACHE_ITEMS)
            .await?;
        if rows.len() == MAX_CACHE_ITEMS && !rows.iter().any(|(existing, _)| existing == &key) {
            writes.insert(rows[0].0.clone(), None);
        }
        writes.insert(key, Some(URL_SAFE_NO_PAD.encode(value)));
        self.backend.commit(generation, writes).await?;
        Ok(hash)
    }

    pub async fn cache_get(&self, hash: &str) -> Result<Option<Vec<u8>>> {
        use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
        if !crate::receipt::is_hash(hash) {
            return Err(StorageError::Invalid);
        }
        let entry = self.backend.read(&format!("{CACHE_PREFIX}{hash}")).await?;
        let Some(entry) = entry else { return Ok(None) };
        let bytes = URL_SAFE_NO_PAD
            .decode(entry)
            .map_err(|_| StorageError::Invalid)?;
        if bytes.len() > MAX_CACHE_ITEM || format!("{:x}", Sha256::digest(&bytes)) != hash {
            return Err(StorageError::Invalid);
        }
        Ok(Some(bytes))
    }

    pub async fn cache_evict(&self) -> Result<()> {
        let generation = self.generation().await?;
        let writes = self
            .backend
            .scan(CACHE_PREFIX, CACHE_PREFIX, MAX_CACHE_ITEMS)
            .await?
            .into_iter()
            .map(|(key, _)| (key, None))
            .collect();
        self.backend.commit(generation, writes).await
    }
}

pub(crate) fn by_key(records: Vec<Record>) -> BTreeMap<Key, Record> {
    records
        .into_iter()
        .map(|record| (record.key(), record))
        .collect()
}

fn library_key(record: &Record) -> Option<String> {
    let Data::Game(game) = &record.data else {
        return None;
    };
    if game.is_study_root() {
        return None;
    }
    let timestamp = game
        .metadata
        .finished_at_ms
        .or(game.metadata.started_at_ms)
        .unwrap_or(0);
    Some(format!(
        "library/{:016}/{}",
        SAFE_INTEGER.saturating_sub(timestamp),
        record.id
    ))
}

fn add_record(writes: &mut Writes, record: &Record) -> Result<()> {
    let value = serde_json::to_string(record).map_err(|_| StorageError::Invalid)?;
    if let Some(index) = library_key(record) {
        writes.insert(index, Some(value.clone()));
    }
    writes.insert(record.key().storage()?, Some(value));
    Ok(())
}

fn decode<T: serde::de::DeserializeOwned>(value: &str) -> Result<T> {
    serde_json::from_str(value).map_err(|_| StorageError::Invalid)
}

pub(crate) fn compare_generation(current: Option<&str>, expected: u64) -> Result<String> {
    let parsed = current
        .unwrap_or("0")
        .parse::<u64>()
        .map_err(|_| StorageError::Version)?;
    if parsed != expected {
        return Err(StorageError::Conflict);
    }
    Ok(parsed
        .checked_add(1)
        .filter(|value| *value <= SAFE_INTEGER)
        .ok_or(StorageError::Capacity)?
        .to_string())
}

#[derive(Default)]
pub struct Memory(RefCell<BTreeMap<String, String>>);

impl sealed::Sealed for Memory {}

impl Backend for Memory {
    async fn read(&self, key: &str) -> Result<Option<String>> {
        Ok(self.0.borrow().get(key).cloned())
    }

    async fn scan(&self, prefix: &str, after: &str, limit: usize) -> Result<Rows> {
        use std::ops::Bound::{Excluded, Unbounded};
        Ok(self
            .0
            .borrow()
            .range((Excluded(after.to_owned()), Unbounded))
            .take_while(|(key, _)| key.starts_with(prefix))
            .take(limit)
            .map(|(key, value)| (key.clone(), value.clone()))
            .collect())
    }

    async fn commit(&self, generation: u64, writes: Writes) -> Result<()> {
        let mut rows = self.0.borrow_mut();
        let next = compare_generation(rows.get(GENERATION).map(String::as_str), generation)?;
        for (key, value) in writes {
            if let Some(value) = value {
                rows.insert(key, value);
            } else {
                rows.remove(&key);
            }
        }
        rows.insert(GENERATION.to_owned(), next);
        Ok(())
    }

    fn capability(&self) -> Capability {
        Capability::RamOnly
    }
}
