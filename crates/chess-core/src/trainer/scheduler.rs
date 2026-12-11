use libm::{exp, pow};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::{SECONDS_PER_DAY, TrainerError, UtcSeconds};

pub const FSRS6_VERSION: u16 = 1;
const MIN_STABILITY: f64 = 0.001;

// FSRS-6 default coefficients and published weight ranges, checked against Py-FSRS 6.3.0.
const DEFAULT_WEIGHTS: [f64; 21] = [
    0.212, 1.2931, 2.3065, 8.2956, 6.4133, 0.8334, 3.0194, 0.001, 1.8722, 0.1666, 0.796, 1.4835,
    0.0614, 0.2629, 1.6483, 0.6014, 1.8729, 0.5425, 0.0912, 0.0658, 0.1542,
];
const LOWER: [f64; 21] = [
    MIN_STABILITY,
    MIN_STABILITY,
    MIN_STABILITY,
    MIN_STABILITY,
    1.,
    0.001,
    0.001,
    0.001,
    0.,
    0.,
    0.001,
    0.001,
    0.001,
    0.001,
    0.,
    0.,
    1.,
    0.,
    0.,
    0.,
    0.1,
];
const UPPER: [f64; 21] = [
    100., 100., 100., 100., 10., 4., 4., 0.75, 4.5, 0.8, 3.5, 5., 0.25, 0.9, 4., 1., 6., 2., 2.,
    0.8, 0.8,
];

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Grade {
    Again = 1,
    Hard = 2,
    Good = 3,
    Easy = 4,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SchedulerParameters {
    pub scheduler_version: u16,
    pub weights: [f64; 21],
    pub desired_retention: f64,
    pub maximum_interval_days: u16,
}

impl Default for SchedulerParameters {
    fn default() -> Self {
        Self {
            scheduler_version: FSRS6_VERSION,
            weights: DEFAULT_WEIGHTS,
            desired_retention: 0.90,
            maximum_interval_days: 3650,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SchedulerIdentity {
    pub version: u16,
    pub params_hash: [u8; 32],
}

#[derive(Clone, Debug)]
pub struct Scheduler {
    params: SchedulerParameters,
    identity: SchedulerIdentity,
    decay: f64,
    factor: f64,
}

impl Scheduler {
    pub fn new(mut params: SchedulerParameters) -> Result<Self, TrainerError> {
        if params.scheduler_version != FSRS6_VERSION {
            return Err(TrainerError::UnknownVersion);
        }
        if !(0.70..=0.99).contains(&params.desired_retention)
            || !(1..=3650).contains(&params.maximum_interval_days)
            || params
                .weights
                .iter()
                .enumerate()
                .any(|(i, weight)| !(LOWER[i]..=UPPER[i]).contains(weight))
        {
            return Err(TrainerError::InvalidParameters);
        }

        let mut hash = Sha256::new();
        hash.update(b"chessrust/fsrs-6/days");
        hash.update(params.scheduler_version.to_be_bytes());
        for weight in &mut params.weights {
            if *weight == 0.0 {
                *weight = 0.0; // Canonicalize the alternate IEEE signed-zero encoding.
            }
            hash.update(weight.to_be_bytes());
        }
        hash.update(params.desired_retention.to_be_bytes());
        hash.update(params.maximum_interval_days.to_be_bytes());
        let identity = SchedulerIdentity {
            version: params.scheduler_version,
            params_hash: hash.finalize().into(),
        };
        let decay = -params.weights[20];
        Ok(Self {
            params,
            identity,
            decay,
            factor: pow(0.9, decay.recip()) - 1.0,
        })
    }

    pub fn parameters(&self) -> &SchedulerParameters {
        &self.params
    }

    pub fn identity(&self) -> SchedulerIdentity {
        self.identity
    }

    fn initial_difficulty(&self, grade: Grade) -> f64 {
        self.params.weights[4] + 1.0 - exp(self.params.weights[5] * (f64::from(grade as u8) - 1.0))
    }

    fn memory(&self, old: Option<&PuzzleSchedule>, at: UtcSeconds, grade: Grade) -> (f64, f64) {
        let w = &self.params.weights;
        let g = f64::from(grade as u8);
        let Some(old) = old else {
            return (
                w[usize::from(grade as u8) - 1],
                self.initial_difficulty(grade).clamp(1.0, 10.0),
            );
        };
        let (s, d) = (old.stability_days, old.difficulty);
        let days = (at.0 - old.last_review.0).max(0) / SECONDS_PER_DAY;
        let stability = if days == 0 {
            let gain = exp(w[17] * (g - 3.0 + w[18])) * pow(s, -w[19]);
            s * match grade {
                Grade::Good | Grade::Easy => gain.max(1.0),
                Grade::Again | Grade::Hard => gain,
            }
        } else {
            let r = pow(1.0 + self.factor * days as f64 / s, self.decay);
            match grade {
                Grade::Again => {
                    let forget = w[11]
                        * pow(d, -w[12])
                        * (pow(s + 1.0, w[13]) - 1.0)
                        * exp((1.0 - r) * w[14]);
                    forget.min(s / exp(w[17] * w[18]))
                }
                _ => {
                    let modifier = match grade {
                        Grade::Hard => w[15],
                        Grade::Easy => w[16],
                        _ => 1.0,
                    };
                    s * (1.0
                        + exp(w[8])
                            * (11.0 - d)
                            * pow(s, -w[9])
                            * (exp((1.0 - r) * w[10]) - 1.0)
                            * modifier)
                }
            }
        };
        let damped = d - (10.0 - d) * w[6] * (g - 3.0) / 9.0;
        let difficulty = w[7] * self.initial_difficulty(Grade::Easy) + (1.0 - w[7]) * damped;
        (stability.max(MIN_STABILITY), difficulty.clamp(1.0, 10.0))
    }

    pub(super) fn step(
        &self,
        old: Option<&PuzzleSchedule>,
        at: UtcSeconds,
        grade: Grade,
    ) -> PuzzleSchedule {
        let (stability_days, difficulty) = self.memory(old, at, grade);
        let interval = stability_days / self.factor
            * (pow(self.params.desired_retention, self.decay.recip()) - 1.0);
        // FSRS whole-day scheduling, ties to even. No fuzz, learning steps or wall-clock reads.
        let days = interval
            .round_ties_even()
            .clamp(1.0, f64::from(self.params.maximum_interval_days)) as i64;
        let (reps, lapses) = old.map_or((1, 0), |value| {
            (
                value.reps + 1,
                value.lapses + u64::from(grade == Grade::Again),
            )
        });
        PuzzleSchedule {
            difficulty,
            stability_days,
            due_at: at.after(days * SECONDS_PER_DAY),
            last_review: at,
            reps,
            lapses,
            scheduler: self.identity,
        }
    }
}

/// Derived cache. Rebuild from the log rather than trusting imported schedule data.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PuzzleSchedule {
    pub difficulty: f64,
    pub stability_days: f64,
    pub due_at: UtcSeconds,
    pub last_review: UtcSeconds,
    pub reps: u64,
    pub lapses: u64,
    pub scheduler: SchedulerIdentity,
}
