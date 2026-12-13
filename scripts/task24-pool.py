"""Isolated engine fixtures on temporary Windows PostgreSQL and authenticated WSS."""
from collections import defaultdict
from concurrent.futures import ThreadPoolExecutor
from contextlib import ExitStack
import os
from pathlib import Path
import runpy
import time
from uuid import UUID

shared = runpy.run_path("scripts/task24-server.py")
service, signup, snapshot, receipt, request, send, control, call, RANKED, OPENING = (
    shared[key] for key in ("service", "signup", "snapshot", "receipt", "request", "send",
                            "control", "call", "RANKED", "OPENING"))
BOT = str(UUID(bytes=b"ChessRust-bot-\x00\x01"))
duration = int(os.environ.get("TASK24_SECONDS", "1800"))


def reserve(ws, variant="Standard", color="black"):
    result = call(ws, "ai_ranked", settings=dict(RANKED, variant=variant), challenge_bot=BOT, color=color)
    assert result["kind"] == "reserved", result
    return result["game_id"]


def play(client, entry, game_id, failure=False):
    account, _, ws = entry
    until = time.monotonic() + 10
    while True:
        state = snapshot(client, account[0], game_id)
        if state["payload"]["terminal"] or state["payload"]["ply"]:
            break
        assert time.monotonic() < until
        time.sleep(0.12)
    if failure:
        assert state["payload"]["terminal"]["result"] == "aborted"
        assert receipt(client, account[0], game_id)["rating_events"] == []
        return
    move = state["payload"]["moves"][0]
    assert move["clock"]["white_ms"] < 60000 and move["clock"]["black_ms"] == 60000
    send(ws, request(game_id, state["revision"], "resign"))
    events = receipt(client, account[0], game_id)["rating_events"]
    assert len(events) == 1 and events[0]["account_id"] == account[1]
    return move["uci"]


def human(client, pair, samples, threads, bots):
    host, guest = pair
    token = call(host[1], "friend_create", settings=RANKED)["invite"]
    gid = call(guest[1], "friend_join", settings=RANKED, invite=token)["game_id"]
    state = snapshot(client, host[0][0], gid)
    seats = pair if state["payload"]["match"]["white"]["id"] == host[0][1] else pair[::-1]
    revision = 0
    for _, _, ws in seats:
        ack, _ = send(ws, request(gid, revision, "ready"))
        revision = ack["revision"]
    jobs = []
    if bots:
        ids = [reserve(entry[1], "Chess960" if i % 2 else "Standard") for i, entry in enumerate(bots)]
        assert call(host[1], "ai_ranked", settings=RANKED)["kind"] == "error"
        jobs = [threads.submit(send, entry[2], request(game_id, 0, "ready"))
                for entry, game_id in zip(bots, ids)]
    for i, uci in enumerate(OPENING):
        frame = request(gid, revision, "move", {"uci": uci})
        start = time.perf_counter_ns()
        ack, _ = send(seats[i % 2][2], frame)
        samples.append((time.perf_counter_ns() - start) // 1000)
        revision = ack["revision"]
    send(host[2], request(gid, revision, "resign"))
    if jobs:
        for job in jobs:
            job.result()
        futures = [threads.submit(play, client, entry, game_id) for entry, game_id in zip(bots, ids)]
        assert all(job.result() for job in futures)


def summary(label, samples, path):
    metrics = defaultdict(list)
    metrics["wss_us"] = samples
    for line in path.read_text().splitlines():
        name, value = line.split()
        metrics[name].append(int(value))
    for name, values in metrics.items():
        data = sorted(values)
        print(label, name, len(data), "max", max(data), "p50/p95/p99", *[data[(len(data)*p+99)//100-1] for p in (50,95,99)])
    if label == "saturated":
        assert max(metrics["occupied_slots"]) == 4
        assert len(metrics["nodes"]) == len(samples) // len(OPENING) * 4
    import gzip
    (Path("target/task24") / f"{label}.txt.gz").write_bytes(gzip.compress(
        path.read_bytes() + "".join(f"wss_us {sample}\n" for sample in samples).encode(), mtime=0))


def suite(binary, env, listen, sql, root):
    sql("UPDATE chess.match_admission_policy SET human_pair_limit=1000, bot_anchor_limit=1000", "task22")
    for label in ("idle", "saturated"):
        path = root / label
        samples = []
        with service(binary, dict(env, CHESSRUST_TEST_TIMINGS=str(path)), listen) as client, ExitStack() as stack:
            accounts = [signup(client, f"{label}_{i}") for i in range(11)]
            users = [(a, stack.enter_context(control(client,a[0])), stack.enter_context(client.ws(a[0])))
                     for a in accounts]
            # Run a disconnected bullet clock concurrently with each load phase.
            token = call(users[9][1], "friend_create", settings=RANKED)["invite"]
            flag = call(users[10][1], "friend_join", settings=RANKED, invite=token)["game_id"]
            for revision, entry in enumerate(users[9:11]):
                send(entry[2], request(flag, revision, "ready"))
                entry[2].close()
            bots = users[4:8] if label == "saturated" else []
            if bots:
                ids = [reserve(entry[1]) for entry in bots]
                assert call(users[8][1], "ai_ranked", settings=RANKED)["code"] == "rate_limited"
                for entry, gid in zip(bots, ids):
                    send(entry[2], request(gid, 0, "abort"))
                print("4 slots reserved, excess rejected before start, all released")
            with ThreadPoolExecutor(8) as threads:
                start = time.monotonic()
                count = 0
                while True:
                    pair = users[:2] if count % 2 == 0 else users[2:4]
                    human(client, pair, samples, threads, bots)
                    count += 1
                    elapsed = time.monotonic() - start
                    if count % 5 == 1:
                        print(label, count, round(elapsed, 2), "seconds")
                    if elapsed >= (72 if label == "idle" else duration):
                        break
                    time.sleep(max(0, start + count*12 - time.monotonic()))
                print(label, count, "cycles completed in", round(elapsed, 2), "seconds")
            terminal = snapshot(client, users[9][0][0], flag)["payload"]["terminal"]
            assert terminal["termination"] == "timeout"
        summary(label, samples, path)
        assert sql("SELECT count(*) FROM chess.active_ranked_locks", "task22") == "0"


if __name__ == "__main__":
    shared["main"](suite)
