//! Immutable, untimed self-play history, separate from personal and official games.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::{
    Action, BotId, ChessGame, Color, GameCommand, GameMetadata, GameRecordDto, GameResult,
    GameStatus, MonotonicMs, MoveProvenance, Outcome, Participant, ParticipantKind, Position,
    RecordSource, RecordedGame, TerminationReason, Variant, analysis_game,
    universe::{BotProfile, HeadToHead, PracticeOpponent},
};

pub const PAGE_SIZE: usize = 20;
pub const LABEL: &str = "Simulated AI game";
const FORMAT: u16 = 1;
const MAX_PACK: usize = 1024 * 1024;
const MAX_ENTRIES: usize = 256;
const MAX_GAME: usize = 64 * 1024;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CorpusError;

impl std::fmt::Display for CorpusError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("invalid or unavailable simulated history")
    }
}

impl std::error::Error for CorpusError {}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CorpusBuild {
    pub source_sha256: String,
    pub rustc: String,
    pub generator: String,
    pub seed: u64,
    pub nodes_per_ply: u64,
    pub max_plies: usize,
    pub attempts_per_pair: u8,
    pub attempt_timeout_ms: u64,
    pub run_timeout_ms: u64,
}

impl CorpusBuild {
    fn valid(&self) -> bool {
        crate::record::is_hex(&self.source_sha256, 64)
            && !self.rustc.is_empty()
            && self.rustc.len() <= 256
            && !self.generator.is_empty()
            && self.generator.len() <= 80
            && self.nodes_per_ply > 0
            && (1..=1024).contains(&self.max_plies)
            && self.attempts_per_pair > 0
            && self.attempt_timeout_ms > 0
            && self.run_timeout_ms >= self.attempt_timeout_ms
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GameSummary {
    pub id: String,
    pub sequence: u32,
    pub attempt: u8,
    /// White, then Black.
    pub bots: [BotId; 2],
    pub variant: Variant,
    pub outcome: Outcome,
    pub plies: usize,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    summary: GameSummary,
    bytes: usize,
    sha256: [u8; 32],
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    format: u16,
    version: u16,
    source: String,
    license: String,
    build: CorpusBuild,
    pack_sha256: [u8; 32],
    games: Vec<Entry>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Payload {
    bots: [PracticeOpponent; 2],
    transcript: GameRecordDto,
    claim_move: Option<String>,
    pgn: String,
}

#[derive(Clone, Debug)]
pub struct CorpusGame {
    record: RecordedGame,
    payload: Payload,
}

impl CorpusGame {
    /// Convert a finished harness game into a portable, replay-checked sample.
    pub fn from_game(
        game: &ChessGame,
        bots: [PracticeOpponent; 2],
        claim_move: Option<String>,
    ) -> Result<Self, CorpusError> {
        let record = RecordedGame::from_finalized(
            &game.finalized_record().ok_or(CorpusError)?,
            RecordSource::Local,
            GameMetadata {
                participants: Some(bots.each_ref().map(|bot| Participant {
                    kind: ParticipantKind::Bot,
                    label: Some(bot.handle().to_owned()),
                })),
                ..GameMetadata::default()
            },
        )
        .map_err(|_| CorpusError)?;
        let mut transcript = record.dto().clone();
        transcript.tags.push(crate::PgnTag {
            name: "Event".into(),
            value: LABEL.into(),
        });
        let record = RecordedGame::from_dto(transcript.clone()).map_err(|_| CorpusError)?;
        let pgn = record.export_canonical_pgn().map_err(|_| CorpusError)?;
        Self::validate_with_record(
            Payload {
                bots,
                transcript,
                claim_move,
                pgn,
            },
            record,
        )
    }

    pub fn record(&self) -> &RecordedGame {
        &self.record
    }
    pub fn opponents(&self) -> &[PracticeOpponent; 2] {
        &self.payload.bots
    }

    pub fn pgn(&self) -> &str {
        &self.payload.pgn
    }

    fn validate(payload: Payload) -> Result<Self, CorpusError> {
        let record = RecordedGame::from_dto(payload.transcript.clone()).map_err(|_| CorpusError)?;
        Self::validate_with_record(payload, record)
    }

    fn validate_with_record(payload: Payload, record: RecordedGame) -> Result<Self, CorpusError> {
        let dto = &payload.transcript;
        let bots = &payload.bots;
        if dto.moves.is_empty()
            || dto.moves.len() > 1024
            || payload.pgn.len() > MAX_GAME
            || dto.time_control.is_some()
            || dto.source != RecordSource::Local
            || dto.metadata.started_at_ms.is_some()
            || dto.metadata.finished_at_ms.is_some()
            || dto.tags.len() != 1
            || dto.tags[0].name != "Event"
            || dto.tags[0].value != LABEL
            || dto
                .moves
                .iter()
                .any(|m| m.provenance != MoveProvenance::Bot)
            || bots[0].id() == bots[1].id()
            || dto.metadata.participants.as_ref().is_none_or(|sides| {
                sides.iter().zip(bots).any(|(side, bot)| {
                    side.kind != ParticipantKind::Bot || side.label.as_deref() != Some(bot.handle())
                })
            })
        {
            return Err(CorpusError);
        }
        if !bots
            .iter()
            .all(|bot| bot.valid_corpus_snapshot(record.id()))
            || match dto.variant {
                Variant::Standard => *record.initial_position() != Position::default(),
                Variant::Chess960 => dto.indexed_start.is_none(),
            }
        {
            return Err(CorpusError);
        }

        // RecordedGame validates board finishes. Claims need the exact reducer
        // action (including a proposed move which was never played).
        let revision = dto.moves.len() as u64;
        match dto.outcome.reason {
            TerminationReason::Claimed(claim) => {
                let mut game = analysis_game(record.id(), record.initial_position())
                    .map_err(|_| CorpusError)?;
                for entry in &dto.moves {
                    let mv = game
                        .position()
                        .parse_uci(&entry.uci)
                        .map_err(|_| CorpusError)?;
                    apply(
                        &mut game,
                        Action::Play {
                            mv,
                            provenance: MoveProvenance::Bot,
                        },
                    )?;
                }
                let proposed = payload
                    .claim_move
                    .as_ref()
                    .map(|uci| game.position().parse_uci(uci).map_err(|_| CorpusError))
                    .transpose()?;
                apply(&mut game, Action::ClaimDraw { claim, proposed })?;
                if game.status() != GameStatus::Finished(dto.outcome)
                    || dto.revision != game.revision().0
                {
                    return Err(CorpusError);
                }
            }
            TerminationReason::Checkmate
            | TerminationReason::Stalemate
            | TerminationReason::DeadPosition
            | TerminationReason::FivefoldRepetition
            | TerminationReason::SeventyFiveMove
                if dto.revision == revision && payload.claim_move.is_none() => {}
            _ => return Err(CorpusError),
        }
        if record.export_canonical_pgn().map_err(|_| CorpusError)? != payload.pgn {
            return Err(CorpusError);
        }
        Ok(Self { record, payload })
    }
}

fn apply(game: &mut ChessGame, action: Action) -> Result<(), CorpusError> {
    game.apply(GameCommand {
        game_id: game.id(),
        expected_revision: game.revision(),
        now: MonotonicMs(0),
        action,
    })
    .map(|_| ())
    .map_err(|_| CorpusError)
}

fn digest(bytes: &[u8]) -> [u8; 32] {
    Sha256::digest(bytes).into()
}

/// Validate the small manifest once when the reader is first opened. Game
/// records and PGNs are decoded only when explicitly selected.
#[derive(Debug)]
pub struct Corpus<'a> {
    manifest: Manifest,
    pack: &'a [u8],
    entries: Vec<usize>,
    participants: BTreeMap<BotId, Vec<usize>>,
    manifest_hash: [u8; 32],
}

impl<'a> Corpus<'a> {
    pub fn load(index: &[u8], pack: &'a [u8]) -> Result<Self, CorpusError> {
        if index.len() > MAX_PACK {
            return Err(CorpusError);
        }
        Self::load_with_hash(index, pack, digest(index))
    }

    fn load_with_hash(
        index: &[u8],
        pack: &'a [u8],
        manifest_hash: [u8; 32],
    ) -> Result<Self, CorpusError> {
        if pack.len() > MAX_PACK {
            return Err(CorpusError);
        }
        let manifest: Manifest = serde_json::from_slice(index).map_err(|_| CorpusError)?;
        if manifest.format != FORMAT
            || manifest.version == 0
            || manifest.source != LABEL
            || manifest.license != "CC0-1.0"
            || !manifest.build.valid()
            || !(24..=MAX_ENTRIES).contains(&manifest.games.len())
            || digest(pack) != manifest.pack_sha256
        {
            return Err(CorpusError);
        }
        let mut entries = Vec::with_capacity(manifest.games.len());
        let mut ids = BTreeSet::new();
        let mut participants = BTreeMap::<_, Vec<_>>::new();
        let mut end = 0_usize;
        for (i, entry) in manifest.games.iter().enumerate() {
            let g = &entry.summary;
            if g.sequence as usize != i + 1
                || !crate::record::is_hex(&g.id, 32)
                || !ids.insert(&g.id)
                || g.bots[0] == g.bots[1]
                || g.bots.iter().any(|id| BotProfile::by_id(*id).is_none())
                || g.attempt >= manifest.build.attempts_per_pair
                || !(1..=manifest.build.max_plies).contains(&g.plies)
                || g.outcome.result == GameResult::Unfinished
                || !(1..=MAX_GAME).contains(&entry.bytes)
            {
                return Err(CorpusError);
            }
            for bot in g.bots {
                participants.entry(bot).or_default().push(i);
            }
            entries.push(end);
            end = end.checked_add(entry.bytes).ok_or(CorpusError)?;
        }
        if end != pack.len() {
            return Err(CorpusError);
        }
        Ok(Self {
            manifest,
            pack,
            entries,
            participants,
            manifest_hash,
        })
    }

    pub fn load_verified(
        index: &[u8],
        pack: &'a [u8],
        manifest_sha256: &str,
    ) -> Result<Self, CorpusError> {
        if index.len() > MAX_PACK {
            return Err(CorpusError);
        }
        let hash = Sha256::digest(index);
        if format!("{hash:x}") != manifest_sha256.trim_end() {
            return Err(CorpusError);
        }
        Self::load_with_hash(index, pack, hash.into())
    }

    pub fn version(&self) -> u16 {
        self.manifest.version
    }

    pub fn page(
        &self,
        bot: Option<BotId>,
        variant: Option<Variant>,
        page: usize,
    ) -> Vec<&GameSummary> {
        self.filtered(bot, variant)
            .skip(page.saturating_mul(PAGE_SIZE))
            .take(PAGE_SIZE)
            .collect()
    }

    pub fn count(&self, bot: Option<BotId>, variant: Option<Variant>) -> usize {
        self.filtered(bot, variant).count()
    }

    pub fn totals(&self, bot: BotId, variant: Option<Variant>) -> HeadToHead {
        let mut totals = HeadToHead::default();
        for game in self.filtered(Some(bot), variant) {
            match game.outcome.result {
                GameResult::Draw => totals.draws += 1,
                GameResult::Win(side) if game.bots[side as usize] == bot => totals.wins += 1,
                GameResult::Win(_) => totals.losses += 1,
                GameResult::Unfinished => {}
            }
        }
        totals
    }

    fn filtered(
        &self,
        bot: Option<BotId>,
        variant: Option<Variant>,
    ) -> impl Iterator<Item = &GameSummary> {
        let matches = bot.map(|id| {
            self.participants
                .get(&id)
                .map(Vec::as_slice)
                .unwrap_or_default()
        });
        let count = matches.map_or(self.manifest.games.len(), |list| list.len());
        (0..count)
            .rev()
            .map(move |i| &self.manifest.games[matches.map_or(i, |list| list[i])].summary)
            .filter(move |g| variant.is_none_or(|v| v == g.variant))
    }

    pub fn game(&self, id: &str) -> Result<CorpusGame, CorpusError> {
        self.game_entry(id).map(|(_, game)| game)
    }

    fn game_entry(&self, id: &str) -> Result<(&Entry, CorpusGame), CorpusError> {
        let i = self
            .manifest
            .games
            .iter()
            .position(|e| e.summary.id == id)
            .ok_or(CorpusError)?;
        let e = &self.manifest.games[i];
        let start = self.entries[i];
        let bytes = &self.pack[start..start + e.bytes];
        if digest(bytes) != e.sha256 {
            return Err(CorpusError);
        }
        let game = CorpusGame::validate(serde_json::from_slice(bytes).map_err(|_| CorpusError)?)?;
        let dto = game.record().dto();
        if dto.id != e.summary.id
            || dto.variant != e.summary.variant
            || dto.outcome != e.summary.outcome
            || dto.moves.len() != e.summary.plies
            || game.payload.bots.each_ref().map(|bot| bot.id()) != e.summary.bots
        {
            return Err(CorpusError);
        }
        Ok((e, game))
    }

    /// Persist these bytes alongside a study's tree to resolve the original
    /// game even if a later app bundle replaces or removes that corpus version.
    pub fn pin_study_source(&self, id: &str) -> Result<Vec<u8>, CorpusError> {
        let (entry, game) = self.game_entry(id)?;
        let snapshot = StudySource {
            format: FORMAT,
            version: self.version(),
            manifest_hash: self.manifest_hash,
            record_hash: game.record.hash(),
            build: self.manifest.build.clone(),
            sequence: entry.summary.sequence,
            attempt: entry.summary.attempt,
            payload: game.payload,
        };
        serde_json::to_vec(&snapshot).map_err(|_| CorpusError)
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct StudySource {
    format: u16,
    version: u16,
    manifest_hash: [u8; 32],
    record_hash: [u8; 32],
    build: CorpusBuild,
    sequence: u32,
    attempt: u8,
    payload: Payload,
}

pub fn restore_study_source(bytes: &[u8]) -> Result<CorpusGame, CorpusError> {
    if bytes.len() > MAX_GAME + 1024 {
        return Err(CorpusError);
    }
    let snapshot: StudySource = serde_json::from_slice(bytes).map_err(|_| CorpusError)?;
    if snapshot.format != FORMAT
        || snapshot.version == 0
        || !snapshot.build.valid()
        || snapshot.sequence == 0
        || snapshot.attempt >= snapshot.build.attempts_per_pair
    {
        return Err(CorpusError);
    }
    let game = CorpusGame::validate(snapshot.payload)?;
    if game.record.hash() != snapshot.record_hash {
        return Err(CorpusError);
    }
    Ok(game)
}

/// Encode a release asset from replay-validated games in generation order.
pub fn encode_corpus(
    version: u16,
    build: CorpusBuild,
    games: &[(CorpusGame, u8)],
) -> Result<(Vec<u8>, Vec<u8>), CorpusError> {
    let mut pack = Vec::new();
    let mut entries = Vec::new();
    for (i, (game, attempt)) in games.iter().enumerate() {
        let dto = game.record().dto();
        let mut data = serde_json::to_vec(&game.payload).map_err(|_| CorpusError)?;
        data.push(b'\n');
        entries.push(Entry {
            summary: GameSummary {
                id: dto.id.clone(),
                sequence: (i + 1) as u32,
                attempt: *attempt,
                bots: game.payload.bots.each_ref().map(|bot| bot.id()),
                variant: dto.variant,
                outcome: dto.outcome,
                plies: dto.moves.len(),
            },
            sha256: digest(&data),
            bytes: data.len(),
        });
        pack.extend_from_slice(&data);
    }
    let manifest = Manifest {
        format: FORMAT,
        version,
        source: LABEL.into(),
        license: "CC0-1.0".into(),
        build,
        pack_sha256: digest(&pack),
        games: entries,
    };
    let index = serde_json::to_vec_pretty(&manifest).map_err(|_| CorpusError)?;
    Corpus::load(&index, &pack)?;
    Ok((index, pack))
}

pub fn result_label(result: GameResult) -> &'static str {
    match result {
        GameResult::Win(Color::White) => "1–0",
        GameResult::Win(Color::Black) => "0–1",
        GameResult::Draw => "½–½",
        GameResult::Unfinished => "Unfinished",
    }
}
