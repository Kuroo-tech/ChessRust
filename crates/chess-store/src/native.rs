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
