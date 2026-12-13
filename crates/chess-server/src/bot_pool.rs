use crate::{Api, Error};
use chess_bot::{AiRequest, AiSelection, BotGameDecision, BotPolicy, SearchSignal};
use chess_core::{BotAnchor, ChessGame, MonotonicMs, RealtimePreset};
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};
use tokio::sync::Semaphore;

pub fn select(request: AiRequest, preset: RealtimePreset, seed: [u8; 32]) -> Api<AiSelection> {
    #[cfg(feature = "fixture-anchors")]
    {
        use chess_bot::{AiCandidate, select_ai};
        use chess_core::{
            AnchorQualification, BotPolicyVersions, BotRuntime, Rating, universe::ROSTER,
        };
        let one = std::num::NonZeroU32::MIN;
        let policy = AnchorQualification::Qualified(BotPolicyVersions {
            anchor: one,
            strength: one,
            evaluator: one,
            time: one,
            runtime: BotRuntime::Native,
            model: None,
            book: None,
        });
        let mut candidates = Vec::new();
        let mut anchors = Vec::new();
        for (profile, target) in ROSTER.iter().zip([1200, 1350, 1250]) {
            let rating = Rating::new(target).map_err(|_| Error::Invalid)?;
            anchors.push([BotAnchor::new(
                profile.id,
                rating,
                request.variant,
                preset,
                policy,
            )]);
        }
        for (profile, anchors) in ROSTER.iter().zip(&anchors) {
            candidates.push(AiCandidate {
                id: profile.id,
                variant: request.variant,
                practice_target: profile.practice_target(),
                anchors,
            });
        }
        select_ai(request, &candidates, seed).map_err(|_| Error::Unavailable)
    }
    #[cfg(not(feature = "fixture-anchors"))]
    chess_bot::universe::select_roster(request, Some(preset), &Default::default(), seed)
        .map_err(|_| Error::Unavailable)
}

pub struct Pool {
    slots: Arc<Semaphore>,
    capacity: usize,
}

pub struct Turn {
    pub game: ChessGame,
    pub anchor: BotAnchor,
    pub preset: RealtimePreset,
    pub previous: Option<BotGameDecision>,
}

impl Pool {
    pub fn new() -> Self {
        // Single-threaded searches. Reserve at least half the logical CPUs for
        // actor, database and transport work, with a fixed memory ceiling.
        let capacity = std::thread::available_parallelism().map_or(0, |n| (n.get() / 2).min(4));
        Self {
            slots: Arc::new(Semaphore::new(capacity)),
            capacity,
        }
    }
    pub fn capacity(&self) -> i64 {
        self.capacity as i64
    }
    pub fn available(&self) -> bool {
        self.slots.available_permits() > 0
    }

    pub async fn run(
        &self,
        turn: Turn,
        origin: std::time::Instant,
        cancel: Arc<AtomicBool>,
    ) -> Option<BotGameDecision> {
        let permit = self.slots.clone().try_acquire_owned().ok()?;
        metric(
            "occupied_slots",
            (self.capacity - self.slots.available_permits()) as u128,
        );
        let stop = cancel.clone();
        let worker = tokio::task::spawn_blocking(move || {
            let _permit = permit;
            #[cfg(feature = "fixture-anchors")]
            if std::env::var_os("CHESSRUST_TEST_PANIC").is_some() {
                std::panic::resume_unwind(Box::new(()));
            }
            #[cfg(not(feature = "fixture-anchors"))]
            let seed = turn.game.id().0 as u64;
            #[cfg(feature = "fixture-anchors")]
            let seed = 24;
            BotPolicy::ranked_turn(
                &turn.game,
                turn.anchor,
                turn.preset,
                seed,
                turn.previous.as_ref(),
                || SearchSignal {
                    now: MonotonicMs(origin.elapsed().as_millis() as u64),
                    cancelled: stop.load(Ordering::Acquire),
                },
            )
        });
        let Ok(joined) = tokio::time::timeout(Duration::from_secs(5), worker).await else {
            cancel.store(true, Ordering::Release);
            return None;
        };
        let result = joined.ok()?.ok()?;
        metric("search_ms", result.decision().search_ms.into());
        metric("nodes", result.decision().nodes.into());
        let wait = result
            .decision()
            .play_at
            .0
            .saturating_sub(origin.elapsed().as_millis() as u64);
        tokio::time::sleep(Duration::from_millis(wait)).await;
        metric(
            "policy_delay_jitter_ms",
            origin
                .elapsed()
                .as_millis()
                .saturating_sub(result.decision().play_at.0.into()),
        );
        Some(result)
    }
}

#[cfg(feature = "fixture-anchors")]
pub fn metric(name: &str, value: u128) {
    use std::io::Write;
    static FILE: std::sync::OnceLock<Option<std::sync::Mutex<std::fs::File>>> =
        std::sync::OnceLock::new();
    if let Some(file) = FILE.get_or_init(|| {
        let path = std::env::var_os("CHESSRUST_TEST_TIMINGS")?;
        std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
            .ok()
            .map(std::sync::Mutex::new)
    }) && let Ok(mut writer) = file.lock()
    {
        let _ = writeln!(writer, "{name} {value}");
    }
}
#[cfg(not(feature = "fixture-anchors"))]
pub fn metric(_: &str, _: u128) {}
