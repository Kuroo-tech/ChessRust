//! Opt-in Chess.com World Explorer adapter (`CONTRACTS/09-universe-study.md §9.4`).
//!
//! All requests are read-only, strictly allowlisted to `https://api.chess.com/pub/player/`,
//! and guarded by a single in-flight permit, 5s timeout, circuit breaker, `429` backoff,
//! and bounded LRU cache. Importing games never modifies official ChessRust ratings.

mod dto;
mod import;
mod resilience;
mod transport;
mod validate;

use std::cell::RefCell;
use std::fmt;

pub use dto::{
    Accuracies, ArchiveGames, ArchiveList, ChessComGame, GameRules, GameSide, GamesPage, ModeStats,
    PlayerProfile, PlayerStats, ProviderSource, PuzzleRushScore, PuzzleRushStats, RatingSnapshot,
    RecordSummary, TacticsBound, TacticsStats, TimeClass,
};
pub use import::{
    BatchImportReport, ImportedChessComGame, SkipReason, SkippedChessComGame, import_chesscom_game,
    import_chesscom_games,
};
pub use resilience::{BreakerState, Clock};
#[cfg(target_arch = "wasm32")]
pub use transport::BrowserTransport;
pub use transport::{HttpResponse, HttpTransport, TransportError};
pub use validate::{ArchiveUrl, Username};

use dto::{decode_archive_games, decode_archives, decode_profile, decode_stats};
use resilience::{BeginDecision, CacheKey, CacheValue, EndpointKind, ExplorerCore};

pub const CHESSCOM_API_PREFIX: &str = "https://api.chess.com/pub/player/";
pub const REQUEST_TIMEOUT_MS: u64 = 5_000;
pub const MAX_IN_FLIGHT: usize = 1;
pub const MAX_USERNAME_LEN: usize = 32;

pub const MAX_PROFILE_BYTES: usize = 64 * 1024;
pub const MAX_STATS_BYTES: usize = 64 * 1024;
pub const MAX_ARCHIVES_BYTES: usize = 256 * 1024;
pub const MAX_ARCHIVE_GAMES_BYTES: usize = 8 * 1024 * 1024;
pub const MAX_ARCHIVE_URLS: usize = 512;
pub const MAX_GAMES_PER_ARCHIVE: usize = 2_048;
pub const MAX_GAME_PGN_BYTES: usize = 256 * 1024;

pub const DEFAULT_PAGE_SIZE: usize = 15;
pub const MAX_PAGE_SIZE: usize = 15;

pub const PROFILE_TTL_MS: u64 = 15 * 60 * 1_000;
pub const STATS_TTL_MS: u64 = 15 * 60 * 1_000;
pub const ARCHIVES_TTL_MS: u64 = 5 * 60 * 1_000;
pub const GAME_LIST_TTL_MS: u64 = 5 * 60 * 1_000;

pub const MAX_CACHE_ENTRIES: usize = 100;
pub const MAX_CACHE_BYTES: usize = 16 * 1024 * 1024;

pub const BREAKER_FAILURE_THRESHOLD: u32 = 3;
pub const BREAKER_OPEN_MS: u64 = 180_000;
pub const BACKOFF_BASE_MS: u64 = 1_000;
pub const BACKOFF_MAX_MS: u64 = 60_000;
pub const MAX_RETRY_AFTER_MS: u64 = 180_000;

/// Envelope attaching source provenance, fetch time, and staleness to provider data.
#[derive(Clone, Debug, PartialEq)]
pub struct Cached<T> {
    pub source: ProviderSource,
    pub fetched_at_ms: u64,
    pub fetched_at_unix_secs: Option<u64>,
    pub stale: bool,
    pub data: T,
}

impl<T> Cached<T> {
    fn map<U>(self, f: impl FnOnce(T) -> U) -> Cached<U> {
        Cached {
            source: self.source,
            fetched_at_ms: self.fetched_at_ms,
            fetched_at_unix_secs: self.fetched_at_unix_secs,
            stale: self.stale,
            data: f(self.data),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProviderError {
    InvalidUsername,
    DisallowedUrl,
    InFlightBusy,
    CircuitOpen { retry_after_ms: u64 },
    RateLimited { retry_after_ms: u64 },
    Timeout,
    NotFound,
    Gone,
    HttpStatus(u16),
    Network,
    InvalidContentType,
    ResponseTooLarge { limit: usize },
    LimitExceeded { kind: &'static str, limit: usize },
    MalformedJson,
    Cancelled,
}

impl fmt::Display for ProviderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidUsername => f.write_str("invalid Chess.com username"),
            Self::DisallowedUrl => f.write_str("URL rejected by Chess.com allowlist"),
            Self::InFlightBusy => f.write_str("another World Explorer request is already running"),
            Self::CircuitOpen { retry_after_ms } => {
                write!(f, "Chess.com circuit breaker open ({retry_after_ms} ms)")
            }
            Self::RateLimited { retry_after_ms } => {
                write!(f, "Chess.com rate limit active ({retry_after_ms} ms)")
            }
            Self::Timeout => f.write_str("Chess.com request timed out"),
            Self::NotFound => f.write_str("Chess.com resource not found"),
            Self::Gone => f.write_str("Chess.com resource is gone"),
            Self::HttpStatus(code) => write!(f, "Chess.com returned HTTP {code}"),
            Self::Network => f.write_str("Chess.com network error"),
            Self::InvalidContentType => f.write_str("Chess.com response was not JSON"),
            Self::ResponseTooLarge { limit } => {
                write!(f, "Chess.com response exceeded {limit} bytes")
            }
            Self::LimitExceeded { kind, limit } => {
                write!(f, "Chess.com {kind} exceeded limit {limit}")
            }
            Self::MalformedJson => f.write_str("Chess.com JSON payload could not be decoded"),
            Self::Cancelled => f.write_str("Chess.com request was cancelled"),
        }
    }
}

impl std::error::Error for ProviderError {}

struct ActivePermit<'a> {
    core: &'a RefCell<ExplorerCore>,
    generation: u64,
    armed: bool,
}

impl<'a> ActivePermit<'a> {
    fn new(core: &'a RefCell<ExplorerCore>, generation: u64) -> Self {
        Self {
            core,
            generation,
            armed: true,
        }
    }

    fn disarm(&mut self) {
        self.armed = false;
    }
}

impl Drop for ActivePermit<'_> {
    fn drop(&mut self) {
        if self.armed
            && let Ok(mut core) = self.core.try_borrow_mut()
        {
            core.abandon_in_flight(self.generation);
        }
    }
}

/// Read-only Chess.com World Explorer client parameterized over transport and clock.
///
/// No `RefCell` borrow is ever held across an `.await`, so overlapping calls safely
/// fail with [`ProviderError::InFlightBusy`] (or serve stale cache) without panicking.
pub struct ChessComClient<T, C> {
    transport: T,
    clock: C,
    core: RefCell<ExplorerCore>,
}

impl<T: HttpTransport, C: Clock> ChessComClient<T, C> {
    pub fn new(transport: T, clock: C) -> Self {
        Self::with_cache_limits(transport, clock, MAX_CACHE_ENTRIES, MAX_CACHE_BYTES)
    }

    pub fn with_cache_limits(
        transport: T,
        clock: C,
        max_cache_entries: usize,
        max_cache_bytes: usize,
    ) -> Self {
        Self {
            transport,
            clock,
            core: RefCell::new(ExplorerCore::new(max_cache_entries, max_cache_bytes)),
        }
    }

    pub fn breaker_state(&self) -> BreakerState {
        self.core.borrow().breaker_state()
    }

    pub fn is_in_flight(&self) -> bool {
        self.core.borrow().is_in_flight()
    }

    pub fn cache_len(&self) -> usize {
        self.core.borrow().cache_len()
    }

    pub fn cache_bytes(&self) -> usize {
        self.core.borrow().cache_bytes()
    }

    /// Mark the active request cancelled while retaining its in-flight permit until the
    /// underlying future finishes or drops, keeping `MAX_IN_FLIGHT = 1` intact on the wire.
    pub fn cancel_active(&self) {
        self.core.borrow_mut().cancel_active();
    }

    pub fn clear_cache(&self) {
        self.core.borrow_mut().clear_cache();
    }

    pub async fn fetch_profile(
        &self,
        username: &str,
    ) -> Result<Cached<PlayerProfile>, ProviderError> {
        let user = Username::parse(username)?;
        let url = user.profile_api_url();
        let cached = self
            .fetch_cached(
                EndpointKind::Profile,
                url,
                MAX_PROFILE_BYTES,
                PROFILE_TTL_MS,
                |bytes| decode_profile(bytes).map(|profile| CacheValue::Profile(Box::new(profile))),
            )
            .await?;
        extract_profile(cached)
    }

    pub async fn fetch_stats(&self, username: &str) -> Result<Cached<PlayerStats>, ProviderError> {
        let user = Username::parse(username)?;
        let url = user.stats_api_url();
        let cached = self
            .fetch_cached(
                EndpointKind::Stats,
                url,
                MAX_STATS_BYTES,
                STATS_TTL_MS,
                |bytes| decode_stats(bytes).map(|stats| CacheValue::Stats(Box::new(stats))),
            )
            .await?;
        extract_stats(cached)
    }

    pub async fn fetch_archives(
        &self,
        username: &str,
    ) -> Result<Cached<ArchiveList>, ProviderError> {
        let user = Username::parse(username)?;
        let url = user.archives_api_url();
        let user_for_decode = user.clone();
        let cached = self
            .fetch_cached(
                EndpointKind::Archives,
                url,
                MAX_ARCHIVES_BYTES,
                ARCHIVES_TTL_MS,
                |bytes| decode_archives(&user_for_decode, bytes).map(CacheValue::Archives),
            )
            .await?;
        extract_archives(cached)
    }

    pub async fn fetch_games(
        &self,
        archive: &ArchiveUrl,
    ) -> Result<Cached<ArchiveGames>, ProviderError> {
        let url = archive.as_str().to_owned();
        let cached = self
            .fetch_cached(
                EndpointKind::Games,
                url,
                MAX_ARCHIVE_GAMES_BYTES,
                GAME_LIST_TTL_MS,
                |bytes| decode_archive_games(bytes).map(CacheValue::Games),
            )
            .await?;
        extract_games(cached)
    }

    /// Fetch a **0-based** page of games ordered **newest first** (`end_time` descending,
    /// ties broken by reverse archive order), reusing the cached monthly archive.
    ///
    /// A `page_size` of `0` defaults to [`DEFAULT_PAGE_SIZE`] (`15`), and values above
    /// [`MAX_PAGE_SIZE`] (`15`) are clamped to `15`.
    pub async fn fetch_games_page(
        &self,
        archive: &ArchiveUrl,
        page: usize,
        page_size: usize,
    ) -> Result<Cached<GamesPage>, ProviderError> {
        let effective_size = if page_size == 0 {
            DEFAULT_PAGE_SIZE
        } else {
            page_size.min(MAX_PAGE_SIZE)
        };
        let cached_archive = self.fetch_games(archive).await?;
        Ok(cached_archive.map(|archive_games| {
            let total_games = archive_games.games.len();
            let mut indexed: Vec<(usize, ChessComGame)> =
                archive_games.games.into_iter().enumerate().collect();
            indexed.sort_by(|(idx_a, a), (idx_b, b)| {
                b.end_time.cmp(&a.end_time).then_with(|| idx_b.cmp(idx_a))
            });
            let start = page.saturating_mul(effective_size);
            let items = if start >= total_games {
                Vec::new()
            } else {
                let end = start.saturating_add(effective_size).min(total_games);
                indexed
                    .into_iter()
                    .skip(start)
                    .take(end - start)
                    .map(|(_, game)| game)
                    .collect()
            };
            let has_next = start.saturating_add(effective_size) < total_games;
            GamesPage {
                items,
                page,
                page_size: effective_size,
                total_games,
                has_next,
            }
        }))
    }

    async fn fetch_cached(
        &self,
        kind: EndpointKind,
        url: String,
        max_bytes: usize,
        ttl_ms: u64,
        decode: impl FnOnce(&[u8]) -> Result<CacheValue, ProviderError>,
    ) -> Result<Cached<CacheValue>, ProviderError> {
        let key = CacheKey {
            kind,
            url: url.clone(),
        };
        let (generation, stale_candidate) = {
            let now_ms = self.clock.now_ms();
            let mut core = self.core.borrow_mut();
            match core.begin_request(&key, now_ms)? {
                BeginDecision::FreshHit(hit) | BeginDecision::StaleFallback(hit) => {
                    return Ok(hit);
                }
                BeginDecision::Fetch {
                    generation,
                    stale_candidate,
                } => (generation, stale_candidate),
            }
        };

        let mut permit = ActivePermit::new(&self.core, generation);
        let outcome = self
            .transport
            .get(&url, max_bytes, REQUEST_TIMEOUT_MS)
            .await;
        permit.disarm();

        let now_ms = self.clock.now_ms();
        let now_unix_secs = self.clock.now_unix_secs();
        let mut core = self.core.borrow_mut();
        match outcome {
            Ok(response) => match response.status {
                200 => {
                    if !is_json_content_type(response.content_type.as_deref()) {
                        return core.finish_non_transient_error(
                            generation,
                            ProviderError::InvalidContentType,
                        );
                    }
                    if response.body.len() > max_bytes {
                        return core.finish_non_transient_error(
                            generation,
                            ProviderError::ResponseTooLarge { limit: max_bytes },
                        );
                    }
                    match decode(&response.body) {
                        Ok(value) => core.finish_success(
                            generation,
                            key,
                            value,
                            ttl_ms,
                            now_ms,
                            now_unix_secs,
                        ),
                        Err(err) => core.finish_non_transient_error(generation, err),
                    }
                }
                404 => core.finish_not_found_or_gone(generation, &key, ProviderError::NotFound),
                410 => core.finish_not_found_or_gone(generation, &key, ProviderError::Gone),
                429 => core.finish_rate_limited(
                    generation,
                    response.retry_after.as_deref(),
                    now_ms,
                    now_unix_secs,
                    stale_candidate,
                ),
                code @ 500..=599 => core.finish_transient_error(
                    generation,
                    ProviderError::HttpStatus(code),
                    now_ms,
                    stale_candidate,
                ),
                code => {
                    core.finish_non_transient_error(generation, ProviderError::HttpStatus(code))
                }
            },
            Err(TransportError::Timeout) => core.finish_transient_error(
                generation,
                ProviderError::Timeout,
                now_ms,
                stale_candidate,
            ),
            Err(TransportError::Network) => core.finish_transient_error(
                generation,
                ProviderError::Network,
                now_ms,
                stale_candidate,
            ),
            Err(TransportError::ResponseTooLarge) => core.finish_non_transient_error(
                generation,
                ProviderError::ResponseTooLarge { limit: max_bytes },
            ),
            Err(TransportError::DisallowedRedirect) => {
                core.finish_non_transient_error(generation, ProviderError::DisallowedUrl)
            }
            Err(TransportError::Cancelled) => {
                core.finish_non_transient_error(generation, ProviderError::Cancelled)
            }
        }
    }
}

fn is_json_content_type(header: Option<&str>) -> bool {
    let Some(raw) = header else {
        return false;
    };
    let media = raw.split(';').next().unwrap_or_default().trim();
    media.eq_ignore_ascii_case("application/json")
}

fn extract_profile(cached: Cached<CacheValue>) -> Result<Cached<PlayerProfile>, ProviderError> {
    match cached.data {
        CacheValue::Profile(profile) => Ok(Cached {
            source: cached.source,
            fetched_at_ms: cached.fetched_at_ms,
            fetched_at_unix_secs: cached.fetched_at_unix_secs,
            stale: cached.stale,
            data: *profile,
        }),
        _ => Err(ProviderError::MalformedJson),
    }
}

fn extract_stats(cached: Cached<CacheValue>) -> Result<Cached<PlayerStats>, ProviderError> {
    match cached.data {
        CacheValue::Stats(stats) => Ok(Cached {
            source: cached.source,
            fetched_at_ms: cached.fetched_at_ms,
            fetched_at_unix_secs: cached.fetched_at_unix_secs,
            stale: cached.stale,
            data: *stats,
        }),
        _ => Err(ProviderError::MalformedJson),
    }
}

fn extract_archives(cached: Cached<CacheValue>) -> Result<Cached<ArchiveList>, ProviderError> {
    match cached.data {
        CacheValue::Archives(archives) => Ok(Cached {
            source: cached.source,
            fetched_at_ms: cached.fetched_at_ms,
            fetched_at_unix_secs: cached.fetched_at_unix_secs,
            stale: cached.stale,
            data: archives,
        }),
        _ => Err(ProviderError::MalformedJson),
    }
}

fn extract_games(cached: Cached<CacheValue>) -> Result<Cached<ArchiveGames>, ProviderError> {
    match cached.data {
        CacheValue::Games(games) => Ok(Cached {
            source: cached.source,
            fetched_at_ms: cached.fetched_at_ms,
            fetched_at_unix_secs: cached.fetched_at_unix_secs,
            stale: cached.stale,
            data: games,
        }),
        _ => Err(ProviderError::MalformedJson),
    }
}
