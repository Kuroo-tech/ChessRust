use std::{error::Error, path::Path};

use redb::{Database, ReadableDatabase, ReadableTable, TableDefinition};

const TABLE: TableDefinition<&str, &str> = TableDefinition::new("bootstrap");

pub fn write_probe(path: &Path, value: &str) -> Result<(), Box<dyn Error>> {
    write_with_boundary(path, value, |_| {})
}

pub fn write_with_boundary(
    path: &Path,
    value: &str,
    boundary: impl Fn(&'static str),
) -> Result<(), Box<dyn Error>> {
    let database = Database::create(path)?;
    let transaction = database.begin_write()?;
    {
        let mut table = transaction.open_table(TABLE)?;
        table.insert(chess_core::PROBE_KEY, value)?;
    }
    boundary("before-commit");
    transaction.commit()?;
    boundary("after-commit");
    Ok(())
}

pub fn read_probe(path: &Path) -> Result<Option<String>, Box<dyn Error>> {
    let database = Database::open(path)?;
    let transaction = database.begin_read()?;
    let table = transaction.open_table(TABLE)?;
    Ok(table
        .get(chess_core::PROBE_KEY)?
        .map(|guard| guard.value().to_owned()))
}

use crate::ProfileUpdate;
use chess_core::universe::{OpponentProfiles, PROFILE_KEY};

pub fn profiles(
    database: &Database,
    update: Option<ProfileUpdate<'_>>,
) -> Result<OpponentProfiles, Box<dyn Error>> {
    let transaction = database.begin_write()?;
    let profiles = {
        let mut table = transaction.open_table(TABLE)?;
        let mut profiles = match table.get(PROFILE_KEY)? {
            Some(value) => OpponentProfiles::decode(value.value())?,
            None => OpponentProfiles::default(),
        };
        if let Some(update) = update {
            update.apply(&mut profiles)?;
            table.insert(PROFILE_KEY, profiles.encode()?.as_str())?;
        }
        profiles
    };
    transaction.commit()?;
    Ok(profiles)
}

use crate::repository::{
    Backend, Capability, GENERATION, Result as StoreResult, Rows, StorageError, Writes,
    compare_generation, sealed,
};

const RECORDS: TableDefinition<&str, &str> = TableDefinition::new("repository_v1");
const SCHEMA: &str = "meta/schema";

pub struct Redb {
    database: Database,
}

impl Redb {
    /// The caller supplies a path inside the application-private data directory.
    pub fn open(path: &Path) -> StoreResult<Self> {
        let database = Database::create(path).map_err(map_error)?;
        let txn = database.begin_write().map_err(map_error)?;
        {
            let mut table = txn.open_table(RECORDS).map_err(map_error)?;
            let schema = table
                .get(SCHEMA)
                .map_err(map_error)?
                .map(|guard| guard.value().to_owned());
            match schema.as_deref() {
                Some("1") => (),
                Some(_) => return Err(StorageError::Version),
                None => {
                    table.insert(SCHEMA, "1").map_err(map_error)?;
                }
            }
        }
        txn.commit().map_err(map_error)?;
        Ok(Self { database })
    }
}

fn map_error(error: impl Into<redb::Error>) -> StorageError {
    use std::io::ErrorKind;
    match error.into() {
        redb::Error::Io(error) if error.kind() == ErrorKind::StorageFull => StorageError::Capacity,
        redb::Error::Io(error) if error.kind() == ErrorKind::PermissionDenied => {
            StorageError::Permission
        }
        _ => StorageError::Unavailable,
    }
}

impl sealed::Sealed for Redb {}

impl Backend for Redb {
    async fn read(&self, key: &str) -> StoreResult<Option<String>> {
        let txn = self.database.begin_read().map_err(map_error)?;
        let table = txn.open_table(RECORDS).map_err(map_error)?;
        Ok(table
            .get(key)
            .map_err(map_error)?
            .map(|guard| guard.value().to_owned()))
    }

    async fn scan(&self, prefix: &str, after: &str, limit: usize) -> StoreResult<Rows> {
        use std::ops::Bound::{Excluded, Unbounded};
        let txn = self.database.begin_read().map_err(map_error)?;
        let table = txn.open_table(RECORDS).map_err(map_error)?;
        let mut rows = Vec::new();
        for row in table
            .range((Excluded(after), Unbounded))
            .map_err(map_error)?
            .take(limit)
        {
            let (key, value) = row.map_err(map_error)?;
            if !key.value().starts_with(prefix) {
                break;
            }
            rows.push((key.value().to_owned(), value.value().to_owned()));
        }
        Ok(rows)
    }

    async fn commit(&self, generation: u64, writes: Writes) -> StoreResult<()> {
        self.commit_at(generation, writes, |_| {})
    }

    fn capability(&self) -> Capability {
        Capability::Durable
    }
}

impl Redb {
    fn commit_at(
        &self,
        generation: u64,
        writes: Writes,
        boundary: impl Fn(&'static str),
    ) -> StoreResult<()> {
        let mut txn = self.database.begin_write().map_err(map_error)?;
        txn.set_durability(redb::Durability::Immediate)
            .map_err(map_error)?;
        {
            let mut table = txn.open_table(RECORDS).map_err(map_error)?;
            let next = compare_generation(
                table
                    .get(GENERATION)
                    .map_err(map_error)?
                    .as_ref()
                    .map(redb::AccessGuard::value),
                generation,
            )?;
            for (key, value) in &writes {
                match value {
                    Some(value) => {
                        table
                            .insert(key.as_str(), value.as_str())
                            .map_err(map_error)?;
                    }
                    None => {
                        table.remove(key.as_str()).map_err(map_error)?;
                    }
                }
            }
            table.insert(GENERATION, next.as_str()).map_err(map_error)?;
        }
        boundary("before-commit");
        txn.commit().map_err(map_error)?;
        boundary("after-commit");
        Ok(())
    }
}

#[cfg(all(test, any(unix, windows)))]
mod tests;
