use std::cell::RefCell;
use std::collections::VecDeque;
use std::future::Future;
use std::pin::Pin;
use std::rc::Rc;
use std::task::{Context, Poll, Waker};

use chess_connect::world_explorer::{
    ARCHIVES_TTL_MS, ArchiveUrl, BACKOFF_BASE_MS, BACKOFF_MAX_MS, BREAKER_OPEN_MS, BreakerState,
    ChessComClient, ChessComGame, Clock, DEFAULT_PAGE_SIZE, GAME_LIST_TTL_MS, GameRules, GameSide,
    HttpResponse, HttpTransport, MAX_ARCHIVE_URLS, MAX_GAME_PGN_BYTES, MAX_GAMES_PER_ARCHIVE,
    MAX_PAGE_SIZE, MAX_RETRY_AFTER_MS, PROFILE_TTL_MS, ProviderError, ProviderSource,
    REQUEST_TIMEOUT_MS, STATS_TTL_MS, SkipReason, TimeClass, TransportError, Username,
    import_chesscom_games,
};
use chess_core::{
    GameId, GameMode, GameResult, MonotonicMs, PgnErrorKind, RecordSource, TerminationReason,
    Variant,
};

fn poll_once<F: Future>(fut: Pin<&mut F>) -> Poll<F::Output> {
    let mut cx = Context::from_waker(Waker::noop());
    fut.poll(&mut cx)
}

fn block_on<F: Future>(fut: F) -> F::Output {
    let mut fut = std::pin::pin!(fut);
    for _ in 0..32 {
        if let Poll::Ready(value) = poll_once(fut.as_mut()) {
            return value;
        }
    }
    panic!("mock future did not resolve within bounded polls");
}

#[derive(Clone, Default)]
struct MockClock {
    inner: Rc<RefCell<(u64, Option<u64>)>>,
}

impl MockClock {
    fn new(now_ms: u64, now_unix_secs: Option<u64>) -> Self {
        Self {
            inner: Rc::new(RefCell::new((now_ms, now_unix_secs))),
        }
    }

    fn advance_ms(&self, delta: u64) {
        let mut guard = self.inner.borrow_mut();
        guard.0 = guard.0.saturating_add(delta);
        if let Some(secs) = guard.1.as_mut() {
            *secs = secs.saturating_add(delta / 1_000);
        }
    }
}

impl Clock for MockClock {
    fn now_ms(&self) -> MonotonicMs {
        MonotonicMs(self.inner.borrow().0)
    }

    fn now_unix_secs(&self) -> Option<u64> {
        self.inner.borrow().1
    }
}

enum ScriptedResponse {
    Ready(Result<HttpResponse, TransportError>),
    Gated {
        gate: Rc<RefCell<Option<Result<HttpResponse, TransportError>>>>,
    },
}

#[derive(Clone, Default)]
struct MockTransport {
    queue: Rc<RefCell<VecDeque<ScriptedResponse>>>,
    calls: Rc<RefCell<Vec<(String, usize, u64)>>>,
}

impl MockTransport {
    fn push_ok(&self, body: impl Into<Vec<u8>>) {
        self.queue
            .borrow_mut()
            .push_back(ScriptedResponse::Ready(Ok(HttpResponse {
                status: 200,
                content_type: Some("application/json; charset=utf-8".to_owned()),
                retry_after: None,
                body: body.into(),
            })));
    }

    fn push_response(&self, resp: HttpResponse) {
        self.queue
            .borrow_mut()
            .push_back(ScriptedResponse::Ready(Ok(resp)));
    }

    fn push_err(&self, err: TransportError) {
        self.queue
            .borrow_mut()
            .push_back(ScriptedResponse::Ready(Err(err)));
    }

    fn push_gated(&self) -> Rc<RefCell<Option<Result<HttpResponse, TransportError>>>> {
        let gate = Rc::new(RefCell::new(None));
        self.queue.borrow_mut().push_back(ScriptedResponse::Gated {
            gate: Rc::clone(&gate),
        });
        gate
    }

    fn call_count(&self) -> usize {
        self.calls.borrow().len()
    }

    fn calls(&self) -> Vec<(String, usize, u64)> {
        self.calls.borrow().clone()
    }
}

struct GatedFuture {
    step: Option<ScriptedResponse>,
}

impl Future for GatedFuture {
    type Output = Result<HttpResponse, TransportError>;

    fn poll(mut self: Pin<&mut Self>, _cx: &mut Context<'_>) -> Poll<Self::Output> {
        match self.step.take() {
            Some(ScriptedResponse::Ready(res)) => Poll::Ready(res),
            Some(ScriptedResponse::Gated { gate }) => {
                if let Some(res) = gate.borrow_mut().take() {
                    Poll::Ready(res)
                } else {
                    self.step = Some(ScriptedResponse::Gated { gate });
                    Poll::Pending
                }
            }
            None => Poll::Ready(Err(TransportError::Cancelled)),
        }
    }
}

impl HttpTransport for MockTransport {
    fn get(
        &self,
        url: &str,
        max_bytes: usize,
        timeout_ms: u64,
    ) -> impl Future<Output = Result<HttpResponse, TransportError>> {
        self.calls
            .borrow_mut()
            .push((url.to_owned(), max_bytes, timeout_ms));
        let step = self.queue.borrow_mut().pop_front();
        GatedFuture { step }
    }
}

fn json_response(status: u16, retry_after: Option<&str>, body: &str) -> HttpResponse {
    HttpResponse {
        status,
        content_type: Some("application/json; charset=utf-8".to_owned()),
        retry_after: retry_after.map(str::to_owned),
        body: body.as_bytes().to_vec(),
    }
}

fn profile_json(username: &str, extra_name: &str) -> String {
    format!(
        r#"{{
            "avatar": "https://images.chesscomfiles.com/uploads/v1/user/1.png",
            "player_id": 15448422,
            "@id": "https://api.chess.com/pub/player/{username}",
            "url": "https://www.chess.com/member/{username}",
            "name": "{extra_name}",
            "username": "{username}",
            "title": "GM",
            "followers": 1000,
            "country": "https://api.chess.com/pub/country/US",
            "location": "Earth",
            "last_online": 1797877444,
            "joined": 1389043258,
            "status": "premium",
            "is_streamer": true,
            "twitch_url": "https://twitch.tv/example",
            "verified": false,
            "league": "Legend",
            "streaming_platforms": [{{"type":"twitch","channel_url":"https://twitch.tv/example"}}],
            "future_unknown_field": {{"nested": [1, 2, 3]}}
        }}"#
    )
}

fn stats_json() -> &'static str {
    r#"{
        "chess_daily": {
            "last": { "rating": 2239, "date": 1770563021, "rd": 103 },
            "best": { "rating": 2464, "date": 1397136740, "game": "https://www.chess.com/game/daily/84604826" },
            "record": { "win": 73, "loss": 11, "draw": 4, "time_per_move": 32755, "timeout_percent": 0 }
        },
        "chess_blitz": {
            "last": { "rating": 3422, "date": 1797874859, "rd": 29 },
            "record": { "win": 100, "loss": 10, "draw": 5 }
        },
        "fide": 2814,
        "future_pool": { "rating": 9999 }
    }"#
}

fn sample_game(rules: GameRules, pgn: Option<&str>, uuid: &str, end_time: u64) -> ChessComGame {
    ChessComGame {
        url: Some("https://www.chess.com/game/live/1".to_owned()),
        uuid: Some(uuid.to_owned()),
        time_control: "300".to_owned(),
        time_class: TimeClass::Blitz,
        rules,
        rated: true,
        start_time: None,
        end_time,
        pgn: pgn.map(str::to_owned),
        white: GameSide {
            username: "Hikaru".to_owned(),
            rating: 3400,
            result: "win".to_owned(),
            uuid: None,
        },
        black: GameSide {
            username: "Opponent".to_owned(),
            rating: 2900,
            result: "resigned".to_owned(),
            uuid: None,
        },
        accuracies: None,
        eco: None,
    }
}

#[test]
fn validation_normalizes_usernames_and_enforces_allowlist() {
    let user = Username::parse("HiKaRu_99-a").expect("valid username");
    assert_eq!(user.as_str(), "hikaru_99-a");

    for bad in [
        "",
        "a/b",
        "..",
        "hikaru?x=1",
        "hikaru#frag",
        "hikaru%2f..",
        "hi karu",
        "tên",
        "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
    ] {
        assert_eq!(
            Username::parse(bad),
            Err(ProviderError::InvalidUsername),
            "{bad}"
        );
    }

    let ok = ArchiveUrl::parse_for(
        &user,
        "https://api.chess.com/pub/player/HIKARU_99-A/games/2026/12",
    )
    .expect("valid archive url");
    assert_eq!(
        ok.as_str(),
        "https://api.chess.com/pub/player/hikaru_99-a/games/2026/12"
    );
    assert_eq!(ok.year(), 2026);
    assert_eq!(ok.month(), 12);

    for bad in [
        "http://api.chess.com/pub/player/hikaru_99-a/games/2026/12",
        "https://evil.test/pub/player/hikaru_99-a/games/2026/12",
        "https://api.chess.com:443/pub/player/hikaru_99-a/games/2026/12",
        "https://api.chess.com/pub/player/other/games/2026/12",
        "https://api.chess.com/pub/player/hikaru_99-a/games/2026/12?extra=1",
        "https://api.chess.com/pub/player/hikaru_99-a/games/2026/12#frag",
        "https://api.chess.com/pub/player/hikaru_99-a/games/../2026/12",
        "https://api.chess.com/pub/player/hikaru_99-a/games/2026/1%32",
        "https://api.chess.com/pub/player/hikaru_99-a/games/2026/00",
        "https://api.chess.com/pub/player/hikaru_99-a/games/2026/13",
        "https://api.chess.com/pub/player/hikaru_99-a/games/2006/12",
        "https://api.chess.com/pub/player/hikaru_99-a/games/2026/1",
        "https://api.chess.com/pub/player/hikaru_99-a/games/2026/12/extra",
    ] {
        assert_eq!(
            ArchiveUrl::parse_for(&user, bad),
            Err(ProviderError::DisallowedUrl),
            "{bad}"
        );
    }
}

#[test]
fn profile_and_stats_tolerate_unknown_fields_and_strip_tracking_data() {
    let transport = MockTransport::default();
    let clock = MockClock::new(1_000, Some(1_797_913_575));
    transport.push_ok(profile_json("hikaru", "Hikaru Nakamura"));
    transport.push_ok(stats_json());

    let client = ChessComClient::new(transport.clone(), clock);
    let profile = block_on(client.fetch_profile("Hikaru")).expect("profile");
    assert_eq!(profile.source, ProviderSource::ChessCom);
    assert!(!profile.stale);
    assert_eq!(profile.fetched_at_ms, 1_000);
    assert_eq!(profile.data.username, "hikaru");
    assert_eq!(profile.data.country_code.as_deref(), Some("US"));
    assert_eq!(
        profile.data.profile_url.as_deref(),
        Some("https://www.chess.com/member/hikaru")
    );
    let debug = format!("{:?}", profile.data);
    assert!(!debug.contains("chesscomfiles"));
    assert!(!debug.contains("twitch"));

    // Invalid external URLs in JSON are stripped safely rather than surfaced.
    let stats = block_on(client.fetch_stats("hikaru")).expect("stats");
    assert_eq!(stats.data.fide, Some(2814));
    assert_eq!(
        stats
            .data
            .chess_daily
            .as_ref()
            .and_then(|m| m.record.as_ref())
            .and_then(|r| r.time_per_move),
        Some(32755)
    );
    assert!(
        stats
            .data
            .chess_blitz
            .as_ref()
            .is_some_and(|m| m.best.is_none())
    );
    assert_eq!(transport.calls()[0].2, REQUEST_TIMEOUT_MS);

    transport.push_ok(r#"{"username":"badurl","player_id":1,"url":"https://evil.test/x","followers":0,"status":"basic","joined":1,"last_online":1,"country":"https://api.chess.com/pub/country/us?a=1","is_streamer":false}"#);
    let badurl = block_on(client.fetch_profile("badurl")).expect("profile with stripped urls");
    assert!(badurl.data.profile_url.is_none());
    assert!(badurl.data.country_code.is_none());
}

#[test]
fn bounds_reject_non_json_oversized_and_excess_counts() {
    let transport = MockTransport::default();
    let clock = MockClock::new(0, None);
    let client = ChessComClient::new(transport.clone(), clock);

    transport.push_response(HttpResponse {
        status: 200,
        content_type: Some("text/html; charset=utf-8".to_owned()),
        retry_after: None,
        body: b"{}".to_vec(),
    });
    assert_eq!(
        block_on(client.fetch_profile("hikaru")),
        Err(ProviderError::InvalidContentType)
    );

    transport.push_err(TransportError::ResponseTooLarge);
    assert!(matches!(
        block_on(client.fetch_profile("hikaru")),
        Err(ProviderError::ResponseTooLarge { .. })
    ));

    let too_many_archives: Vec<String> = (0..=MAX_ARCHIVE_URLS)
        .map(|i| {
            let year = 2007 + (i / 12);
            let month = (i % 12) + 1;
            format!("https://api.chess.com/pub/player/hikaru/games/{year:04}/{month:02}")
        })
        .collect();
    transport.push_ok(serde_json::json!({ "archives": too_many_archives }).to_string());
    assert_eq!(
        block_on(client.fetch_archives("hikaru")),
        Err(ProviderError::LimitExceeded {
            kind: "archives",
            limit: MAX_ARCHIVE_URLS,
        })
    );

    let archive = ArchiveUrl::parse("https://api.chess.com/pub/player/hikaru/games/2026/12")
        .expect("archive url");
    let too_many_games: Vec<serde_json::Value> = (0..=MAX_GAMES_PER_ARCHIVE)
        .map(|i| {
            serde_json::json!({
                "time_control": "60",
                "time_class": "bullet",
                "rules": "chess",
                "rated": true,
                "end_time": i,
                "white": { "username": "a", "rating": 1000, "result": "win" },
                "black": { "username": "b", "rating": 1000, "result": "resigned" }
            })
        })
        .collect();
    transport.push_ok(serde_json::json!({ "games": too_many_games }).to_string());
    assert_eq!(
        block_on(client.fetch_games(&archive)),
        Err(ProviderError::LimitExceeded {
            kind: "games",
            limit: MAX_GAMES_PER_ARCHIVE,
        })
    );

    // Non-transient validation failures do not trip the circuit breaker.
    assert_eq!(client.breaker_state(), BreakerState::Closed { failures: 0 });
}

#[test]
fn in_flight_guard_cancel_and_drop_preserve_single_request_invariant() {
    let transport = MockTransport::default();
    let clock = MockClock::new(100, Some(1_797_913_575));
    let client = ChessComClient::new(transport.clone(), clock.clone());

    // Pre-populate stale entry for "alice" so we also verify stale fallback during busy state.
    transport.push_ok(profile_json("alice", "Alice"));
    let _ = block_on(client.fetch_profile("alice")).expect("seed alice");
    clock.advance_ms(PROFILE_TTL_MS + 1);

    let gate1 = transport.push_gated();
    let mut fut1 = std::pin::pin!(client.fetch_profile("bob"));
    assert!(matches!(poll_once(fut1.as_mut()), Poll::Pending));
    assert!(client.is_in_flight());

    // Overlapping call must NOT panic with BorrowMutError.
    assert_eq!(
        block_on(client.fetch_profile("charlie")),
        Err(ProviderError::InFlightBusy)
    );
    let stale_alice = block_on(client.fetch_profile("alice")).expect("stale fallback");
    assert!(stale_alice.stale);
    assert_eq!(stale_alice.data.username, "alice");

    // cancel_active keeps permit occupied until fut1 settles.
    client.cancel_active();
    assert!(client.is_in_flight());
    assert_eq!(
        block_on(client.fetch_profile("dave")),
        Err(ProviderError::InFlightBusy)
    );

    // Settling cancelled fut1 releases the permit and does not mutate cache/breaker.
    *gate1.borrow_mut() = Some(Ok(json_response(200, None, &profile_json("bob", "Bob"))));
    assert_eq!(
        poll_once(fut1.as_mut()),
        Poll::Ready(Err(ProviderError::Cancelled))
    );
    assert!(!client.is_in_flight());
    assert_eq!(client.breaker_state(), BreakerState::Closed { failures: 0 });

    // Next request succeeds cleanly.
    transport.push_ok(profile_json("bob", "Bob Fresh"));
    let bob = block_on(client.fetch_profile("bob")).expect("bob after cancel");
    assert!(!bob.stale);
    assert_eq!(bob.data.name.as_deref(), Some("Bob Fresh"));

    // Dropping a HalfOpen probe mid-flight must release both in-flight lock and probe flag.
    for _ in 0..3 {
        transport.push_err(TransportError::Network);
        assert_eq!(
            block_on(client.fetch_profile("err")),
            Err(ProviderError::Network)
        );
    }
    assert!(matches!(client.breaker_state(), BreakerState::Open { .. }));
    clock.advance_ms(BREAKER_OPEN_MS);

    let _gate_drop = transport.push_gated();
    {
        let mut probe_fut = std::pin::pin!(client.fetch_profile("probe"));
        assert!(matches!(poll_once(probe_fut.as_mut()), Poll::Pending));
        assert_eq!(client.breaker_state(), BreakerState::HalfOpen);
        assert!(client.is_in_flight());
    }
    assert!(!client.is_in_flight());
    assert_eq!(client.breaker_state(), BreakerState::HalfOpen);

    transport.push_ok(profile_json("probe", "Probe OK"));
    let recovered = block_on(client.fetch_profile("probe")).expect("recovered probe");
    assert_eq!(recovered.data.username, "probe");
    assert_eq!(client.breaker_state(), BreakerState::Closed { failures: 0 });
}

#[test]
fn breaker_transitions_and_404_410_purge_stale_cache() {
    let transport = MockTransport::default();
    let clock = MockClock::new(10_000, Some(1_797_913_575));
    let client = ChessComClient::new(transport.clone(), clock.clone());

    // 404 purges expired cache entry and never trips breaker.
    transport.push_ok(profile_json("ghost", "Ghost"));
    let _ = block_on(client.fetch_profile("ghost")).expect("seed ghost");
    clock.advance_ms(PROFILE_TTL_MS + 1);
    transport.push_response(json_response(
        404,
        None,
        r#"{"code":0,"message":"missing"}"#,
    ));
    assert_eq!(
        block_on(client.fetch_profile("ghost")),
        Err(ProviderError::NotFound)
    );
    assert_eq!(client.cache_len(), 0);
    assert_eq!(client.breaker_state(), BreakerState::Closed { failures: 0 });

    // Confirm purged entry cannot be served as stale on subsequent 500.
    transport.push_response(json_response(500, None, "{}"));
    assert_eq!(
        block_on(client.fetch_profile("ghost")),
        Err(ProviderError::HttpStatus(500))
    );
    assert_eq!(client.breaker_state(), BreakerState::Closed { failures: 1 });

    // 410 also purges stale entry without tripping breaker.
    transport.push_ok(profile_json("gone", "Gone"));
    let _ = block_on(client.fetch_profile("gone")).expect("seed gone");
    assert_eq!(client.breaker_state(), BreakerState::Closed { failures: 0 });
    clock.advance_ms(PROFILE_TTL_MS + 1);
    transport.push_response(json_response(410, None, "{}"));
    assert_eq!(
        block_on(client.fetch_profile("gone")),
        Err(ProviderError::Gone)
    );
    assert_eq!(client.cache_len(), 0);
    assert_eq!(client.breaker_state(), BreakerState::Closed { failures: 0 });

    // Seed an expired entry for stale fallback while breaker is Open.
    transport.push_ok(profile_json("fallback", "Fallback"));
    let _ = block_on(client.fetch_profile("fallback")).expect("seed fallback");
    clock.advance_ms(PROFILE_TTL_MS + 1);

    transport.push_response(json_response(503, None, "{}"));
    assert_eq!(
        block_on(client.fetch_profile("x1")),
        Err(ProviderError::HttpStatus(503))
    );
    transport.push_err(TransportError::Timeout);
    assert_eq!(
        block_on(client.fetch_profile("x2")),
        Err(ProviderError::Timeout)
    );
    transport.push_err(TransportError::Network);
    assert_eq!(
        block_on(client.fetch_profile("x3")),
        Err(ProviderError::Network)
    );

    let open_until = clock.now_ms().0 + BREAKER_OPEN_MS;
    assert_eq!(
        client.breaker_state(),
        BreakerState::Open {
            until_ms: open_until
        }
    );

    let calls_before = transport.call_count();
    assert_eq!(
        block_on(client.fetch_profile("x4")),
        Err(ProviderError::CircuitOpen {
            retry_after_ms: BREAKER_OPEN_MS
        })
    );
    let stale_fb = block_on(client.fetch_profile("fallback")).expect("stale while open");
    assert!(stale_fb.stale);
    assert_eq!(transport.call_count(), calls_before);

    // After cooldown, HalfOpen failure immediately re-opens breaker.
    clock.advance_ms(BREAKER_OPEN_MS);
    transport.push_response(json_response(502, None, "{}"));
    assert_eq!(
        block_on(client.fetch_profile("probe1")),
        Err(ProviderError::HttpStatus(502))
    );
    assert_eq!(
        client.breaker_state(),
        BreakerState::Open {
            until_ms: clock.now_ms().0 + BREAKER_OPEN_MS
        }
    );

    // Next cooldown: 404 proves origin is reachable and closes HalfOpen breaker.
    clock.advance_ms(BREAKER_OPEN_MS);
    transport.push_response(json_response(404, None, "{}"));
    assert_eq!(
        block_on(client.fetch_profile("missing")),
        Err(ProviderError::NotFound)
    );
    assert_eq!(client.breaker_state(), BreakerState::Closed { failures: 0 });
}

#[test]
fn rate_limit_retry_after_and_cors_absent_backoff() {
    // 2026-12-22 04:26:15 UTC = 1797913575 unix seconds.
    let base_unix = 1_797_913_575_u64;
    let transport = MockTransport::default();
    let clock = MockClock::new(1_000, Some(base_unix));
    let client = ChessComClient::new(transport.clone(), clock.clone());

    // Delta seconds Retry-After.
    transport.push_response(json_response(429, Some("12"), "{}"));
    assert_eq!(
        block_on(client.fetch_profile("u1")),
        Err(ProviderError::RateLimited {
            retry_after_ms: 12_000
        })
    );
    // Still cooling down: transport is not called.
    let calls_before = transport.call_count();
    assert_eq!(
        block_on(client.fetch_profile("u1")),
        Err(ProviderError::RateLimited {
            retry_after_ms: 12_000
        })
    );
    assert_eq!(transport.call_count(), calls_before);

    // Clamped Retry-After seconds > MAX_RETRY_AFTER_MS.
    clock.advance_ms(12_000);
    transport.push_response(json_response(429, Some("999"), "{}"));
    assert_eq!(
        block_on(client.fetch_profile("u1")),
        Err(ProviderError::RateLimited {
            retry_after_ms: MAX_RETRY_AFTER_MS
        })
    );

    // Recover breaker and test RFC 9110 HTTP-date Retry-After (+20s from base_unix).
    clock.advance_ms(MAX_RETRY_AFTER_MS);
    transport.push_ok(profile_json("u1", "U1"));
    let _ = block_on(client.fetch_profile("u1")).expect("recover u1");
    let now_date = "Tue, 22 Dec 2026 04:29:47 GMT"; // 1797913575 + 192 + 20 = +20s after current clock
    transport.push_response(json_response(429, Some(now_date), "{}"));
    assert_eq!(
        block_on(client.fetch_profile("u2")),
        Err(ProviderError::RateLimited {
            retry_after_ms: 20_000
        })
    );

    // Past HTTP-date maps to 0 ms.
    clock.advance_ms(20_000);
    transport.push_response(json_response(
        429,
        Some("Mon, 21 Dec 2026 00:00:00 GMT"),
        "{}",
    ));
    assert_eq!(
        block_on(client.fetch_profile("u3")),
        Err(ProviderError::RateLimited { retry_after_ms: 0 })
    );

    // Absent Retry-After (simulating browser CORS hiding the header) uses capped exponential backoff.
    clock.advance_ms(BREAKER_OPEN_MS);
    transport.push_ok(profile_json("u4", "U4"));
    let _ = block_on(client.fetch_profile("u4")).expect("reset streak");

    transport.push_response(json_response(429, None, "{}"));
    let wait1 = match block_on(client.fetch_profile("u5")) {
        Err(ProviderError::RateLimited { retry_after_ms }) => retry_after_ms,
        other => panic!("expected RateLimited, got {other:?}"),
    };
    assert!((BACKOFF_BASE_MS..=(BACKOFF_BASE_MS + BACKOFF_BASE_MS / 4)).contains(&wait1));

    clock.advance_ms(wait1);
    transport.push_response(json_response(429, None, "{}"));
    let wait2 = match block_on(client.fetch_profile("u6")) {
        Err(ProviderError::RateLimited { retry_after_ms }) => retry_after_ms,
        other => panic!("expected RateLimited, got {other:?}"),
    };
    assert!(
        ((BACKOFF_BASE_MS * 2)..=(BACKOFF_BASE_MS * 2 + (BACKOFF_BASE_MS * 2) / 4))
            .contains(&wait2)
    );
    assert!(wait2 <= BACKOFF_MAX_MS);
}

#[test]
fn lru_cache_respects_ttls_entry_cap_byte_budget_and_skips_oversized_entries() {
    let transport = MockTransport::default();
    let clock = MockClock::new(0, None);
    let client = ChessComClient::new(transport.clone(), clock.clone());

    transport.push_ok(profile_json("a", "A"));
    transport.push_ok(stats_json());
    transport.push_ok(r#"{"archives":["https://api.chess.com/pub/player/a/games/2026/12"]}"#);
    let archive =
        ArchiveUrl::parse("https://api.chess.com/pub/player/a/games/2026/12").expect("archive url");
    transport.push_ok(r#"{"games":[]}"#);

    let _ = block_on(client.fetch_profile("a")).expect("profile");
    let _ = block_on(client.fetch_stats("a")).expect("stats");
    let _ = block_on(client.fetch_archives("a")).expect("archives");
    let _ = block_on(client.fetch_games(&archive)).expect("games");
    assert_eq!(transport.call_count(), 4);

    // At +4m59s all four remain fresh.
    clock.advance_ms(ARCHIVES_TTL_MS - 1);
    let _ = block_on(client.fetch_profile("a")).expect("fresh profile");
    let _ = block_on(client.fetch_stats("a")).expect("fresh stats");
    let _ = block_on(client.fetch_archives("a")).expect("fresh archives");
    let _ = block_on(client.fetch_games(&archive)).expect("fresh games");
    assert_eq!(transport.call_count(), 4);

    // After 5m, archives and games expire while profile/stats (15m) stay fresh.
    assert_eq!(PROFILE_TTL_MS, STATS_TTL_MS);
    assert_eq!(ARCHIVES_TTL_MS, GAME_LIST_TTL_MS);
    clock.advance_ms(2);
    let _ = block_on(client.fetch_profile("a")).expect("still fresh profile");
    assert_eq!(transport.call_count(), 4);
    transport.push_err(TransportError::Network);
    let stale_archives = block_on(client.fetch_archives("a")).expect("stale archives");
    assert!(stale_archives.stale);
    assert_eq!(transport.call_count(), 5);

    // Entry-count LRU eviction (cap = 2).
    let lru_transport = MockTransport::default();
    let lru_clock = MockClock::new(0, None);
    let lru = ChessComClient::with_cache_limits(lru_transport.clone(), lru_clock, 2, 1024 * 1024);
    lru_transport.push_ok(profile_json("first", "First"));
    lru_transport.push_ok(profile_json("second", "Second"));
    let _ = block_on(lru.fetch_profile("first")).expect("first");
    let _ = block_on(lru.fetch_profile("second")).expect("second");
    // Touch "first" so "second" becomes LRU.
    let _ = block_on(lru.fetch_profile("first")).expect("touch first");
    lru_transport.push_ok(profile_json("third", "Third"));
    let _ = block_on(lru.fetch_profile("third")).expect("third");
    assert_eq!(lru.cache_len(), 2);
    // "first" is still cached (no transport call); "second" was evicted.
    let calls = lru_transport.call_count();
    let _ = block_on(lru.fetch_profile("first")).expect("first still cached");
    assert_eq!(lru_transport.call_count(), calls);
    lru_transport.push_ok(profile_json("second", "Second Reload"));
    let reloaded = block_on(lru.fetch_profile("second")).expect("second reloaded");
    assert_eq!(reloaded.data.name.as_deref(), Some("Second Reload"));

    // Oversized single entry must be skipped without evicting existing entries.
    let small_transport = MockTransport::default();
    let small_clock = MockClock::new(0, None);
    let seed = ChessComClient::new(small_transport.clone(), small_clock.clone());
    small_transport.push_ok(profile_json("keep", "Keep"));
    let _ = block_on(seed.fetch_profile("keep")).expect("measure");
    let keep_bytes = seed.cache_bytes();

    let bounded_transport = MockTransport::default();
    let bounded_clock = MockClock::new(0, None);
    let bounded = ChessComClient::with_cache_limits(
        bounded_transport.clone(),
        bounded_clock,
        10,
        keep_bytes + 8,
    );
    bounded_transport.push_ok(profile_json("keep", "Keep"));
    let _ = block_on(bounded.fetch_profile("keep")).expect("keep cached");
    let before_bytes = bounded.cache_bytes();
    bounded_transport.push_ok(profile_json("huge", &"X".repeat(1024)));
    let huge = block_on(bounded.fetch_profile("huge")).expect("huge still returned");
    assert!(!huge.stale);
    assert_eq!(bounded.cache_len(), 1);
    assert_eq!(bounded.cache_bytes(), before_bytes);
    let calls = bounded_transport.call_count();
    let kept = block_on(bounded.fetch_profile("keep")).expect("keep survived");
    assert_eq!(kept.data.username, "keep");
    assert_eq!(bounded_transport.call_count(), calls);
}

#[test]
fn fetch_games_page_is_zero_based_newest_first_and_reuses_archive_cache() {
    let transport = MockTransport::default();
    let clock = MockClock::new(0, None);
    let client = ChessComClient::new(transport.clone(), clock);

    let games: Vec<serde_json::Value> = (0..18)
        .map(|i| {
            let end_time = if i == 5 || i == 6 { 500 } else { 100 + i };
            serde_json::json!({
                "uuid": format!("g-{i}"),
                "time_control": "60",
                "time_class": "bullet",
                "rules": "chess",
                "rated": true,
                "end_time": end_time,
                "white": { "username": "hikaru", "rating": 3400, "result": "win" },
                "black": { "username": "opp", "rating": 3000, "result": "resigned" }
            })
        })
        .collect();
    transport.push_ok(serde_json::json!({ "games": games }).to_string());

    let archive = ArchiveUrl::parse("https://api.chess.com/pub/player/hikaru/games/2026/12")
        .expect("archive url");

    // page_size = 0 defaults to 15; ties on end_time=500 break by reverse archive index (g-6 before g-5).
    let page0 = block_on(client.fetch_games_page(&archive, 0, 0)).expect("page 0");
    assert_eq!(page0.data.page, 0);
    assert_eq!(page0.data.page_size, DEFAULT_PAGE_SIZE);
    assert_eq!(page0.data.total_games, 18);
    assert!(page0.data.has_next);
    assert_eq!(page0.data.items.len(), 15);
    assert_eq!(page0.data.items[0].uuid.as_deref(), Some("g-6"));
    assert_eq!(page0.data.items[1].uuid.as_deref(), Some("g-5"));
    assert_eq!(page0.data.items[2].uuid.as_deref(), Some("g-17"));

    // Oversized page_size clamps to MAX_PAGE_SIZE.
    let page1 = block_on(client.fetch_games_page(&archive, 1, 99)).expect("page 1");
    assert_eq!(page1.data.page, 1);
    assert_eq!(page1.data.page_size, MAX_PAGE_SIZE);
    assert!(!page1.data.has_next);
    assert_eq!(page1.data.items.len(), 3);

    // Out-of-range page returns empty items cleanly.
    let page2 = block_on(client.fetch_games_page(&archive, 2, 15)).expect("page 2");
    assert!(page2.data.items.is_empty());
    assert!(!page2.data.has_next);

    // All three pages reused the single cached archive response.
    assert_eq!(transport.call_count(), 1);
}

#[test]
fn import_bridge_handles_standard_chess960_aborted_and_skips_bad_entries() {
    let std_pgn = "\
[Event \"Live Chess\"]
[Site \"Chess.com\"]
[Date \"2026.12.01\"]
[Round \"-\"]
[White \"Hikaru\"]
[Black \"Opponent\"]
[Result \"1-0\"]

1. c4 {[%clk 0:04:53.6]} 1... g6 {[%clk 0:04:58.4]} 2. d4 {[%clk 0:04:50.7]} 2... Bg7 1-0";

    // Uses Shredder-FEN castling GBgb inside PGN while top-level JSON may report KQkq.
    let c960_pgn = "\
[Event \" - Chess960\"]
[Site \"Chess.com\"]
[Date \"2014.03.22\"]
[Round \"-\"]
[White \"Hikaru\"]
[Black \"Ceress\"]
[Result \"1-0\"]
[Variant \"Chess960\"]
[SetUp \"1\"]
[FEN \"brnnkqrb/pppppppp/8/8/8/8/PPPPPPPP/BRNNKQRB w GBgb - 0 1\"]

1. c4 c5 2. Nc3 Nc6 3. Nd5 Nd4 4. Nc7+ Kd8 5. Nxa8 1-0";

    let aborted_pgn = "\
[Event \"Live Chess\"]
[White \"Hikaru\"]
[Black \"Opponent\"]
[Result \"*\"]

1. e4 {[%clk 0:01:00]} 1... g6 {[%clk 0:01:00]} *";

    let smuggled_multi_pgn = "\
[Result \"1-0\"]\n\n1. e4 e5 1-0\n\n[Result \"0-1\"]\n\n1. d4 d5 0-1";

    let oversized_pgn = "x".repeat(MAX_GAME_PGN_BYTES + 1);

    let batch = vec![
        sample_game(GameRules::Chess, Some(std_pgn), "std-1", 100),
        sample_game(GameRules::Chess960, Some(c960_pgn), "c960-1", 200),
        sample_game(GameRules::Chess, Some(aborted_pgn), "abort-1", 300),
        sample_game(
            GameRules::Unsupported("crazyhouse".to_owned()),
            Some(std_pgn),
            "ch-1",
            400,
        ),
        sample_game(GameRules::Chess, None, "missing-1", 500),
        sample_game(GameRules::Chess, Some(&oversized_pgn), "huge-1", 600),
        sample_game(
            GameRules::Chess,
            Some("[Result \"1-0\"] 1. e4 e5 1.INVALID 1-0"),
            "bad-1",
            700,
        ),
        sample_game(GameRules::Chess, Some(smuggled_multi_pgn), "multi-1", 800),
        sample_game(GameRules::Chess960, Some(std_pgn), "mismatch-1", 900),
    ];

    let report = import_chesscom_games(&batch, |idx, _| GameId(1000 + idx as u128));
    assert_eq!(report.imported.len(), 3);
    assert_eq!(report.skipped.len(), 6);

    for item in &report.imported {
        assert_eq!(
            item.imported.record().dto().source,
            RecordSource::ImportedPgn
        );
        assert_eq!(item.imported.record().dto().mode, GameMode::Casual);
    }
    assert_eq!(
        report.imported[0].imported.record().dto().variant,
        Variant::Standard
    );
    assert_eq!(
        report.imported[1].imported.record().dto().variant,
        Variant::Chess960
    );
    assert_eq!(
        report.imported[2].imported.record().dto().outcome.result,
        GameResult::Unfinished
    );
    assert_eq!(
        report.imported[2].imported.record().dto().outcome.reason,
        TerminationReason::Imported
    );

    assert_eq!(
        report.skipped[0].reason,
        SkipReason::UnsupportedVariant("crazyhouse".to_owned())
    );
    assert_eq!(report.skipped[1].reason, SkipReason::MissingPgn);
    assert_eq!(report.skipped[2].reason, SkipReason::PgnTooLarge);
    assert!(matches!(
        report.skipped[3].reason,
        SkipReason::Parse(PgnErrorKind::MoveNumber | PgnErrorKind::InvalidSan)
    ));
    assert_eq!(report.skipped[4].reason, SkipReason::MultiGamePayload);
    assert_eq!(report.skipped[5].reason, SkipReason::VariantMismatch);
}
