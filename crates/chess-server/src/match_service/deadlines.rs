//! Isolated Task 23 fixture. The launcher owns a disposable loopback cluster.
use super::*;
use std::sync::LazyLock;

// Milliseconds from due: commit and broadcast (original columns), admission and adjudication.
static TIMES: LazyLock<Mutex<HashMap<Uuid, [u64; 4]>>> = LazyLock::new(Default::default);

pub(super) fn observe(
    id: Uuid,
    due: u64,
    admitted: u64,
    adjudicated: u64,
    commit: u64,
    event: u64,
) {
    if commit >= due {
        assert!(
            TIMES
                .lock()
                .unwrap()
                .insert(
                    id,
                    [
                        commit - due,
                        event - due,
                        admitted.saturating_sub(due),
                        adjudicated.saturating_sub(due)
                    ]
                )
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
    failed_batch(&mut service, &pool, &moves[..8]).await;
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
                        .all(|id| samples.get(id).is_some_and(|times| times[1] <= 10_000))
                );
            }
        }
    }
    exhausted_pool(&mut service, &pool, &moves[..8]).await;
}

async fn exhausted_pool(service: &mut Arc<Service>, pool: &PgPool, moves: &[&str]) {
    let start = service.now();
    let id = seed(pool, moves, start).await;
    // One connection is permanently held by the service epoch guard.
    let mut held = Vec::new();
    for _ in 1..pool.options().get_max_connections() {
        held.push(pool.acquire().await.unwrap());
    }
    assert!(pool.try_acquire().is_none());
    Arc::get_mut(service).unwrap().origin = Instant::now() - Duration::from_millis(start + 60_000);
    let watch = tokio::spawn(service.clone().watch());
    tokio::time::sleep(Duration::from_millis(350)).await;
    assert!(TIMES.lock().unwrap().is_empty());
    drop(held);
    wait_for(1).await;
    watch.abort();
    let _ = watch.await;
    assert!(TIMES.lock().unwrap().contains_key(&id));
}

// Force real transaction rollbacks on the oldest page, then remove the fault.
async fn failed_batch(service: &mut Arc<Service>, pool: &PgPool, moves: &[&str]) {
    let start = service.now();
    let mut ids = Vec::new();
    for _ in 0..32 {
        ids.push(seed(pool, moves, start).await);
    }
    let locked = seed(pool, moves, start).await;
    let mut blocker = pool.begin().await.unwrap();
    sqlx::query("SELECT id FROM chess.matches WHERE id=$1 FOR UPDATE")
        .bind(locked)
        .execute(&mut *blocker)
        .await
        .unwrap();
    ids.push(locked);
    let healthy = seed(pool, moves, start + 1).await;
    sqlx::query(
        "CREATE FUNCTION reject_old() RETURNS trigger LANGUAGE plpgsql AS $$
        BEGIN IF NEW.game_id <> (SELECT id FROM healthy_fixture) THEN
        RAISE EXCEPTION 'fixture rollback'; END IF; RETURN NEW; END $$",
    )
    .execute(pool)
    .await
    .unwrap();
    sqlx::query("CREATE TABLE healthy_fixture AS SELECT $1::uuid AS id")
        .bind(healthy)
        .execute(pool)
        .await
        .unwrap();
    sqlx::query(
        "CREATE TRIGGER reject_old BEFORE INSERT ON chess.final_receipts
        FOR EACH ROW EXECUTE FUNCTION reject_old()",
    )
    .execute(pool)
    .await
    .unwrap();
    Arc::get_mut(service).unwrap().origin = Instant::now() - Duration::from_millis(start + 60_001);
    let watch = tokio::spawn(service.clone().watch());
    wait_for(1).await;
    assert!(TIMES.lock().unwrap().contains_key(&healthy));
    let leaked: i64 =
        sqlx::query_scalar("SELECT count(*) FROM chess.rating_events WHERE game_id=ANY($1)")
            .bind(&ids)
            .fetch_one(pool)
            .await
            .unwrap();
    assert_eq!(leaked, 0);
    sqlx::query("DROP TRIGGER reject_old ON chess.final_receipts")
        .execute(pool)
        .await
        .unwrap();
    blocker.rollback().await.unwrap();
    wait_for(34).await;
    watch.abort();
    let _ = watch.await;
    let samples = std::mem::take(&mut *TIMES.lock().unwrap());
    println!(
        "rollback recovery: {} receipts, healthy delay {:?}",
        samples.len(),
        samples[&healthy]
    );
    assert!(ids.iter().all(|id| samples.contains_key(id)));
}

async fn wait_for(count: usize) {
    let until = Instant::now() + Duration::from_secs(10);
    while TIMES.lock().unwrap().len() < count {
        assert!(
            Instant::now() < until,
            "deadline queue stalled waiting for {count}"
        );
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}
