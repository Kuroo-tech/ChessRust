use std::num::NonZeroU32;

use chess_core::*;

const ID: GameId = GameId(501);
const ALLOW: AccountEligibility = AccountEligibility {
    authenticated: true,
    verified: true,
    agreed: true,
    blocked: false,
};
const ADMISSION: Admission = Admission {
    assisted: false,
    prior_against_opponent: 0,
};
const PRESET: RealtimePreset = RealtimePreset::Blitz3_2;

fn account(id: u8, value: u16, count: u32) -> AccountRating {
    AccountRating::try_from(AccountRatingDto {
        id: AccountId([id; 16]),
        rating: Rating::new(value).unwrap(),
        rated_games: count,
        revision: u64::from(count) + 3,
    })
    .unwrap()
}

fn human(id: u8, value: u16, count: u32) -> RankedHuman {
    RankedHuman::new(account(id, value, count), ALLOW).unwrap()
}

fn ordinary(action: Action, game: &ChessGame, now: u64) -> GameCommand {
    GameCommand {
        game_id: game.id(),
        expected_revision: game.revision(),
        now: MonotonicMs(now),
        action,
    }
}

fn play(uci: &str, game: &ChessGame) -> Action {
    Action::Play {
        mv: game.position().parse_uci(uci).unwrap(),
        provenance: MoveProvenance::Human,
    }
}

fn conclude(game: &mut ChessGame, score: RatedScore) {
    let (action, offer) = match score {
        RatedScore::Win => (Action::Resign { side: Color::Black }, None),
        RatedScore::Loss => (Action::Resign { side: Color::White }, None),
        RatedScore::Draw => (
            Action::AcceptDraw { side: Color::Black },
            Some(Action::OfferDraw { side: Color::White }),
        ),
    };
    if let Some(offer) = offer {
        game.apply(ordinary(offer, game, 0)).unwrap();
    }
    game.apply(ordinary(action, game, 0)).unwrap();
}

fn terms(id: GameId, format: RankedFormat) -> RankedTerms {
    let time = if format == RankedFormat::Correspondence {
        RankedTime::Correspondence24h
    } else {
        RankedTime::Realtime(PRESET)
    };
    RankedTerms::new(id, format, time, RankedStart::Standard).unwrap()
}

fn anchor(value: u16, qualification: AnchorQualification) -> BotAnchor {
    BotAnchor::new(
        BotId([9; 16]),
        Rating::new(value).unwrap(),
        Variant::Standard,
        PRESET,
        qualification,
    )
}

fn qualified() -> AnchorQualification {
    let v = NonZeroU32::MIN;
    AnchorQualification::Qualified(BotPolicyVersions {
        anchor: v,
        strength: v,
        evaluator: v,
        model: None,
        book: None,
        runtime: BotRuntime::Compat,
        time: v,
    })
}

fn timed_position(fen: &str) -> ChessGame {
    let position = Position::from_fen(fen).unwrap();
    ChessGame::start(StartGame::casual(
        ID,
        StartPosition::Custom(position),
        Some(LiveTimeControl::Custom(
            CustomTimeControl::new(1000, 250).unwrap(),
        )),
        MonotonicMs(10),
    ))
    .unwrap()
}

#[test]
fn exact_flag_priority_mate_and_duplicate_receipts() {
    let fen = "7k/8/5KQ1/8/8/8/8/8 w - - 149 1";
    let mut flag = timed_position(fen);
    let mut mate = flag.clone();
    assert_eq!(
        flag.clock_view(MonotonicMs(1009)).unwrap().unwrap(),
        ClockView {
            remaining_ms: [1, 1000],
            active_side: Some(Color::White),
            deadline: Some(MonotonicMs(1010)),
        }
    );
    let mut journal = CommandJournal::new(ID);
    let key = CommandId([1; 16]);
    let at_tie = ordinary(play("g6g7", &flag), &flag, 1010);
    let accepted = journal.apply(&mut flag, key, at_tie).unwrap();
    let CommandAck::Committed(transition) = accepted else {
        panic!("expected commitment");
    };
    assert_eq!(
        transition.status,
        GameStatus::Finished(Outcome {
            result: GameResult::Draw,
            reason: TerminationReason::Timeout {
                flagged: Color::White
            },
        })
    );
    assert_eq!(flag.moves().len(), 0);
    let snapshot = flag.clone();
    assert_eq!(
        journal.apply(
            &mut flag,
            key,
            GameCommand {
                now: MonotonicMs(1015),
                ..at_tie
            }
        ),
        Ok(CommandAck::Duplicate(transition))
    );
    assert_eq!(flag, snapshot);
    assert_eq!(
        journal.apply(
            &mut flag,
            key,
            GameCommand {
                action: Action::Flag,
                ..at_tie
            }
        ),
        Err(GameError::CommandIdConflict)
    );

    let early = ordinary(Action::Flag, &mate, 1009);
    assert_eq!(mate.apply(early), Err(GameError::ClockNotExpired));
    let before_tie = ordinary(play("g6g7", &mate), &mate, 1009);
    let transition = mate.apply(before_tie).unwrap();
    assert_eq!(
        transition.status,
        GameStatus::Finished(Outcome {
            result: GameResult::Win(Color::White),
            reason: TerminationReason::Checkmate,
        })
    );
    assert_eq!(
        mate.moves().next().unwrap().clock_after_ms,
        Some([251, 1000])
    );
    assert_eq!(mate.apply(early), Err(GameError::StaleRevision));
}

#[test]
fn increment_once_projection_recovery_and_draw_race() {
    let mut game = ChessGame::start(StartGame::casual(
        ID,
        StartPosition::Standard,
        Some(LiveTimeControl::Custom(
            CustomTimeControl::new(1000, 250).unwrap(),
        )),
        MonotonicMs(10),
    ))
    .unwrap();
    let move_ = ordinary(play("e2e4", &game), &game, 510);
    let mut journal = CommandJournal::new(ID);
    let key = CommandId([2; 16]);
    let CommandAck::Committed(committed) = journal.apply(&mut game, key, move_).unwrap() else {
        panic!("expected commitment");
    };
    assert_eq!(game.clock().unwrap().remaining_ms(Color::White), 750);
    assert_eq!(
        journal
            .apply(
                &mut game,
                key,
                GameCommand {
                    now: MonotonicMs(700),
                    ..move_
                }
            )
            .unwrap(),
        CommandAck::Duplicate(committed)
    );
    assert_eq!(game.clock().unwrap().remaining_ms(Color::White), 750);
    assert_eq!(game.moves().len(), 1);
    assert_eq!(
        game.clock_view(MonotonicMs(509)),
        Err(GameError::NonMonotonicTime)
    );

    game.apply(ordinary(Action::RecoverClock, &game, 1))
        .unwrap();
    assert_eq!(
        game.status(),
        GameStatus::Paused(PauseReason::ClockContinuityLost)
    );
    assert_eq!(
        game.clock_view(MonotonicMs(50000)).unwrap().unwrap(),
        ClockView {
            remaining_ms: [750, 1000],
            active_side: None,
            deadline: None,
        }
    );
    game.apply(ordinary(Action::Resume, &game, 7)).unwrap();
    assert_eq!(
        game.clock_view(MonotonicMs(7)).unwrap().unwrap().deadline,
        Some(MonotonicMs(1007))
    );

    let mut claim = timed_position("7k/8/8/8/8/8/P7/R3K3 w - - 100 1");
    let mut before = claim.clone();
    let action = Action::ClaimDraw {
        claim: DrawClaim::FiftyMove,
        proposed: None,
    };
    before.apply(ordinary(action, &before, 1009)).unwrap();
    assert_eq!(
        before.finalized_record().unwrap().outcome.reason,
        TerminationReason::Claimed(DrawClaim::FiftyMove)
    );
    claim.apply(ordinary(action, &claim, 1010)).unwrap();
    assert_eq!(
        claim.finalized_record().unwrap().outcome.reason,
        TerminationReason::Timeout {
            flagged: Color::White
        }
    );
}

#[test]
fn all_presets_custom_wire_bounds_and_correspondence_deadline() {
    let expected = [
        (60000, 0),
        (180000, 0),
        (180000, 2000),
        (300000, 0),
        (300000, 3000),
        (600000, 0),
        (600000, 5000),
        (900000, 10000),
        (1800000, 0),
    ];
    for (preset, (base_ms, increment_ms)) in RealtimePreset::ALL.into_iter().zip(expected) {
        assert_eq!(
            preset.time_control(),
            TimeControl {
                base_ms,
                increment_ms
            }
        );
    }
    for (base, inc) in [
        (999, 0),
        (0, 0),
        (CustomTimeControl::MAX_BASE_MS + 1, 0),
        (1000, CustomTimeControl::MAX_INCREMENT_MS + 1),
    ] {
        assert_eq!(
            CustomTimeControl::new(base, inc),
            Err(GameError::InvalidTimeControl)
        );
    }
    let custom = CustomTimeControl::new(
        CustomTimeControl::MAX_BASE_MS,
        CustomTimeControl::MAX_INCREMENT_MS,
    )
    .unwrap();
    assert_eq!(
        serde_json::from_slice::<CustomTimeControl>(&serde_json::to_vec(&custom).unwrap()).unwrap(),
        custom
    );
    assert!(
        serde_json::from_str::<CustomTimeControl>(r#"{"base_ms":0,"increment_ms":0}"#).is_err()
    );
    let deadline = CorrespondenceDeadline::start(ServerUtcMs(11)).unwrap();
    assert_eq!(deadline.due(), ServerUtcMs(86_400_011));
    assert_eq!(
        deadline.expired_at(ServerUtcMs(10)),
        Err(GameError::NonMonotonicTime)
    );
    assert_eq!(deadline.expired_at(ServerUtcMs(86_400_010)), Ok(false));
    assert_eq!(deadline.expired_at(ServerUtcMs(86_400_011)), Ok(true));
    assert_eq!(
        CorrespondenceDeadline::start(ServerUtcMs(u64::MAX)),
        Err(GameError::Overflow)
    );
}

const GOLDEN: [(u16, u32, u16, RatedScore, u16, i16); 15] = [
    (1200, 0, 1200, RatedScore::Win, 32, 16),
    (1200, 29, 1200, RatedScore::Loss, 32, -16),
    (1200, 30, 1200, RatedScore::Win, 24, 12),
    (2099, 30, 2099, RatedScore::Win, 24, 12),
    (2100, 30, 2100, RatedScore::Win, 16, 8),
    (2199, 29, 1200, RatedScore::Loss, 32, -32),
    (1199, 30, 1400, RatedScore::Draw, 24, 6),
    (2199, 30, 2000, RatedScore::Draw, 16, -4),
    (4000, 30, 4000, RatedScore::Win, 16, 0),
    (100, 30, 100, RatedScore::Loss, 24, 0),
    (3999, 30, 3999, RatedScore::Win, 16, 1),
    (101, 29, 101, RatedScore::Loss, 32, -1),
    (1900, 30, 1600, RatedScore::Win, 24, 4),
    (100, 29, 4000, RatedScore::Draw, 32, 16),
    (4000, 30, 100, RatedScore::Draw, 16, -8),
];

#[test]
fn independent_elo_vectors_same_delta_in_every_format() {
    let random_960 = RankedStart::Chess960(Chess960Start::random(8, || 1478).unwrap());
    for (rating, count, opponent, result, k, expected) in GOLDEN {
        for (variant, start) in [
            (Variant::Standard, RankedStart::Standard),
            (Variant::Chess960, random_960),
        ] {
            for format in [
                RankedFormat::Ai,
                RankedFormat::PublicHuman,
                RankedFormat::Friend,
                RankedFormat::Correspondence,
            ] {
                let time = terms(ID, format).time();
                let terms = RankedTerms::new(ID, format, time, start).unwrap();
                let player = human(1, rating, count);
                let snapshot = if format == RankedFormat::Ai {
                    let opponent = BotAnchor::new(
                        BotId([2; 16]),
                        Rating::new(opponent).unwrap(),
                        variant,
                        PRESET,
                        qualified(),
                    );
                    RankedSnapshot::ai(
                        terms,
                        player,
                        Color::White,
                        opponent,
                        ADMISSION,
                        OpponentLimits::default(),
                    )
                    .unwrap()
                } else {
                    RankedSnapshot::humans(
                        terms,
                        player,
                        human(2, opponent, 0),
                        ADMISSION,
                        OpponentLimits::default(),
                    )
                    .unwrap()
                };
                let mut locks = RankedLocks::default();
                locks.reserve(snapshot).unwrap();
                let mut reducer = locks.start_game(ID, MonotonicMs(0)).unwrap();
                conclude(&mut reducer, result);
                let record = reducer.finalized_record().unwrap();
                let first = locks
                    .propose(ID, RatingEvidence::Authoritative(&record))
                    .unwrap();
                let replay = locks
                    .propose(ID, RatingEvidence::Authoritative(&record))
                    .unwrap();
                assert_eq!(first, replay);
                let delta = first.changes[0].unwrap();
                assert_eq!(
                    (delta.before.k(), delta.delta),
                    (k, expected),
                    "{format:?}, {variant:?}, {rating}/{opponent}"
                );
                assert_eq!(delta.after.rated_games(), count + 1);
                assert_eq!(delta.after.revision(), delta.before.revision() + 1);
                assert_eq!(first.changes[1].is_none(), format == RankedFormat::Ai);
            }
        }
    }
    println!(
        "15 independently fixed Elo vectors across 4 ranked formats and 2 variants (120 proposals)"
    );
}

#[test]
fn ranked_locks_all_or_nothing_admission_and_source_rejection() {
    let mut locks = RankedLocks::default();
    let a = human(1, 1200, 0);
    let b = human(2, 1200, 30);
    let c = human(3, 1200, 3);
    let first = RankedSnapshot::humans(
        terms(ID, RankedFormat::Friend),
        a,
        b,
        ADMISSION,
        OpponentLimits::default(),
    )
    .unwrap();
    let other_id = GameId(502);
    let other = RankedSnapshot::humans(
        terms(other_id, RankedFormat::Correspondence),
        b,
        c,
        ADMISSION,
        OpponentLimits::default(),
    )
    .unwrap();
    assert_eq!(first.terms().policy_version(), RATING_POLICY_VERSION);
    locks.reserve(first).unwrap();
    locks.reserve(first).unwrap();
    assert_eq!(locks.reserve(other), Err(RatingError::AccountLocked));
    assert_eq!(locks.active(AccountId([3; 16])), None);
    assert_eq!(locks.active(AccountId([2; 16])), Some(ID));
    let different = RankedSnapshot::humans(
        terms(ID, RankedFormat::PublicHuman),
        a,
        c,
        ADMISSION,
        OpponentLimits::default(),
    )
    .unwrap();
    assert_eq!(
        locks.reserve(different),
        Err(RatingError::ReservationConflict)
    );
    assert_eq!(locks.release(other_id), Err(RatingError::NoReservation));

    for evidence in [
        RatingEvidence::ClientReported,
        RatingEvidence::Offline,
        RatingEvidence::Imported,
        RatingEvidence::Disputed,
        RatingEvidence::ContinuityLost,
    ] {
        assert_eq!(
            locks.propose(ID, evidence),
            Err(RatingError::UnratedOutcome)
        );
    }
    let mut casual = ChessGame::start(StartGame::casual(
        ID,
        StartPosition::Standard,
        Some(LiveTimeControl::Preset(PRESET)),
        MonotonicMs(0),
    ))
    .unwrap();
    conclude(&mut casual, RatedScore::Win);
    assert_eq!(
        locks.propose(
            ID,
            RatingEvidence::Authoritative(&casual.finalized_record().unwrap())
        ),
        Err(RatingError::RecordMismatch)
    );
    let mut aborted = locks.start_game(ID, MonotonicMs(0)).unwrap();
    aborted.apply(ordinary(Action::Abort, &aborted, 0)).unwrap();
    assert_eq!(
        locks.propose(
            ID,
            RatingEvidence::Authoritative(&aborted.finalized_record().unwrap())
        ),
        Err(RatingError::UnratedOutcome)
    );
    let mut complete = locks.start_game(ID, MonotonicMs(0)).unwrap();
    conclude(&mut complete, RatedScore::Win);
    let [white, black] = locks
        .propose(
            ID,
            RatingEvidence::Authoritative(&complete.finalized_record().unwrap()),
        )
        .unwrap()
        .changes;
    assert_eq!((white.unwrap().delta, black.unwrap().delta), (16, -12));
    locks.release(ID).unwrap();
    locks.reserve(other).unwrap();
    assert_eq!(locks.active(AccountId([1; 16])), None);

    let limits = OpponentLimits::default();
    let over_human = Admission {
        prior_against_opponent: 5,
        ..ADMISSION
    };
    assert_eq!(
        RankedSnapshot::humans(terms(ID, RankedFormat::Friend), a, b, over_human, limits),
        Err(RatingError::OpponentLimit)
    );
    assert_eq!(
        RankedSnapshot::humans(
            terms(ID, RankedFormat::PublicHuman),
            a,
            a,
            ADMISSION,
            limits
        ),
        Err(RatingError::SelfMatch)
    );
    let ai = terms(ID, RankedFormat::Ai);
    assert_eq!(
        RankedSnapshot::ai(
            ai,
            a,
            Color::Black,
            anchor(1200, AnchorQualification::PracticeOnly),
            ADMISSION,
            limits
        ),
        Err(RatingError::UnqualifiedAnchor)
    );
    assert_eq!(
        RankedSnapshot::ai(
            ai,
            a,
            Color::Black,
            anchor(1200, qualified()),
            Admission {
                assisted: true,
                ..ADMISSION
            },
            limits
        ),
        Err(RatingError::IneligibleFormat)
    );
    assert_eq!(
        RankedSnapshot::ai(
            ai,
            a,
            Color::Black,
            anchor(1200, qualified()),
            Admission {
                prior_against_opponent: 10,
                ..ADMISSION
            },
            limits
        ),
        Err(RatingError::OpponentLimit)
    );
    let wrong_start =
        RankedStart::Chess960(Chess960Start::indexed(ScharnaglIndex::ORTHODOX_LAYOUT));
    assert_eq!(
        RankedTerms::new(
            ID,
            RankedFormat::PublicHuman,
            RankedTime::Realtime(PRESET),
            wrong_start
        ),
        Err(RatingError::IneligibleFormat)
    );
    assert_eq!(
        RankedHuman::new(
            account(10, 1200, 0),
            AccountEligibility {
                verified: false,
                ..ALLOW
            }
        ),
        Err(RatingError::IneligibleAccount)
    );
}

#[test]
fn rating_wire_shape_and_seeded_properties() {
    let initial = AccountRating::initial(AccountId([255; 16]));
    assert_eq!(
        (
            initial.rating().get(),
            initial.rated_games(),
            initial.revision()
        ),
        (1200, 0, 0)
    );
    let encoded = serde_json::to_value(initial).unwrap();
    let fields = encoded.as_object().unwrap();
    assert_eq!(fields.len(), 4);
    assert!(
        ["id", "rated_games", "rating", "revision"]
            .into_iter()
            .all(|name| fields.contains_key(name))
    );
    assert_eq!(
        serde_json::from_value::<AccountRating>(encoded.clone()).unwrap(),
        initial
    );
    for (key, invalid) in [
        ("rating", 99),
        ("rating", 4001),
        ("rated_games", 1),
        ("variant", 0),
        ("pool", 0),
    ] {
        let mut value = encoded.clone();
        value[key] = invalid.into();
        assert!(serde_json::from_value::<AccountRating>(value).is_err());
    }
    assert!(serde_json::from_str::<Rating>("-1").is_err());
    let mut seed = 0x778e_4816_1e44_aa51_u64;
    let mut word = || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (100 + seed % 3901) as u16
    };
    for _ in 0..10_000 {
        let left = Rating::new(word()).unwrap();
        let right = Rating::new(word()).unwrap();
        let expected = expected_score(left, right);
        assert!((0.0..=1.0).contains(&expected));
        assert!((expected + expected_score(right, left) - 1.0).abs() < 1e-14);
        assert_eq!(expected >= 0.5, left >= right);
    }
}

fn queue_settings() -> QueueSettings {
    QueueSettings {
        variant: Variant::Standard,
        time: LiveTimeControl::Preset(PRESET),
        ranked: true,
        connection_group: 1,
        wider_after_30s: None,
    }
}

fn ticket(id: u8, account_id: u8, value: u16, joined: u64, settings: QueueSettings) -> HumanTicket {
    HumanTicket::new(
        TicketRef {
            id: TicketId([id; 16]),
            generation: 3,
        },
        QueuePeer::Account {
            rating: account(account_id, value, 0),
            eligibility: ALLOW,
        },
        settings,
        joined,
        90_000,
    )
    .unwrap()
}

#[test]
fn human_queue_exact_expansion_and_closest_oldest_selection() {
    let settings = queue_settings();
    let request = ticket(1, 1, 1200, 0, settings);
    for (gap, earliest) in [
        (100, 0),
        (101, 10_000),
        (200, 10_000),
        (201, 30_000),
        (400, 30_000),
        (401, 90_000),
    ] {
        let peer = ticket(2, 2, 1200 + gap, 0, settings);
        let queue = [request, peer];
        if earliest != 0 {
            assert_eq!(
                find_human(&queue, request.reference(), earliest - 1),
                Ok(None)
            );
        }
        if earliest < 90_000 {
            assert_eq!(
                find_human(&queue, request.reference(), earliest)
                    .unwrap()
                    .unwrap()
                    .opponent,
                peer.reference()
            );
        }
    }
    let opt_in = QueueSettings {
        wider_after_30s: Some(550),
        ..settings
    };
    let peer = ticket(2, 2, 1710, 0, opt_in);
    assert_eq!(
        find_human(&[request, peer], request.reference(), 30_000),
        Ok(None)
    );
    let request = ticket(1, 1, 1200, 0, opt_in);
    assert_eq!(
        find_human(&[request, peer], request.reference(), 30_000)
            .unwrap()
            .unwrap()
            .opponent,
        peer.reference()
    );
    let early = ticket(3, 3, 1240, 50, settings);
    let late = ticket(4, 4, 1160, 200, settings);
    let farther = ticket(5, 5, 1250, 0, settings);
    let fake_self = ticket(6, 1, 1200, 0, settings);
    let region = ticket(
        7,
        7,
        1200,
        0,
        QueueSettings {
            connection_group: 2,
            ..settings
        },
    );
    let variant = ticket(
        8,
        8,
        1200,
        0,
        QueueSettings {
            variant: Variant::Chess960,
            ..settings
        },
    );
    let queue = [late, farther, region, fake_self, request, variant, early];
    let found = find_human(&queue, request.reference(), 200)
        .unwrap()
        .unwrap();
    assert_eq!(found.opponent, early.reference());
    assert_eq!(
        found.opponent_identity,
        HumanIdentity::Account(AccountId([3; 16]))
    );
    assert_eq!(
        find_human(
            &queue,
            TicketRef {
                generation: 2,
                ..request.reference()
            },
            200
        ),
        Err(QueueError::StaleTicket)
    );
    assert_eq!(
        find_human(&queue, request.reference(), 90_000),
        Err(QueueError::StaleTicket)
    );
    assert_eq!(find_human(&[request], request.reference(), 1000), Ok(None));
    assert_eq!(
        HumanTicket::new(
            early.reference(),
            QueuePeer::Guest([2; 16]),
            settings,
            0,
            500
        ),
        Err(QueueError::Ineligible)
    );
}

#[test]
fn rating_overflow_and_seat_provenance_leave_proposals_atomic() {
    let saturated = RankedHuman::new(
        AccountRating::try_from(AccountRatingDto {
            id: AccountId([8; 16]),
            rating: Rating::INITIAL,
            rated_games: u32::MAX,
            revision: u64::MAX,
        })
        .unwrap(),
        ALLOW,
    )
    .unwrap();
    let snapshot = RankedSnapshot::humans(
        terms(ID, RankedFormat::PublicHuman),
        human(1, 1200, 0),
        saturated,
        ADMISSION,
        OpponentLimits::default(),
    )
    .unwrap();
    let mut locks = RankedLocks::default();
    locks.reserve(snapshot).unwrap();
    let mut game = locks.start_game(ID, MonotonicMs(0)).unwrap();
    conclude(&mut game, RatedScore::Win);
    let before = locks.clone();
    assert_eq!(
        locks.propose(
            ID,
            RatingEvidence::Authoritative(&game.finalized_record().unwrap())
        ),
        Err(RatingError::Overflow)
    );
    assert_eq!(locks, before);
    locks.release(ID).unwrap();

    let pin = anchor(1200, qualified());
    let snapshot = RankedSnapshot::ai(
        terms(ID, RankedFormat::Ai),
        human(1, 1200, 0),
        Color::Black,
        pin,
        ADMISSION,
        OpponentLimits::default(),
    )
    .unwrap();
    locks.reserve(snapshot).unwrap();
    let mut game = locks.start_game(ID, MonotonicMs(0)).unwrap();
    let human_move = play("e2e4", &game);
    let mut incorrect = game.clone();
    incorrect
        .apply(ordinary(human_move, &incorrect, 0))
        .unwrap();
    conclude(&mut incorrect, RatedScore::Loss);
    assert_eq!(
        locks.propose(
            ID,
            RatingEvidence::Authoritative(&incorrect.finalized_record().unwrap())
        ),
        Err(RatingError::RecordMismatch)
    );
    let mv = game.position().parse_uci("e2e4").unwrap();
    game.apply(ordinary(
        Action::Play {
            mv,
            provenance: MoveProvenance::Bot,
        },
        &game,
        0,
    ))
    .unwrap();
    conclude(&mut game, RatedScore::Loss);
    let proposal = locks
        .propose(
            ID,
            RatingEvidence::Authoritative(&game.finalized_record().unwrap()),
        )
        .unwrap();
    assert_eq!(
        proposal
            .changes
            .map(|change| change.map(|delta| delta.delta)),
        [Some(16), None]
    );
    assert_eq!(snapshot.bot_anchor(), Some(pin));
}
