use std::collections::BTreeSet;

use chess_bot::{universe::*, *};
use chess_core::{universe::*, *};

fn request(variant: Variant) -> AiRequest {
    AiRequest {
        variant,
        play: AiPlay::Practice {
            last_confirmed: None,
        },
        choice: AiChoice::Matchmake,
        color: ColorChoice::White,
        previous_bot: None,
    }
}

fn apply(game: &mut PracticeGame, action: Action) {
    let game = game.game_mut();
    game.apply(GameCommand {
        game_id: game.id(),
        expected_revision: game.revision(),
        now: MonotonicMs(1_001),
        action,
    })
    .unwrap();
}

#[test]
fn roster_selection_preserves_branch_color_and_anchor_admission() {
    let favorite = ROSTER[1].id;
    for variant in [Variant::Standard, Variant::Chess960] {
        let mut inner = 0;
        let mut favorites = [0; 2];
        for n in 0_u64..10_000 {
            let mut seed = [0; 32];
            seed[..8].copy_from_slice(&n.to_le_bytes());
            for (index, stars) in [BTreeSet::new(), BTreeSet::from([favorite])]
                .iter()
                .enumerate()
            {
                let found = select_roster(request(variant), None, stars, seed).unwrap();
                let AiSelection::Selected(game) = found else {
                    panic!("expected practice selection")
                };
                assert_eq!(
                    found,
                    select_roster(request(variant), None, stars, seed).unwrap()
                );
                assert_eq!(game.route, AiRoute::RequestedBand);
                assert_eq!(game.requested_band, AiBand::for_gap(game.gap));
                assert!(game.anchor.is_none());
                assert!((250..=800).contains(&game.presentation_ms));
                inner += usize::from(index == 0 && game.requested_band == Some(AiBand::Within100));
                favorites[index] += usize::from(game.bot == favorite);
            }
        }
        assert!((8850..=9150).contains(&inner));
        assert!(favorites[1] > favorites[0] * 3 / 2);
        for preset in RealtimePreset::ALL {
            let ranked = AiPlay::Ranked {
                confirmed: Rating::INITIAL,
                preset,
            };
            for choice in [AiChoice::Matchmake, AiChoice::Challenge(favorite)] {
                assert_eq!(
                    select_roster(
                        AiRequest {
                            play: ranked,
                            choice,
                            ..request(variant)
                        },
                        Some(preset),
                        &BTreeSet::new(),
                        [0; 32]
                    ),
                    Ok(AiSelection::OfferPractice)
                );
            }
            assert!(ROSTER.iter().all(|bot| bot.supports(variant, Some(preset))));
        }
        println!(
            "{variant:?}: inner {inner}, outer {}, favorite picks {} → {}",
            10000 - inner,
            favorites[0],
            favorites[1]
        );
    }
}

#[test]
fn direct_challenge_cancel_rematch_and_personal_records() {
    let bot = &ROSTER[0];
    let mut profiles = OpponentProfiles::default();
    assert!(profiles.rivals().is_empty());
    profiles.set_favorite(bot.id, true).unwrap();
    assert!(profiles.set_favorite(BotId([0; 16]), true).is_err());
    for (number, variant) in [Variant::Standard, Variant::Chess960]
        .into_iter()
        .enumerate()
    {
        let id = GameId(number as u128 + 1);
        let challenge = || {
            PendingPractice::new(
                AiRequest {
                    choice: AiChoice::Challenge(bot.id),
                    ..request(variant)
                },
                Some(RealtimePreset::Blitz3_2),
                id,
                [124; 32],
                MonotonicMs(0),
                profiles.favorites(),
            )
            .unwrap()
        };
        assert_eq!(challenge().match_details().requested_band, None);
        assert_eq!(challenge().match_details().route, AiRoute::Challenge);
        assert_eq!(
            challenge().start(MonotonicMs(0)).err(),
            Some(PracticeError::Clock)
        );
        let mut game = challenge().start(MonotonicMs(1_000)).unwrap();
        assert_eq!(game.game().id(), id);
        assert_eq!(game.game().variant(), variant);
        assert!(!game.game().is_ranked());
        assert_eq!(game.opponent().id(), bot.id);
        assert_eq!(
            game.rematch(GameId(124), [1; 32], MonotonicMs(1_000)).err(),
            Some(PracticeError::Unavailable)
        );
        assert_eq!(
            profiles.record_completed(game.game(), game.opponent().clone(), game.human()),
            Err(ProfileError::Unfinished)
        );
        apply(&mut game, Action::Resign { side: Color::White });
        profiles
            .record_completed(game.game(), game.opponent().clone(), game.human())
            .unwrap();
        profiles
            .record_completed(game.game(), game.opponent().clone(), game.human())
            .unwrap();
        assert_eq!(profiles.head_to_head(bot.id, variant).losses, 1);
        assert_eq!(
            game.rematch(id, [1; 32], MonotonicMs(1_001)).err(),
            Some(PracticeError::InvalidId)
        );
        let new_id = GameId(id.0 + 10);
        let rematch = game
            .rematch(new_id, [1; 32], MonotonicMs(1_001))
            .unwrap()
            .start(MonotonicMs(2_000))
            .unwrap();
        assert_eq!(rematch.opponent().id(), bot.id);
        assert_eq!(rematch.human(), Color::Black);
        assert_eq!(rematch.game().id(), new_id);
        assert_eq!(rematch.game().variant(), variant);
        assert!(rematch.game().clock().is_some());
    }
    let json = profiles.encode().unwrap();
    let reopened = OpponentProfiles::decode(&json).unwrap();
    assert_eq!(json, reopened.encode().unwrap());
    assert_eq!(reopened.rivals(), [bot.id]);
    assert!(reopened.favorites().contains(&bot.id));
    assert_eq!(reopened.head_to_head(bot.id, Variant::Chess960).losses, 1);
    assert!(OpponentProfiles::decode(&json.replacen("scalar-hce-1", "bogus", 1)).is_err());
    assert!(
        OpponentProfiles::decode(&json.replacen(
            "\"anchor_version\":null",
            "\"anchor_version\":3",
            1
        ))
        .is_err()
    );
}
