use std::collections::{BTreeMap, BTreeSet};

use chess_core::{
    GameId, GameMode, RecordHash, RecordSource, RecordedGame,
    trainer::{PuzzleId, ReviewLog},
};
use sha2::{Digest, Sha256};

use super::{ConflictPolicy, Preview};
use crate::{
    Key, Repository, StorageError,
    records::{Data, Kind, Record, hex},
    repository::{Backend, Result, by_key},
};

#[derive(Clone, Debug)]
pub struct GameCopy {
    pub incoming_id: String,
    pub new_id: GameId,
}

impl<B: Backend> Repository<B> {
    /// Resolve selected local game conflicts by copying the incoming graph.
    /// Other conflicts follow the separately selected merge policy.
    pub async fn merge_import_copies(
        &self,
        preview: Preview,
        choices: &[GameCopy],
        remainder: ConflictPolicy,
    ) -> Result<()> {
        let mut incoming = by_key(preview.incoming);
        let mut current = by_key(preview.before.records.clone());
        let mut reserved: BTreeSet<Key> = current.keys().chain(incoming.keys()).cloned().collect();
        let mut destinations = BTreeSet::new();
        for choice in choices {
            if !destinations.insert(choice.new_id) {
                return Err(StorageError::Conflict);
            }
            let old = Key::new(Kind::Game, &choice.incoming_id);
            if !preview.conflicts.contains(&old) {
                return Err(StorageError::Conflict);
            }
            let copies = copy_graph(choice, &mut incoming)?;
            for record in copies {
                let key = record.key();
                if !reserved.insert(key.clone()) && current.get(&key) != Some(&record) {
                    return Err(StorageError::Conflict);
                }
                current.insert(key, record);
            }
        }
        for (key, record) in incoming {
            match current.entry(key) {
                std::collections::btree_map::Entry::Vacant(entry) => {
                    entry.insert(record);
                }
                std::collections::btree_map::Entry::Occupied(entry)
                    if remainder == ConflictPolicy::Reject && *entry.get() != record =>
                {
                    return Err(StorageError::Conflict);
                }
                std::collections::btree_map::Entry::Occupied(_) => (),
            }
        }
        self.activate(preview.before, current.into_values().collect())
            .await
    }
}

fn copy_graph(choice: &GameCopy, incoming: &mut BTreeMap<Key, Record>) -> Result<Vec<Record>> {
    let old = &choice.incoming_id;
    let id = format!("{:032x}", choice.new_id.0);
    let key = Key::new(Kind::Game, old);
    let mut game = incoming.remove(&key).ok_or(StorageError::Conflict)?;
    let Data::Game(dto) = &mut game.data else {
        return Err(StorageError::Invalid);
    };
    if matches!(dto.source, RecordSource::OfficialMatch { .. }) || dto.mode != GameMode::Casual {
        return Err(StorageError::Untrusted);
    }
    dto.id.clone_from(&id);
    game.id.clone_from(&id);
    let hash = RecordedGame::from_dto(dto.clone())
        .map_err(|_| StorageError::Invalid)?
        .hash();
    let mut copied = vec![game];
    let mut trees = BTreeMap::new();
    let mut puzzles = BTreeMap::new();

    for record in take_matching(incoming, |record| match &record.data {
        Data::AnalysisTree(tree) => tree.game_id == *old,
        Data::Puzzle(puzzle) => puzzle.game_id == *old,
        _ => false,
    })? {
        let mut record = record;
        match &mut record.data {
            Data::AnalysisTree(tree) => {
                tree.game_id.clone_from(&id);
                tree.game_hash = hash;
                let copied_id = copy_id(&id, Kind::AnalysisTree, &record.id);
                trees.insert(record.id, copied_id.clone());
                record.id = copied_id;
            }
            Data::Puzzle(puzzle) => {
                puzzle.game_id.clone_from(&id);
                let copied_id = copy_hash(&id, Kind::Puzzle, &record.id);
                puzzles.insert(puzzle.puzzle_id, copied_id);
                puzzle.puzzle_id = copied_id;
                record.id = hex(&copied_id);
            }
            _ => return Err(StorageError::Invalid),
        }
        copied.push(record);
    }

    for mut record in take_matching(incoming, |record| match &record.data {
        Data::Study(study) => trees.contains_key(&study.analysis_tree_id),
        Data::ReviewReport(progress) => progress.game_id == *old,
        Data::ReviewCheckpoint(saved) => saved.game_id == *old,
        Data::FsrsSchedule(state) => puzzles.contains_key(&state.puzzle_id),
        _ => false,
    })? {
        let kind = record.key().kind;
        match &mut record.data {
            Data::Study(study) => {
                study.id = copy_id(&id, kind, &study.id);
                study.analysis_tree_id = trees
                    .get(&study.analysis_tree_id)
                    .cloned()
                    .ok_or(StorageError::Missing)?;
                record.id.clone_from(&study.id);
            }
            Data::ReviewReport(progress) => {
                progress.game_id.clone_from(&id);
                progress.game_hash = hash;
                remap_tree(&mut progress.analysis_tree_id, &trees)?;
                record.id = copy_id(&id, kind, &record.id);
            }
            Data::ReviewCheckpoint(saved) => {
                saved.game_id.clone_from(&id);
                remap_tree(&mut saved.analysis_tree_id, &trees)?;
                let state = &mut saved.checkpoint;
                state.key.game_id = choice.new_id;
                state.key.game_hash = hash;
                for puzzle in &mut state.puzzles {
                    // Engine puzzle keys are position identities, independent of game provenance.
                    for member in &mut puzzle.provenance {
                        member.game = choice.new_id;
                        member.job.game_id = choice.new_id;
                        member.job.game_hash = hash;
                    }
                }
                record.id = copy_id(&id, kind, &record.id);
            }
            Data::FsrsSchedule(state) => {
                state.puzzle_id = *puzzles.get(&state.puzzle_id).ok_or(StorageError::Missing)?;
                record.id = hex(&state.puzzle_id);
            }
            _ => return Err(StorageError::Invalid),
        }
        copied.push(record);
    }
    copy_events(incoming, &puzzles, &mut copied)?;
    Ok(copied)
}

fn take_matching(
    records: &mut BTreeMap<Key, Record>,
    mut include: impl FnMut(&Record) -> bool,
) -> Result<Vec<Record>> {
    let keys = records
        .iter()
        .filter(|(_, record)| include(record))
        .map(|(key, _)| key.clone())
        .collect::<Vec<_>>();
    keys.into_iter()
        .map(|key| records.remove(&key).ok_or(StorageError::Missing))
        .collect()
}

fn copy_events(
    incoming: &mut BTreeMap<Key, Record>,
    puzzles: &BTreeMap<PuzzleId, PuzzleId>,
    copied: &mut Vec<Record>,
) -> Result<()> {
    let entries = take_matching(
        incoming,
        |record| matches!(record.data, Data::FsrsEvent(event) if puzzles.contains_key(&event.puzzle_id())),
    )?;
    let log = ReviewLog::from_entries(entries.into_iter().filter_map(|record| match record.data {
        Data::FsrsEvent(event) => Some(event),
        _ => None,
    }))
    .map_err(|_| StorageError::Invalid)?;
    for (&source, &target) in puzzles {
        copied.extend(
            log.copy_puzzle(source, target)
                .map_err(|_| StorageError::Invalid)?
                .into_iter()
                .map(|event| Record {
                    id: hex(&event.id().bytes()),
                    revision: 0,
                    data: Data::FsrsEvent(event),
                }),
        );
    }
    Ok(())
}

fn remap_tree(tree: &mut Option<String>, trees: &BTreeMap<String, String>) -> Result<()> {
    if let Some(id) = tree {
        *id = trees.get(id).cloned().ok_or(StorageError::Missing)?;
    }
    Ok(())
}

fn copy_id(game: &str, kind: Kind, id: &str) -> String {
    hex(&copy_hash(game, kind, id))
}

fn copy_hash(game: &str, kind: Kind, id: &str) -> RecordHash {
    Sha256::digest(format!("ChessRust/backup-copy/v1\0{game}/{}/{id}", kind.name()).as_bytes())
        .into()
}
