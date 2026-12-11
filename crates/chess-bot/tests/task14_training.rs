use chess_bot::SearchSignal;
use chess_bot::review::{Profile, PuzzleCollection, ReviewJob, Step};
use chess_core::trainer::{
    AttemptId, Grade, ReviewClock, ReviewEventId, ReviewLog, ReviewProposal, ReviewSource,
    Scheduler, SchedulerParameters, SolveProgress, TrainerError, UtcSeconds,
};
use chess_core::{GameId, MonotonicMs, Variant, import_pgn};

#[test]
fn training_keeps_progress_when_review_adds_equivalent_solution_provenance() {
    for variant in ["Standard", "Chess960"] {
        let mut collection = PuzzleCollection::default();
        let mut reviews = ReviewLog::default();
        let scheduler = Scheduler::new(SchedulerParameters::default()).unwrap();
        let now = UtcSeconds::try_from(1_741_478_400).unwrap();
        let mut progress = None;
        for game_id in 1..=2 {
            let tag = if variant == "Chess960" {
                "[Variant \"Chess960\"]\n"
            } else {
                ""
            };
            let pgn = format!(
                "{tag}[SetUp \"1\"]\n[FEN \"7k/5Q2/6K1/8/8/8/8/8 w - - 0 1\"]\n\n1. Qe6 1/2-1/2"
            );
            let parsed = import_pgn(pgn.as_bytes(), |_| GameId(game_id)).unwrap();
            let record = parsed.games()[0].record();
            let original = record.to_json().unwrap();
            let mut job = ReviewJob::mainline(record, Profile::Quick, None).unwrap();
            let tick = || SearchSignal {
                now: MonotonicMs(0),
                cancelled: false,
            };
            assert_eq!(job.step(tick).unwrap(), Step::Advanced);
            assert_eq!(job.step(tick).unwrap(), Step::Complete);
            let checkpoint = job.checkpoint();
            let puzzle = &checkpoint.puzzles()[0];
            let id = puzzle.id();
            collection.merge(puzzle.clone());
            collection.merge(puzzle.clone());
            let merged = collection.get(&id).unwrap();
            assert_eq!(merged.provenance().len(), game_id as usize);
            assert_eq!(record.to_json().unwrap(), original);
            let position = record.initial_position();
            assert_eq!(
                position.variant() == Variant::Chess960,
                variant == "Chess960"
            );
            let alternatives = &puzzle.provenance()[0].solutions;
            assert!(alternatives.len() > 1);
            assert!(matches!(
                merged.training_challenge(checkpoint.key(), 2),
                Err(TrainerError::IncorrectPuzzle)
            ));
            let mut attempt = merged
                .training_challenge(checkpoint.key(), 1)
                .unwrap()
                .begin(
                    AttemptId::from_bytes([game_id as u8; 16]),
                    ReviewSource::Manual,
                );
            assert!(attempt.submit(alternatives[1]).unwrap());
            let attempt = attempt.finish();
            if game_id == 1 {
                assert!(reviews.rebuild(id, &scheduler, now).is_none());
                let ReviewProposal::Append(update) = reviews
                    .grade(
                        attempt,
                        ReviewEventId::from_bytes([1; 16]),
                        Grade::Good,
                        &scheduler,
                        ReviewClock {
                            observed: now,
                            high_water: None,
                        },
                    )
                    .unwrap()
                else {
                    panic!("first explicit grade must append")
                };
                progress = Some((update.schedule.unwrap(), attempt));
                reviews = reviews.merge([update.entry]).unwrap();
            } else {
                let (schedule, original_attempt) = progress.unwrap();
                assert_eq!(reviews.entries().count(), 1);
                assert_eq!(reviews.rebuild(id, &scheduler, now), Some(schedule));
                assert_eq!(
                    SolveProgress::summarize(id, 3, [original_attempt, attempt, attempt])
                        .unwrap()
                        .solved_count,
                    5
                );
            }
        }
    }
}
