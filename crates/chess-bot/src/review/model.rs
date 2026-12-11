use chess_core::Color;

use super::{LineEvidence, MateEvidence};
use crate::{Eval, ScoreBound};

pub const WIN_MODEL_VERSION: u16 = 1;
pub const CLASSIFIER_VERSION: u16 = 1;
pub const ACCURACY_VERSION: u16 = 1;
pub const CONFIDENCE_VERSION: u16 = 1;

const THRESHOLDS: [(f64, MoveClass); 4] = [
    (0.01, MoveClass::Best),
    (0.03, MoveClass::Accurate),
    (0.08, MoveClass::Inaccuracy),
    (0.18, MoveClass::Mistake),
];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MoveClass {
    Best,
    Accurate,
    Inaccuracy,
    Mistake,
    Blunder,
}

/// ChessRust v1 expected score proxy. No calibrated W/D/L distribution is implied.
pub fn expected_score_v1(line: &LineEvidence, mover: Color) -> Option<f64> {
    expected_score(line.mover_score, line.bound, line.mate, mover)
}

pub(super) fn expected_score(
    eval: Eval,
    bound: ScoreBound,
    mate: MateEvidence,
    mover: Color,
) -> Option<f64> {
    if bound != ScoreBound::Exact {
        return None;
    }
    match eval {
        Eval::Cp(cp) => {
            Some(1.0 / (1.0 + 10.0_f64.powf(-f64::from(cp.clamp(-2000, 2000)) / 400.0)))
        }
        Eval::Mate { side, .. } if mate == MateEvidence::Verified => {
            Some(if mover == side { 1.0 } else { 0.0 })
        }
        Eval::Mate { .. } => None,
    }
}

pub(super) fn classify(loss: f64, same_move: bool) -> MoveClass {
    if same_move {
        return MoveClass::Best;
    }
    THRESHOLDS
        .into_iter()
        .find_map(|(threshold, class)| (loss <= threshold).then_some(class))
        .unwrap_or(MoveClass::Blunder)
}

pub(super) fn near_boundary(loss: f64) -> bool {
    THRESHOLDS
        .iter()
        .any(|(threshold, _)| (loss - threshold).abs() <= 0.01 + f64::EPSILON)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Coverage {
    pub classified: usize,
    pub eligible: usize,
    pub accuracy: Option<f64>,
}

pub(super) fn accuracy(total_loss: f64, classified: usize, eligible: usize) -> Coverage {
    Coverage {
        classified,
        eligible,
        accuracy: (classified != 0).then(|| 100.0 * (-4.0 * total_loss / classified as f64).exp()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thresholds_proxy_bounds_and_accuracy() {
        for (loss, class) in THRESHOLDS {
            assert_eq!(classify(loss, false), class);
            assert_ne!(classify(loss.next_up(), false), class);
            assert!(near_boundary(loss));
        }
        assert_eq!(classify(0.181, false), MoveClass::Blunder);
        assert!(!near_boundary(0.13));
        let w = |cp, bound| expected_score(Eval::Cp(cp), bound, MateEvidence::None, Color::White);
        assert_eq!(w(0, ScoreBound::Exact), Some(0.5));
        assert_eq!(w(400, ScoreBound::Upper), None);
        assert_eq!(w(400, ScoreBound::Lower), None);
        assert_eq!(w(400, ScoreBound::Exact), Some(10.0 / 11.0));
        assert_eq!(w(-400, ScoreBound::Exact), Some(1.0 / 11.0));
        assert_eq!(w(5200, ScoreBound::Exact), w(2000, ScoreBound::Exact));
        assert_eq!(accuracy(0.0, 0, 4).accuracy, None);
        assert_eq!(accuracy(0.0, 1, 4).accuracy, Some(100.0));
    }
}
