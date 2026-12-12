//! Local history projections. The portable game and receipt rows remain authoritative.
use chess_core::{
    BotId, GameRecordDto, GameResult, ParticipantKind, Position, RecordSource, RecordedGame, Side,
    TimeControl, Variant, universe::ROSTER,
};
use serde::{Deserialize, Serialize};

use crate::{
    Backend, Key, Repository, StorageError,
    records::{Data, Kind, Record},
    repository::{Result, Writes, library_key, valid_id},
};

const INDEX: &str = "history-v1/";
const WATERMARK: &str = "meta/history-v1";
const BATCH: usize = 64;
pub const PAGE_SIZE: usize = 20;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    content = "control",
    rename_all = "snake_case",
    deny_unknown_fields
)]
pub enum TimeFilter {
    #[default]
    Any,
    Untimed,
    Correspondence,
    Timed(TimeControl),
}

impl TimeFilter {
    fn key(self) -> String {
        match self {
            Self::Any => "all".into(),
            Self::Untimed => "untimed".into(),
            Self::Correspondence => "correspondence".into(),
            Self::Timed(time) => format!("{}-{}", time.base_ms, time.increment_ms),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    Practice,
    Hotseat,
    Imported,
    Ranked,
    ServerCasual,
    SimulationCopy,
    LocalOther,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Game {
    pub id: String,
    pub variant: Variant,
    pub clock: Option<TimeControl>,
    pub source: Source,
    pub result: GameResult,
    pub players: [String; 2],
    pub bots: [Option<BotId>; 2],
    pub human: Option<Side>,
    pub opening: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Page {
    pub games: Vec<Game>,
    pub next: Option<String>,
    pub generation: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Replay {
    pub game: Game,
    pub record: GameRecordDto,
}

fn participant_key(bot: BotId) -> String {
    bot.0.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn summary(dto: &GameRecordDto) -> Game {
    let mut players = [0, 1].map(|seat| {
        dto.metadata
            .participants
            .as_ref()
            .and_then(|p| p[seat].label.clone())
            .unwrap_or_else(|| {
                if seat == 0 {
                    "White".into()
                } else {
                    "Black".into()
                }
            })
    });
    let bots = [0, 1].map(|seat| {
        if matches!(dto.source, RecordSource::OfficialMatch { .. }) {
            return None;
        }
        let participant = &dto.metadata.participants.as_ref()?[seat];
        if participant.kind != ParticipantKind::Bot {
            return None;
        }
        ROSTER
            .iter()
            .find(|bot| participant.label.as_deref() == Some(bot.handle))
            .map(|bot| bot.id)
    });
    let human = (dto.source == RecordSource::Local)
        .then_some(&dto.metadata)
        .and_then(|metadata| metadata.participants.as_ref())
        .and_then(|p| match (p[0].kind, p[1].kind) {
            (ParticipantKind::Local, ParticipantKind::Bot) => Some(Side::White),
            (ParticipantKind::Bot, ParticipantKind::Local) => Some(Side::Black),
            _ => None,
        });
    if let Some(human) = human {
        players[if human == Side::White { 0 } else { 1 }] = "You".into();
    }
    let source = match dto.source {
        RecordSource::Local if human.is_some() => Source::Practice,
        RecordSource::Local
            if dto
                .metadata
                .participants
                .as_ref()
                .is_some_and(|p| p.iter().all(|seat| seat.kind == ParticipantKind::Bot)) =>
        {
            Source::SimulationCopy
        }
        RecordSource::Local
            if dto
                .metadata
                .participants
                .as_ref()
                .is_some_and(|p| p.iter().all(|seat| seat.kind == ParticipantKind::Local)) =>
        {
            Source::Hotseat
        }
        RecordSource::Local => Source::LocalOther,
        RecordSource::ImportedPgn => Source::Imported,
        RecordSource::OfficialMatch { .. } if dto.mode == chess_core::GameMode::Ranked => {
            Source::Ranked
        }
        RecordSource::OfficialMatch { .. } => Source::ServerCasual,
    };
    let opening = dto.moves.first().and_then(|entry| {
        let position = Position::from_variant_fen(dto.variant, &dto.initial_fen).ok()?;
        let san = position.san(position.parse_uci(&entry.uci).ok()?).ok()?;
        if let Some(start) = dto.indexed_start {
            Some(format!("Chess960 #{} · {san}", start.index))
        } else if position == Position::default() {
            Some(format!("Standard · {san}"))
        } else {
            None
        }
    });
    Game {
        id: dto.id.clone(),
        variant: dto.variant,
        clock: dto.time_control,
        source,
        result: dto.outcome.result,
        players,
        bots,
        human,
        opening,
    }
}

fn keys(record: &Record, game: &Game) -> impl Iterator<Item = String> {
    let order = library_key(record).and_then(|key| key.strip_prefix("library/").map(str::to_owned));
    let variant = match game.variant {
        Variant::Standard => "standard",
        Variant::Chess960 => "960",
    };
    let all = std::iter::once("all".to_owned());
    let bots = game
        .bots
        .into_iter()
        .flatten()
        .filter(move |_| game.source != Source::SimulationCopy)
        .map(participant_key);
    let control = match (game.clock, game.source) {
        (Some(clock), _) => TimeFilter::Timed(clock),
        (None, Source::Ranked) => TimeFilter::Correspondence,
        (None, _) => TimeFilter::Untimed,
    }
    .key();
    all.chain(bots).flat_map(move |scope| {
        order
            .iter()
            .flat_map(|order| {
                [
                    format!("{INDEX}{scope}/all/all/{order}"),
                    format!("{INDEX}{scope}/{variant}/all/{order}"),
                    format!("{INDEX}{scope}/all/{control}/{order}"),
                    format!("{INDEX}{scope}/{variant}/{control}/{order}"),
                ]
            })
            .collect::<Vec<_>>()
    })
}

fn with_receipt(game: &mut Game, receipt: &crate::receipt::ServerHistory) {
    use crate::receipt::ParticipantKind;
    let seats = &receipt.transcript.started.settings;
    let players = [&seats.white, &seats.black];
    game.players = players.map(|player| player.handle.clone());
    game.bots = players.map(|player| {
        if player.kind != ParticipantKind::Bot || player.id.len() != 32 {
            return None;
        }
        let id = BotId(u128::from_str_radix(&player.id, 16).ok()?.to_be_bytes());
        ROSTER.iter().find(|bot| bot.id == id).map(|bot| bot.id)
    });
}

pub(crate) fn index(writes: &mut Writes, record: &Record, delete: bool) -> Result<()> {
    index_with_receipt(writes, record, None, delete)
}

pub(crate) fn index_with_receipt(
    writes: &mut Writes,
    record: &Record,
    receipt: Option<&crate::receipt::ServerHistory>,
    delete: bool,
) -> Result<()> {
    let Data::Game(dto) = &record.data else {
        return Ok(());
    };
    let mut game = summary(dto);
    if let Some(receipt) = receipt {
        with_receipt(&mut game, receipt);
    }
    let value = if delete {
        None
    } else {
        Some(serde_json::to_string(&game).map_err(|_| StorageError::Invalid)?)
    };
    writes.extend(keys(record, &game).map(|key| (key, value.clone())));
    Ok(())
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TrainingCounts {
    pub due: usize,
    pub new: usize,
}

impl<B: Backend> Repository<B> {
    pub async fn history_version(&self) -> Result<u64> {
        self.generation().await
    }

    pub async fn training_counts(
        &self,
        now: chess_core::trainer::UtcSeconds,
    ) -> Result<TrainingCounts> {
        let generation = self.generation().await?;
        let mut counts = TrainingCounts::default();
        let mut after = None;
        loop {
            let page = self.page(Kind::Puzzle, after.as_deref(), BATCH).await?;
            for puzzle in page.records {
                let key = Key::new(Kind::FsrsSchedule, puzzle.id);
                match self.get(&key).await? {
                    Some(Record {
                        data: Data::FsrsSchedule(state),
                        ..
                    }) => match state.schedule {
                        Some(schedule) if schedule.due_at <= now => counts.due += 1,
                        Some(_) => (),
                        None => counts.new += 1,
                    },
                    None => counts.new += 1,
                    Some(_) => return Err(StorageError::Invalid),
                }
            }
            after = page.next;
            if after.is_none() {
                break;
            }
        }
        if self.generation().await? != generation {
            return Err(StorageError::Conflict);
        }
        Ok(counts)
    }

    /// Resume a bounded backfill. New writes and backup replacement maintain the
    /// projection in the same transaction, including during a resumed backfill.
    pub async fn history_index_step(&self) -> Result<bool> {
        let generation = self.generation().await?;
        let cursor = self.backend.read(WATERMARK).await?;
        if cursor.as_deref() == Some("done") {
            return Ok(true);
        }
        let page = self.library(cursor.as_deref(), BATCH).await?;
        let mut writes = Writes::new();
        for record in page.records {
            record.validate(self.trust())?;
            let receipt = if let Data::Game(dto) = &record.data
                && matches!(dto.source, RecordSource::OfficialMatch { .. })
                && let Some(Record {
                    data: Data::ServerReceipt(receipt),
                    ..
                }) = self.get(&Key::new(Kind::ServerReceipt, &record.id)).await?
                && self.trust().verify(&receipt.receipt).is_ok()
                && receipt.verify_game(dto, self.trust()).is_ok()
            {
                Some(receipt)
            } else {
                None
            };
            index_with_receipt(&mut writes, &record, receipt.as_deref(), false)?;
        }
        let complete = page.next.is_none();
        writes.insert(
            WATERMARK.into(),
            Some(page.next.unwrap_or_else(|| "done".into())),
        );
        self.backend.commit(generation, writes).await?;
        Ok(complete)
    }

    pub async fn history_page(
        &self,
        bot: Option<BotId>,
        variant: Option<Variant>,
        time: TimeFilter,
        after: Option<&str>,
    ) -> Result<Page> {
        if self.backend.read(WATERMARK).await?.as_deref() != Some("done") {
            return Err(StorageError::Missing);
        }
        if bot.is_some_and(|id| !ROSTER.iter().any(|bot| bot.id == id)) {
            return Err(StorageError::Invalid);
        }
        let generation = self.generation().await?;
        let scope = bot.map_or_else(|| "all".into(), participant_key);
        let variant = match variant {
            None => "all",
            Some(Variant::Standard) => "standard",
            Some(Variant::Chess960) => "960",
        };
        let prefix = format!("{INDEX}{scope}/{variant}/{}/", time.key());
        let start = match after {
            None => prefix.clone(),
            Some(cursor) => {
                let (order, id) = cursor.split_once('/').ok_or(StorageError::Invalid)?;
                if order.len() != 16 || !order.bytes().all(|c| c.is_ascii_digit()) || !valid_id(id)
                {
                    return Err(StorageError::Invalid);
                }
                format!("{prefix}{cursor}")
            }
        };
        let mut rows = self.backend.scan(&prefix, &start, PAGE_SIZE + 1).await?;
        let next = if rows.len() > PAGE_SIZE {
            rows.pop();
            rows.last()
                .and_then(|(key, _)| key.strip_prefix(&prefix))
                .map(str::to_owned)
        } else {
            None
        };
        let mut games = Vec::with_capacity(rows.len());
        for (_, value) in rows {
            let game: Game = serde_json::from_str(&value).map_err(|_| StorageError::Invalid)?;
            // An official row never lends authority to the local projection.
            // Recheck the installed trust policy for historical receipts on read.
            if matches!(game.source, Source::Ranked | Source::ServerCasual) {
                match self.history_replay(&game.id).await {
                    Ok(Some(replay)) => games.push(replay.game),
                    Ok(None) | Err(StorageError::Untrusted) => (),
                    Err(error) => return Err(error),
                }
            } else {
                games.push(game);
            }
        }
        if self.generation().await? != generation {
            return Err(StorageError::Conflict);
        }
        Ok(Page {
            games,
            next,
            generation,
        })
    }

    pub async fn history_replay(&self, id: &str) -> Result<Option<Replay>> {
        let Some(Record {
            data: Data::Game(dto),
            ..
        }) = self.get(&Key::new(Kind::Game, id)).await?
        else {
            return Ok(None);
        };
        if dto.id != id {
            return Err(StorageError::Invalid);
        }
        let mut game = summary(&dto);
        if matches!(dto.source, RecordSource::OfficialMatch { .. }) {
            let Some(Record {
                data: Data::ServerReceipt(receipt),
                ..
            }) = self.get(&Key::new(Kind::ServerReceipt, id)).await?
            else {
                return Err(StorageError::Untrusted);
            };
            self.trust().verify(&receipt.receipt)?;
            receipt.verify_game(&dto, self.trust())?;
            with_receipt(&mut game, &receipt);
        }
        RecordedGame::from_dto(dto.clone()).map_err(|_| StorageError::Invalid)?;
        Ok(Some(Replay { game, record: dto }))
    }
}

#[cfg(all(test, feature = "native", not(target_arch = "wasm32")))]
mod tests {
    use super::*;
    use crate::{native::Redb, receipt::ReceiptTrust};
    use chess_core::{
        Action, ChessGame, Color, GameCommand, GameId, GameMetadata, MonotonicMs, StartGame,
        StartPosition,
        universe::{OpponentProfiles, PracticeOpponent},
    };

    fn practice(id: u128) -> Record {
        let mut game = ChessGame::start(StartGame::casual(
            GameId(id),
            StartPosition::Standard,
            None,
            MonotonicMs(0),
        ))
        .unwrap();
        game.apply(GameCommand {
            game_id: game.id(),
            expected_revision: game.revision(),
            now: MonotonicMs(1),
            action: Action::Resign { side: Color::Black },
        })
        .unwrap();
        let bot = &ROSTER[usize::from(id % 2 != 0)];
        let mut game = OpponentProfiles::practice_record(
            &game,
            PracticeOpponent::pin(bot, GameId(id), 0),
            Color::White,
        )
        .unwrap()
        .game;
        game.metadata.finished_at_ms = Some(id as u64);
        Record {
            id: game.id.clone(),
            revision: game.revision,
            data: Data::Game(game),
        }
    }

    #[test]
    fn redb_legacy_history_backfills_and_pages_without_duplicate_ids() {
        futures_lite::future::block_on(async {
            let temp = tempfile::tempdir().unwrap();
            let path = temp.path().join("history.redb");
            let open = || Repository::new(Redb::open(&path).unwrap(), ReceiptTrust::default());
            let mut old = Writes::new();
            for id in 1..=1024 {
                let row = practice(id);
                let value = serde_json::to_string(&row).unwrap();
                old.insert(row.key().storage().unwrap(), Some(value.clone()));
                old.insert(library_key(&row).unwrap(), Some(value));
            }
            let repository = open();
            repository.backend.commit(0, old).await.unwrap();
            assert_eq!(
                repository
                    .history_page(None, None, TimeFilter::Any, None)
                    .await
                    .unwrap_err(),
                StorageError::Missing
            );
            assert!(!repository.history_index_step().await.unwrap());
            drop(repository);

            let repository = open();
            let mut steps = 1;
            loop {
                steps += 1;
                if repository.history_index_step().await.unwrap() {
                    break;
                }
                assert!(steps < 17);
            }
            assert_eq!(steps, 16);
            let mut ids = std::collections::BTreeSet::new();
            let mut after = None;
            loop {
                let page = repository
                    .history_page(
                        Some(ROSTER[0].id),
                        Some(Variant::Standard),
                        TimeFilter::Untimed,
                        after.as_deref(),
                    )
                    .await
                    .unwrap();
                assert!(page.games.len() <= PAGE_SIZE);
                for game in page.games {
                    assert_eq!(game.source, Source::Practice);
                    assert_eq!(game.human, Some(Side::White));
                    assert_eq!(game.bots, [None, Some(ROSTER[0].id)]);
                    assert!(ids.insert(game.id));
                }
                after = page.next;
                if after.is_none() {
                    break;
                }
            }
            assert_eq!(ids.len(), 512);
            let first = repository
                .history_page(None, None, TimeFilter::Any, None)
                .await
                .unwrap();
            assert_eq!(first.games[0].id, format!("{:032x}", 1024));
            let retained = practice(1024);
            let generation = repository.generation().await.unwrap();
            repository
                .activate(
                    crate::Snapshot {
                        generation,
                        records: vec![practice(1023), retained.clone()],
                    },
                    vec![retained],
                )
                .await
                .unwrap();
            assert!(
                repository
                    .history_replay(&format!("{:032x}", 1023))
                    .await
                    .unwrap()
                    .is_none()
            );
            let first = repository
                .history_page(None, None, TimeFilter::Any, None)
                .await
                .unwrap();
            assert!(
                !first
                    .games
                    .iter()
                    .any(|game| game.id == format!("{:032x}", 1023))
            );
            assert!(
                repository
                    .history_replay(&format!("{:032x}", 1024))
                    .await
                    .unwrap()
                    .is_some()
            );

            let simulated = practice(4048);
            let Data::Game(mut simulated) = simulated.data else {
                unreachable!()
            };
            simulated.metadata = GameMetadata {
                participants: Some([
                    chess_core::Participant {
                        kind: ParticipantKind::Bot,
                        label: Some(ROSTER[0].handle.into()),
                    },
                    chess_core::Participant {
                        kind: ParticipantKind::Bot,
                        label: Some(ROSTER[1].handle.into()),
                    },
                ]),
                ..GameMetadata::default()
            };
            assert_eq!(summary(&simulated).source, Source::SimulationCopy);
        });
    }
}
