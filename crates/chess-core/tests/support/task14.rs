use std::collections::BTreeSet;

use chess_core::trainer::*;
use chess_core::{Move, Position, Variant};
use serde::Deserialize;

const DAY: i64 = SECONDS_PER_DAY;
const NOW: i64 = 1_741_478_400;
const FEN: &str = "7k/5Q2/6K1/8/8/8/8/8 w - - 0 1";

fn time(seconds: i64) -> UtcSeconds {
    UtcSeconds::try_from(seconds).unwrap()
}

fn clock(seconds: i64) -> ReviewClock {
    ReviewClock {
        observed: time(seconds),
        high_water: None,
    }
}

fn event(id: u32) -> ReviewEventId {
    let mut bytes = [0; 16];
    bytes[12..].copy_from_slice(&id.to_be_bytes());
    ReviewEventId::from_bytes(bytes)
}

fn attempt_id(id: u32) -> AttemptId {
    let mut bytes = [0; 16];
    bytes[12..].copy_from_slice(&id.to_be_bytes());
    AttemptId::from_bytes(bytes)
}

fn puzzle(id: u32) -> PuzzleId {
    let mut bytes = [0; 32];
    bytes[28..].copy_from_slice(&id.to_be_bytes());
    bytes
}

fn root(variant: Variant) -> (Position, Vec<Move>, Move) {
    let position = Position::from_variant_fen(variant, FEN).unwrap();
    let solutions = position
        .legal_moves()
        .into_iter()
        .filter(|&mv| {
            let child = position.after(mv).unwrap();
            child.in_check() && child.legal_moves().is_empty()
        })
        .collect();
    let wrong = position.parse_san("Qe6").unwrap();
    (position, solutions, wrong)
}

fn attempt(
    card: PuzzleId,
    id: u32,
    grade: Grade,
    variant: Variant,
    source: ReviewSource,
) -> AttemptResult {
    let (position, solutions, wrong) = root(variant);
    let correct = solutions[0];
    let mut attempt = PuzzleChallenge::new(card, position, solutions)
        .unwrap()
        .begin(attempt_id(id), source);
    if grade == Grade::Again {
        assert!(!attempt.submit(wrong).unwrap());
    } else {
        assert!(attempt.submit(correct).unwrap());
    }
    attempt.finish()
}

fn append(proposal: Result<ReviewProposal, TrainerError>) -> ReviewUpdate {
    match proposal.unwrap() {
        ReviewProposal::Append(update) => update,
        ReviewProposal::AlreadyRecorded(_) => panic!("expected a new log entry"),
    }
}

fn scheduler() -> Scheduler {
    Scheduler::new(SchedulerParameters::default()).unwrap()
}

#[derive(Deserialize)]
struct Reference {
    parameters: SchedulerParameters,
    histories: Vec<Vec<Transition>>,
}

#[derive(Deserialize)]
struct Transition(i64, u8, f64, f64, i64);

pub fn reference_vectors() -> Vec<PuzzleSchedule> {
    let mut output = Vec::new();
    let vectors: Vec<Reference> =
        serde_json::from_str(include_str!("../../../../tests/fixtures/fsrs6.json")).unwrap();
    for (configuration, reference) in vectors.into_iter().enumerate() {
        let scheduler = Scheduler::new(reference.parameters).unwrap();
        let json = serde_json::to_vec(scheduler.parameters()).unwrap();
        assert_eq!(
            Scheduler::new(serde_json::from_slice(&json).unwrap())
                .unwrap()
                .identity(),
            scheduler.identity()
        );
        for history in reference.histories {
            let mut log = ReviewLog::default();
            let card = puzzle(configuration as u32);
            for (index, Transition(timestamp, rating, difficulty, stability, due)) in
                history.into_iter().enumerate()
            {
                let grade =
                    [Grade::Again, Grade::Hard, Grade::Good, Grade::Easy][usize::from(rating) - 1];
                let id = (index + 1) as u32;
                let variant = if index % 2 == 0 {
                    Variant::Standard
                } else {
                    Variant::Chess960
                };
                let update = append(log.grade(
                    attempt(card, id, grade, variant, ReviewSource::Scheduled),
                    event(id),
                    grade,
                    &scheduler,
                    clock(timestamp),
                ));
                let state = update.schedule.unwrap();
                let epsilon = 1e-9;
                assert!((state.difficulty - difficulty).abs() <= epsilon * difficulty.max(1.0));
                assert!((state.stability_days - stability).abs() <= epsilon * stability.max(1.0));
                assert_eq!(state.due_at, time(due));
                assert_eq!(state.last_review, time(timestamp));
                assert_eq!(state.reps, u64::from(id));
                log = log.merge([update.entry]).unwrap();
                assert_eq!(log.rebuild(card, &scheduler, time(timestamp)), Some(state));
                output.push(state);
            }
        }
    }
    output
}

pub fn attempts_and_idempotency() {
    let scheduler = scheduler();
    let card = puzzle(1);
    let log = ReviewLog::default();
    for variant in [Variant::Standard, Variant::Chess960] {
        let (position, solutions, wrong) = root(variant);
        assert!(solutions.len() >= 2);
        let illegal = Position::default().parse_uci("e2e4").unwrap();
        let mut manual = PuzzleChallenge::new(card, position.clone(), solutions.clone())
            .unwrap()
            .begin(attempt_id(1), ReviewSource::Manual);
        assert_eq!(manual.submit(illegal), Err(TrainerError::IllegalAnswer));
        assert!(manual.submit(solutions[1]).unwrap());
        manual.use_hint();
        let manual = manual.finish();
        assert!(manual.solved());
        assert_eq!(manual.suggested_grade(), Some(Grade::Good));
        assert!(log.rebuild(card, &scheduler, time(NOW)).is_none());

        let mut retry = PuzzleChallenge::new(card, position.clone(), solutions.clone())
            .unwrap()
            .begin(attempt_id(2), ReviewSource::Scheduled);
        assert!(!retry.submit(wrong).unwrap());
        assert!(retry.submit(solutions[0]).unwrap());
        assert!(retry.submit(wrong).unwrap());
        let retry = retry.finish();
        assert_eq!(retry.suggested_grade(), Some(Grade::Again));
        assert!(retry.solved());
        assert_eq!(
            log.grade(retry, event(2), Grade::Hard, &scheduler, clock(NOW)),
            Err(TrainerError::GradeUnavailable)
        );

        let mut revealed = PuzzleChallenge::new(card, position.clone(), solutions.clone())
            .unwrap()
            .begin(attempt_id(3), ReviewSource::Scheduled);
        revealed.use_hint();
        let revealed = revealed.finish();
        assert!(!revealed.solved());
        assert_eq!(revealed.suggested_grade(), Some(Grade::Again));
        let abandoned = PuzzleChallenge::new(card, position, solutions)
            .unwrap()
            .begin(attempt_id(4), ReviewSource::Scheduled)
            .finish();
        assert_eq!(abandoned.suggested_grade(), None);
        assert_eq!(
            SolveProgress::summarize(card, 12, [manual, retry, revealed, manual]).unwrap(),
            SolveProgress {
                recorded_attempts: 3,
                solved_count: 14
            }
        );

        let update = append(log.grade(manual, event(1), Grade::Good, &scheduler, clock(NOW)));
        let updated = log.merge([update.entry, update.entry]).unwrap();
        assert_eq!(
            updated.grade(manual, event(6), Grade::Good, &scheduler, clock(NOW + 10)),
            Ok(ReviewProposal::AlreadyRecorded(update.entry))
        );
        assert_eq!(
            updated.grade(manual, event(1), Grade::Easy, &scheduler, clock(NOW)),
            Err(TrainerError::AttemptConflict)
        );
        assert_eq!(
            updated.grade(retry, event(1), Grade::Again, &scheduler, clock(NOW)),
            Err(TrainerError::EventConflict)
        );
        let different = append(log.grade(manual, event(6), Grade::Good, &scheduler, clock(NOW)));
        assert_eq!(
            updated.merge([different.entry]).unwrap_err(),
            TrainerError::AttemptConflict
        );
        let invalid = append(log.grade(retry, event(1), Grade::Again, &scheduler, clock(NOW)));
        assert_eq!(
            updated.merge([invalid.entry]).unwrap_err(),
            TrainerError::EventConflict
        );
    }
}

pub fn history_and_migration() {
    let scheduler = scheduler();
    let card = puzzle(1);
    let log = ReviewLog::default();
    let build = |id, g, c| {
        append(log.grade(
            attempt(card, id, g, Variant::Chess960, ReviewSource::Scheduled),
            event(id),
            g,
            &scheduler,
            c,
        ))
    };
    let high_water = ReviewClock {
        observed: time(NOW - 3600),
        high_water: Some(time(NOW)),
    };
    let first = build(1, Grade::Good, clock(NOW));
    let same_second = build(2, Grade::Hard, high_water);
    let future = build(3, Grade::Again, clock(NOW + 100 * DAY));
    assert_eq!(same_second.entry.timestamp(), time(NOW));
    let entries = [first.entry, same_second.entry, future.entry];
    let as_of = time(NOW + 2 * DAY);
    let combined = log.merge(entries).unwrap();
    let state = combined.rebuild(card, &scheduler, as_of).unwrap();
    assert_eq!(state.last_review, as_of);
    assert_eq!((state.reps, state.lapses), (3, 1));
    for order in [
        [0, 1, 2],
        [0, 2, 1],
        [1, 0, 2],
        [1, 2, 0],
        [2, 0, 1],
        [2, 1, 0],
    ] {
        let current = ReviewLog::from_entries(order.map(|i| entries[i])).unwrap();
        assert_eq!(current.rebuild(card, &scheduler, as_of), Some(state));
    }

    let undo = append(combined.undo(event(3), event(4), &scheduler, clock(i64::from(as_of))));
    let duplicate_undo =
        append(combined.undo(event(3), event(5), &scheduler, clock(i64::from(as_of))));
    assert_eq!(
        combined.undo(event(8), event(4), &scheduler, clock(NOW)),
        Err(TrainerError::CorrectionConflict)
    );
    assert_eq!(
        log.merge([undo.entry]).unwrap_err(),
        TrainerError::CorrectionConflict
    );
    let corrected = combined.merge([undo.entry, undo.entry]).unwrap();
    assert_eq!(
        corrected.undo(event(3), event(4), &scheduler, clock(NOW)),
        Ok(ReviewProposal::AlreadyRecorded(undo.entry))
    );
    assert_eq!(
        corrected.undo(event(4), event(6), &scheduler, clock(NOW)),
        Err(TrainerError::CorrectionConflict)
    );
    assert_eq!(
        corrected.merge([duplicate_undo.entry]).unwrap_err(),
        TrainerError::CorrectionConflict
    );
    assert_eq!(corrected.rebuild(card, &scheduler, as_of), undo.schedule);
    assert_eq!(undo.schedule.unwrap().reps, 2);
    assert!(corrected.entries().any(|entry| entry == future.entry));

    let only = log.merge([first.entry]).unwrap();
    let erased = append(only.undo(event(1), event(4), &scheduler, high_water));
    assert_eq!(erased.schedule, None);
    assert_eq!(only.merge([erased.entry]).unwrap().entries().count(), 2);

    let migrated = Scheduler::new(SchedulerParameters {
        desired_retention: 0.97,
        maximum_interval_days: 1,
        ..SchedulerParameters::default()
    })
    .unwrap();
    let preview = corrected.preview_migration(card, &scheduler, &migrated, as_of);
    assert_ne!(preview.from.params_hash, preview.to.params_hash);
    assert_eq!(preview.before, undo.schedule);
    let after = preview.after.unwrap();
    assert_eq!(after.reps, 2);
    assert_eq!(after.due_at, time(NOW + DAY));
    assert_eq!(
        corrected
            .preview_migration(card, &migrated, &scheduler, as_of)
            .after,
        preview.before
    );

    let serialized = serde_json::to_string(&corrected.entries().collect::<Vec<_>>()).unwrap();
    let replayed =
        ReviewLog::from_entries(serde_json::from_str::<Vec<ReviewEntry>>(&serialized).unwrap())
            .unwrap();
    assert_eq!(replayed.rebuild(card, &migrated, as_of), Some(after));
    assert_eq!(replayed.entries().count(), 4);
    let mut bad = serde_json::to_value(first.entry).unwrap();
    bad["data"]["record_version"] = 2.into();
    let decoded = serde_json::from_value::<ReviewEntry>(bad.clone()).unwrap();
    assert_eq!(
        log.merge([decoded]).unwrap_err(),
        TrainerError::UnknownVersion
    );
    bad["data"]["record_version"] = 1.into();
    bad["data"]["rating"] = "again".into();
    let decoded = serde_json::from_value::<ReviewEntry>(bad.clone()).unwrap();
    assert_eq!(
        log.merge([decoded]).unwrap_err(),
        TrainerError::InvalidEvent
    );
    bad["data"]["timestamp"] = (-1).into();
    assert!(serde_json::from_value::<ReviewEntry>(bad).is_err());
    let mut bad_correction = serde_json::to_value(undo.entry).unwrap();
    bad_correction["data"]["puzzle_id"] = serde_json::json!(puzzle(2));
    let decoded = serde_json::from_value::<ReviewEntry>(bad_correction).unwrap();
    assert_eq!(
        combined.merge([decoded]).unwrap_err(),
        TrainerError::CorrectionConflict
    );
    let raw = serde_json::to_string(&first.entry).unwrap();
    assert!(
        serde_json::from_str::<ReviewEntry>(&raw.replacen(
            "\"record_version\":1",
            "\"record_version\":1,\"record_version\":1",
            1,
        ))
        .is_err()
    );
    assert!(
        serde_json::from_str::<ReviewEntry>(&raw.replacen(
            "\"record_version\":1",
            "\"record_version\":1,\"unexpected\":true",
            1,
        ))
        .is_err()
    );
    assert_eq!(
        Scheduler::new(SchedulerParameters {
            scheduler_version: 2,
            ..SchedulerParameters::default()
        })
        .unwrap_err(),
        TrainerError::UnknownVersion
    );
    assert_eq!(
        Scheduler::new(SchedulerParameters {
            desired_retention: f64::NAN,
            ..SchedulerParameters::default()
        })
        .unwrap_err(),
        TrainerError::InvalidParameters
    );
    assert_eq!(
        UtcSeconds::try_from(i64::MAX),
        Err(TrainerError::InvalidTime)
    );
}

pub fn queue_boundaries() {
    let scheduler = scheduler();
    let catalog = (0..1000).map(puzzle).collect::<BTreeSet<_>>();
    let empty = ReviewLog::default();
    let grade = |id, g, t| {
        append(empty.grade(
            attempt(
                puzzle(id),
                id,
                g,
                Variant::Standard,
                ReviewSource::Scheduled,
            ),
            event(id),
            g,
            &scheduler,
            clock(t),
        ))
        .entry
    };
    let log = empty
        .merge([
            grade(3, Grade::Again, NOW - DAY - 1),
            grade(2, Grade::Hard, NOW - DAY),
            grade(1, Grade::Hard, NOW - DAY),
            grade(4, Grade::Good, NOW),
        ])
        .unwrap();
    let default = QueueLimits::default();
    let before = log
        .queue(&catalog, &scheduler, clock(NOW - 1), default)
        .unwrap();
    assert_eq!(before.due, [puzzle(3)]);
    assert_eq!(before.new.len(), 17); // The future-dated introduction is clamped.
    let after = log
        .queue(&catalog, &scheduler, clock(NOW), default)
        .unwrap();
    assert_eq!(after.due, [puzzle(3), puzzle(1), puzzle(2)]);
    assert_eq!(after.counts.new_available, 996);
    assert_eq!(after.counts.introduced_today, 1);
    assert_eq!(after.counts.due_today, 3);
    assert_eq!(after.counts.consecutive_review_days, 3);
    let ahead = log
        .queue(
            &catalog,
            &scheduler,
            clock(NOW),
            QueueLimits {
                daily_new: 0,
                ahead_days: 2,
                ..default
            },
        )
        .unwrap();
    assert_eq!(ahead.ahead, [puzzle(4)]);
    let capped = log
        .queue(
            &catalog,
            &scheduler,
            clock(NOW),
            QueueLimits {
                daily_grades: Some(1),
                ..default
            },
        )
        .unwrap();
    assert!(capped.due.is_empty());
    assert_eq!(capped.counts.due_now, 3);
    assert_eq!(capped.counts.new_available, 996);
    let small = log
        .queue(
            &catalog,
            &scheduler,
            clock(NOW),
            QueueLimits {
                page_size: 2,
                ahead_days: 30,
                ..default
            },
        )
        .unwrap();
    assert_eq!(small.due, [puzzle(3), puzzle(1)]);
    assert!(small.new.is_empty() && small.ahead.is_empty());
    let later = log
        .queue(&catalog, &scheduler, clock(NOW + DAY), default)
        .unwrap();
    assert_eq!(later.new.len(), 20);
    assert_eq!(
        log.queue(
            &catalog,
            &scheduler,
            clock(NOW),
            QueueLimits {
                page_size: MAX_QUEUE_PAGE + 1,
                ..default
            }
        ),
        Err(TrainerError::InvalidLimits)
    );
}

pub fn id_entropy() {
    let ids: BTreeSet<_> = (0..32)
        .map(|_| ReviewEventId::generate().unwrap())
        .collect();
    assert_eq!(ids.len(), 32);
    assert_ne!(
        AttemptId::generate().unwrap(),
        AttemptId::generate().unwrap()
    );
}

pub fn benchmark() -> (usize, usize, usize) {
    let catalog = (0..10_000).map(puzzle).collect::<BTreeSet<_>>();
    let scheduler = scheduler();
    let empty = ReviewLog::default();
    let log = empty
        .merge((0..5_000).map(|index| {
            let card = index % 1000;
            let id = index + 1;
            append(empty.grade(
                attempt(
                    puzzle(card),
                    id,
                    Grade::Good,
                    Variant::Standard,
                    ReviewSource::Scheduled,
                ),
                event(id),
                Grade::Good,
                &scheduler,
                clock(NOW + i64::from(index) * 60),
            ))
            .entry
        }))
        .unwrap();
    let queue = log
        .queue(
            &catalog,
            &scheduler,
            clock(NOW + 365 * DAY),
            QueueLimits::default(),
        )
        .unwrap();
    assert_eq!(queue.counts.new_available, 9000);
    assert_eq!(queue.counts.due_now, 1000);
    (catalog.len(), log.entries().count(), queue.due.len())
}

pub fn replay_properties() {
    let mut seed = 0x5f2ee717u32;
    for j in 0..24 {
        let params = SchedulerParameters {
            desired_retention: 0.70 + f64::from(j) / 100.0,
            maximum_interval_days: (j + 1) as u16,
            ..SchedulerParameters::default()
        };
        let scheduler = Scheduler::new(params.clone()).unwrap();
        let card = puzzle(j);
        let mut now = NOW;
        let mut log = ReviewLog::default();
        let mut entries = Vec::new();
        for id in 1..=40 {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            let g =
                [Grade::Again, Grade::Hard, Grade::Good, Grade::Easy][(seed >> 29) as usize % 4];
            now += i64::from(seed & 0x1ffff);
            let update = append(log.grade(
                attempt(card, id, g, Variant::Standard, ReviewSource::Scheduled),
                event(id),
                g,
                &scheduler,
                clock(now),
            ));
            let state = update.schedule.unwrap();
            assert!((1.0..=10.0).contains(&state.difficulty));
            assert!(state.stability_days.is_finite() && state.stability_days >= 0.001);
            let interval = i64::from(state.due_at) - i64::from(state.last_review);
            assert!((DAY..=DAY * i64::from(params.maximum_interval_days)).contains(&interval));
            assert_eq!(interval % DAY, 0);
            entries.push(update.entry);
            log = log.merge([update.entry]).unwrap();
        }
        let undo = append(log.undo(event(20), event(41), &scheduler, clock(now)));
        let before_replay = undo.schedule;
        entries.push(undo.entry);
        entries.rotate_left(j as usize);
        entries.reverse();
        entries.push(undo.entry);
        let after_replay =
            ReviewLog::from_entries(entries)
                .unwrap()
                .rebuild(card, &scheduler, time(now));
        assert_eq!(after_replay, before_replay);
        assert_eq!(after_replay.unwrap().reps, 39);
    }
}
