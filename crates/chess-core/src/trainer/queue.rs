use std::collections::BTreeSet;

use super::{
    PuzzleId, ReviewClock, ReviewLog, SECONDS_PER_DAY, Scheduler, TrainerError, UtcSeconds,
};

pub const MAX_QUEUE_PAGE: u16 = 200;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct QueueLimits {
    pub daily_new: u16,
    pub daily_grades: Option<u16>,
    pub page_size: u16,
    /// Zero disables review ahead. The horizon is relative to the effective UTC time.
    pub ahead_days: u16,
}

impl Default for QueueLimits {
    fn default() -> Self {
        Self {
            daily_new: 20,
            daily_grades: None,
            page_size: 50,
            ahead_days: 0,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct TrainingCounts {
    pub due_now: usize,
    pub due_today: usize,
    pub new_available: usize,
    pub reviewed_today: usize,
    pub introduced_today: usize,
    pub consecutive_review_days: u64,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct TrainerQueue {
    pub due: Vec<PuzzleId>,
    pub new: Vec<PuzzleId>,
    pub ahead: Vec<PuzzleId>,
    pub counts: TrainingCounts,
}

impl ReviewLog {
    /// Derive queues from the active scheduler and immutable history. The catalog
    /// includes older puzzles with no recorded reviews.
    pub fn queue(
        &self,
        catalog: &BTreeSet<PuzzleId>,
        scheduler: &Scheduler,
        clock: ReviewClock,
        limits: QueueLimits,
    ) -> Result<TrainerQueue, TrainerError> {
        if !(1..=MAX_QUEUE_PAGE).contains(&limits.page_size)
            || limits.daily_new > 1000
            || limits.daily_grades.is_some_and(|limit| limit > 5000)
            || limits.ahead_days > 3650
        {
            return Err(TrainerError::InvalidLimits);
        }

        let now = clock.now();
        let today = now.utc_day();
        let mut days = BTreeSet::new();
        let mut counts = TrainingCounts::default();
        for (day, introduced) in self.active_days(today) {
            days.insert(day);
            if day == today {
                counts.reviewed_today += 1;
                counts.introduced_today += usize::from(introduced);
            }
        }

        let mut streak_day = if days.contains(&today) {
            today
        } else {
            today - 1
        };
        while days.contains(&streak_day) {
            counts.consecutive_review_days += 1;
            streak_day -= 1;
        }

        let page_size = usize::from(limits.page_size);
        let slots = limits.daily_grades.map_or(page_size, |max| {
            page_size.min(usize::from(max).saturating_sub(counts.reviewed_today))
        });
        let new_slots =
            slots.min(usize::from(limits.daily_new).saturating_sub(counts.introduced_today));
        let horizon = now.after(i64::from(limits.ahead_days) * SECONDS_PER_DAY);
        let mut due = BTreeSet::new();
        let mut new = Vec::new();
        let mut ahead = BTreeSet::new();
        for &id in catalog {
            let Some(schedule) = self.rebuild(id, scheduler, now) else {
                counts.new_available += 1;
                if new.len() < new_slots {
                    new.push(id);
                }
                continue;
            };
            counts.due_today += usize::from(schedule.due_at.utc_day() <= today);
            if schedule.due_at <= now {
                counts.due_now += 1;
                keep_soonest(&mut due, (schedule.due_at, id), slots);
            } else if schedule.due_at <= horizon {
                keep_soonest(&mut ahead, (schedule.due_at, id), slots);
            }
        }
        new.truncate(slots - due.len());
        Ok(TrainerQueue {
            ahead: ahead
                .into_iter()
                .take(slots - due.len() - new.len())
                .map(|(_, id)| id)
                .collect(),
            due: due.into_iter().map(|(_, id)| id).collect(),
            new,
            counts,
        })
    }
}

fn keep_soonest(
    queue: &mut BTreeSet<(UtcSeconds, PuzzleId)>,
    card: (UtcSeconds, PuzzleId),
    slots: usize,
) {
    if slots > 0 {
        queue.insert(card);
        if queue.len() > slots {
            queue.pop_last();
        }
    }
}
