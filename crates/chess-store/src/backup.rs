//! Portable client backup. Decode and verify every part before creating a restore plan.
use std::collections::{BTreeMap, BTreeSet};

mod copy;
pub use copy::GameCopy;

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{
    Key, Repository, Snapshot, StorageError,
    receipt::{is_hash, jcs, utc},
    records::{Data, Kind, Record, validate_set},
    repository::{Backend, Result, SAFE_INTEGER, by_key, valid_id},
};

const MAX_PART_BYTES: usize = 64 * 1024 * 1024;
const MAX_PART_RECORDS: usize = 100_000;
const MAX_STAGE_BYTES: usize = 128 * 1024 * 1024;
const MAX_STAGE_RECORDS: usize = 250_000;
const CHUNK_BYTES: usize = 192 * 1024;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum ManifestKind {
    Manifest,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum PartKind {
    Part,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum SingleKind {
    Single,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum ChunkKind {
    RecordChunk,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct PartInfo {
    index: usize,
    bytes: usize,
    records: usize,
    sha256: String,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    schema_version: u16,
    kind: ManifestKind,
    snapshot_id: String,
    created_at: String,
    part_count: usize,
    parts: Vec<PartInfo>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Part {
    schema_version: u16,
    kind: PartKind,
    snapshot_id: String,
    index: usize,
    records: Vec<Portable>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Single {
    schema_version: u16,
    kind: SingleKind,
    manifest: Manifest,
    part: Part,
}

#[derive(Deserialize, Serialize)]
#[serde(untagged)]
enum Portable {
    Record(Box<Record>),
    Chunk(Chunk),
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Chunk {
    #[serde(rename = "type")]
    kind: ChunkKind,
    id: String,
    revision: u64,
    record_version: u16,
    data: ChunkData,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct ChunkData {
    owner_type: Kind,
    owner_id: String,
    index: usize,
    bytes_base64url: String,
    sha256: String,
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum ExportBundle {
    Single {
        file: Vec<u8>,
    },
    Multipart {
        manifest: Vec<u8>,
        parts: Vec<Vec<u8>>,
    },
}

impl ExportBundle {
    pub fn build(
        snapshot: &Snapshot,
        snapshot_id: &str,
        created_at: &str,
        records_per_part: usize,
    ) -> Result<Self> {
        if !valid_id(snapshot_id)
            || !utc(created_at)
            || !(1..=MAX_PART_RECORDS).contains(&records_per_part)
        {
            return Err(StorageError::Invalid);
        }
        let mut part = new_part(snapshot_id, 0);
        let mut length = 0;
        let mut total = 0;
        let mut infos = Vec::new();
        let mut parts = Vec::new();
        for record in &snapshot.records {
            let records = encode_record(record)?;
            for portable in records {
                let size = jcs(&portable)?.len() + 1;
                if part.records.len() == records_per_part || length + size > MAX_PART_BYTES - 1024 {
                    push_part(part, &mut infos, &mut parts, &mut total)?;
                    part = new_part(snapshot_id, parts.len());
                    length = 0;
                }
                length += size;
                part.records.push(portable);
            }
        }
        push_part(part, &mut infos, &mut parts, &mut total)?;
        let manifest = Manifest {
            schema_version: 1,
            kind: ManifestKind::Manifest,
            snapshot_id: snapshot_id.to_owned(),
            created_at: created_at.to_owned(),
            part_count: parts.len(),
            parts: infos,
        };
        if parts.len() == 1 && total <= MAX_PART_BYTES - 2048 {
            let part = parse(&parts[0])?;
            Ok(Self::Single {
                file: jcs(&Single {
                    schema_version: 1,
                    kind: SingleKind::Single,
                    manifest,
                    part,
                })?,
            })
        } else {
            Ok(Self::Multipart {
                manifest: jcs(&manifest)?,
                parts,
            })
        }
    }

    fn decode(&self) -> Result<Vec<Record>> {
        let (manifest, encoded): (Manifest, Vec<&[u8]>);
        let single_part;
        match self {
            Self::Single { file } => {
                let single: Single = parse(file)?;
                if single.schema_version != 1 {
                    return Err(StorageError::Version);
                }
                single_part = jcs(&single.part)?;
                manifest = single.manifest;
                encoded = vec![single_part.as_slice()];
            }
            Self::Multipart {
                manifest: source,
                parts,
            } => {
                manifest = parse(source)?;
                encoded = parts.iter().map(Vec::as_slice).collect();
            }
        }
        manifest.admit(StagingBudget::default())?;
        if encoded.len() != manifest.part_count {
            return Err(StorageError::Invalid);
        }
        let mut stage = Stage::default();
        for (info, bytes) in manifest.parts.iter().zip(encoded) {
            stage.load_part(&manifest.snapshot_id, info, bytes)?;
        }
        stage.finish()
    }
}

fn encode_record(record: &Record) -> Result<Vec<Portable>> {
    let (encoded, must_chunk) = match jcs(record) {
        Ok(encoded) => (encoded, false),
        Err(_) => (
            serde_json::to_vec(record).map_err(|_| StorageError::Invalid)?,
            true,
        ),
    };
    Ok(if must_chunk || encoded.len() > CHUNK_BYTES {
        encoded
            .chunks(CHUNK_BYTES)
            .enumerate()
            .map(|(index, bytes)| {
                let id = chunk_id(record.key().kind, &record.id, index);
                Portable::Chunk(Chunk {
                    kind: ChunkKind::RecordChunk,
                    id,
                    revision: record.revision,
                    record_version: 1,
                    data: ChunkData {
                        owner_type: record.key().kind,
                        owner_id: record.id.clone(),
                        index,
                        bytes_base64url: URL_SAFE_NO_PAD.encode(bytes),
                        sha256: digest(bytes),
                    },
                })
            })
            .collect()
    } else {
        vec![Portable::Record(Box::new(record.clone()))]
    })
}

fn new_part(id: &str, index: usize) -> Part {
    Part {
        schema_version: 1,
        kind: PartKind::Part,
        snapshot_id: id.to_owned(),
        index,
        records: Vec::new(),
    }
}

fn push_part(
    part: Part,
    infos: &mut Vec<PartInfo>,
    parts: &mut Vec<Vec<u8>>,
    total: &mut usize,
) -> Result<()> {
    let bytes = jcs(&part)?;
    if bytes.len() > MAX_PART_BYTES || parts.len() >= MAX_PART_RECORDS {
        return Err(StorageError::Capacity);
    }
    *total = total
        .checked_add(bytes.len())
        .filter(|bytes| *bytes <= MAX_STAGE_BYTES)
        .ok_or(StorageError::Capacity)?;
    infos.push(PartInfo {
        index: part.index,
        bytes: bytes.len(),
        sha256: digest(&bytes),
        records: part.records.len(),
    });
    parts.push(bytes);
    Ok(())
}

/// Validate the closed portable record structure before processing its contents.
pub fn check_record_dto(bytes: &[u8]) -> Result<()> {
    if let Portable::Record(record) = parse(bytes)?
        && matches!(record.data, Data::Study(_))
    {
        record.validate(&crate::receipt::ReceiptTrust::default())?;
    }
    Ok(())
}

pub(crate) fn parse<T: serde::de::DeserializeOwned + Serialize>(bytes: &[u8]) -> Result<T> {
    if bytes.len() > MAX_PART_BYTES {
        return Err(StorageError::Capacity);
    }
    let value: T = serde_json::from_slice(bytes).map_err(|_| StorageError::Invalid)?;
    let input = serde_json::from_slice(bytes).map_err(|_| StorageError::Invalid)?;
    let output = serde_json::to_value(&value).map_err(|_| StorageError::Invalid)?;
    if !same_shape(&input, &output) {
        return Err(StorageError::Invalid);
    }
    Ok(value)
}

// Serde's Option accepts omitted fields. The portable format requires explicit
// nulls, including in reused domain DTOs whose callers can omit those fields.
fn same_shape(input: &serde_json::Value, output: &serde_json::Value) -> bool {
    use serde_json::Value;
    match (input, output) {
        (Value::Object(input), Value::Object(output)) => {
            input.len() == output.len()
                && input.iter().all(|(key, value)| {
                    output
                        .get(key)
                        .is_some_and(|expected| same_shape(value, expected))
                })
        }
        (Value::Array(input), Value::Array(output)) => {
            input.len() == output.len() && input.iter().zip(output).all(|(a, b)| same_shape(a, b))
        }
        _ => true,
    }
}

fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn chunk_id(kind: Kind, owner: &str, index: usize) -> String {
    digest(format!("{}/{owner}/{index}", kind.name()).as_bytes())
}

#[derive(Default)]
struct Stage {
    records: BTreeMap<Key, Record>,
    chunks: BTreeMap<Key, Chunks>,
    ids: BTreeSet<String>,
}

#[derive(Default)]
struct Chunks {
    revision: u64,
    bytes: BTreeMap<usize, Vec<u8>>,
}

impl Stage {
    fn load_part(&mut self, snapshot_id: &str, info: &PartInfo, bytes: &[u8]) -> Result<()> {
        if info.bytes != bytes.len() || digest(bytes) != info.sha256 {
            return Err(StorageError::Invalid);
        }
        let part: Part = parse(bytes)?;
        if part.schema_version != 1
            || part.index != info.index
            || part.snapshot_id != snapshot_id
            || part.records.len() != info.records
        {
            return Err(StorageError::Invalid);
        }
        for record in part.records {
            self.add(record)?;
        }
        Ok(())
    }

    fn add(&mut self, item: Portable) -> Result<()> {
        match item {
            Portable::Record(record) => self.record(*record),
            Portable::Chunk(chunk) => {
                let data = chunk.data;
                if !valid_id(&data.owner_id)
                    || data.index > MAX_PART_RECORDS
                    || chunk.record_version != 1
                    || chunk.revision > SAFE_INTEGER
                    || chunk.id != chunk_id(data.owner_type, &data.owner_id, data.index)
                    || data.bytes_base64url.len() > CHUNK_BYTES / 3 * 4
                    || !self.ids.insert(chunk.id)
                {
                    return Err(StorageError::Invalid);
                }
                let bytes = URL_SAFE_NO_PAD
                    .decode(data.bytes_base64url)
                    .map_err(|_| StorageError::Invalid)?;
                if bytes.is_empty() || digest(&bytes) != data.sha256 {
                    return Err(StorageError::Invalid);
                }
                let item = self
                    .chunks
                    .entry(Key::new(data.owner_type, data.owner_id))
                    .or_insert_with(|| Chunks {
                        revision: chunk.revision,
                        ..Chunks::default()
                    });
                if item.revision != chunk.revision || item.bytes.insert(data.index, bytes).is_some()
                {
                    return Err(StorageError::Conflict);
                }
                Ok(())
            }
        }
    }

    fn record(&mut self, record: Record) -> Result<()> {
        let key = record.key();
        if let Some(old) = self.records.get(&key) {
            return if *old == record {
                Ok(())
            } else {
                Err(StorageError::Conflict)
            };
        }
        self.records.insert(key, record);
        Ok(())
    }

    fn finish(mut self) -> Result<Vec<Record>> {
        for (key, chunks) in std::mem::take(&mut self.chunks) {
            let mut bytes = Vec::new();
            let count = chunks.bytes.len();
            for (index, (actual, chunk)) in chunks.bytes.into_iter().enumerate() {
                if index != actual
                    || (index + 1 < count && chunk.len() != CHUNK_BYTES)
                    || bytes.len() + chunk.len() > MAX_PART_BYTES
                {
                    return Err(StorageError::Invalid);
                }
                bytes.extend(chunk);
            }
            let record: Record = parse(&bytes)?;
            if record.key() != key
                || record.revision != chunks.revision
                || self.records.contains_key(&key)
            {
                return Err(StorageError::Conflict);
            }
            self.record(record)?;
        }
        Ok(self.records.into_values().collect())
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ConflictPolicy {
    Reject,
    KeepExisting,
}

pub struct Preview {
    before: Snapshot,
    incoming: Vec<Record>,
    conflicts: Vec<Key>,
    identical: usize,
}

impl Preview {
    pub(crate) fn generation(&self) -> u64 {
        self.before.generation
    }

    pub fn conflicts(&self) -> &[Key] {
        &self.conflicts
    }
    pub fn identical(&self) -> usize {
        self.identical
    }
    pub fn imported_count(&self) -> usize {
        self.incoming.len()
    }
}

impl<B: Backend> Repository<B> {
    pub async fn preview_import(&self, bundle: &ExportBundle) -> Result<Preview> {
        self.preview_records(bundle.decode()?).await
    }

    pub(crate) async fn preview_records(&self, incoming: Vec<Record>) -> Result<Preview> {
        let before = self.snapshot().await?;
        for record in &incoming {
            record.validate(self.trust())?;
        }
        let current: BTreeMap<_, _> = before
            .records
            .iter()
            .map(|record| (record.key(), record))
            .collect();
        let mut overlay = by_key(before.records.clone());
        for record in &incoming {
            overlay.insert(record.key(), record.clone());
        }
        let mut conflicts = Vec::new();
        let mut identical = 0;
        for record in &incoming {
            if let Some(existing) = current.get(&record.key()) {
                if *existing == record {
                    identical += 1;
                } else {
                    conflicts.push(record.key());
                }
            }
        }
        if let Err(error) = validate_set(&overlay, self.trust()) {
            if conflicts.is_empty() {
                return Err(error);
            }
            // A conflict can make the overlay temporarily inconsistent with
            // live dependents. The independent incoming graph must still pass.
            validate_set(&by_key(incoming.clone()), self.trust())?;
        }
        Ok(Preview {
            before,
            incoming,
            conflicts,
            identical,
        })
    }

    pub async fn merge_import(&self, preview: Preview, policy: ConflictPolicy) -> Result<()> {
        if policy == ConflictPolicy::Reject && !preview.conflicts.is_empty() {
            return Err(StorageError::Conflict);
        }
        let mut result = by_key(preview.before.records.clone());
        for record in preview.incoming {
            result.entry(record.key()).or_insert(record);
        }
        self.activate(preview.before, result.into_values().collect())
            .await
    }

    /// Replaces only the generation represented by the confirmed, verified backup.
    pub async fn replace_import(
        &self,
        preview: Preview,
        pre_import_backup: &ExportBundle,
        confirmed: bool,
    ) -> Result<()> {
        if !confirmed {
            return Err(StorageError::Conflict);
        }
        let prior = by_key(pre_import_backup.decode()?);
        if prior != by_key(preview.before.records.clone()) {
            return Err(StorageError::Conflict);
        }
        validate_set(&prior, self.trust())?;
        self.activate(preview.before, preview.incoming).await
    }
}

/// Byte and record budgets available for a restore. Applications can lower these
/// limits to match the device. An inadmissible manifest is rejected before any part is read.
#[derive(Clone, Copy, Debug)]
pub struct StagingBudget {
    pub bytes: usize,
    pub records: usize,
}

impl Default for StagingBudget {
    fn default() -> Self {
        Self {
            bytes: MAX_STAGE_BYTES,
            records: MAX_STAGE_RECORDS,
        }
    }
}

impl Manifest {
    fn admit(&self, budget: StagingBudget) -> Result<()> {
        if self.schema_version != 1 {
            return Err(StorageError::Version);
        }
        if !valid_id(&self.snapshot_id)
            || !utc(&self.created_at)
            || !(1..=MAX_PART_RECORDS).contains(&self.part_count)
            || self.parts.len() != self.part_count
        {
            return Err(StorageError::Invalid);
        }
        let mut bytes = 0usize;
        let mut records = 0usize;
        for (index, part) in self.parts.iter().enumerate() {
            if part.index != index
                || !(1..=MAX_PART_BYTES).contains(&part.bytes)
                || part.records > MAX_PART_RECORDS
                || !is_hash(&part.sha256)
            {
                return Err(StorageError::Invalid);
            }
            bytes = bytes
                .checked_add(part.bytes)
                .filter(|&n| n <= budget.bytes.min(MAX_STAGE_BYTES))
                .ok_or(StorageError::Capacity)?;
            records = records
                .checked_add(part.records)
                .filter(|&n| n <= budget.records.min(MAX_STAGE_RECORDS))
                .ok_or(StorageError::Capacity)?;
        }
        Ok(())
    }
}

fn serialize_part(part: Part) -> Result<(PartInfo, Vec<u8>)> {
    let bytes = jcs(&part)?;
    if bytes.len() > MAX_PART_BYTES || part.index >= MAX_PART_RECORDS {
        return Err(StorageError::Capacity);
    }
    let info = PartInfo {
        index: part.index,
        bytes: bytes.len(),
        records: part.records.len(),
        sha256: digest(&bytes),
    };
    Ok((info, bytes))
}

impl<B: Backend> Repository<B> {
    /// Stream a coherent multipart export. The caller retains each part outside
    /// WASM memory and publishes the manifest only when this function succeeds.
    /// A concurrent writer or sink failure leaves no valid manifest for partial output.
    ///
    /// The selection must include any required dependent records. The destination
    /// validates all references again before applying an explicitly selected subset.
    pub async fn export_multipart<F, Fut>(
        &self,
        snapshot_id: &str,
        created_at: &str,
        records_per_part: usize,
        mut include: impl FnMut(&Record) -> bool,
        mut emit: F,
    ) -> Result<Vec<u8>>
    where
        F: FnMut(usize, Vec<u8>) -> Fut,
        Fut: std::future::Future<Output = Result<()>>,
    {
        if !valid_id(snapshot_id)
            || !utc(created_at)
            || !(1..=MAX_PART_RECORDS).contains(&records_per_part)
        {
            return Err(StorageError::Invalid);
        }
        let generation = self.generation().await?;
        let mut after = crate::repository::RECORD_PREFIX.to_owned();
        let mut part = new_part(snapshot_id, 0);
        let mut infos = Vec::new();
        let mut len = 0usize;
        while let Some((key, record)) = self.next_portable_record(&after).await? {
            after = key;
            if !include(&record) {
                continue;
            }
            for portable in encode_record(&record)? {
                let size = jcs(&portable)?.len() + 1;
                if part.records.len() == records_per_part || len + size > MAX_PART_BYTES - 1024 {
                    let (info, bytes) = serialize_part(part)?;
                    emit(info.index, bytes).await?;
                    infos.push(info);
                    if self.generation().await? != generation {
                        return Err(StorageError::Conflict);
                    }
                    part = new_part(snapshot_id, infos.len());
                    len = 0;
                }
                len += size;
                part.records.push(portable);
            }
        }
        let (info, bytes) = serialize_part(part)?;
        emit(info.index, bytes).await?;
        infos.push(info);
        if self.generation().await? != generation {
            return Err(StorageError::Conflict);
        }
        jcs(&Manifest {
            schema_version: 1,
            kind: ManifestKind::Manifest,
            snapshot_id: snapshot_id.to_owned(),
            created_at: created_at.to_owned(),
            part_count: infos.len(),
            parts: infos,
        })
    }

    /// Read one bounded file at a time. `read` receives the admitted length so
    /// a file adapter can enforce the limit before allocating or reading it.
    pub async fn preview_multipart<F, Fut>(
        &self,
        manifest: &[u8],
        budget: StagingBudget,
        mut read: F,
    ) -> Result<Preview>
    where
        F: FnMut(usize, usize) -> Fut,
        Fut: std::future::Future<Output = Result<Vec<u8>>>,
    {
        let manifest: Manifest = parse(manifest)?;
        manifest.admit(budget)?;
        let mut stage = Stage::default();
        for info in &manifest.parts {
            let bytes = read(info.index, info.bytes).await?;
            stage.load_part(&manifest.snapshot_id, info, &bytes)?;
        }
        self.preview_records(stage.finish()?).await
    }
}
