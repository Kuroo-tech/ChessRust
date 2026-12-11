use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::{
    AttemptId, AttemptResult, FSRS6_VERSION, Grade, PuzzleId, PuzzleSchedule, ReviewClock,
    ReviewSource, Scheduler, SchedulerIdentity, TrainerError, UtcSeconds, random_id,
};

pub const REVIEW_ENTRY_VERSION: u16 = 1;

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize, Deserialize)]
pub struct ReviewEventId([u8; 16]);

impl ReviewEventId {
    pub fn generate() -> Result<Self, TrainerError> {
        random_id().map(Self)
    }

    pub const fn bytes(self) -> [u8; 16] {
        self.0
    }

    pub const fn from_bytes(bytes: [u8; 16]) -> Self {
        Self(bytes)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReviewEvent {
    record_version: u16,
    event_id: ReviewEventId,
    puzzle_id: PuzzleId,
    attempt_id: AttemptId,
    timestamp: UtcSeconds,
    rating: Grade,
    source: ReviewSource,
    hint_used: bool,
    correctness: bool,
    wrong_answers: u32,
    scheduler: SchedulerIdentity,
}

impl ReviewEvent {
    pub fn attempt(self) -> AttemptResult {
        AttemptResult {
            attempt_id: self.attempt_id,
            puzzle_id: self.puzzle_id,
            source: self.source,
            wrong_answers: self.wrong_answers,
            correctness: self.correctness,
            hint_used: self.hint_used,
        }
    }

    pub fn rating(self) -> Grade {
        self.rating
    }

    pub fn scheduler(self) -> SchedulerIdentity {
        self.scheduler
    }

    fn validate(self) -> Result<(), TrainerError> {
        if self.record_version != REVIEW_ENTRY_VERSION || self.scheduler.version != FSRS6_VERSION {
            return Err(TrainerError::UnknownVersion);
        }
        if !self.attempt().allows_grade(self.rating) {
            return Err(TrainerError::InvalidEvent);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReviewCorrection {
    record_version: u16,
    event_id: ReviewEventId,
    puzzle_id: PuzzleId,
    timestamp: UtcSeconds,
    target: ReviewEventId,
}

impl ReviewCorrection {
    pub fn target(self) -> ReviewEventId {
        self.target
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    content = "data",
    rename_all = "snake_case",
    deny_unknown_fields
)]
pub enum ReviewEntry {
    Review(ReviewEvent),
    Correction(ReviewCorrection),
}

impl ReviewEntry {
    pub fn id(self) -> ReviewEventId {
        match self {
            Self::Review(event) => event.event_id,
            Self::Correction(event) => event.event_id,
        }
    }

    pub fn puzzle_id(self) -> PuzzleId {
        match self {
            Self::Review(event) => event.puzzle_id,
            Self::Correction(event) => event.puzzle_id,
        }
    }

    pub fn timestamp(self) -> UtcSeconds {
        match self {
            Self::Review(event) => event.timestamp,
            Self::Correction(event) => event.timestamp,
        }
    }
}

/// A transaction proposal for the caller's immutable snapshot. Persist the entry, schedule
/// (including removal of a derived schedule), and expected revision in one transaction.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ReviewUpdate {
    pub entry: ReviewEntry,
    pub schedule: Option<PuzzleSchedule>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ReviewProposal {
    Append(ReviewUpdate),
    AlreadyRecorded(ReviewEntry),
}

/// Immutable validated snapshot. Imports construct a new snapshot or return a conflict.
#[derive(Debug, Default)]
pub struct ReviewLog {
    entries: BTreeMap<ReviewEventId, ReviewEntry>,
    attempts: BTreeMap<AttemptId, ReviewEventId>,
    corrections: BTreeSet<ReviewEventId>,
    order: BTreeMap<(PuzzleId, UtcSeconds, ReviewEventId), ReviewEvent>,
}

impl ReviewLog {
    pub fn from_entries(
        entries: impl IntoIterator<Item = ReviewEntry>,
    ) -> Result<Self, TrainerError> {
        let mut log = Self::default();
        for entry in entries {
            if let Some(old) = log.entries.insert(entry.id(), entry) {
                if old != entry {
                    return Err(TrainerError::EventConflict);
                }
                continue;
            }

            if let ReviewEntry::Review(event) = entry {
                event.validate()?;
                if log
                    .attempts
                    .insert(event.attempt_id, event.event_id)
                    .is_some()
                {
                    return Err(TrainerError::AttemptConflict);
                }
                log.order
                    .insert((event.puzzle_id, event.timestamp, event.event_id), event);
            }
        }

        for entry in log.entries.values() {
            if let ReviewEntry::Correction(correction) = *entry {
                log.validate_correction(correction)?;
                log.corrections.insert(correction.target);
            }
        }
        Ok(log)
    }

    /// Copy a puzzle's existing history without reusing event or attempt identities.
    /// The ID suffix retains source ordering when original timestamps tie.
    pub fn copy_puzzle(
        &self,
        source: PuzzleId,
        target: PuzzleId,
    ) -> Result<Vec<ReviewEntry>, TrainerError> {
        use sha2::{Digest, Sha256};
        if source == target {
            return Err(TrainerError::EventConflict);
        }
        let prefix =
            Sha256::digest([b"ChessRust/copied-fsrs-event/v1".as_slice(), &target].concat());
        let remap = self
            .entries
            .iter()
            .filter(|(_, entry)| entry.puzzle_id() == source)
            .enumerate()
            .map(|(index, (&id, _))| {
                let mut bytes = [0; 16];
                bytes[..8].copy_from_slice(&prefix[..8]);
                bytes[8..].copy_from_slice(&(index as u64).to_be_bytes());
                (id, ReviewEventId(bytes))
            })
            .collect::<BTreeMap<_, _>>();
        remap
            .iter()
            .map(|(id, &new_id)| match self.entries[id] {
                ReviewEntry::Review(mut review) => {
                    review.event_id = new_id;
                    review.puzzle_id = target;
                    let hash = Sha256::digest(
                        [
                            b"ChessRust/copied-fsrs-attempt/v1".as_slice(),
                            &target,
                            &review.attempt_id.bytes(),
                        ]
                        .concat(),
                    );
                    let mut bytes = [0; 16];
                    bytes.copy_from_slice(&hash[..16]);
                    review.attempt_id = AttemptId::from_bytes(bytes);
                    Ok(ReviewEntry::Review(review))
                }
                ReviewEntry::Correction(mut correction) => {
                    correction.event_id = new_id;
                    correction.puzzle_id = target;
                    correction.target = *remap
                        .get(&correction.target)
                        .ok_or(TrainerError::InvalidEvent)?;
                    Ok(ReviewEntry::Correction(correction))
                }
            })
            .collect()
    }

    pub fn entries(&self) -> impl Iterator<Item = ReviewEntry> + '_ {
        self.entries.values().copied()
    }

    pub fn merge(
        &self,
        incoming: impl IntoIterator<Item = ReviewEntry>,
    ) -> Result<Self, TrainerError> {
        Self::from_entries(self.entries().chain(incoming))
    }

    pub fn rebuild(
        &self,
        puzzle_id: PuzzleId,
        scheduler: &Scheduler,
        as_of: UtcSeconds,
    ) -> Option<PuzzleSchedule> {
        self.replay(puzzle_id, scheduler, as_of, None, None)
    }

    /// The scheduler argument is the caller's confirmed active configuration.
    /// An attempt only touches scheduling via this explicit grade operation.
    pub fn grade(
        &self,
        attempt: AttemptResult,
        event_id: ReviewEventId,
        rating: Grade,
        scheduler: &Scheduler,
        clock: ReviewClock,
    ) -> Result<ReviewProposal, TrainerError> {
        if !attempt.allows_grade(rating) {
            return Err(TrainerError::GradeUnavailable);
        }

        let prior = self.attempts.get(&attempt.attempt_id);
        if self.entries.contains_key(&event_id) && prior != Some(&event_id) {
            return Err(TrainerError::EventConflict);
        }
        if let Some(entry @ ReviewEntry::Review(event)) = prior.and_then(|id| self.entries.get(id))
        {
            return if event.attempt() == attempt && event.rating == rating {
                Ok(ReviewProposal::AlreadyRecorded(*entry))
            } else {
                Err(TrainerError::AttemptConflict)
            };
        }

        let event = ReviewEvent {
            record_version: REVIEW_ENTRY_VERSION,
            event_id,
            puzzle_id: attempt.puzzle_id,
            attempt_id: attempt.attempt_id,
            timestamp: clock.now(),
            rating,
            source: attempt.source,
            hint_used: attempt.hint_used,
            correctness: attempt.correctness,
            wrong_answers: attempt.wrong_answers,
            scheduler: scheduler.identity(),
        };
        Ok(ReviewProposal::Append(ReviewUpdate {
            entry: ReviewEntry::Review(event),
            schedule: self.replay(event.puzzle_id, scheduler, clock.now(), Some(event), None),
        }))
    }

    pub fn undo(
        &self,
        target: ReviewEventId,
        event_id: ReviewEventId,
        scheduler: &Scheduler,
        clock: ReviewClock,
    ) -> Result<ReviewProposal, TrainerError> {
        if let Some(entry) = self.entries.get(&event_id).copied() {
            return match entry {
                ReviewEntry::Correction(correction) if correction.target == target => {
                    Ok(ReviewProposal::AlreadyRecorded(entry))
                }
                _ => Err(TrainerError::EventConflict),
            };
        }
        let Some(ReviewEntry::Review(review)) = self.entries.get(&target) else {
            return Err(TrainerError::CorrectionConflict);
        };
        // The target establishes causality even if an imported timestamp is ahead
        // of the clock. Preserve the correction’s own observed time.
        let correction = ReviewCorrection {
            record_version: REVIEW_ENTRY_VERSION,
            event_id,
            puzzle_id: review.puzzle_id,
            timestamp: clock.now(),
            target,
        };
        self.validate_correction(correction)?;
        Ok(ReviewProposal::Append(ReviewUpdate {
            entry: ReviewEntry::Correction(correction),
            schedule: self.replay(review.puzzle_id, scheduler, clock.now(), None, Some(target)),
        }))
    }

    fn validate_correction(&self, correction: ReviewCorrection) -> Result<(), TrainerError> {
        if correction.record_version != REVIEW_ENTRY_VERSION {
            return Err(TrainerError::UnknownVersion);
        }
        let Some(ReviewEntry::Review(review)) = self.entries.get(&correction.target) else {
            return Err(TrainerError::CorrectionConflict);
        };
        if correction.puzzle_id != review.puzzle_id || self.corrections.contains(&correction.target)
        {
            return Err(TrainerError::CorrectionConflict);
        }
        Ok(())
    }

    fn reviews_for(&self, puzzle: PuzzleId) -> impl Iterator<Item = ReviewEvent> + '_ {
        let first = (puzzle, UtcSeconds(0), ReviewEventId([0; 16]));
        let last = (puzzle, UtcSeconds(super::MAX_UTC), ReviewEventId([255; 16]));
        self.order
            .range(first..=last)
            .map(|(_, review)| *review)
            .filter(|review| !self.corrections.contains(&review.event_id))
    }

    fn replay(
        &self,
        puzzle: PuzzleId,
        scheduler: &Scheduler,
        as_of: UtcSeconds,
        extra: Option<ReviewEvent>,
        excluded: Option<ReviewEventId>,
    ) -> Option<PuzzleSchedule> {
        let mut extra = extra;
        let mut schedule = None;
        let advance = |previous: Option<PuzzleSchedule>, review: ReviewEvent| {
            Some(scheduler.step(
                previous.as_ref(),
                review.timestamp.min(as_of),
                review.rating,
            ))
        };
        for review in self
            .reviews_for(puzzle)
            .filter(|review| Some(review.event_id) != excluded)
        {
            if extra.is_some_and(|event| {
                (event.timestamp, event.event_id) < (review.timestamp, review.event_id)
            }) && let Some(event) = extra.take()
            {
                schedule = advance(schedule, event);
            }
            schedule = advance(schedule, review);
        }
        if let Some(event) = extra {
            schedule = advance(schedule, event);
        }
        schedule
    }

    pub(super) fn active_days(&self, today: i64) -> impl Iterator<Item = (i64, bool)> + '_ {
        let mut previous = None;
        self.order.values().filter_map(move |review| {
            if self.corrections.contains(&review.event_id) {
                return None;
            }
            let introduced = previous != Some(review.puzzle_id);
            previous = Some(review.puzzle_id);
            Some((review.timestamp.utc_day().min(today), introduced))
        })
    }

    /// Preview a cache rebuild under a candidate scheduler without changing activated settings.
    /// Keep the original scheduler configuration and use the same log for rollback.
    pub fn preview_migration(
        &self,
        puzzle_id: PuzzleId,
        before: &Scheduler,
        candidate: &Scheduler,
        as_of: UtcSeconds,
    ) -> ScheduleMigration {
        ScheduleMigration {
            puzzle_id,
            as_of,
            from: before.identity(),
            to: candidate.identity(),
            before: self.rebuild(puzzle_id, before, as_of),
            after: self.rebuild(puzzle_id, candidate, as_of),
        }
    }
}

/// Rebuild preview for a single card. Task 15 will commit the candidate with revision checks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScheduleMigration {
    pub puzzle_id: PuzzleId,
    pub as_of: UtcSeconds,
    pub from: SchedulerIdentity,
    pub to: SchedulerIdentity,
    pub before: Option<PuzzleSchedule>,
    pub after: Option<PuzzleSchedule>,
}
