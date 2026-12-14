use std::collections::BTreeMap;

use chess_core::{
    AnalysisTree, AnalysisTreeDto, GameMode, GameRecordDto, Position, RecordSource, RecordedGame,
    Variant,
    trainer::{
        PuzzleId, PuzzleSchedule, ReviewEntry, ReviewLog, Scheduler, SchedulerParameters,
        UtcSeconds,
    },
};
use serde::{Deserialize, Serialize};

use crate::{
    receipt::{ReceiptTrust, ServerHistory},
    repository::{Key, Result, SAFE_INTEGER, StorageError, valid_id},
};

macro_rules! record_types {
    ($($variant:ident($data:ty) => $name:literal),+ $(,)?) => {
        #[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize, Deserialize)]
        pub enum Kind {
            $(#[serde(rename = $name)] $variant),+
        }

        impl Kind {
            pub const fn name(self) -> &'static str {
                match self { $(Self::$variant => $name),+ }
            }
        }

        #[derive(Clone, Debug, PartialEq)]
        pub enum Data { $($variant($data)),+ }

        impl Data {
            fn kind(&self) -> Kind {
                match self { $(Self::$variant(_) => Kind::$variant),+ }
            }
        }

        // Deserialize the complete envelope as one closed tagged type. Serde
        // rejects duplicate envelope fields before dispatching the typed data.
        #[derive(Deserialize)]
        #[serde(tag = "type", deny_unknown_fields)]
        enum WireRecord {
            $(#[serde(rename = $name)]
            $variant { id: String, revision: u64, record_version: u16, data: $data }),+
        }

        impl<'de> Deserialize<'de> for Record {
            fn deserialize<D: serde::Deserializer<'de>>(de: D) -> std::result::Result<Self, D::Error> {
                let wire = WireRecord::deserialize(de)?;
                let record = match wire {
                    $(WireRecord::$variant { id, revision, record_version, data } => {
                        if record_version != 1 {
                            return Err(serde::de::Error::custom("unsupported record version"));
                        }
                        Self { id, revision, data: Data::$variant(data) }
                    }),+
                };
                Ok(record)
            }
        }

        impl Serialize for Record {
            fn serialize<S: serde::Serializer>(&self, ser: S) -> std::result::Result<S::Ok, S::Error> {
                use serde::ser::SerializeStruct;
                let mut fields = ser.serialize_struct("Record", 5)?;
                fields.serialize_field("type", &self.data.kind())?;
                fields.serialize_field("id", &self.id)?;
                fields.serialize_field("revision", &self.revision)?;
                fields.serialize_field("record_version", &1u16)?;
                match &self.data {
                    $(Data::$variant(data) => fields.serialize_field("data", data)?),+
                }
                fields.end()
            }
        }
    };
}

record_types! {
    Profile(Profile) => "profile",
    Game(GameRecordDto) => "game",
    ActiveGame(ActiveGame) => "active_game",
    AnalysisTree(AnalysisTreeDto) => "analysis_tree",
    Study(Study) => "study",
    Puzzle(Puzzle) => "puzzle",
    FsrsEvent(ReviewEntry) => "fsrs_event",
    FsrsSchedule(FsrsState) => "fsrs_schedule",
    ReviewReport(ReviewProgress) => "review_report",
    ReviewCheckpoint(StoredCheckpoint) => "review_checkpoint",
    Setting(Setting) => "setting",
    BotRoster(BotRoster) => "bot_roster",
    BotReference(BotReference) => "bot_reference",
    Favorite(Favorite) => "favorite",
    ServerReceipt(Box<ServerHistory>) => "server_receipt",
}

#[derive(Clone, Debug, PartialEq)]
pub struct Record {
    pub id: String,
    pub revision: u64,
    pub data: Data,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Profile {
    pub id: String,
    pub display_name: String,
    pub practice: Option<chess_core::universe::PracticeHistory>,
}

pub use chess_core::LocalSnapshot as ActiveGame;

pub(crate) fn continues(active: &ActiveGame, previous: &ActiveGame) -> bool {
    active.variant == previous.variant
        && active.initial_fen == previous.initial_fen
        && active.indexed_start == previous.indexed_start
        && active.time_control == previous.time_control
        && active.practice == previous.practice
        && (active.game_revision > previous.game_revision
            || (active.game_revision == previous.game_revision && active.moves == previous.moves))
        && active.moves.len().abs_diff(previous.moves.len()) <= 1
        && (active.moves.starts_with(&previous.moves) || previous.moves.starts_with(&active.moves))
}

pub(crate) fn matches_final(active: &ActiveGame, game: &GameRecordDto) -> bool {
    active.variant == game.variant
        && active.initial_fen == game.initial_fen
        && active.indexed_start == game.indexed_start
        && active.time_control == game.time_control
        && game.moves.starts_with(&active.moves)
        && game.moves.len().saturating_sub(active.moves.len()) <= 1
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Study {
    pub id: String,
    pub title: String,
    pub initial_fen: String,
    pub analysis_tree_id: String,
    pub notes: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "present_ms"
    )]
    pub created_at_ms: Option<u64>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "present_ms"
    )]
    pub updated_at_ms: Option<u64>,
}

fn present_ms<'de, D: serde::Deserializer<'de>>(
    input: D,
) -> std::result::Result<Option<u64>, D::Error> {
    u64::deserialize(input).map(Some)
}

impl Study {
    fn valid(&self) -> bool {
        self.title.len() <= 1024
            && self.notes.len() <= 256 * 1024
            && self.tags.len() <= 32
            && self.tags.iter().all(|tag| {
                !tag.trim().is_empty() && tag.len() <= 128 && !tag.chars().any(char::is_control)
            })
            && match (self.created_at_ms, self.updated_at_ms) {
                (None, None) => true,
                (Some(created), Some(updated)) => {
                    created <= updated && updated <= 9_007_199_254_740_991
                }
                _ => false,
            }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Puzzle {
    pub puzzle_id: PuzzleId,
    pub game_id: String,
    pub ply: u32,
    pub variant: Variant,
    pub initial_fen: String,
    pub solutions: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FsrsState {
    pub puzzle_id: PuzzleId,
    pub parameters: SchedulerParameters,
    pub as_of: UtcSeconds,
    pub schedule: Option<PuzzleSchedule>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StoredCheckpoint {
    pub game_id: String,
    pub analysis_tree_id: Option<String>,
    pub path: Vec<chess_core::NodeId>,
    pub checkpoint: chess_core::review_data::Checkpoint,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReviewProgress {
    pub game_id: String,
    pub game_hash: [u8; 32],
    pub path: Vec<chess_core::NodeId>,
    pub analysis_tree_id: Option<String>,
    pub policy_version: u16,
    pub analyzed: Vec<ReviewPly>,
    pub interrupted_nodes: u64,
    pub interrupted_ms: u64,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReviewPly {
    pub ply: u32,
    pub played: String,
    pub principal_variation: Vec<String>,
    pub score: ReviewScore,
    pub nodes: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    content = "value",
    rename_all = "snake_case",
    deny_unknown_fields
)]
pub enum ReviewScore {
    Unknown,
    Centipawns(i32),
    Mate(i16),
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(
    tag = "key",
    content = "value",
    rename_all = "snake_case",
    deny_unknown_fields
)]
pub enum Setting {
    BoardFlipped(bool),
    DisplayPreferences(DisplayPreferences),
    SoundEnabled(bool),
}

impl Setting {
    fn name(&self) -> &'static str {
        match self {
            Self::BoardFlipped(_) => "board_flipped",
            Self::DisplayPreferences(_) => DisplayPreferences::ID,
            Self::SoundEnabled(_) => "sound_enabled",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Theme {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BoardPalette {
    #[default]
    Sage,
    Clay,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PieceSet {
    #[default]
    Classic,
    Geometric,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DisplayPreferences {
    pub theme: Theme,
    pub palette: BoardPalette,
    pub pieces: PieceSet,
    pub coordinates: bool,
    pub highlights: bool,
    pub legal_targets: bool,
    pub animation: bool,
    pub flipped: bool,
}

impl DisplayPreferences {
    pub const ID: &'static str = "display_preferences";
}

impl Default for DisplayPreferences {
    fn default() -> Self {
        Self {
            theme: Theme::System,
            palette: BoardPalette::Sage,
            pieces: PieceSet::Classic,
            coordinates: true,
            highlights: true,
            legal_targets: true,
            animation: true,
            flipped: false,
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BotRoster {
    pub roster_version: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BotReference {
    pub bot_id: chess_core::BotId,
    pub roster_version: String,
    pub corpus_id: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Favorite {
    pub bot_id: chess_core::BotId,
}

fn position(variant: Variant, fen: &str) -> Result<Position> {
    let position = Position::from_variant_fen(variant, fen).map_err(|_| StorageError::Invalid)?;
    if position.to_string() != fen {
        return Err(StorageError::Invalid);
    }
    Ok(position)
}

fn play(position: Position, uci: &str) -> Result<Position> {
    let mv = position.parse_uci(uci).map_err(|_| StorageError::Invalid)?;
    if position.uci(mv).as_deref() != Ok(uci) {
        return Err(StorageError::Invalid);
    }
    position.after(mv).map_err(|_| StorageError::Invalid)
}

pub(crate) fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write;
    let mut text = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        let _ = write!(text, "{byte:02x}");
    }
    text
}

fn encoded_id(id: impl Serialize) -> Result<String> {
    let bytes: Vec<u8> =
        serde_json::from_value(serde_json::to_value(id).map_err(|_| StorageError::Invalid)?)
            .map_err(|_| StorageError::Invalid)?;
    Ok(hex(&bytes))
}

impl Record {
    pub fn key(&self) -> Key {
        Key::new(self.data.kind(), &self.id)
    }

    pub(crate) fn requires_references(&self) -> bool {
        matches!(
            self.data,
            Data::AnalysisTree(_)
                | Data::Study(_)
                | Data::Puzzle(_)
                | Data::ReviewCheckpoint(_)
                | Data::ReviewReport(_)
                | Data::BotReference(_)
        )
    }

    pub(crate) fn validate(&self, trust: &ReceiptTrust) -> Result<()> {
        self.validate_contents(trust, false)
    }

    fn validate_contents(&self, trust: &ReceiptTrust, existing_set: bool) -> Result<()> {
        if !valid_id(&self.id) || self.revision > SAFE_INTEGER {
            return Err(StorageError::Invalid);
        }
        let expected = match &self.data {
            Data::Profile(profile) if profile.display_name.len() <= 1024 => {
                if let Some(history) = &profile.practice {
                    chess_core::universe::OpponentProfiles::from_practice_history(history.clone())
                        .map_err(|_| StorageError::Invalid)?;
                }
                profile.id.clone()
            }
            Data::Game(game) if game.revision == self.revision => {
                match RecordedGame::from_dto(game.clone()) {
                    Ok(_) => (),
                    // Existing immutable rows must remain exportable. Admission and
                    // references still require strict replay, even for a legacy row.
                    Err(chess_core::RecordError::ImpossibleClaim) if existing_set => (),
                    Err(_) => return Err(StorageError::Invalid),
                }
                game.id.clone()
            }
            Data::ActiveGame(active) if active.game_revision <= SAFE_INTEGER => {
                active.restore_paused().map_err(|_| StorageError::Invalid)?;
                if active.game_id.len() != 32
                    || !active
                        .game_id
                        .bytes()
                        .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
                {
                    return Err(StorageError::Invalid);
                }
                active.game_id.clone()
            }
            Data::AnalysisTree(_) | Data::ReviewReport(_) | Data::ReviewCheckpoint(_) => {
                self.id.clone()
            }
            Data::Study(study) if study.valid() => study.id.clone(),
            Data::Puzzle(puzzle)
                if !puzzle.solutions.is_empty() && puzzle.solutions.len() <= 256 =>
            {
                let root = position(puzzle.variant, &puzzle.initial_fen)?;
                for mv in &puzzle.solutions {
                    play(root.clone(), mv)?;
                }
                hex(&puzzle.puzzle_id)
            }
            Data::FsrsEvent(event) => encoded_id(event.id())?,
            Data::FsrsSchedule(state) => hex(&state.puzzle_id),
            Data::Setting(setting) => setting.name().to_owned(),
            Data::BotRoster(roster) => roster.roster_version.clone(),
            Data::BotReference(reference)
                if chess_core::universe::BotProfile::by_id(reference.bot_id).is_some()
                    && reference.corpus_id.as_deref().is_none_or(valid_id) =>
            {
                hex(&reference.bot_id.0)
            }
            Data::Favorite(favorite)
                if chess_core::universe::BotProfile::by_id(favorite.bot_id).is_some() =>
            {
                hex(&favorite.bot_id.0)
            }
            Data::ServerReceipt(receipt) => {
                trust.verify(&receipt.receipt)?;
                receipt.receipt.game_id.clone()
            }
            _ => return Err(StorageError::Invalid),
        };
        if self.id != expected {
            return Err(StorageError::Invalid);
        }
        Ok(())
    }
}

pub(crate) fn validate_set(records: &BTreeMap<Key, Record>, trust: &ReceiptTrust) -> Result<()> {
    let get = |kind, id: &str| {
        records
            .get(&Key::new(kind, id))
            .map(|rec| &rec.data)
            .ok_or(StorageError::Missing)
    };
    let game = |id: &str| match get(Kind::Game, id)? {
        Data::Game(game) => RecordedGame::from_dto(game.clone()).map_err(|_| StorageError::Invalid),
        _ => Err(StorageError::Invalid),
    };
    let mut entries = Vec::new();
    for record in records.values() {
        record.validate_contents(trust, true)?;
        match &record.data {
            Data::Profile(profile) if profile.practice.is_some() => {
                if let Some(history) = &profile.practice {
                    for entry in &history.encounters {
                        if game(&entry.game.id)?.dto() != &entry.game {
                            return Err(StorageError::Conflict);
                        }
                    }
                }
            }
            Data::Game(game) if matches!(game.source, RecordSource::OfficialMatch { .. }) => {
                let Data::ServerReceipt(receipt) = get(Kind::ServerReceipt, &record.id)? else {
                    return Err(StorageError::Untrusted);
                };
                receipt.verify_game(game, trust)?;
            }
            Data::Game(_) if get(Kind::ActiveGame, &record.id).is_ok() => {
                return Err(StorageError::Conflict);
            }
            Data::Game(game) if game.mode == GameMode::Ranked => {
                return Err(StorageError::Untrusted);
            }
            Data::ServerReceipt(receipt) => {
                receipt.verify_game(game(&receipt.receipt.game_id)?.dto(), trust)?
            }
            Data::AnalysisTree(tree) => {
                AnalysisTree::from_dto(&game(&tree.game_id)?, tree.clone())
                    .map_err(|_| StorageError::Invalid)?;
            }
            Data::Study(study) => {
                let Data::AnalysisTree(tree) = get(Kind::AnalysisTree, &study.analysis_tree_id)?
                else {
                    return Err(StorageError::Invalid);
                };
                if game(&tree.game_id)?.dto().initial_fen != study.initial_fen {
                    return Err(StorageError::Invalid);
                }
            }
            Data::Puzzle(puzzle) => {
                let record = game(&puzzle.game_id)?;
                let dto = record.dto();
                if puzzle.variant != dto.variant || puzzle.ply as usize > dto.moves.len() {
                    return Err(StorageError::Invalid);
                }
                let mut root = record.initial_position().clone();
                for entry in dto.moves.iter().take(puzzle.ply as usize) {
                    root = play(root, &entry.uci)?;
                }
                if root.to_string() != puzzle.initial_fen {
                    return Err(StorageError::Invalid);
                }
            }
            Data::ReviewReport(progress) => {
                validate_progress(progress, &game(&progress.game_id)?, records)?
            }
            Data::ReviewCheckpoint(saved) => {
                let game = game(&saved.game_id)?;
                let path = review_path(
                    &saved.path,
                    saved.analysis_tree_id.as_deref(),
                    &game,
                    records,
                )?;
                let steps = path
                    .iter()
                    .map(|(uci, node)| (uci.as_str(), *node))
                    .collect::<Vec<_>>();
                if !saved.checkpoint.validates(&game, &steps) {
                    return Err(StorageError::Invalid);
                }
            }
            Data::FsrsEvent(entry) => {
                let id = hex(&entry.puzzle_id());
                get(Kind::Puzzle, &id)?;
                get(Kind::FsrsSchedule, &id)?;
                entries.push(*entry);
            }
            Data::BotReference(reference) => {
                get(Kind::BotRoster, &reference.roster_version)?;
            }
            _ => (),
        }
    }
    let log = ReviewLog::from_entries(entries).map_err(|_| StorageError::Invalid)?;
    for record in records.values() {
        if let Data::FsrsSchedule(state) = &record.data {
            get(Kind::Puzzle, &record.id)?;
            let scheduler =
                Scheduler::new(state.parameters.clone()).map_err(|_| StorageError::Invalid)?;
            if log.rebuild(state.puzzle_id, &scheduler, state.as_of) != state.schedule {
                return Err(StorageError::Invalid);
            }
        }
    }
    Ok(())
}

fn validate_progress(
    progress: &ReviewProgress,
    game: &RecordedGame,
    records: &BTreeMap<Key, Record>,
) -> Result<()> {
    if progress.policy_version != 1
        || progress.game_hash != game.hash()
        || progress.interrupted_ms > SAFE_INTEGER
        || progress.interrupted_nodes > SAFE_INTEGER
    {
        return Err(StorageError::Invalid);
    }
    let mut position = game.initial_position().clone();
    let moves = review_path(
        &progress.path,
        progress.analysis_tree_id.as_deref(),
        game,
        records,
    )?;
    if progress.analyzed.len() != moves.len() {
        return Err(StorageError::Invalid);
    }
    for (index, report) in progress.analyzed.iter().enumerate() {
        if report.ply as usize != index + 1
            || report.played != moves[index].0
            || report.nodes > SAFE_INTEGER
            || report.principal_variation.len() > 256
        {
            return Err(StorageError::Invalid);
        }
        let mut branch = position.clone();
        for entry in &report.principal_variation {
            branch = play(branch, entry)?;
        }
        position = play(position, &report.played)?;
    }
    Ok(())
}

pub(crate) fn review_path(
    path: &[chess_core::NodeId],
    tree_id: Option<&str>,
    game: &RecordedGame,
    records: &BTreeMap<Key, Record>,
) -> Result<Vec<(String, Option<chess_core::NodeId>)>> {
    if let Some(id) = tree_id {
        let Some(Record {
            data: Data::AnalysisTree(dto),
            ..
        }) = records.get(&Key::new(Kind::AnalysisTree, id))
        else {
            return Err(StorageError::Missing);
        };
        let tree = AnalysisTree::from_dto(game, dto.clone()).map_err(|_| StorageError::Invalid)?;
        let last = *path.last().ok_or(StorageError::Invalid)?;
        if tree.path_to(last).map_err(|_| StorageError::Invalid)? != path {
            return Err(StorageError::Invalid);
        }
        path.iter()
            .skip(1)
            .map(|id| {
                tree.node(*id)
                    .map_err(|_| StorageError::Invalid)?
                    .dto()
                    .uci
                    .clone()
                    .map(|uci| (uci, Some(*id)))
                    .ok_or(StorageError::Invalid)
            })
            .collect::<Result<Vec<_>>>()
    } else {
        if !path.is_empty() {
            return Err(StorageError::Invalid);
        }
        Ok(game
            .dto()
            .moves
            .iter()
            .map(|entry| (entry.uci.clone(), None))
            .collect())
    }
}
