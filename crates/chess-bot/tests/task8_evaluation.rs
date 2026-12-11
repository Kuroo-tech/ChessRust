use std::{collections::HashMap, num::NonZeroU32};

use chess_bot::{
    EvaluationFallback, Evaluator, SCALAR_EVAL_VERSION, SearchBudget, SearchHistory, SearchSignal,
    search,
};
use chess_core::*;

const PRESET: RealtimePreset = RealtimePreset::Blitz3_2;

fn fixed() -> SearchSignal {
    SearchSignal {
        now: MonotonicMs(0),
        cancelled: false,
    }
}

#[test]
fn unavailable_local_models_fall_back_before_a_job_and_do_not_warm_its_tt() {
    let budget = SearchBudget {
        max_nodes: 12_000,
        max_depth: 5,
        ..SearchBudget::default()
    };
    for position in [
        Position::default(),
        Position::chess960(ScharnaglIndex::new(333).unwrap()),
    ] {
        let history = SearchHistory::new(&position);
        let baseline = search(&history, budget, fixed).unwrap();
        assert_eq!(baseline.versions.evaluator, SCALAR_EVAL_VERSION);
        assert_eq!(baseline.versions.network, None);
        assert!(baseline.tt_hits > 0);
        for (version, asset, expected) in [
            (None, None, None),
            (Some(SCALAR_EVAL_VERSION), None, None),
            (
                Some("nnue-unavailable"),
                None,
                Some(EvaluationFallback::UnavailableEvaluator),
            ),
            (
                Some("nnue-unavailable"),
                Some(b"\xfftruncated" as &[u8]),
                Some(EvaluationFallback::UnqualifiedModel),
            ),
            (
                Some(SCALAR_EVAL_VERSION),
                Some(b"" as &[u8]),
                Some(EvaluationFallback::UnqualifiedModel),
            ),
        ] {
            let (selected, fallback) = Evaluator::for_practice(version, asset);
            assert_eq!(fallback, expected);
            let result = selected.search(&history, budget, fixed).unwrap();
            assert_eq!(result, baseline);
        }
    }
}

#[test]
fn review_cache_keys_reject_a_different_evaluator_or_model() {
    let current = Evaluator::default().versions();
    let cache = HashMap::from([(current, "cached score")]);
    assert_eq!(cache.get(&current), Some(&"cached score"));

    let changed_evaluator = chess_bot::SearchVersions {
        evaluator: "different-version",
        ..current
    };
    let changed_model = chess_bot::SearchVersions {
        network: Some("different-model"),
        ..current
    };
    assert_eq!(cache.get(&changed_evaluator), None);
    assert_eq!(cache.get(&changed_model), None);
    assert_ne!(changed_evaluator, changed_model);
}

fn ranked_human() -> RankedHuman {
    let account = AccountRating::try_from(AccountRatingDto {
        id: AccountId([1; 16]),
        rating: Rating::INITIAL,
        rated_games: 0,
        revision: 0,
    })
    .unwrap();
    RankedHuman::new(
        account,
        AccountEligibility {
            authenticated: true,
            verified: true,
            agreed: true,
            blocked: false,
        },
    )
    .unwrap()
}

#[test]
fn ranked_pins_reject_old_evaluators_and_unavailable_models_in_both_variants() {
    let revision = NonZeroU32::MIN;
    let compatible = BotPolicyVersions {
        anchor: revision,
        strength: revision,
        evaluator: revision,
        model: None,
        book: None,
        runtime: BotRuntime::Compat,
        time: revision,
    };
    let start960 = Chess960Start::random(8, || 1478).unwrap();
    for (start, position) in [
        (RankedStart::Standard, Position::default()),
        (
            RankedStart::Chess960(start960),
            Position::chess960(start960.index()),
        ),
    ] {
        let terms = RankedTerms::new(
            GameId(82),
            RankedFormat::Ai,
            RankedTime::Realtime(PRESET),
            start,
        )
        .unwrap();
        for (versions, supported) in [
            (compatible, true),
            (
                BotPolicyVersions {
                    evaluator: revision.checked_add(1).unwrap(),
                    ..compatible
                },
                false,
            ),
            (
                BotPolicyVersions {
                    model: Some(revision),
                    ..compatible
                },
                false,
            ),
        ] {
            let anchor = BotAnchor::new(
                BotId([2; 16]),
                Rating::INITIAL,
                position.variant(),
                PRESET,
                AnchorQualification::Qualified(versions),
            );
            let snapshot = RankedSnapshot::ai(
                terms,
                ranked_human(),
                Color::White,
                anchor,
                Admission {
                    assisted: false,
                    prior_against_opponent: 0,
                },
                OpponentLimits::default(),
            )
            .unwrap();
            let pinned = Evaluator::for_ranked(&snapshot);
            assert_eq!(pinned.is_some(), supported);
            if let Some(pinned) = pinned {
                let mut history = SearchHistory::new(&position);
                let budget = SearchBudget {
                    max_nodes: 2_000,
                    ..SearchBudget::default()
                };
                let first = pinned.search(&history, budget, fixed).unwrap();
                history.play(first.best_move.unwrap()).unwrap();
                let next = Evaluator::for_ranked(&snapshot).unwrap();
                assert_eq!(
                    next.search(&history, budget, fixed).unwrap().versions,
                    first.versions
                );
            }

            let request = chess_bot::AiRequest {
                variant: position.variant(),
                play: chess_bot::AiPlay::Ranked {
                    confirmed: Rating::INITIAL,
                    preset: PRESET,
                },
                choice: chess_bot::AiChoice::Challenge(anchor.id()),
                color: chess_bot::ColorChoice::White,
                previous_bot: None,
            };
            let roster = [chess_bot::AiCandidate {
                id: anchor.id(),
                variant: position.variant(),
                practice_target: Rating::INITIAL,
                anchors: &[anchor],
            }];
            let selection = chess_bot::select_ai(request, &roster, [0; 32]).unwrap();
            assert_eq!(
                matches!(selection, chess_bot::AiSelection::Selected(_)),
                supported
            );
        }
    }
}
