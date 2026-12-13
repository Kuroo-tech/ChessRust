"""Task 24 control-plane parity and Windows PostgreSQL/WSS regression."""
from concurrent.futures import ThreadPoolExecutor
from contextlib import ExitStack
import base64
import json
import os
from pathlib import Path
import runpy
import sys
import tempfile
import time
from uuid import uuid4

from jsonschema import Draft202012Validator, FormatChecker
from websockets.exceptions import ConnectionClosed, InvalidStatus
from websockets.sync.client import connect


match = runpy.run_path("scripts/task23-server.py")
postgres, service, run, port, signup, snapshot, receipt, request, send = (
    match[key] for key in ("postgres", "service", "run", "port", "signup", "snapshot",
                           "receipt", "request", "send")
)
schema = Draft202012Validator(
    json.loads(Path("crates/chess-server/tests/control-wire.v1.schema.json").read_bytes()),
    format_checker=FormatChecker(),
)
RANKED = dict(variant="Standard", preset="Bullet1_0", ranked=True)
CASUAL = dict(RANKED, ranked=False)
FRIEND = dict(RANKED, variant="Chess960", preset="Blitz3_2")
CONFLICT = dict(kind="error", code="unavailable_use_casual_or_retry")


def control(client, credential, origin=None):
    return connect("wss://" + client.listen + "/v1/control", origin=origin or client.url,
                   ssl=client.tls, additional_headers=[credential] if credential else None,
                   subprotocols=["chessrust.v1"], proxy=None, open_timeout=6, close_timeout=2)


def frame(kind, **fields):
    return dict(protocol_version=1, request_id=str(uuid4()), command=dict(kind=kind, **fields))


def call(ws, kind, **fields):
    value = frame(kind, **fields)
    schema.validate(value)
    ws.send(json.dumps(value))
    reply = json.loads(ws.recv(timeout=8))
    schema.validate(reply)
    assert reply["request_id"] == value["request_id"]
    return reply["status"]


def game(client, accounts, game_id, sockets, rated):
    creds = [account[0] for account in accounts]
    state = snapshot(client, creds[0], game_id)
    assert state["payload"]["state"] == "waiting"
    terms = state["payload"]["match"]
    assert all(player["kind"] in {"human", "guest"} for player in (
        terms["white"], terms["black"],
    ))
    revision = state["revision"]
    for ws in sockets:
        ack, _ = send(ws, request(game_id, revision, "ready"))
        revision = ack["revision"]
    side = terms["white"]["id"]
    white = 0 if accounts[0][1] is None or side == accounts[0][1] else 1
    ack, _ = send(sockets[white], request(game_id, revision, "move", {"uci": "e2e4"})) \
        if terms["variant"] == "standard" and rated else ({"revision": revision}, [])
    _, events = send(sockets[0], request(game_id, ack["revision"], "resign"))
    terminal = next(event["payload"] for event in events if event["kind"] == "finished")
    assert terminal["rating_status"] == ("rated" if rated else "unrated")
    if rated:
        result = receipt(client, creds[0], game_id)
        assert {event["account_id"] for event in result["rating_events"]} == {entry[1] for entry in accounts}
        return result
    assert not terminal["receipt_available"]


def require_closed(client, credential, value):
    assert not schema.is_valid(value)
    with control(client, credential) as ws:
        ws.send(json.dumps(value))
        try:
            ws.recv(timeout=5)
        except ConnectionClosed as error:
            assert error.rcvd and error.rcvd.code == 1007
        else:
            raise AssertionError("malformed control command accepted")


def run_checks(client, sql):
    a, b, outsider = [signup(client, handle) for handle in ("queue_first", "queue_second", "room_outsider")]
    guest, _ = client.sign("/v1/guest", {}, 201, native=True)
    alternate, _ = client.sign("/v1/login", {"handle": "queue_first", "password": "temp-synthetic-password"},
                               native=True)

    for cred, origin, expected in [(None, None, 401), (a[0], "https://wrong.invalid", 403)]:
        try:
            control(client, cred, origin)
        except InvalidStatus as error:
            assert error.response.status_code == expected
        else:
            raise AssertionError("unauthorized control socket opened")

    require_closed(client, a[0], frame("queue_join", settings=dict(RANKED, rating=2000)))
    require_closed(client, a[0], frame("ai_ranked", settings=RANKED, move="e2e4"))
    require_closed(client, a[0], dict(frame("friend_revoke"), protocol_version=2))

    with ExitStack() as sockets:
        ca, cb, co, cg = [sockets.enter_context(control(client, cred))
                          for cred in (a[0], b[0], outsider[0], guest)]
        ga, gb, gg = [sockets.enter_context(client.ws(cred)) for cred in (a[0], b[0], guest)]
        assert call(ca, "ai_ranked", settings=RANKED) == dict(kind="practice_only")
        assert call(cg, "queue_join", settings=RANKED) == dict(kind="error", code="forbidden")
        first = call(ca, "queue_join", settings=RANKED)
        assert first["kind"] == "waiting"
        assert call(ca, "queue_join", settings=RANKED) == CONFLICT
        with control(client, alternate) as duplicate:
            assert call(duplicate, "queue_join", settings=RANKED) == CONFLICT
        assert call(ca, "ai_ranked", settings=RANKED) == CONFLICT
        with ThreadPoolExecutor(2) as threads:
            cancel = threads.submit(call, ca, "queue_cancel", generation=first["generation"])
            join = threads.submit(call, cb, "queue_join", settings=RANKED)
        cancelled, matched = cancel.result(), join.result()
        if cancelled["kind"] == "idle":
            assert matched["kind"] == "waiting", (cancelled, matched)
            matched = call(ca, "queue_join", settings=RANKED)
        else:
            assert cancelled == CONFLICT and matched["kind"] == "reserved", (cancelled, matched)
        game_id = matched["game_id"]
        assert call(cb, "queue_status") == dict(kind="reserved", game_id=game_id)
        client.request("GET", f"/v1/games/{game_id}/snapshot", 404, credential=outsider[0])
        assert call(ca, "friend_create", settings=FRIEND) == CONFLICT
        counter = sql("SELECT count(*) FROM chess.active_ranked_locks", "task22")
        assert counter == "2"
        revision = snapshot(client, a[0], game_id)["revision"]
        send(ga, request(game_id, revision, "ready"))
        sql(f"UPDATE chess.live_matches SET ready_until=clock_timestamp() WHERE game_id='{game_id}'", "task22")
        end = time.monotonic() + 5
        while snapshot(client, a[0], game_id)["payload"]["state"] != "finished":
            assert time.monotonic() < end, "expired reservation not aborted"
            time.sleep(0.05)
        ready = call(ca, "queue_status")
        assert ready["kind"] == "waiting" and call(cb, "queue_status") == dict(kind="idle")
        assert sql("SELECT count(*) FROM chess.active_ranked_locks", "task22") == "0"
        assert sql("SELECT count(*) FROM chess.rating_events", "task22") == "0"
        assert call(ca, "queue_cancel", generation=ready["generation"]) == dict(kind="idle")
        print("24-A race, reservation expiry/requeue, account-only ranked and no bot substitution")

        ticket = call(ca, "queue_join", settings=RANKED)
        mismatch = call(cb, "queue_join", settings=FRIEND)
        assert ticket["kind"] == mismatch["kind"] == "waiting"
        assert call(cb, "queue_cancel", generation=mismatch["generation"]) == dict(kind="idle")
        public = call(cb, "queue_join", settings=RANKED)
        res = game(client, [a, b], public["game_id"], [ga, gb], True)
        assert res["mode"] == "public_ranked"

        token = call(ca, "friend_create", settings=FRIEND, chess960_index=518)["invite"]
        assert call(ca, "friend_join", invite=token, settings=FRIEND, chess960_index=518)["code"] == "invalid_request"
        assert call(cg, "friend_preview", invite=token)["code"] == "forbidden"
        assert call(ca, "friend_revoke") == dict(kind="idle")
        assert call(cb, "friend_preview", invite=token)["code"] == "not_found"
        token = call(ca, "friend_create", settings=FRIEND, chess960_index=518)["invite"]
        sql("UPDATE chess.friend_invites SET expires_at=clock_timestamp()", "task22")
        assert call(cb, "friend_preview", invite=token)["code"] == "not_found"
        token = call(ca, "friend_create", settings=FRIEND, chess960_index=518)["invite"]
        preview = call(cb, "friend_preview", invite=token)
        assert preview == dict(kind="friend_terms", settings=FRIEND, chess960_index=518)
        assert call(cb, "friend_join", invite=token, settings=FRIEND, chess960_index=517)["code"] == "invalid_request"
        with ThreadPoolExecutor(2) as threads:
            jobs = [threads.submit(call, ws, "friend_join", invite=token, settings=FRIEND, chess960_index=518)
                    for ws in (cb, co)]
        pair = [job.result() for job in jobs]
        assert sorted(entry["kind"] for entry in pair) == ["error", "reserved"], pair
        winner = b if pair[0]["kind"] == "reserved" else outsider
        game_id = next(entry["game_id"] for entry in pair if entry["kind"] == "reserved")
        assert call(ca, "queue_status") == dict(kind="reserved", game_id=game_id)
        won = gb if winner == b else sockets.enter_context(client.ws(outsider[0]))
        res = game(client, [a, winner], game_id, [ga, won], True)
        assert res["mode"] == "friend_ranked" and res["variant"] == "chess960" and res["chess960_index"] == 518
        print("24-B invite auth, expiry, revoke, single redemption, agreed Chess960 and shared Elo")

        sql("UPDATE chess.match_admission_policy SET human_pair_limit=1", "task22")
        token = call(ca, "friend_create", settings=FRIEND)["invite"]
        assert call(cb, "friend_join", invite=token, settings=FRIEND) == CONFLICT
        assert call(ca, "friend_revoke") == dict(kind="idle")
        assert call(cg, "queue_join", settings=CASUAL)["kind"] == "waiting"
        casual = call(ca, "queue_join", settings=CASUAL)
        before = client.request("GET", "/v1/account", 200, credential=a[0])[0]
        game(client, [a, (guest, None)], casual["game_id"], [ga, gg], False)
        assert client.request("GET", "/v1/account", 200, credential=a[0])[0] == before
        assert sql("SELECT count(*) FROM chess.active_ranked_locks", "task22") == "0"
        assert call(ca, "ai_ranked", settings=RANKED) == dict(kind="practice_only")
        assert sql("SELECT count(*) FROM chess.matches WHERE mode='ai_ranked'", "task22") == "0"
        assert sql("SELECT count(*) FROM chess.match_fairness_flags", "task22") == "2"
        print("Shared human-pair cap, guest casual authority, one lock, practice fallback and zero synthetic AI games")


OPENING = (
    "e2e4 e7e5 g1f3 b8c6 f1b5 a7a6 b5a4 g8f6 e1g1 f8e7 f1e1 b7b5 "
    "a4b3 d7d6 c2c3 e8g8 h2h3 c6b8 d2d4 b8d7 c3c4 c7c6 b1c3 d8c7"
).split()


def human_game(client, accounts):
    a, b = accounts
    with control(client, a[0]) as host, control(client, b[0]) as friend:
        token = call(host, "friend_create", settings=RANKED)["invite"]
        game_id = call(friend, "friend_join", settings=RANKED, invite=token)["game_id"]
    state = snapshot(client, a[0], game_id)
    white, black = accounts if state["payload"]["match"]["white"]["id"] == a[1] else (b, a)
    with client.ws(white[0]) as w, client.ws(black[0]) as b:
        revision = state["revision"]
        for ws in (w, b):
            ack, _ = send(ws, request(game_id, revision, "ready"))
            revision = ack["revision"]
        samples = []
        for index, uci in enumerate(OPENING):
            move = request(game_id, revision, "move", {"uci": uci})
            start = time.perf_counter_ns()
            ack, events = send((w, b)[index % 2], move)
            samples.append((time.perf_counter_ns() - start) / 1_000_000)
            assert any(event["kind"] == "move" for event in events)
            revision = ack["revision"]
        send(w, request(game_id, revision, "resign"))
        result = receipt(client, white[0], game_id)
        assert result["mode"] == "friend_ranked" and len(result["rating_events"]) == 2
        return samples


def human_load(client, sql):
    def emit(label, samples):
        ordered = sorted(samples)
        points = " ".join(f"p{p}={ordered[(len(ordered)*p+99)//100-1]:.2f}ms" for p in (50, 95, 99))
        print(f"Human {label} WSS move-to-ACK n={len(ordered)} {points}")

    users = [signup(client, f"load_user_{i}") for i in range(8)]
    pairs = list(zip(users[::2], users[1::2], strict=True))
    emit("one-game", human_game(client, pairs[0]))
    with ThreadPoolExecutor(len(pairs)) as jobs:
        batches = jobs.map(lambda pair: human_game(client, pair), pairs)
        emit("four-concurrent-games", [sample for batch in batches for sample in batch])
    assert sql("SELECT count(*) FROM chess.active_ranked_locks", "task22") == "0"


def main(suite=None):
    binary, pg, openssl = (Path(item).resolve() for item in sys.argv[1:])
    Draft202012Validator.check_schema(schema.schema)
    with tempfile.TemporaryDirectory(prefix="chessrust-24-") as directory:
        root = Path(directory)
        cert, key = root / "cert.pem", root / "key.pem"
        run(openssl, "req", "-x509", "-newkey", "rsa:2048", "-noenc", "-days", "1",
            "-subj", "/CN=ChessRust Task 24 loopback", "-addext", "subjectAltName=IP:127.0.0.1",
            "-keyout", key, "-out", cert)
        with postgres(root, pg) as (_, url, sql):
            sql("CREATE ROLE task24_writer LOGIN NOSUPERUSER NOCREATEDB NOCREATEROLE")
            listen = f"127.0.0.1:{port()}"
            owner = dict(os.environ, DATABASE_URL=url("task22"))
            env = dict(os.environ, DATABASE_URL=url("task22", "task22_service"),
                       CHESSRUST_MATCH_DATABASE_URL=url("task22", "task24_writer"),
                       CHESSRUST_LISTEN=listen, CHESSRUST_ORIGIN=f"https://{listen}",
                       CHESSRUST_TLS_CERT=str(cert), CHESSRUST_TLS_KEY=str(key),
                       CHESSRUST_RECEIPT_SEED=base64.urlsafe_b64encode(os.urandom(32)).decode().rstrip("="))
            run(binary, "migrate", env=owner)
            run(binary, "migrate", env=owner)
            for role, name, flag in (("task22_service", "runtime", "runtime"), ("task24_writer", "match", "writer")):
                run(pg / "psql.exe", "-Xw", "-d", url("task22"), "-v", f"{flag}={role}", "-f",
                    f"crates/chess-server/migrations/{name}-grants.psql")
            sql("SELECT * FROM chess.friend_invites", "task22", "task22_service", check=False)
            sql("SELECT token_hash FROM chess.sessions", "task22", "task24_writer", check=False)
            sql("UPDATE chess.match_admission_policy SET human_pair_limit=999", "task22", "task24_writer", check=False)
            if suite:
                suite(binary, env, listen, sql, root)
                return
            with service(binary, env, listen) as client:
                run_checks(client, sql)
            sql("UPDATE chess.match_admission_policy SET human_pair_limit=5", "task22")
            with service(binary, env, listen) as client:
                human_load(client, sql)


if __name__ == "__main__":
    main()
