//! Offline asset authoring. This Cargo example is outside every shipped target.

use std::{
    env,
    error::Error,
    fs,
    path::Path,
    time::{Duration, Instant},
};

use chess_bot::{BotAction, BotError, BotPolicy, SearchSignal};
use chess_core::{
    Chess960Start, ChessGame, GameId, GameStatus, MonotonicMs, ScharnaglIndex, StartGame,
    StartPosition,
    corpus::{CorpusBuild, CorpusGame, encode_corpus},
    universe::{BotProfile, PracticeOpponent, ROSTER},
};

const SEED: u64 = 0x0001_2960_2026;
const NODES: u64 = 8_000;
const PLIES: usize = 512;
const ATTEMPTS: u8 = 4;
const ATTEMPT_TIME: Duration = Duration::from_secs(30);
const RUN_TIME: Duration = Duration::from_secs(240);

fn play(
    sequence: usize,
    attempt: u8,
    players: [&BotProfile; 2],
    run_deadline: Instant,
) -> Result<Option<CorpusGame>, Box<dyn Error>> {
    let seed = SEED ^ ((sequence as u64) << 16) ^ u64::from(attempt);
    let id = GameId(
        (0x4352_434f_5250_5553_0001_u128 << 48)
            | ((sequence as u128 + 1) << 8)
            | u128::from(attempt),
    );
    let start = if sequence.is_multiple_of(3) {
        let index = ScharnaglIndex::new((seed % 960) as u16)?;
        StartPosition::Chess960(Chess960Start::indexed(index))
    } else {
        StartPosition::Standard
    };
    let pins = players.map(|bot| {
        let side_seed = if bot.id == players[0].id {
            seed.rotate_left(17)
        } else {
            seed.rotate_left(41)
        };
        PracticeOpponent::pin(bot, id, side_seed)
    });
    let policies = pins.each_ref().map(|bot| {
        let (_, rating, style, seed) = bot.policy();
        BotPolicy::practice(rating, style, seed)
    });
    let mut game = ChessGame::start(StartGame::casual(id, start, None, MonotonicMs(0)))?;
    let deadline = (Instant::now() + ATTEMPT_TIME).min(run_deadline);
    let mut claim_move = None;
    let mut nodes = 0;
    for _ in 0..=PLIES {
        if let GameStatus::Finished(outcome) = game.status() {
            println!(
                "{:02} attempt {attempt}: {:?} {} plies {nodes} nodes {outcome:?}",
                sequence + 1,
                game.variant(),
                game.moves().len()
            );
            return Ok(Some(CorpusGame::from_game(&game, pins, claim_move)?));
        }
        if game.moves().len() == PLIES || Instant::now() >= deadline {
            break;
        }
        let policy = policies[game.position().side_to_move() as usize];
        // No resignation streak. Board adjudication and valid draw claims decide the outcome.
        let decision = match policy.decide_bounded(&game, None, NODES, || SearchSignal {
            now: MonotonicMs(0),
            cancelled: Instant::now() >= deadline,
        }) {
            Ok(decision) => decision,
            Err(BotError::Cancelled) => break,
            Err(error) => return Err(format!("engine rejected {id:?}: {error:?}").into()),
        };
        let detail = decision.decision();
        nodes += detail.nodes;
        match detail.action {
            BotAction::ClaimDraw(claim) => {
                claim_move = claim
                    .proposed
                    .map(|mv| game.position().uci(mv))
                    .transpose()?;
            }
            BotAction::Play(_) => {}
            other => return Err(format!("unexpected self-play action: {other:?}").into()),
        }
        game.apply(
            decision
                .command(&game, detail.play_at)
                .ok_or("stale self-play decision")?,
        )?;
    }
    println!(
        "{:02} attempt {attempt}: unfinished at {} plies {nodes} nodes",
        sequence + 1,
        game.moves().len()
    );
    Ok(None)
}

fn main() -> Result<(), Box<dyn Error>> {
    let [directory, source_sha256, rustc]: [String; 3] = env::args()
        .skip(1)
        .collect::<Vec<_>>()
        .try_into()
        .map_err(|_| "usage: task12_corpus OUTPUT_DIRECTORY SOURCE_SHA256 RUSTC")?;
    let deadline = Instant::now() + RUN_TIME;
    let mut games = Vec::new();
    // A cycle guarantees one White and one Black appearance per roster bot.
    for sequence in 0..ROSTER.len() {
        let players = [&ROSTER[sequence], &ROSTER[(sequence + 1) % ROSTER.len()]];
        let mut completed = None;
        for attempt in 0..ATTEMPTS {
            if Instant::now() >= deadline {
                break;
            }
            if let Some(game) = play(sequence, attempt, players, deadline)? {
                completed = Some((game, attempt));
                break;
            }
        }
        games.push(
            completed.ok_or_else(|| format!("coverage blocked at roster pair {}", sequence + 1))?,
        );
    }
    let (index, pack) = encode_corpus(
        1,
        CorpusBuild {
            source_sha256,
            rustc,
            generator: "task12_corpus/v1 release scalar".into(),
            seed: SEED,
            nodes_per_ply: NODES,
            max_plies: PLIES,
            attempts_per_pair: ATTEMPTS,
            attempt_timeout_ms: ATTEMPT_TIME.as_millis() as u64,
            run_timeout_ms: RUN_TIME.as_millis() as u64,
        },
        &games,
    )?;
    let directory = Path::new(&directory);
    fs::create_dir_all(directory)?;
    fs::write(directory.join("manifest.json"), index)?;
    fs::write(directory.join("games.jsonl"), pack)?;
    Ok(())
}
