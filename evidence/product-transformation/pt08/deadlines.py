"""Disposable PT-08 deadline/expiry and promotion fixture. Invoke from repository root."""
from concurrent.futures import ThreadPoolExecutor
from importlib import import_module
import os
from pathlib import Path
import secrets
import sys
import tempfile
import time

sys.path.insert(0, "scripts")
pt = import_module("pt08-browser")
game = pt.game
server = pt.foundation


def run_case(client, sql, loaded):
    def post(user, action, **config):
        return client.request("POST", "/v1/lobby", (200, 429) if action == "status" else 200,
                              dict(action=action, **config), credential=user)[0]

    def pair(a, b):
        settings = dict(ranked=False, preset="Bullet1_0", variant="Standard")
        assert post(a, "queue", **settings)["state"] == "waiting"
        seat = post(b, "queue", **settings)
        return seat["game_id"], (b, a) if seat["white"] else (a, b)

    a, b, x, y, *load = [client.sign("/v1/guest", {}, 201, native=True)[0] for _ in range(12)]
    key, players = pair(a, b)
    revision = game.start(client, *players, key)
    for i, uci in enumerate("a2a4 h7h5 a4a5 h5h4 a5a6 h4h3 a6b7 h3g2 b7a8q".split()):
        frame = game.request(key, revision, "move", {"uci": uci})
        ack, _ = game.command(client, players[i % 2], frame)
        revision = ack["revision"]
    snap = game.snapshot(client, a, key)["payload"]
    assert snap["moves"][-1]["san"].startswith("bxa8=Q")
    # Concurrent resignation and next move may serialize either way. No double commit.
    with ThreadPoolExecutor(2) as pool:
        move = pool.submit(game.command, client, players[1], game.request(key, revision, "move", {"uci": "g2h1q"}), None)
        resign = pool.submit(game.command, client, players[0], game.request(key, revision, "resign"), None)
        results = [f.result()[0]["payload"].get("disposition") for f in [move, resign]]
    assert sorted(results) == ["applied", "resync_required"], results
    state = game.snapshot(client, a, key)
    if not state["payload"]["terminal"]:
        game.command(client, a, game.request(key, state["revision"], "resign"))
    print("Promotion with capture and concurrent move/resignation", results)
    waiting, _ = pair(x, y)
    current, players = pair(a, b)
    game.command(client, players[0], game.request(current, 0, "ready"))
    before = time.perf_counter()
    game.command(client, players[1], game.request(current, 1, "ready"))
    after = time.perf_counter()
    with client.ws(a) as ws, ThreadPoolExecutor(8) as pool:
        game.send(ws, game.request(current, 2, "sync", {"last_seq": 0}))
        def queue(user):
            replies = []
            while time.perf_counter() < after+60.45 and len(replies) < 84:
                replies.append(post(user, "status").get("state"))
            return len(replies), replies.count(None)
        time.sleep(max(0, after+59.75-time.perf_counter()))
        work = [pool.submit(queue, u) for u in load] if loaded else []
        packet = game.receive(ws)
        visible = time.perf_counter()
        assert packet["kind"] == "finished" and packet["payload"]["termination"] == "timeout"
        print("Saturated" if loaded else "Idle", "flag broadcast overshoot bounds ms",
              round((visible-after-60)*1000, 2), round((visible-before-60)*1000, 2))
        print("Per client requests / backpressure", [f.result() for f in work])
    time.sleep(.5)
    assert game.snapshot(client, x, waiting)["payload"]["terminal"]["result"] == "aborted"
    assert sql("SELECT count(*) FROM chess.rating_events", "task22") == "0"
    assert sql("SELECT count(*) FROM chess.seats WHERE active", "task22") == "0"
    post(x, "queue", ranked=False, preset="Bullet1_0", variant="Standard")
    print("Waiting expiry, no ratings, explicit requeue verified")
    post(x, "cancel", generation=post(x, "status")["generation"])


binary, pg, openssl = map(Path, sys.argv[1:])
with tempfile.TemporaryDirectory() as tmp:
    root = Path(tmp)
    cert, key = root / "cert.pem", root / "key.pem"
    server.run(openssl, "req", "-x509", "-newkey", "rsa:2048", "-noenc", "-days", "1",
               "-subj", "/CN=ChessRust loopback", "-addext", "subjectAltName=IP:127.0.0.1",
               "-keyout", key, "-out", cert)
    with server.postgres(root, pg) as (pg, url, sql):
        sql("CREATE ROLE task23_writer LOGIN NOSUPERUSER NOCREATEDB NOCREATEROLE")
        listen = f"127.0.0.1:{server.port()}"
        env = dict(os.environ, DATABASE_URL=url("task22", "task22_service"),
                   CHESSRUST_MATCH_DATABASE_URL=url("task22", "task23_writer"),
                   CHESSRUST_LISTEN=listen, CHESSRUST_ORIGIN="https://"+listen,
                   CHESSRUST_TLS_CERT=str(cert), CHESSRUST_TLS_KEY=str(key),
                   CHESSRUST_RECEIPT_SEED=secrets.token_urlsafe(32))
        server.run(binary, "migrate", env=env | {"DATABASE_URL": url("task22")})
        for role, name, flag in (("task22_service", "runtime", "runtime"), ("task23_writer", "match", "writer")):
            server.run(server.pg_bin(pg, "psql"), "-Xw", "-d", url("task22"), "-v", f"{flag}={role}",
                       "-f", f"crates/chess-server/migrations/{name}-grants.psql")
        for loaded in (False, True):
            with server.service(binary, env, listen) as client:
                run_case(client, sql, loaded)
