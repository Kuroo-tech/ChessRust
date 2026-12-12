//! The app-owned native window can request bounded local operations.
use serde::{Deserialize, Serialize};

use crate::{
    Capability, Key, Page, Repository, StorageError,
    records::Record,
    repository::{Backend, Result},
};

const MAX_MESSAGE: usize = 2 * 1024 * 1024;

#[derive(Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub enum Request {
    Capability {},
    PracticeProfiles {
        update: Option<crate::PracticeUpdate>,
        legacy: Option<chess_core::universe::PracticeHistory>,
    },
    Read {
        key: Key,
    },
    ActiveGames {
        after: Option<String>,
    },
    Library {
        after: Option<String>,
        limit: usize,
    },
    Persist {
        expected_revision: Option<u64>,
        record: Box<Record>,
    },
    SaveStudyTree {
        source: Box<chess_core::GameRecordDto>,
        tree: Box<Record>,
        expected_revision: Option<u64>,
    },
    FinalizeLocal {
        expected_revision: u64,
        record: Box<Record>,
    },
    AppendFsrs {
        expected_revision: Option<u64>,
        event: Box<Record>,
        schedule: Box<Record>,
    },
}

#[derive(Serialize, Deserialize)]
#[serde(
    tag = "result",
    content = "data",
    rename_all = "snake_case",
    deny_unknown_fields
)]
pub(crate) enum Response {
    Capability(Capability),
    PracticeProfiles(Option<chess_core::universe::PracticeHistory>),
    Record(Option<Box<Record>>),
    Library(Page),
    Committed,
}

pub async fn execute<B: Backend>(repository: &Repository<B>, payload: &str) -> Result<String> {
    if payload.len() > MAX_MESSAGE {
        return Err(StorageError::Capacity);
    }
    let response = match crate::backup::parse(payload.as_bytes())? {
        Request::Capability {} => Response::Capability(repository.capability()),
        Request::PracticeProfiles { update, legacy } => {
            Response::PracticeProfiles(repository.practice_history(update, legacy).await?)
        }
        Request::Read { key } => Response::Record(repository.get(&key).await?.map(Box::new)),
        Request::ActiveGames { after } => Response::Library(
            repository
                .page(crate::records::Kind::ActiveGame, after.as_deref(), 10)
                .await?,
        ),
        Request::Library { after, limit } => {
            Response::Library(repository.library(after.as_deref(), limit).await?)
        }
        Request::Persist {
            expected_revision,
            record,
        } => {
            repository.persist(expected_revision, &record).await?;
            Response::Committed
        }
        Request::SaveStudyTree {
            source,
            tree,
            expected_revision,
        } => {
            repository
                .save_study_tree(&source, &tree, expected_revision)
                .await?;
            Response::Committed
        }
        Request::FinalizeLocal {
            expected_revision,
            record,
        } => {
            repository
                .finalize_local(expected_revision, &record)
                .await?;
            Response::Committed
        }
        Request::AppendFsrs {
            expected_revision,
            event,
            schedule,
        } => {
            repository
                .append_fsrs(expected_revision, &event, &schedule)
                .await?;
            Response::Committed
        }
    };
    let encoded = serde_json::to_string(&response).map_err(|_| StorageError::Invalid)?;
    if encoded.len() > MAX_MESSAGE {
        return Err(StorageError::Capacity);
    }
    Ok(encoded)
}
