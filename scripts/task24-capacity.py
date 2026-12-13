"""Local 100-socket/50-match capacity probe using the normal rate limits."""
from concurrent.futures import ThreadPoolExecutor
from contextlib import ExitStack
import runpy
import time

shared = runpy.run_path("scripts/task24-server.py")
service, signup, request, send, receipt, match = (
    shared[key] for key in ("service", "signup", "request", "send", "receipt", "match"))


def suite(binary, env, listen, sql, root):
    with service(binary, env, listen) as client, ExitStack() as stack:
        users = []
        for batch in range(5):
            if batch:
                time.sleep(61)
            for number in range(20):
                account = signup(client, f"capacity_{batch}_{number}")
                for attempt in range(3):
                    try:
                        ws = client.ws(account[0])
                        break
                    except TimeoutError:
                        print("Handshake timeout at", len(users), "open sockets")
                        if attempt == 2:
                            raise
                        time.sleep(1)
                users.append((account, stack.enter_context(ws)))
            print(len(users), "authenticated sockets open")
        games = []
        for white, black in zip(users[::2], users[1::2], strict=True):
            terms = match["pair"](white[0], black[0], preset="Bullet1_0")
            gid = match["reserve"](binary, env, terms)
            games.append((white, black, gid))

        def phase(index, action, uci=None):
            def apply(game):
                white, black, gid = game
                seat = (white, black)[index % 2]
                payload = {"uci": uci} if uci else None
                frame = request(gid, index, action, payload)
                begin = time.perf_counter_ns()
                ack, events = send(seat[1], frame)
                elapsed = (time.perf_counter_ns() - begin) / 1e6
                assert ack["revision"] == index + 1
                if uci:
                    assert any(e["kind"] == "move" and e["payload"]["uci"] == uci for e in events)
                return elapsed

            with ThreadPoolExecutor(50) as jobs:
                times = sorted(jobs.map(apply, games))
            print(action, index, "50 ACK p50/p95/p99 ms", *(round(times[i], 2) for i in (24, 47, 49)))

        phase(0, "ready")
        phase(1, "ready")
        for turn, uci in enumerate(shared["OPENING"][:6]):
            phase(turn + 2, "move", uci)
        phase(8, "resign")
        for white, _, gid in games:
            assert len(receipt(client, white[0][0], gid)["rating_events"]) == 2
        assert sql("SELECT count(*) FROM chess.active_ranked_locks", "task22") == "0"
        assert sql("SELECT count(*) FROM chess.rating_events", "task22") == "100"
        print("50 finalized games, 100 rating events, no remaining locks")


if __name__ == "__main__":
    shared["main"](suite)
