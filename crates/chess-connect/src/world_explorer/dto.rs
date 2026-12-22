//! Fault-tolerant DTO decoding for Chess.com Published-Data API responses.
//!
//! Raw serde structs deliberately omit `deny_unknown_fields` so newly added API fields
//! do not break decoding, while omitting tracking/media fields (`avatar`, `twitch_url`,
//! `streaming_platforms`) so they are never deserialized, stored, or surfaced.

use std::mem::size_of;

use serde::Deserialize;

use super::validate::{
    ArchiveUrl, CHESSCOM_GAME_PREFIX, CHESSCOM_MEMBER_PREFIX, CHESSCOM_OPENINGS_PREFIX, Username,
    extract_country_code, validate_chesscom_web_url,
};
use super::{
    MAX_ARCHIVE_GAMES_BYTES, MAX_ARCHIVE_URLS, MAX_ARCHIVES_BYTES, MAX_GAMES_PER_ARCHIVE,
    MAX_PROFILE_BYTES, MAX_STATS_BYTES, ProviderError,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProviderSource {
    ChessCom,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlayerProfile {
    pub username: String,
    pub player_id: u64,
    pub profile_url: Option<String>,
    pub name: Option<String>,
    pub title: Option<String>,
    pub followers: u64,
    pub status: String,
    pub joined: u64,
    /// Informational timestamp only; never derive live online presence from this field.
    pub last_online: u64,
    pub league: Option<String>,
    pub country_code: Option<String>,
    pub location: Option<String>,
    pub is_streamer: bool,
    pub verified: Option<bool>,
}

impl PlayerProfile {
    pub(crate) fn approx_bytes(&self) -> usize {
        size_of::<Self>()
            .saturating_add(self.username.len())
            .saturating_add(opt_str_len(&self.profile_url))
            .saturating_add(opt_str_len(&self.name))
            .saturating_add(opt_str_len(&self.title))
            .saturating_add(self.status.len())
            .saturating_add(opt_str_len(&self.league))
            .saturating_add(opt_str_len(&self.country_code))
            .saturating_add(opt_str_len(&self.location))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct PlayerStats {
    pub chess_daily: Option<ModeStats>,
    pub chess960_daily: Option<ModeStats>,
    pub chess_rapid: Option<ModeStats>,
    pub chess_bullet: Option<ModeStats>,
    pub chess_blitz: Option<ModeStats>,
    pub fide: Option<u32>,
    pub tactics: Option<TacticsStats>,
    pub puzzle_rush: Option<PuzzleRushStats>,
}

impl PlayerStats {
    pub(crate) fn approx_bytes(&self) -> usize {
        size_of::<Self>()
            .saturating_add(mode_stats_bytes(&self.chess_daily))
            .saturating_add(mode_stats_bytes(&self.chess960_daily))
            .saturating_add(mode_stats_bytes(&self.chess_rapid))
            .saturating_add(mode_stats_bytes(&self.chess_bullet))
            .saturating_add(mode_stats_bytes(&self.chess_blitz))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ModeStats {
    pub last: Option<RatingSnapshot>,
    pub best: Option<RatingSnapshot>,
    pub record: Option<RecordSummary>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RatingSnapshot {
    pub rating: u32,
    pub date: u64,
    pub rd: Option<u32>,
    pub game_url: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct RecordSummary {
    pub win: u64,
    pub loss: u64,
    pub draw: u64,
    pub time_per_move: Option<u64>,
    pub timeout_percent: Option<f64>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct TacticsStats {
    pub highest: Option<TacticsBound>,
    pub lowest: Option<TacticsBound>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct TacticsBound {
    pub rating: u32,
    pub date: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct PuzzleRushStats {
    pub best: Option<PuzzleRushScore>,
    pub daily: Option<PuzzleRushScore>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct PuzzleRushScore {
    pub total_attempts: u64,
    pub score: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArchiveList {
    pub archives: Vec<ArchiveUrl>,
}

impl ArchiveList {
    pub(crate) fn approx_bytes(&self) -> usize {
        self.archives.iter().fold(size_of::<Self>(), |acc, item| {
            acc.saturating_add(size_of::<ArchiveUrl>())
                .saturating_add(item.as_str().len())
                .saturating_add(item.username().as_str().len())
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ArchiveGames {
    pub games: Vec<ChessComGame>,
}

impl ArchiveGames {
    pub(crate) fn approx_bytes(&self) -> usize {
        self.games.iter().fold(size_of::<Self>(), |acc, game| {
            acc.saturating_add(size_of::<ChessComGame>())
                .saturating_add(opt_str_len(&game.url))
                .saturating_add(opt_str_len(&game.uuid))
                .saturating_add(game.time_control.len())
                .saturating_add(time_class_len(&game.time_class))
                .saturating_add(game_rules_len(&game.rules))
                .saturating_add(opt_str_len(&game.pgn))
                .saturating_add(game_side_bytes(&game.white))
                .saturating_add(game_side_bytes(&game.black))
                .saturating_add(opt_str_len(&game.eco))
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct GamesPage {
    pub items: Vec<ChessComGame>,
    /// Zero-based page index.
    pub page: usize,
    pub page_size: usize,
    pub total_games: usize,
    pub has_next: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ChessComGame {
    pub url: Option<String>,
    pub uuid: Option<String>,
    pub time_control: String,
    pub time_class: TimeClass,
    pub rules: GameRules,
    pub rated: bool,
    pub start_time: Option<u64>,
    pub end_time: u64,
    pub pgn: Option<String>,
    pub white: GameSide,
    pub black: GameSide,
    pub accuracies: Option<Accuracies>,
    pub eco: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct GameSide {
    pub username: String,
    pub rating: u32,
    pub result: String,
    pub uuid: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
pub struct Accuracies {
    pub white: f64,
    pub black: f64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TimeClass {
    Bullet,
    Blitz,
    Rapid,
    Daily,
    Other(String),
}

impl TimeClass {
    fn from_raw(raw: String) -> Self {
        match raw.as_str() {
            "bullet" => Self::Bullet,
            "blitz" => Self::Blitz,
            "rapid" => Self::Rapid,
            "daily" => Self::Daily,
            _ => Self::Other(raw),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GameRules {
    Chess,
    Chess960,
    Unsupported(String),
}

impl GameRules {
    fn from_raw(raw: String) -> Self {
        match raw.as_str() {
            "chess" => Self::Chess,
            "chess960" => Self::Chess960,
            _ => Self::Unsupported(raw),
        }
    }
}

// Raw deserialization structs intentionally omit avatar and streaming fields.
#[derive(Deserialize)]
struct RawPlayerProfile {
    username: String,
    player_id: u64,
    url: Option<String>,
    name: Option<String>,
    title: Option<String>,
    followers: u64,
    status: String,
    joined: u64,
    last_online: u64,
    league: Option<String>,
    country: Option<String>,
    location: Option<String>,
    is_streamer: bool,
    verified: Option<bool>,
}

#[derive(Deserialize)]
struct RawPlayerStats {
    chess_daily: Option<RawModeStats>,
    chess960_daily: Option<RawModeStats>,
    chess_rapid: Option<RawModeStats>,
    chess_bullet: Option<RawModeStats>,
    chess_blitz: Option<RawModeStats>,
    fide: Option<u32>,
    tactics: Option<TacticsStats>,
    puzzle_rush: Option<PuzzleRushStats>,
}

#[derive(Deserialize)]
struct RawModeStats {
    last: Option<RawRatingSnapshot>,
    best: Option<RawRatingSnapshot>,
    record: Option<RecordSummary>,
}

#[derive(Deserialize)]
struct RawRatingSnapshot {
    rating: u32,
    date: u64,
    rd: Option<u32>,
    game: Option<String>,
}

#[derive(Deserialize)]
struct RawArchives {
    archives: Vec<String>,
}

#[derive(Deserialize)]
struct RawArchiveGames {
    games: Vec<RawChessComGame>,
}

#[derive(Deserialize)]
struct RawChessComGame {
    url: Option<String>,
    uuid: Option<String>,
    time_control: String,
    time_class: String,
    rules: String,
    rated: bool,
    start_time: Option<u64>,
    end_time: u64,
    pgn: Option<String>,
    white: GameSide,
    black: GameSide,
    accuracies: Option<Accuracies>,
    eco: Option<String>,
}

pub(crate) fn decode_profile(bytes: &[u8]) -> Result<PlayerProfile, ProviderError> {
    check_size(bytes, MAX_PROFILE_BYTES)?;
    let raw: RawPlayerProfile =
        serde_json::from_slice(bytes).map_err(|_| ProviderError::MalformedJson)?;
    Ok(PlayerProfile {
        username: raw.username,
        player_id: raw.player_id,
        profile_url: raw
            .url
            .as_deref()
            .and_then(|u| validate_chesscom_web_url(u, CHESSCOM_MEMBER_PREFIX)),
        name: raw.name,
        title: raw.title,
        followers: raw.followers,
        status: raw.status,
        joined: raw.joined,
        last_online: raw.last_online,
        league: raw.league,
        country_code: raw.country.as_deref().and_then(extract_country_code),
        location: raw.location,
        is_streamer: raw.is_streamer,
        verified: raw.verified,
    })
}

pub(crate) fn decode_stats(bytes: &[u8]) -> Result<PlayerStats, ProviderError> {
    check_size(bytes, MAX_STATS_BYTES)?;
    let raw: RawPlayerStats =
        serde_json::from_slice(bytes).map_err(|_| ProviderError::MalformedJson)?;
    Ok(PlayerStats {
        chess_daily: raw.chess_daily.map(convert_mode_stats),
        chess960_daily: raw.chess960_daily.map(convert_mode_stats),
        chess_rapid: raw.chess_rapid.map(convert_mode_stats),
        chess_bullet: raw.chess_bullet.map(convert_mode_stats),
        chess_blitz: raw.chess_blitz.map(convert_mode_stats),
        fide: raw.fide,
        tactics: raw.tactics,
        puzzle_rush: raw.puzzle_rush,
    })
}

pub(crate) fn decode_archives(user: &Username, bytes: &[u8]) -> Result<ArchiveList, ProviderError> {
    check_size(bytes, MAX_ARCHIVES_BYTES)?;
    let raw: RawArchives =
        serde_json::from_slice(bytes).map_err(|_| ProviderError::MalformedJson)?;
    if raw.archives.len() > MAX_ARCHIVE_URLS {
        return Err(ProviderError::LimitExceeded {
            kind: "archives",
            limit: MAX_ARCHIVE_URLS,
        });
    }
    let mut archives = Vec::with_capacity(raw.archives.len());
    for entry in raw.archives {
        archives.push(ArchiveUrl::parse_for(user, &entry)?);
    }
    Ok(ArchiveList { archives })
}

pub(crate) fn decode_archive_games(bytes: &[u8]) -> Result<ArchiveGames, ProviderError> {
    check_size(bytes, MAX_ARCHIVE_GAMES_BYTES)?;
    let raw: RawArchiveGames =
        serde_json::from_slice(bytes).map_err(|_| ProviderError::MalformedJson)?;
    if raw.games.len() > MAX_GAMES_PER_ARCHIVE {
        return Err(ProviderError::LimitExceeded {
            kind: "games",
            limit: MAX_GAMES_PER_ARCHIVE,
        });
    }
    let games = raw
        .games
        .into_iter()
        .map(|g| ChessComGame {
            url: g
                .url
                .as_deref()
                .and_then(|u| validate_chesscom_web_url(u, CHESSCOM_GAME_PREFIX)),
            uuid: g.uuid,
            time_control: g.time_control,
            time_class: TimeClass::from_raw(g.time_class),
            rules: GameRules::from_raw(g.rules),
            rated: g.rated,
            start_time: g.start_time,
            end_time: g.end_time,
            pgn: g.pgn,
            white: g.white,
            black: g.black,
            accuracies: g.accuracies,
            eco: g
                .eco
                .as_deref()
                .and_then(|u| validate_chesscom_web_url(u, CHESSCOM_OPENINGS_PREFIX)),
        })
        .collect();
    Ok(ArchiveGames { games })
}

fn convert_mode_stats(raw: RawModeStats) -> ModeStats {
    ModeStats {
        last: raw.last.map(convert_snapshot),
        best: raw.best.map(convert_snapshot),
        record: raw.record,
    }
}

fn convert_snapshot(raw: RawRatingSnapshot) -> RatingSnapshot {
    RatingSnapshot {
        rating: raw.rating,
        date: raw.date,
        rd: raw.rd,
        game_url: raw
            .game
            .as_deref()
            .and_then(|u| validate_chesscom_web_url(u, CHESSCOM_GAME_PREFIX)),
    }
}

fn check_size(bytes: &[u8], limit: usize) -> Result<(), ProviderError> {
    if bytes.len() > limit {
        Err(ProviderError::ResponseTooLarge { limit })
    } else {
        Ok(())
    }
}

fn opt_str_len(value: &Option<String>) -> usize {
    value.as_ref().map_or(0, String::len)
}

fn mode_stats_bytes(stats: &Option<ModeStats>) -> usize {
    let Some(stats) = stats else {
        return 0;
    };
    let snap = |s: &Option<RatingSnapshot>| {
        s.as_ref().map_or(0, |r| {
            size_of::<RatingSnapshot>().saturating_add(opt_str_len(&r.game_url))
        })
    };
    size_of::<ModeStats>()
        .saturating_add(snap(&stats.last))
        .saturating_add(snap(&stats.best))
}

fn time_class_len(class: &TimeClass) -> usize {
    match class {
        TimeClass::Other(s) => s.len(),
        _ => 0,
    }
}

fn game_rules_len(rules: &GameRules) -> usize {
    match rules {
        GameRules::Unsupported(s) => s.len(),
        _ => 0,
    }
}

fn game_side_bytes(side: &GameSide) -> usize {
    side.username
        .len()
        .saturating_add(side.result.len())
        .saturating_add(opt_str_len(&side.uuid))
}
