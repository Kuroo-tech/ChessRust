"""Exercise isolated anchor qualification boundaries against the real match actor."""
from concurrent.futures import ThreadPoolExecutor
from contextlib import ExitStack
import runpy
import time

pool = runpy.run_path("scripts/task24-pool.py")
service, signup, snapshot, receipt, request, send, control, call, ranked, bot, reserve, play = (
    pool[key] for key in ("service", "signup", "snapshot", "receipt", "request", "send",
                          "control", "call", "RANKED", "BOT", "reserve", "play"))


def suite(binary, env, listen, sql, root):
    with service(binary, env, listen) as client, ExitStack() as stack:
        account = signup(client, "anchor_account")
        peer = signup(client, "anchor_peer")
        lobby = stack.enter_context(control(client, account[0]))
        second = stack.enter_context(control(client, account[0]))
        rival = stack.enter_context(control(client, peer[0]))
        ws = stack.enter_context(client.ws(account[0]))
        entry = (account, lobby, ws)
        with ThreadPoolExecutor(2) as threads:
            jobs = [threads.submit(call, s, "ai_ranked", settings=ranked, color="black", challenge_bot=bot)
                    for s in (lobby, second)]
        replies = [job.result() for job in jobs]
        assert sorted(r["kind"] for r in replies) == ["error", "reserved"]
        gid = next(r["game_id"] for r in replies if r["kind"] == "reserved")
        assert call(second, "queue_join", settings=ranked)["kind"] == "error"
        assert call(second, "friend_create", settings=ranked)["kind"] == "error"
        token = call(rival, "friend_create", settings=ranked)["invite"]
        assert call(second, "friend_join", settings=ranked, invite=token)["kind"] == "error"
        call(rival, "friend_revoke")
        send(ws, request(gid, 0, "ready"))
        send(ws, request(gid, 1, "move", {"uci": "e2e4"}), "invalid_command")
        first = play(client, entry, gid)
        gid = reserve(lobby)
        send(ws, request(gid, 0, "ready"))
        assert play(client, entry, gid) == first
        print("Same seeded native opening twice", first, "client bot move rejected and all admissions excluded")
        gid = reserve(lobby, color="white")
        send(ws, request(gid, 0, "ready"))
        move = request(gid, 1, "move", {"uci": "e2e4"})
        send(ws, move)
        send(ws, move, "duplicate")
        with client.ws(account[0]) as reconnect:
            until = time.monotonic() + 6
            while True:
                state = snapshot(client, account[0], gid)
                if state["payload"]["ply"] == 2:
                    break
                assert time.monotonic() < until
                time.sleep(0.15)
            assert state["payload"]["clock"]["black_ms"] < 60000
            send(reconnect, request(gid, state["revision"], "resign"))
        print("Bot reply as Black charged real elapsed time, duplicate ignored, WSS reconnect recovered")
        gid = reserve(lobby, "Chess960")
        send(ws, request(gid, 0, "ready"))
        send(ws, request(gid, 1, "resign"))
        time.sleep(1.5)
        assert snapshot(client, account[0], gid)["payload"]["ply"] == 0
        print("Cancelled in-flight Chess960 turn never committed a stale move")
        for index in range(6):
            gid = reserve(lobby, "Chess960" if index % 2 == 0 else "Standard")
            send(ws, request(gid, 0, "ready"))
            play(client, entry, gid)
        assert call(lobby, "ai_ranked", settings=ranked, challenge_bot=bot)["code"] == "unavailable_use_casual_or_retry"
        assert sql("SELECT count(*) FROM chess.rating_events", "task22") == "10"
        assert sql("SELECT count(*) FROM chess.active_ranked_locks", "task22") == "0"
        sql("UPDATE chess.matches SET created_at=now()-interval '25 hours'", "task22")
        gid = reserve(lobby)
        send(ws, request(gid, 0, "abort"))
        random_game = call(rival, "ai_ranked", settings=ranked)
        assert random_game["kind"] == "reserved"
        with client.ws(peer[0]) as other:
            send(other, request(random_game["game_id"], 0, "abort"))
        print("10 shared anchor games enforced across variants, aged window released, automatic selection admitted")
    with service(binary, dict(env, CHESSRUST_TEST_PANIC="1"), listen) as client:
        with control(client, peer[0]) as lobby, client.ws(peer[0]) as ws:
            gid = reserve(lobby)
            send(ws, request(gid, 0, "ready"))
            play(client, (peer, lobby, ws), gid, failure=True)
            assert sql("SELECT count(*) FROM chess.active_ranked_locks", "task22") == "0"
            assert sql("SELECT count(*) FROM chess.rating_events", "task22") == "10"
            print("Worker unwind aborted with zero rating events and released the global lock")


if __name__ == "__main__":
    pool["shared"]["main"](suite)
