//! Rebuildable opening statistics over canonical mainlines.

use std::collections::{BTreeMap, BTreeSet};

use chess_core::{
    Color, GameRecordDto, GameResult, ParticipantKind, Position, RecordSource, ScharnaglIndex,
    Variant,
};
use sha2::{Digest, Sha256};

pub const VERSION: u16 = 1;
pub const PAGE_SIZE: usize = 50;
// Charge for the B-tree, row arrays, owned keys and transient per-game deduplication.
const MAX_ROWS: usize = (16 * 1024 * 1024) / 1024;

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum Start {
    Standard,
    Chess960(ScharnaglIndex),
}

impl Start {
    pub fn position(self) -> Position {
        match self {
            Self::Standard => Position::default(),
            Self::Chess960(index) => Position::chess960(index),
        }
    }

    pub fn of(game: &GameRecordDto) -> Option<Self> {
        let start = match game.variant {
            Variant::Standard => Self::Standard,
            Variant::Chess960 => {
                Self::Chess960(ScharnaglIndex::new(game.indexed_start?.index).ok()?)
            }
        };
        (start.position().to_string() == game.initial_fen).then_some(start)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Source {
    PersonalAi,
    Hotseat,
    Private,
    Imported,
    Simulated,
    Official,
}

impl Source {
    pub fn of(game: &GameRecordDto) -> Self {
        match game.source {
            RecordSource::ImportedPgn => Self::Imported,
            RecordSource::OfficialMatch { .. } => Self::Official,
            RecordSource::Local => {
                let has = |kind| {
                    game.metadata.participants.as_ref().is_some_and(|sides| {
                        sides.iter().any(|participant| participant.kind == kind)
                    })
                };
                if has(ParticipantKind::Bot) {
                    Self::PersonalAi
                } else if has(ParticipantKind::PrivatePeer) {
                    Self::Private
                } else {
                    Self::Hotseat
                }
            }
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Counts {
    pub white: u64,
    pub draw: u64,
    pub black: u64,
    pub unfinished: u64,
}

impl Counts {
    pub fn finished(self) -> u64 {
        self.white + self.draw + self.black
    }

    pub fn total(self) -> u64 {
        self.finished() + self.unfinished
    }

    fn add_result(&mut self, result: GameResult) {
        match result {
            GameResult::Win(Color::White) => self.white += 1,
            GameResult::Win(Color::Black) => self.black += 1,
            GameResult::Draw => self.draw += 1,
            GameResult::Unfinished => self.unfinished += 1,
        }
    }
}

#[derive(Clone, Copy)]
pub enum Filter {
    Personal,
    Only(Source),
}

impl Filter {
    fn counts(self, all: &[Counts; 6]) -> Counts {
        match self {
            Self::Only(source) => all[source as usize],
            Self::Personal => {
                let [ai, hotseat, private, _, _, official] = *all;
                Counts {
                    white: ai.white + hotseat.white + private.white + official.white,
                    draw: ai.draw + hotseat.draw + private.draw + official.draw,
                    black: ai.black + hotseat.black + private.black + official.black,
                    unfinished: ai.unfinished
                        + hotseat.unfinished
                        + private.unfinished
                        + official.unfinished,
                }
            }
        }
    }
}

#[derive(Default)]
struct PositionRows {
    samples: [Counts; 6],
    moves: BTreeMap<String, [Counts; 6]>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum IndexError {
    InvalidReplay,
    Capacity,
}

#[derive(Default)]
pub struct Index {
    positions: BTreeMap<Start, BTreeMap<String, PositionRows>>,
    seen: BTreeSet<(usize, [u8; 32])>,
    rows: usize,
}

pub struct Page {
    pub samples: Counts,
    pub moves: Vec<(String, Counts)>,
    pub next: Option<String>,
}

pub struct PendingGame<'game, 'index> {
    game: &'game GameRecordDto,
    index: &'index mut Index,
    source: Source,
    identity: (usize, [u8; 32]),
    start: Start,
    position: Position,
    staged: BTreeMap<String, BTreeSet<String>>,
    extra: usize,
    staged_rows: usize,
    ply: usize,
}

impl Index {
    /// Each source record is applied in full or the index retains its previous coverage.
    pub fn add(&mut self, game: &GameRecordDto, source: Source) -> Result<(), IndexError> {
        let mut pending = self.begin(game, source);
        while let Some(game) = pending {
            pending = game.step()?;
        }
        Ok(())
    }

    pub fn begin<'a>(
        &mut self,
        game: &'a GameRecordDto,
        source: Source,
    ) -> Option<PendingGame<'a, '_>> {
        let start = Start::of(game)?;
        if game.moves.is_empty() {
            return None;
        }
        let digest = Sha256::digest(if source == Source::Imported {
            game.original_pgn.as_deref().unwrap_or(&game.id).trim()
        } else {
            &game.id
        });
        let identity = (source as usize, digest.into());
        (!self.seen.contains(&identity)).then(|| PendingGame {
            game,
            index: self,
            source,
            identity,
            start,
            position: start.position(),
            staged: BTreeMap::new(),
            extra: 1,
            staged_rows: 0,
            ply: 0,
        })
    }
}

impl PendingGame<'_, '_> {
    /// Process a bounded replay slice. Dropping pending work leaves the index unchanged.
    pub fn step(self) -> Result<Option<Self>, IndexError> {
        let mut pending = self;
        let end = (pending.ply + 64).min(pending.game.moves.len());
        for entry in &pending.game.moves[pending.ply..end] {
            let mv = pending
                .position
                .parse_uci(&entry.uci)
                .map_err(|_| IndexError::InvalidReplay)?;
            let key = pending.position.repetition_fen();
            pending.position = pending
                .position
                .after(mv)
                .map_err(|_| IndexError::InvalidReplay)?;
            let existing = pending
                .index
                .positions
                .get(&pending.start)
                .and_then(|rows| rows.get(&key));
            let moves = pending.staged.entry(key).or_default();
            if moves.is_empty() {
                pending.staged_rows += 1;
                if existing.is_none() {
                    pending.extra += 1;
                }
            }
            if moves.insert(entry.uci.clone()) {
                pending.staged_rows += 1;
                if existing.is_none_or(|rows| !rows.moves.contains_key(&entry.uci)) {
                    pending.extra += 1;
                }
            }
            if pending.index.rows + pending.extra > MAX_ROWS || pending.staged_rows > MAX_ROWS {
                return Err(IndexError::Capacity);
            }
        }
        pending.ply = end;
        if end != pending.game.moves.len() {
            return Ok(Some(pending));
        }
        pending.index.seen.insert(pending.identity);
        pending.index.rows += pending.extra;
        let result = pending.game.outcome.result;
        for (key, moves) in std::mem::take(&mut pending.staged) {
            let rows = pending
                .index
                .positions
                .entry(pending.start)
                .or_default()
                .entry(key)
                .or_default();
            rows.samples[pending.source as usize].add_result(result);
            for mv in moves {
                rows.moves.entry(mv).or_default()[pending.source as usize].add_result(result);
            }
        }
        Ok(None)
    }
}

impl Index {
    pub fn page(
        &self,
        start: Start,
        position: &Position,
        filter: Filter,
        after: Option<&str>,
    ) -> Page {
        let mut page = Page {
            samples: Counts::default(),
            moves: Vec::new(),
            next: None,
        };
        if matches!(
            (start, position.variant()),
            (Start::Standard, Variant::Standard) | (Start::Chess960(_), Variant::Chess960)
        ) && let Some(rows) = self
            .positions
            .get(&start)
            .and_then(|rows| rows.get(&position.repetition_fen()))
        {
            page.samples = filter.counts(&rows.samples);
            for (mv, counts) in &rows.moves {
                let counts = filter.counts(counts);
                if counts.total() == 0 || after.is_some_and(|after| mv.as_str() <= after) {
                    continue;
                }
                if page.moves.len() == PAGE_SIZE {
                    page.next = page.moves.last().map(|(mv, _)| mv.clone());
                    break;
                }
                page.moves.push((mv.clone(), counts));
            }
        }
        page
    }
}
