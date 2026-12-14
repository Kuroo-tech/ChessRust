//! Isolated Task 23 fixture. The launcher owns a disposable loopback cluster.
use super::*;
use std::sync::LazyLock;

static TIMES: LazyLock<Mutex<HashMap<Uuid, (u64, u64)>>> = LazyLock::new(Default::default);

pub(super) fn observe(id: Uuid, due: u64, commit: u64, event: u64) {
    if commit >= due {
        assert!(
            TIMES
                .lock()
                .unwrap()
                .insert(id, (commit - due, event - due))
                .is_none()
        );
    }
}

async fn seed(pool: &PgPool, moves: &[&str], start: u64) -> Uuid {
    let white = new_id().unwrap();
    let black = new_id().unwrap();
    sqlx::query("INSERT INTO chess.accounts(id,handle,password_hash,recovery_hash)
        SELECT id, left(md5(id::text),20),'fixture',decode(repeat('00',32),'hex') FROM unnest($1::uuid[]) id")
        .bind(&[white,black][..]).execute(pool).await.unwrap();
    let game = reserve(
        pool,
        Pair {
            white,
            black,
            mode: Mode::PublicRanked,
            preset: RealtimePreset::Bullet1_0,
            variant: Variant::Standard,
            chess960_index: None,
        },
    )
    .await
    .unwrap();
    let mut tx = pool.begin().await.unwrap();
    let mut state = Checkpoint::load(&mut tx, game).await.unwrap();
    let mut events = Vec::new();
    let mut inputs = Vec::new();
    for side in [Color::White, Color::Black] {
        state.revision += 1;
        for payload in state.active.ready(side, start).unwrap() {
            state.seq += 1;
            events.push(state.frame(game, payload).unwrap().to_string());
        }
    }
    for (index, uci) in moves.iter().enumerate() {
        let side = if index % 2 == 0 {
            Color::White
        } else {
            Color::Black
        };
        let input = Input {
            at: start,
            side: side.into(),
            action: Applied::Move {
                uci: uci.to_string(),
            },
        };
        state.revision += 1;
        let mut payloads = state.active.apply(&input, state.revision).unwrap();
        assert_eq!(payloads.len(), 1);
        state.seq += 1;
        events.push(
            state
                .frame(game, payloads.pop().unwrap())
                .unwrap()
                .to_string(),
        );
        inputs.push(encode(&input).unwrap());
    }
    assert_eq!(state.active.due(), Some(start + 60_000));
    sqlx::query("INSERT INTO chess.game_events SELECT $1,n,(v::jsonb->>'revision')::bigint,v::jsonb FROM unnest($2::text[]) WITH ORDINALITY AS e(v,n)")
        .bind(game).bind(events).execute(&mut *tx).await.unwrap();
    sqlx::query("INSERT INTO chess.move_inputs SELECT $1,n+3,v::jsonb FROM unnest($2::text[]) WITH ORDINALITY AS e(v,n)")
        .bind(game).bind(inputs).execute(&mut *tx).await.unwrap();
    sqlx::query("UPDATE chess.matches SET revision=$2 WHERE id=$1")
        .bind(game)
        .bind(state.revision)
        .execute(&mut *tx)
        .await
        .unwrap();
    sqlx::query(
        "UPDATE chess.live_matches SET projection=$2::jsonb,last_seq=$3,due_ms=$4 WHERE game_id=$1",
    )
    .bind(game)
    .bind(encode(&state.active.projection).unwrap())
    .bind(state.seq)
    .bind((start + 60_000) as i64)
    .execute(&mut *tx)
    .await
    .unwrap();
    tx.commit().await.unwrap();
    game
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "run via scripts/deadline-load.py with disposable PostgreSQL"]
async fn simultaneous_deadlines() {
    let url = std::env::var("CHESSRUST_DEADLINE_FIXTURE").unwrap();
    assert!(url.starts_with("postgresql://task22_owner@127.0.0.1:"));
    let pool = PgPool::connect(&url).await.unwrap();
    let marker: bool = sqlx::query_scalar("SELECT allowed FROM disposable_deadline_fixture")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert!(marker);
    let moves = std::env::var("CHESSRUST_MOVES").unwrap();
    let moves: Vec<_> = moves.split_whitespace().collect();
    let signer = ReceiptSigner::new(&std::env::var("CHESSRUST_RECEIPT_SEED").unwrap()).unwrap();
    let mut service = Service::open(pool.clone(), signer).await.unwrap();
    let rounds: usize = std::env::var("CHESSRUST_ROUNDS").unwrap().parse().unwrap();
    for ply in [8, 132] {
        for count in [1, 32, 64] {
            for round in 0..rounds {
                let start = service.now();
                let mut ids = Vec::new();
                for _ in 0..count {
                    ids.push(seed(&pool, &moves[..ply], start).await);
                }
                // Advance only the test origin before launching the unmodified watcher.
                let due = start + 60_000;
                Arc::get_mut(&mut service).unwrap().origin =
                    Instant::now() - Duration::from_millis(due - 25);
                let watch = tokio::spawn(service.clone().watch());
                while service.now() < due + 10_000 && TIMES.lock().unwrap().len() < count {
                    tokio::time::sleep(Duration::from_millis(10)).await;
                }
                watch.abort();
                let _ = watch.await;
                let samples = std::mem::take(&mut *TIMES.lock().unwrap());
                let receipts:i64=sqlx::query_scalar("SELECT count(*) FROM chess.final_receipts r JOIN chess.live_matches m USING(game_id)
                    WHERE game_id=ANY($1) AND m.due_ms IS NULL
                    AND r.receipt::jsonb->>'result'=m.projection->'terminal'->>'result'
                    AND r.receipt::jsonb->>'termination'=m.projection->'terminal'->>'termination'
                    AND r.receipt::jsonb->>'result' IN ('black_win','unresolved')")
                    .bind(&ids).fetch_one(&pool).await.unwrap();
                println!(
                    "deadline {ply} {count} {round} {receipts} {}",
                    serde_json::to_string(&samples.values().collect::<Vec<_>>()).unwrap()
                );
                assert_eq!(receipts as usize, count);
                assert!(
                    ids.iter()
                        .all(|id| samples.get(id).is_some_and(|(_, event)| *event <= 10_000))
                );
            }
        }
    }
}
