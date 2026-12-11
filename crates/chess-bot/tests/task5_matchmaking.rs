use std::num::NonZeroU32;

use chess_bot::*;
use chess_core::*;

fn bot(id: u8) -> BotId {
    BotId([id; 16])
}

fn candidate(id: u8, rating: u16) -> AiCandidate<'static> {
    AiCandidate {
        id: bot(id),
        variant: Variant::Standard,
        practice_target: Rating::new(rating).unwrap(),
        anchors: &[],
    }
}

fn seed(n: u64) -> [u8; 32] {
    let mut bytes = [0; 32];
    bytes[..8].copy_from_slice(&n.to_le_bytes());
    bytes
}

fn practice() -> AiRequest {
    AiRequest {
        variant: Variant::Standard,
        play: AiPlay::Practice {
            last_confirmed: None,
        },
        choice: AiChoice::Matchmake,
        color: ColorChoice::Random,
        previous_bot: None,
    }
}

fn selected(result: AiSelection) -> AiMatch {
    let AiSelection::Selected(game) = result else {
        panic!("expected AI selection");
    };
    game
}

#[test]
fn seeded_10000_selection_distribution_disjoint_bands_and_roster_order() {
    let roster = [
        candidate(1, 1100),
        candidate(2, 1300),
        candidate(3, 1099),
        candidate(4, 1400),
        candidate(5, 1401),
    ];
    let mut reverse = roster;
    reverse.reverse();
    let mut near = 0;
    let mut far = 0;
    let mut white = 0;
    for n in 0..10_000 {
        let selection = select_ai(practice(), &roster, seed(n)).unwrap();
        assert_eq!(selection, select_ai(practice(), &reverse, seed(n)).unwrap());
        let game = selected(selection);
        assert_eq!(game.anchor, None);
        assert_eq!(game.target, Rating::INITIAL);
        assert_eq!(game.route, AiRoute::RequestedBand);
        assert_ne!(game.bot, bot(5));
        assert!((250..=800).contains(&game.presentation_ms));
        assert_eq!(game.requested_band, AiBand::for_gap(game.gap));
        match game.requested_band.unwrap() {
            AiBand::Within100 => {
                assert!(game.gap <= 100);
                near += 1;
            }
            AiBand::Over100Through200 => {
                assert!((101..=200).contains(&game.gap));
                far += 1;
            }
        }
        white += usize::from(game.human_color == Color::White);
    }
    assert!((8850..=9150).contains(&near), "{near}/{far}");
    assert!((4750..=5250).contains(&white), "{white}");
    println!(
        "10,000 distinct seeds | near={near}, outer={far}, White={white}, Black={}",
        10_000 - white
    );
}

#[test]
fn fallback_rematch_challenge_and_qualified_anchor_filters() {
    let request = AiRequest {
        color: ColorChoice::Rematch {
            previous_human_color: Color::White,
        },
        previous_bot: Some(bot(1)),
        ..practice()
    };
    let roster = [candidate(1, 1200), candidate(2, 1250), candidate(3, 1350)];
    let matched = (0..50)
        .map(|i| selected(select_ai(request, &roster, seed(i)).unwrap()))
        .find(|game| game.requested_band == Some(AiBand::Within100))
        .unwrap();
    assert_eq!(matched.bot, bot(2));
    assert_eq!(matched.human_color, Color::Black);
    assert_eq!(AiBand::for_gap(100), Some(AiBand::Within100));
    assert_eq!(AiBand::for_gap(101), Some(AiBand::Over100Through200));
    assert_eq!(AiBand::for_gap(200), Some(AiBand::Over100Through200));
    assert_eq!(AiBand::for_gap(201), None);

    let outer_only = [candidate(3, 1350)];
    for n in 0..64 {
        let game = selected(select_ai(practice(), &outer_only, seed(n)).unwrap());
        assert_eq!(game.bot, bot(3));
        let expected_route = if game.requested_band == Some(AiBand::Within100) {
            AiRoute::OtherBand
        } else {
            AiRoute::RequestedBand
        };
        assert_eq!(game.route, expected_route);
    }
    let absent = [candidate(7, 1700), candidate(8, 1700), candidate(9, 1800)];
    let fallback = selected(
        select_ai(
            AiRequest {
                previous_bot: Some(bot(7)),
                ..practice()
            },
            &absent,
            seed(10),
        )
        .unwrap(),
    );
    assert_eq!(
        (fallback.route, fallback.bot),
        (AiRoute::WidenedPractice, bot(8))
    );
    let challenge = selected(
        select_ai(
            AiRequest {
                choice: AiChoice::Challenge(bot(9)),
                ..practice()
            },
            &absent,
            seed(10),
        )
        .unwrap(),
    );
    assert_eq!(
        (challenge.route, challenge.bot, challenge.requested_band),
        (AiRoute::Challenge, bot(9), None)
    );
    assert_eq!(
        select_ai(practice(), &[], seed(0)),
        Ok(AiSelection::Unavailable)
    );

    let prefs = AiRequest {
        play: AiPlay::Practice {
            last_confirmed: Some(Rating::new(1400).unwrap()),
        },
        ..practice()
    };
    assert_eq!(
        selected(select_ai(prefs, &outer_only, seed(6)).unwrap())
            .target
            .get(),
        1400
    );

    let ranked = AiRequest {
        play: AiPlay::Ranked {
            confirmed: Rating::INITIAL,
            preset: RealtimePreset::Blitz3_2,
        },
        ..practice()
    };
    let version = NonZeroU32::MIN;
    let qualified = AnchorQualification::Qualified(BotPolicyVersions {
        anchor: version,
        strength: version,
        evaluator: version,
        book: None,
        model: None,
        runtime: BotRuntime::Compat,
        time: version,
    });
    let mk_anchor = |id, value, preset, qualifier| {
        BotAnchor::new(
            bot(id),
            Rating::new(value).unwrap(),
            Variant::Standard,
            preset,
            qualifier,
        )
    };
    let no = [mk_anchor(
        1,
        1200,
        RealtimePreset::Blitz3_2,
        AnchorQualification::PracticeOnly,
    )];
    let wrong = [mk_anchor(2, 1200, RealtimePreset::Rapid10_0, qualified)];
    let right = [mk_anchor(3, 1330, RealtimePreset::Blitz3_2, qualified)];
    let bots = [
        AiCandidate {
            anchors: &no,
            ..candidate(1, 1200)
        },
        AiCandidate {
            anchors: &wrong,
            ..candidate(2, 1200)
        },
        AiCandidate {
            anchors: &right,
            ..candidate(3, 1700)
        },
    ];
    assert_eq!(
        select_ai(ranked, &bots[..2], seed(5)),
        Ok(AiSelection::OfferPractice)
    );
    assert_eq!(
        select_ai(ranked, &[], seed(5)),
        Ok(AiSelection::OfferPractice)
    );
    let picked = selected(select_ai(ranked, &bots, seed(5)).unwrap());
    assert_eq!(
        (picked.bot, picked.gap, picked.anchor),
        (bot(3), 130, Some(right[0]))
    );
    assert_eq!(
        select_ai(
            practice(),
            &[candidate(1, 1200), candidate(1, 1300)],
            seed(1)
        ),
        Err(AiMatchError::DuplicateBot)
    );
}
