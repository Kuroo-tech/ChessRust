//! Synchronous resilience state machine: in-flight guard, circuit breaker, 429 backoff, and LRU cache.

use std::collections::BTreeMap;

use chess_core::MonotonicMs;

use super::dto::{ArchiveGames, ArchiveList, PlayerProfile, PlayerStats, ProviderSource};
use super::{
    BACKOFF_BASE_MS, BACKOFF_MAX_MS, BREAKER_FAILURE_THRESHOLD, BREAKER_OPEN_MS, Cached,
    MAX_RETRY_AFTER_MS, ProviderError,
};

/// Monotonic and optional wall-clock time source injected for deterministic testing.
pub trait Clock {
    fn now_ms(&self) -> MonotonicMs;
    fn now_unix_secs(&self) -> Option<u64>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BreakerState {
    Closed { failures: u32 },
    Open { until_ms: u64 },
    HalfOpen,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BreakerInternal {
    Closed { failures: u32 },
    Open { until_ms: u64 },
    HalfOpen { probe_in_flight: bool },
}

impl BreakerInternal {
    fn public_state(self) -> BreakerState {
        match self {
            Self::Closed { failures } => BreakerState::Closed { failures },
            Self::Open { until_ms } => BreakerState::Open { until_ms },
            Self::HalfOpen { .. } => BreakerState::HalfOpen,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum EndpointKind {
    Profile,
    Stats,
    Archives,
    Games,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct CacheKey {
    pub(crate) kind: EndpointKind,
    pub(crate) url: String,
}

#[derive(Clone, Debug)]
pub(crate) enum CacheValue {
    Profile(Box<PlayerProfile>),
    Stats(Box<PlayerStats>),
    Archives(ArchiveList),
    Games(ArchiveGames),
}

impl CacheValue {
    pub(crate) fn approx_bytes(&self) -> usize {
        match self {
            Self::Profile(v) => v.approx_bytes(),
            Self::Stats(v) => v.approx_bytes(),
            Self::Archives(v) => v.approx_bytes(),
            Self::Games(v) => v.approx_bytes(),
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct CacheEntry {
    pub(crate) value: CacheValue,
    pub(crate) fetched_at_ms: u64,
    pub(crate) fetched_at_unix_secs: Option<u64>,
    pub(crate) ttl_ms: u64,
    approx_bytes: usize,
    last_access_seq: u64,
}

impl CacheEntry {
    pub(crate) fn to_cached(&self, stale: bool) -> Cached<CacheValue> {
        Cached {
            source: ProviderSource::ChessCom,
            fetched_at_ms: self.fetched_at_ms,
            fetched_at_unix_secs: self.fetched_at_unix_secs,
            stale,
            data: self.value.clone(),
        }
    }
}

pub(crate) struct LruCache {
    entries: BTreeMap<CacheKey, CacheEntry>,
    max_entries: usize,
    max_bytes: usize,
    total_bytes: usize,
    access_seq: u64,
}

impl LruCache {
    pub(crate) fn new(max_entries: usize, max_bytes: usize) -> Self {
        Self {
            entries: BTreeMap::new(),
            max_entries,
            max_bytes,
            total_bytes: 0,
            access_seq: 0,
        }
    }

    pub(crate) fn len(&self) -> usize {
        self.entries.len()
    }

    pub(crate) fn total_bytes(&self) -> usize {
        self.total_bytes
    }

    pub(crate) fn clear(&mut self) {
        self.entries.clear();
        self.total_bytes = 0;
    }

    pub(crate) fn remove(&mut self, key: &CacheKey) {
        if let Some(removed) = self.entries.remove(key) {
            self.total_bytes = self.total_bytes.saturating_sub(removed.approx_bytes);
        }
    }

    fn get_touch(&mut self, key: &CacheKey) -> Option<CacheEntry> {
        self.access_seq = self.access_seq.wrapping_add(1);
        let seq = self.access_seq;
        let entry = self.entries.get_mut(key)?;
        entry.last_access_seq = seq;
        Some(entry.clone())
    }

    fn insert(
        &mut self,
        key: CacheKey,
        value: CacheValue,
        fetched_at_ms: u64,
        fetched_at_unix_secs: Option<u64>,
        ttl_ms: u64,
    ) {
        let entry_bytes = value.approx_bytes();
        // Skip entries that individually exceed the budget so existing cache entries survive.
        if self.max_entries == 0 || entry_bytes > self.max_bytes {
            return;
        }
        if let Some(existing) = self.entries.remove(&key) {
            self.total_bytes = self.total_bytes.saturating_sub(existing.approx_bytes);
        }
        self.access_seq = self.access_seq.wrapping_add(1);
        let entry = CacheEntry {
            value,
            fetched_at_ms,
            fetched_at_unix_secs,
            ttl_ms,
            approx_bytes: entry_bytes,
            last_access_seq: self.access_seq,
        };
        self.entries.insert(key, entry);
        self.total_bytes = self.total_bytes.saturating_add(entry_bytes);
        while self.entries.len() > self.max_entries || self.total_bytes > self.max_bytes {
            let lru_key = self
                .entries
                .iter()
                .min_by_key(|(_, entry)| entry.last_access_seq)
                .map(|(k, _)| k.clone());
            let Some(victim) = lru_key else {
                break;
            };
            self.remove(&victim);
        }
    }
}

struct InFlightState {
    generation: u64,
    was_half_open_probe: bool,
    cancelled: bool,
}

pub(crate) enum BeginDecision {
    FreshHit(Cached<CacheValue>),
    StaleFallback(Cached<CacheValue>),
    Fetch {
        generation: u64,
        stale_candidate: Option<Cached<CacheValue>>,
    },
}

pub(crate) struct ExplorerCore {
    in_flight: Option<InFlightState>,
    next_generation: u64,
    breaker: BreakerInternal,
    rate_limited_until_ms: Option<u64>,
    backoff_streak: u32,
    cache: LruCache,
}

impl ExplorerCore {
    pub(crate) fn new(max_cache_entries: usize, max_cache_bytes: usize) -> Self {
        Self {
            in_flight: None,
            next_generation: 1,
            breaker: BreakerInternal::Closed { failures: 0 },
            rate_limited_until_ms: None,
            backoff_streak: 0,
            cache: LruCache::new(max_cache_entries, max_cache_bytes),
        }
    }

    pub(crate) fn breaker_state(&self) -> BreakerState {
        self.breaker.public_state()
    }

    pub(crate) fn is_in_flight(&self) -> bool {
        self.in_flight.is_some()
    }

    pub(crate) fn cache_len(&self) -> usize {
        self.cache.len()
    }

    pub(crate) fn cache_bytes(&self) -> usize {
        self.cache.total_bytes()
    }

    pub(crate) fn clear_cache(&mut self) {
        self.cache.clear();
    }

    /// Marks the active request cancelled while keeping its permit occupied until the
    /// underlying future finishes or drops, preserving `MAX_IN_FLIGHT = 1` on the wire.
    pub(crate) fn cancel_active(&mut self) {
        if let Some(active) = self.in_flight.as_mut() {
            active.cancelled = true;
        }
    }

    pub(crate) fn abandon_in_flight(&mut self, generation: u64) {
        let Some(active) = self.in_flight.as_ref() else {
            return;
        };
        if active.generation != generation {
            return;
        }
        let was_half_open_probe = active.was_half_open_probe;
        self.in_flight = None;
        if was_half_open_probe && matches!(self.breaker, BreakerInternal::HalfOpen { .. }) {
            self.breaker = BreakerInternal::HalfOpen {
                probe_in_flight: false,
            };
        }
    }

    pub(crate) fn begin_request(
        &mut self,
        key: &CacheKey,
        now_ms: MonotonicMs,
    ) -> Result<BeginDecision, ProviderError> {
        let stale_candidate = if let Some(entry) = self.cache.get_touch(key) {
            if now_ms.0.saturating_sub(entry.fetched_at_ms) < entry.ttl_ms {
                return Ok(BeginDecision::FreshHit(entry.to_cached(false)));
            }
            Some(entry.to_cached(true))
        } else {
            None
        };

        if self.in_flight.is_some() {
            return stale_or_err(stale_candidate, ProviderError::InFlightBusy);
        }

        match self.breaker {
            BreakerInternal::Open { until_ms } if now_ms.0 < until_ms => {
                return stale_or_err(
                    stale_candidate,
                    ProviderError::CircuitOpen {
                        retry_after_ms: until_ms.saturating_sub(now_ms.0),
                    },
                );
            }
            BreakerInternal::Open { .. } => {
                self.breaker = BreakerInternal::HalfOpen {
                    probe_in_flight: false,
                };
            }
            BreakerInternal::HalfOpen {
                probe_in_flight: true,
            } => {
                return stale_or_err(stale_candidate, ProviderError::InFlightBusy);
            }
            BreakerInternal::Closed { .. } | BreakerInternal::HalfOpen { .. } => {}
        }

        if let Some(until_ms) = self.rate_limited_until_ms {
            if now_ms.0 < until_ms {
                return stale_or_err(
                    stale_candidate,
                    ProviderError::RateLimited {
                        retry_after_ms: until_ms.saturating_sub(now_ms.0),
                    },
                );
            }
            self.rate_limited_until_ms = None;
        }

        let generation = self.next_generation;
        self.next_generation = self.next_generation.wrapping_add(1).max(1);
        let was_half_open_probe = matches!(self.breaker, BreakerInternal::HalfOpen { .. });
        if was_half_open_probe {
            self.breaker = BreakerInternal::HalfOpen {
                probe_in_flight: true,
            };
        }
        self.in_flight = Some(InFlightState {
            generation,
            was_half_open_probe,
            cancelled: false,
        });
        Ok(BeginDecision::Fetch {
            generation,
            stale_candidate,
        })
    }

    fn take_in_flight(&mut self, generation: u64) -> Option<InFlightState> {
        if self
            .in_flight
            .as_ref()
            .is_some_and(|state| state.generation == generation)
        {
            self.in_flight.take()
        } else {
            None
        }
    }

    fn check_cancelled(&mut self, generation: u64) -> bool {
        let Some(state) = self.take_in_flight(generation) else {
            return true;
        };
        if state.cancelled {
            if state.was_half_open_probe && matches!(self.breaker, BreakerInternal::HalfOpen { .. })
            {
                self.breaker = BreakerInternal::HalfOpen {
                    probe_in_flight: false,
                };
            }
            return true;
        }
        false
    }

    pub(crate) fn finish_success(
        &mut self,
        generation: u64,
        key: CacheKey,
        value: CacheValue,
        ttl_ms: u64,
        now_ms: MonotonicMs,
        now_unix_secs: Option<u64>,
    ) -> Result<Cached<CacheValue>, ProviderError> {
        if self.check_cancelled(generation) {
            return Err(ProviderError::Cancelled);
        }
        self.breaker = BreakerInternal::Closed { failures: 0 };
        self.backoff_streak = 0;
        self.rate_limited_until_ms = None;
        self.cache
            .insert(key, value.clone(), now_ms.0, now_unix_secs, ttl_ms);
        Ok(Cached {
            source: ProviderSource::ChessCom,
            fetched_at_ms: now_ms.0,
            fetched_at_unix_secs: now_unix_secs,
            stale: false,
            data: value,
        })
    }

    pub(crate) fn finish_not_found_or_gone(
        &mut self,
        generation: u64,
        key: &CacheKey,
        err: ProviderError,
    ) -> Result<Cached<CacheValue>, ProviderError> {
        if self.check_cancelled(generation) {
            return Err(ProviderError::Cancelled);
        }
        self.cache.remove(key);
        if matches!(self.breaker, BreakerInternal::HalfOpen { .. }) {
            self.breaker = BreakerInternal::Closed { failures: 0 };
        }
        Err(err)
    }

    pub(crate) fn finish_non_transient_error(
        &mut self,
        generation: u64,
        err: ProviderError,
    ) -> Result<Cached<CacheValue>, ProviderError> {
        if self.check_cancelled(generation) {
            return Err(ProviderError::Cancelled);
        }
        if matches!(self.breaker, BreakerInternal::HalfOpen { .. }) {
            self.breaker = BreakerInternal::Closed { failures: 0 };
        }
        Err(err)
    }

    pub(crate) fn finish_rate_limited(
        &mut self,
        generation: u64,
        retry_after_header: Option<&str>,
        now_ms: MonotonicMs,
        now_unix_secs: Option<u64>,
        stale_candidate: Option<Cached<CacheValue>>,
    ) -> Result<Cached<CacheValue>, ProviderError> {
        if self.check_cancelled(generation) {
            return Err(ProviderError::Cancelled);
        }
        let wait_ms = retry_after_header
            .and_then(|header| parse_retry_after_ms(header, now_unix_secs))
            .unwrap_or_else(|| compute_backoff_ms(self.backoff_streak, generation));
        self.backoff_streak = self.backoff_streak.saturating_add(1);
        self.rate_limited_until_ms = Some(now_ms.0.saturating_add(wait_ms));
        self.record_transient_failure(now_ms);
        stale_candidate
            .map(Ok)
            .unwrap_or(Err(ProviderError::RateLimited {
                retry_after_ms: wait_ms,
            }))
    }

    pub(crate) fn finish_transient_error(
        &mut self,
        generation: u64,
        err: ProviderError,
        now_ms: MonotonicMs,
        stale_candidate: Option<Cached<CacheValue>>,
    ) -> Result<Cached<CacheValue>, ProviderError> {
        if self.check_cancelled(generation) {
            return Err(ProviderError::Cancelled);
        }
        self.record_transient_failure(now_ms);
        stale_candidate.map(Ok).unwrap_or(Err(err))
    }

    fn record_transient_failure(&mut self, now_ms: MonotonicMs) {
        self.breaker = match self.breaker {
            BreakerInternal::Closed { failures } => {
                let next = failures.saturating_add(1);
                if next >= BREAKER_FAILURE_THRESHOLD {
                    BreakerInternal::Open {
                        until_ms: now_ms.0.saturating_add(BREAKER_OPEN_MS),
                    }
                } else {
                    BreakerInternal::Closed { failures: next }
                }
            }
            BreakerInternal::HalfOpen { .. } => BreakerInternal::Open {
                until_ms: now_ms.0.saturating_add(BREAKER_OPEN_MS),
            },
            BreakerInternal::Open { until_ms } => BreakerInternal::Open { until_ms },
        };
    }
}

fn stale_or_err(
    stale_candidate: Option<Cached<CacheValue>>,
    err: ProviderError,
) -> Result<BeginDecision, ProviderError> {
    match stale_candidate {
        Some(cached) => Ok(BeginDecision::StaleFallback(cached)),
        None => Err(err),
    }
}

/// Deterministic capped exponential backoff with bounded splitmix64 jitter (0..=25%).
pub(crate) fn compute_backoff_ms(streak: u32, generation: u64) -> u64 {
    let shift = streak.min(6);
    let base = BACKOFF_BASE_MS
        .saturating_mul(1_u64 << shift)
        .min(BACKOFF_MAX_MS);
    let mut z = generation ^ u64::from(streak).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^= z >> 31;
    let max_jitter = base / 4;
    let jitter = if max_jitter == 0 {
        0
    } else {
        z % (max_jitter + 1)
    };
    base.saturating_add(jitter).min(BACKOFF_MAX_MS)
}

/// Parse `Retry-After` as delta-seconds or RFC 9110 IMF-fixdate, clamped to `MAX_RETRY_AFTER_MS`.
pub(crate) fn parse_retry_after_ms(header: &str, now_unix_secs: Option<u64>) -> Option<u64> {
    let trimmed = header.trim();
    if trimmed.is_empty() {
        return None;
    }
    if trimmed.bytes().all(|b| b.is_ascii_digit()) {
        let secs = trimmed.parse::<u64>().ok()?;
        return Some(secs.saturating_mul(1_000).min(MAX_RETRY_AFTER_MS));
    }
    let now = now_unix_secs?;
    let target = parse_http_date_unix_secs(trimmed)?;
    Some(
        target
            .saturating_sub(now)
            .saturating_mul(1_000)
            .min(MAX_RETRY_AFTER_MS),
    )
}

fn parse_http_date_unix_secs(input: &str) -> Option<u64> {
    let (weekday, rest) = input.split_once(", ")?;
    if !matches!(
        weekday,
        "Mon" | "Tue" | "Wed" | "Thu" | "Fri" | "Sat" | "Sun"
    ) {
        return None;
    }
    let mut parts = rest.split_ascii_whitespace();
    let (Some(day_s), Some(mon_s), Some(year_s), Some(time_s), Some(tz_s), None) = (
        parts.next(),
        parts.next(),
        parts.next(),
        parts.next(),
        parts.next(),
        parts.next(),
    ) else {
        return None;
    };
    if !matches!(tz_s, "GMT" | "UTC" | "GMT+0000") {
        return None;
    }
    let month = match mon_s {
        "Jan" => 1_u8,
        "Feb" => 2,
        "Mar" => 3,
        "Apr" => 4,
        "May" => 5,
        "Jun" => 6,
        "Jul" => 7,
        "Aug" => 8,
        "Sep" => 9,
        "Oct" => 10,
        "Nov" => 11,
        "Dec" => 12,
        _ => return None,
    };
    let year = parse_fixed_digits(year_s, 4)?;
    if !(1970..=2100).contains(&year) {
        return None;
    }
    let day = parse_fixed_digits(day_s, 2)?;
    if day == 0 || day > u64::from(days_in_month(year as i64, month)) {
        return None;
    }
    let mut hms = time_s.split(':');
    let (Some(h_s), Some(m_s), Some(s_s), None) = (hms.next(), hms.next(), hms.next(), hms.next())
    else {
        return None;
    };
    let hour = parse_fixed_digits(h_s, 2)?;
    let minute = parse_fixed_digits(m_s, 2)?;
    let second = parse_fixed_digits(s_s, 2)?;
    if hour > 23 || minute > 59 || second > 60 {
        return None;
    }
    let second = second.min(59);
    let days = days_from_civil(year as i64, i64::from(month), day as i64);
    if days < 0 {
        return None;
    }
    let total_secs = (days as u64)
        .checked_mul(86_400)?
        .checked_add(hour.checked_mul(3_600)?)?
        .checked_add(minute.checked_mul(60)?)?
        .checked_add(second)?;
    Some(total_secs)
}

fn parse_fixed_digits(value: &str, expected_len: usize) -> Option<u64> {
    if value.len() != expected_len || !value.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    value.parse::<u64>().ok()
}

fn days_in_month(year: i64, month: u8) -> u8 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_leap_year(year) => 29,
        2 => 28,
        _ => 0,
    }
}

fn is_leap_year(year: i64) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

// Howard Hinnant's civil_from_days inverse: days since 1970-01-01.
fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let m = month + if month > 2 { -3 } else { 9 };
    let doy = (153 * m + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}
