//! Development-only clock, rating and matching policy parity/benchmark probe.

use chess_bot::{AiCandidate, AiChoice, AiPlay, AiRequest, AiSelection, ColorChoice, select_ai};
use chess_core::*;

const ID: GameId = GameId(5);
const READY: AccountEligibility = AccountEligibility {
    authenticated: true,
    verified: true,
    agreed: true,
    blocked: false,
};
const PRESET: RealtimePreset = RealtimePreset::Bullet1_0;

fn account(id: u8, value: u16, games: u32) -> AccountRating {
    AccountRating::try_from(AccountRatingDto {
        id: AccountId([id; 16]),
        rating: Rating::new(value).unwrap(),
        rated_games: games,
        revision: u64::from(games),
    })
    .unwrap()
}

fn command(game: &ChessGame, action: Action, now: u64) -> GameCommand {
    GameCommand {
        game_id: game.id(),
        expected_revision: game.revision(),
        now: MonotonicMs(now),
        action,
    }
}

fn delta(rating: u16, opponent: u16, games: u32, score_twice: u8) -> (u16, i16, i16) {
    let human = |id, rating, games| RankedHuman::new(account(id, rating, games), READY).unwrap();
    let terms = RankedTerms::new(
        ID,
        RankedFormat::PublicHuman,
        RankedTime::Realtime(PRESET),
        RankedStart::Standard,
    )
    .unwrap();
    let snapshot = RankedSnapshot::humans(
        terms,
        human(1, rating, games),
        human(2, opponent, games),
        Admission {
            assisted: false,
            prior_against_opponent: 0,
        },
        OpponentLimits::default(),
    )
    .unwrap();
    let mut locks = RankedLocks::default();
    locks.reserve(snapshot).unwrap();
    let mut game = locks.start_game(ID, MonotonicMs(0)).unwrap();
    let action = match score_twice {
        0 => Action::Resign { side: Color::White },
        2 => Action::Resign { side: Color::Black },
        _ => {
            game.apply(command(&game, Action::OfferDraw { side: Color::White }, 0))
                .unwrap();
            Action::AcceptDraw { side: Color::Black }
        }
    };
    game.apply(command(&game, action, 0)).unwrap();
    let record = game.finalized_record().unwrap();
    let result = locks
        .propose(ID, RatingEvidence::Authoritative(&record))
        .unwrap();
    let white = result.changes[0].unwrap();
    (
        white.before.k(),
        white.delta,
        result.changes[1].unwrap().delta,
    )
}

fn vectors() -> impl Iterator<Item = (u16, u16, u32, u8)> {
    let mut seed = 0x9fc9_63a0_037c_51d6_u64;
    std::iter::once((1200, 1200, 0, 2))
        .chain([
            (2099, 2099, 30, 0),
            (2100, 2100, 30, 2),
            (100, 100, 29, 0),
            (4000, 4000, 29, 2),
        ])
        .chain((0..2048).map(move |index| {
            let mut value = || {
                seed ^= seed << 13;
                seed ^= seed >> 7;
                seed ^= seed << 17;
                100 + (seed % 3901) as u16
            };
            (
                value(),
                value(),
                if index % 2 == 0 { 29 } else { 30 },
                (index % 3) as u8,
            )
        }))
}

fn count_ai() -> [u32; 3] {
    let request = AiRequest {
        variant: Variant::Standard,
        play: AiPlay::Practice {
            last_confirmed: None,
        },
        choice: AiChoice::Matchmake,
        color: ColorChoice::Random,
        previous_bot: None,
    };
    let roster = [1100, 1300, 1099, 1400]
        .into_iter()
        .enumerate()
        .map(|(idx, target)| AiCandidate {
            id: BotId([idx as u8; 16]),
            variant: Variant::Standard,
            practice_target: Rating::new(target).unwrap(),
            anchors: &[],
        })
        .collect::<Vec<_>>();
    let mut counts = [0; 3];
    for sample in 0..10_000_u64 {
        let mut seed = [0; 32];
        seed[..8].copy_from_slice(&sample.to_le_bytes());
        let AiSelection::Selected(found) = select_ai(request, &roster, seed).unwrap() else {
            panic!("expected opponent");
        };
        counts[usize::from(found.gap > 100)] += 1;
        counts[2] += u32::from(found.human_color == Color::White);
    }
    counts
}

#[cfg_attr(
    all(target_arch = "wasm32", feature = "web-worker"),
    wasm_bindgen::prelude::wasm_bindgen
)]
pub fn parity() -> String {
    use std::fmt::Write as _;
    let mut out = String::new();
    let mut policy_checksum = 0_u64;
    let mut samples = 0;
    for (rating, opponent, games, score) in vectors() {
        let (k, white, black) = delta(rating, opponent, games, score);
        policy_checksum = policy_checksum.rotate_left(5)
            ^ ((white as u16 as u64) << 32 | (black as u16 as u64) << 16 | u64::from(k));
        samples += 1;
    }
    writeln!(out, "{samples} ranked proposals | {policy_checksum:016x}").unwrap();
    for (r, o, n, s) in [
        (1200, 1200, 0, 2),
        (2100, 1200, 30, 0),
        (100, 100, 30, 0),
        (3999, 3999, 30, 2),
    ] {
        writeln!(out, "{r} {o} {n} {s} {:?}", delta(r, o, n, s)).unwrap();
    }
    let settings = QueueSettings {
        variant: Variant::Standard,
        time: LiveTimeControl::Preset(PRESET),
        ranked: true,
        connection_group: 1,
        wider_after_30s: None,
    };
    let ticket = |id, rating| {
        HumanTicket::new(
            TicketRef {
                id: TicketId([id; 16]),
                generation: 8,
            },
            QueuePeer::Account {
                rating: account(id, rating, 0),
                eligibility: READY,
            },
            settings,
            0,
            60000,
        )
        .unwrap()
    };
    let source = ticket(1, 1200);
    let peer = ticket(2, 1400);
    for timestamp in [9999, 10000, 29999, 30000, 60000] {
        writeln!(
            out,
            "{timestamp} {:?} {:?}",
            source.window(timestamp),
            find_human(&[source, peer], source.reference(), timestamp)
        )
        .unwrap();
    }
    let start = StartGame::casual(
        ID,
        StartPosition::Standard,
        Some(LiveTimeControl::Custom(
            CustomTimeControl::new(1000, 250).unwrap(),
        )),
        MonotonicMs(0),
    );
    let mut game = ChessGame::start(start).unwrap();
    let mut journal = CommandJournal::new(ID);
    let id = CommandId([2; 16]);
    let mv = game.position().parse_uci("e2e4").unwrap();
    let input = command(
        &game,
        Action::Play {
            mv,
            provenance: MoveProvenance::Human,
        },
        500,
    );
    writeln!(out, "commit {:?}", journal.apply(&mut game, id, input)).unwrap();
    writeln!(
        out,
        "retry {:?}",
        journal.apply(
            &mut game,
            id,
            GameCommand {
                now: MonotonicMs(5000),
                ..input
            }
        )
    )
    .unwrap();
    writeln!(out, "view {:?}", game.clock_view(MonotonicMs(550))).unwrap();
    game.apply(command(&game, Action::RecoverClock, 1)).unwrap();
    writeln!(
        out,
        "recovered {:?} {:?}",
        game.status(),
        game.clock_view(MonotonicMs(1))
    )
    .unwrap();
    writeln!(out, "AI bands and colors {:?}", count_ai()).unwrap();
    out
}

#[cfg(not(target_arch = "wasm32"))]
fn main() {
    match std::env::args().nth(1).as_deref() {
        Some("--elo-vectors") => {
            println!("rating,opponent,games,score_twice,k,white_delta,black_delta");
            for (rating, opponent, games, score) in vectors() {
                let (k, white, black) = delta(rating, opponent, games, score);
                println!("{rating},{opponent},{games},{score},{k},{white},{black}");
            }
        }
        Some("--benchmark") => {
            use std::time::Instant;
            println!("sample,selections,near,outer,elapsed_ns");
            for sample in 0..=30 {
                let start = Instant::now();
                let [near, outer, _] = std::hint::black_box(count_ai());
                let elapsed = start.elapsed().as_nanos();
                println!("{sample},10000,{near},{outer},{elapsed}");
            }
        }
        None => print!("{}", parity()),
        _ => panic!("expected --elo-vectors or --benchmark"),
    }
}

#[cfg(target_arch = "wasm32")]
fn main() {}
