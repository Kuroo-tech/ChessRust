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
    LibraryGeneration {},
    OpeningGames {
        after: Option<String>,
    },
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
    FilteredGames {
        after: Option<String>,
        limit: usize,
        filter: GameFilter,
    },
    Records {
        kind: crate::records::Kind,
        after: Option<String>,
        limit: usize,
    },
    ExportLocal {
        id: String,
        created_at: String,
    },
    ImportPgn {
        text: String,
        generation: Option<u64>,
    },
    ImportLocal {
        files: Vec<String>,
        generation: Option<u64>,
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
    CreateStudy {
        source: Box<chess_core::GameRecordDto>,
        tree: Box<Record>,
        study: Box<Record>,
    },
    DeleteStudy {
        id: String,
        expected_revision: u64,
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
    Generation(u64),
    PracticeProfiles(Option<chess_core::universe::PracticeHistory>),
    Record(Option<Box<Record>>),
    Library(Page),
    Export(Vec<String>),
    ImportPreview(ImportPreview),
    Committed,
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GameFilter {
    pub variant: Option<chess_core::Variant>,
    pub source: Option<GameSource>,
    pub timed: Option<bool>,
    // Keep the original IPC shape when no additional filters are active.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub result: Option<chess_core::GameResult>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub player: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub side: Option<PlayerSide>,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlayerSide {
    White,
    Black,
}

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GameSource {
    Local,
    Pgn,
    Official,
}

impl GameFilter {
    pub(crate) fn matches(&self, game: &chess_core::GameRecordDto) -> bool {
        use chess_core::Color;
        let name_matches = |side| {
            game.player_name(side)
                .is_some_and(|name| name.to_lowercase().contains(&self.player))
        };
        let source = match game.source {
            chess_core::RecordSource::Local => GameSource::Local,
            chess_core::RecordSource::ImportedPgn => GameSource::Pgn,
            chess_core::RecordSource::OfficialMatch { .. } => GameSource::Official,
        };
        self.result.is_none_or(|value| game.outcome.result == value)
            && self.variant.is_none_or(|value| game.variant == value)
            && self.source.is_none_or(|value| source == value)
            && self
                .timed
                .is_none_or(|value| game.time_control.is_some() == value)
            && (self.player.is_empty()
                || match self.side {
                    Some(PlayerSide::White) => name_matches(Color::White),
                    Some(PlayerSide::Black) => name_matches(Color::Black),
                    None => name_matches(Color::White) || name_matches(Color::Black),
                })
    }
}

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ImportPreview {
    pub generation: u64,
    pub records: usize,
    pub identical: usize,
    pub conflicts: usize,
}

pub async fn execute<B: Backend>(repository: &Repository<B>, payload: &str) -> Result<String> {
    if payload.len() > MAX_MESSAGE {
        return Err(StorageError::Capacity);
    }
    let response = dispatch(repository, crate::backup::parse(payload.as_bytes())?).await?;
    let encoded = serde_json::to_string(&response).map_err(|_| StorageError::Invalid)?;
    if encoded.len() > MAX_MESSAGE {
        return Err(StorageError::Capacity);
    }
    Ok(encoded)
}

pub(crate) async fn dispatch<B: Backend>(
    repository: &Repository<B>,
    request: Request,
) -> Result<Response> {
    let response = match request {
        Request::Capability {} => Response::Capability(repository.capability()),
        Request::LibraryGeneration {} => Response::Generation(repository.generation().await?),
        Request::OpeningGames { after } => Response::Library(
            repository
                .page(crate::records::Kind::Game, after.as_deref(), 4)
                .await?,
        ),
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
        Request::FilteredGames {
            after,
            limit,
            filter,
        } => Response::Library(
            repository
                .filtered_games(after.as_deref(), limit, filter)
                .await?,
        ),
        Request::Records { kind, after, limit } => {
            if !matches!(
                kind,
                crate::records::Kind::AnalysisTree
                    | crate::records::Kind::Study
                    | crate::records::Kind::Puzzle
                    | crate::records::Kind::FsrsEvent
                    | crate::records::Kind::FsrsSchedule
            ) {
                return Err(StorageError::Invalid);
            }
            Response::Library(repository.page(kind, after.as_deref(), limit).await?)
        }
        Request::ExportLocal { id, created_at } => {
            use crate::backup::ExportBundle;
            let snapshot = repository.snapshot().await?;
            let export = ExportBundle::build(&snapshot, &id, &created_at, 100_000)?;
            let files = match export {
                ExportBundle::Single { file } => vec![file],
                ExportBundle::Multipart { manifest, parts } => {
                    std::iter::once(manifest).chain(parts).collect()
                }
            };
            Response::Export(
                files
                    .into_iter()
                    .map(String::from_utf8)
                    .collect::<std::result::Result<_, _>>()
                    .map_err(|_| StorageError::Invalid)?,
            )
        }
        Request::ImportPgn { text, generation } => {
            use crate::records::{Data, Record};
            use sha2::{Digest, Sha256};
            let base = Sha256::digest(text.as_bytes());
            let imported = chess_core::import_pgn(text.as_bytes(), |index| {
                let mut digest = Sha256::new();
                digest.update(b"chessrust/local-pgn/v1");
                digest.update(base);
                digest.update((index as u64).to_be_bytes());
                let output = digest.finalize();
                let mut id = [0; 16];
                id.copy_from_slice(&output[..16]);
                chess_core::GameId(u128::from_be_bytes(id))
            })
            .map_err(|_| StorageError::Invalid)?;
            let records = imported
                .into_games()
                .into_iter()
                .flat_map(|game| {
                    let (game, tree) = game.into_parts();
                    [
                        Record {
                            id: format!("marks-{}", game.dto().id),
                            revision: 0,
                            data: Data::AnalysisTree(tree.to_dto()),
                        },
                        Record {
                            id: game.dto().id.clone(),
                            revision: game.dto().revision,
                            data: Data::Game(game.dto().clone()),
                        },
                    ]
                })
                .collect();
            let preview = repository.preview_records(records).await?;
            apply_import(repository, preview, generation).await?
        }
        Request::ImportLocal { files, generation } => {
            local_import(repository, files, generation).await?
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
        Request::CreateStudy {
            source,
            tree,
            study,
        } => {
            repository.create_study(&source, &tree, &study).await?;
            Response::Committed
        }
        Request::DeleteStudy {
            id,
            expected_revision,
        } => {
            repository.delete_study(&id, expected_revision).await?;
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
    Ok(response)
}

async fn local_import<B: Backend>(
    repository: &Repository<B>,
    files: Vec<String>,
    generation: Option<u64>,
) -> Result<Response> {
    use crate::backup::ExportBundle;
    let mut files = files.into_iter().map(String::into_bytes);
    let first = files.next().ok_or(StorageError::Invalid)?;
    let parts: Vec<_> = files.collect();
    let bundle = if parts.is_empty() {
        ExportBundle::Single { file: first }
    } else {
        ExportBundle::Multipart {
            manifest: first,
            parts,
        }
    };
    let preview = repository.preview_import(&bundle).await?;
    apply_import(repository, preview, generation).await
}

async fn apply_import<B: Backend>(
    repository: &Repository<B>,
    preview: crate::backup::Preview,
    generation: Option<u64>,
) -> Result<Response> {
    let details = ImportPreview {
        generation: preview.generation(),
        records: preview.imported_count(),
        identical: preview.identical(),
        conflicts: preview.conflicts().len(),
    };
    if let Some(generation) = generation {
        if generation != details.generation {
            return Err(StorageError::Conflict);
        }
        repository
            .merge_import(preview, crate::backup::ConflictPolicy::KeepExisting)
            .await?;
        Ok(Response::Committed)
    } else {
        Ok(Response::ImportPreview(details))
    }
}
