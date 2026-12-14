"""Task 23 runtime verification with a disposable PostgreSQL cluster and WSS."""
from concurrent.futures import ThreadPoolExecutor
from collections import Counter
import base64
import json
import os
from pathlib import Path
import runpy
import random
import subprocess
import sys
import tempfile
import time
from uuid import uuid4

from jsonschema import Draft202012Validator, FormatChecker
from websockets.exceptions import ConnectionClosed


foundation = runpy.run_path("scripts/task22-server.py")
postgres, pg_bin, service, run, port = (foundation[key] for key in ("postgres", "pg_bin", "service", "run", "port"))
wire, receipt_schema = (
    Draft202012Validator(json.loads(Path(f"SCHEMAS/{name}.v1.schema.json").read_bytes()),
                         format_checker=FormatChecker())
    for name in ("online-protocol", "match-receipt")
)


def invoke(binary, mode, data, env):
    return subprocess.run([binary, mode], input=json.dumps(data), env=env, capture_output=True,
                          text=True, timeout=12)


def pair(white, black, mode="public_ranked", variant="Standard", preset="Blitz3_2", index=None):
    return dict(white=white[1], black=black[1], mode=mode, variant=variant,
                preset=preset, chess960_index=index)


def reserve(binary, env, data):
    result = invoke(binary, "reserve", data, env)
    assert result.returncode == 0, result.stderr
    return result.stdout.strip()


def signup(client, name):
    user, _ = client.sign("/v1/signup", {"handle": name, "password": "temp-synthetic-password"},
                          201, native=True)
    return user, client.request("GET", "/v1/account", 200, credential=user)[0]["id"]


def request(game, revision, kind, payload=None):
    event = dict(protocol_version=1, message_type="command", game_id=game, expected_revision=revision,
                 kind=kind, payload={} if payload is None else payload, command_id=str(uuid4()))
    wire.validate(event)
    return event


def receive(socket):
    event = json.loads(socket.recv(timeout=12))
    wire.validate(event)
    return event


def send(socket, frame, result="applied"):
    socket.send(json.dumps(frame))
    seen = []
    while True:
        event = receive(socket)
        if event["kind"] in {"ack", "error"}:
            assert event["payload"]["command_id"] == frame["command_id"], event
            status = event["payload"].get("disposition", event["payload"].get("code"))
            assert result is None or status == result, event
            return event, seen
        seen.append(event)


def command(client, user, frame, result="applied"):
    with client.ws(user) as socket:
        return send(socket, frame, result)


def snapshot(client, user, game, offset=0):
    event = client.request("GET", f"/v1/games/{game}/snapshot?from_ply={offset}", 200,
                           credential=user)[0]
    wire.validate(event)
    assert event["kind"] == "snapshot"
    return event


def receipt(client, user, game):
    data = client.request("GET", f"/v1/games/{game}/receipt", 200, credential=user)[0]
    receipt_schema.validate(data)
    return data


def verify_signature(data, public, root, openssl):
    def unbase(value):
        return base64.urlsafe_b64decode(value + "=" * (-len(value) % 4))
    assert data["key_id"] == public["key_id"]
    unsigned = dict(data)
    signature = unbase(unsigned.pop("signature"))
    unsigned["rating_events"] = [dict(row, score=int(row["score"]) if row["score"] in {0, 1}
                                      else row["score"]) for row in data["rating_events"]]
    canonical = json.dumps(unsigned, ensure_ascii=False, sort_keys=True, separators=(",", ":"))
    (root / "receipt-msg").write_bytes(b"ChessRust/server-receipt/v1\0" + canonical.encode())
    (root / "receipt-sig").write_bytes(signature)
    (root / "receipt-key.der").write_bytes(bytes.fromhex("302a300506032b6570032100")
                                           + unbase(public["public_key"]))
    args = (openssl, "pkeyutl", "-verify", "-pubin", "-keyform", "DER",
            "-inkey", root / "receipt-key.der", "-rawin", "-in", root / "receipt-msg",
            "-sigfile", root / "receipt-sig")
    run(*args)
    (root / "receipt-msg").write_bytes(b"ChessRust/server-receipt/v1\0{}")
    assert subprocess.run(args, capture_output=True).returncode != 0


def start(client, white, black, game):
    command(client, white, request(game, 0, "ready"))
    waiting = snapshot(client, white, game)["payload"]
    assert waiting["state"] == "ready" and waiting["clock"]["status"] == "waiting"
    ack, events = command(client, black, request(game, 1, "ready"))
    assert ack["revision"] == 2 and [item["kind"] for item in events] == ["ready", "started"]
    return ack["revision"]


def accounts(sql, ids):
    values = ",".join(f"'{value}'" for value in ids)
    return sql(f"SELECT handle, rating, rated_games, rating_revision FROM chess.accounts "
               f"WHERE id IN ({values}) ORDER BY handle", "task22")


def standard(client, users, sql, binary, env, root, openssl):
    white, black, outsider = users[:3]
    choices = [pair(white, black), pair(white, outsider, "friend_ranked", "Chess960")]
    with ThreadPoolExecutor(max_workers=2) as executor:
        outcomes = list(executor.map(lambda data: invoke(binary, "reserve", data, env), choices))
    assert [p.returncode for p in outcomes].count(0) == 1, outcomes
    assert sql("SELECT count(*) FROM chess.active_ranked_locks", "task22") == "2"
    race_winner = next(p.stdout.strip() for p in outcomes if p.returncode == 0)
    command(client, white[0], request(race_winner, 0, "abort"))
    game = reserve(binary, env, pair(white, black))
    revision = start(client, white[0], black[0], game)
    command(client, outsider[0], request(game, revision, "move", {"uci": "e2e4"}), "unavailable_game")
    client.request("GET", f"/v1/games/{game}/snapshot", 404, credential=outsider[0])
    client.request("GET", f"/v1/games/{game}/receipt", 404, credential=outsider[0])
    command(client, white[0], request(game, revision, "move", {"uci": "e2e5"}), "invalid_command")
    command(client, black[0], request(game, revision, "move", {"uci": "e7e5"}), "invalid_command")
    first = request(game, revision, "move", {"uci": "e2e4"})
    for payload in ('"elapsed_ms":0,', '"uci":"e2e3",', '"result":"white_win",'):
        forged = json.dumps(first).replace('"uci":', payload + '"uci":')
        with client.ws(white[0]) as socket:
            socket.send(forged)
            try:
                receive(socket)
                raise AssertionError("unexpected acceptance of malformed move")
            except ConnectionClosed as closed:
                assert closed.rcvd and closed.rcvd.code == 1007
    started_seq = snapshot(client, white[0], game)["seq"]
    with client.ws(white[0]) as sender, client.ws(black[0]) as peer:
        _, sync = send(peer, request(game, revision, "sync", {"last_seq": started_seq}))
        assert sync and sync[0]["kind"] == "snapshot"
        sender.send(json.dumps(first))
        played = receive(peer)
        assert played["kind"] == "move" and played["payload"]["uci"] == "e2e4"
        assert started_seq + 1 == played["seq"]
        assert 180_000 < played["payload"]["clock"]["white_ms"] <= 182_000
        # Disconnect with an unread ACK, after the other player observed the commit.
    same, _ = command(client, white[0], first, "duplicate")
    assert same["seq"] == played["seq"] and same["revision"] == played["revision"]
    assert snapshot(client, white[0], game)["payload"]["moves"] == [played["payload"]]
    command(client, white[0], dict(first, payload={"uci": "d2d4"}), "command_conflict")
    command(client, black[0], request(game, revision, "move", {"uci": "e7e5"}), "resync_required")
    revision = same["revision"]
    before = accounts(sql, [white[1], black[1]])
    sql(f"""CREATE FUNCTION chess.reject_second() RETURNS trigger LANGUAGE plpgsql AS $$
        BEGIN
            IF NEW.account_id='{max(white[1], black[1])}' THEN RAISE EXCEPTION 'fixture rollback'; END IF;
            RETURN NEW;
        END $$;
        CREATE TRIGGER fault_rating BEFORE INSERT ON chess.rating_events
        FOR EACH ROW EXECUTE FUNCTION chess.reject_second()""", "task22")
    final = request(game, revision, "resign")
    command(client, black[0], final, "service_unavailable")
    assert accounts(sql, [white[1], black[1]]) == before
    assert snapshot(client, white[0], game)["revision"] == revision
    assert sql(f"SELECT count(*) FROM chess.rating_events WHERE game_id='{game}'", "task22") == "0"
    client.request("GET", f"/v1/games/{game}/receipt", 404, credential=white[0])
    sql("DROP TRIGGER fault_rating ON chess.rating_events; DROP FUNCTION chess.reject_second()", "task22")
    with ThreadPoolExecutor(max_workers=2) as executor:
        outcomes = list(executor.map(lambda _: command(client, black[0], final, None)[0], range(2)))
    assert sorted(ack["payload"]["disposition"] for ack in outcomes) == ["applied", "duplicate"]
    data = receipt(client, white[0], game)
    assert data == receipt(client, black[0], game)
    assert {row["account_id"]: row["delta"] for row in data["rating_events"]} == {white[1]: 16, black[1]: -16}
    assert data["result"] == "white_win"
    assert accounts(sql, [white[1], black[1]]) == "black_user|1184|1|1\nwhite_user|1216|1|1"
    key = client.request("GET", "/v1/receipt-key", 200, credential=white[0])[0]
    verify_signature(data, key, root, openssl)
    assert sql("SELECT count(*) FROM chess.active_ranked_locks", "task22") == "0"
    print("Standard WSS legality, global lock race, server increment, committed event broadcast, missing ACK, "
          "second-write rollback and signed two-player Elo")
    return game, data


def pagination(client, white, black, binary, env):
    game = reserve(binary, env, pair(white, black, preset="Rapid10_5"))
    revision = start(client, white[0], black[0], game)
    routes = [("b1", "a3", "c3"), ("g1", "f3", "h3"), ("b8", "a6", "c6"), ("g8", "f6", "h6")]
    randomizer = random.Random(23)
    active = [0, 0, 0, 0]
    repetitions = Counter({(*active, 0): 1})
    accepted_ms = []
    with client.ws(white[0]) as w, client.ws(black[0]) as b:
        for index in range(132):
            color = index % 2
            candidates = []
            for knight in range(color * 2, color * 2 + 2):
                for next_square in ([1, 2] if active[knight] == 0 else [0]):
                    next_state = active.copy()
                    next_state[knight] = next_square
                    candidates.append((repetitions[(*next_state, 1 - color)], knight, next_square))
            randomizer.shuffle(candidates)
            _, knight, destination = min(candidates, key=lambda entry: entry[0])
            uci = routes[knight][active[knight]] + routes[knight][destination]
            began = time.perf_counter()
            ack, _ = send((w, b)[color], request(game, revision, "move", {"uci": uci}))
            accepted_ms.append((time.perf_counter() - began) * 1000)
            revision = ack["revision"]
            active[knight] = destination
            repetitions[(*active, 1 - color)] += 1
        first = snapshot(client, white[0], game)
        second = snapshot(client, black[0], game, first["payload"]["next_from_ply"])
        assert first["revision"] == second["revision"] == revision
        assert first["payload"]["position_fen"] == second["payload"]["position_fen"]
        assert len(first["payload"]["moves"]) == 128 and second["payload"]["next_from_ply"] is None
        assert [move["ply"] for page in (first, second) for move in page["payload"]["moves"]] == list(range(1, 133))
        _, replay = send(w, request(game, revision, "sync", {"last_seq": second["seq"] - 3}))
        assert [event["seq"] for event in replay] == list(range(second["seq"] - 2, second["seq"] + 1))
        send(b, request(game, revision, "resign"))
    ordered = sorted(accepted_ms)
    print(f"Contiguous 128+4 ply snapshots and bounded replay over WSS. 132 loopback command-to-ACK "
          f"samples p50={ordered[65]:.2f}ms p95={ordered[125]:.2f}ms p99={ordered[130]:.2f}ms")


def chess960(client, white, black, binary, env):
    game = reserve(binary, env, pair(white, black, "friend_ranked", "Chess960", "Rapid10_5", 518))
    revision = start(client, white[0], black[0], game)
    moves = ["e2e4", "e7e5", "g1f3", "b8c6", "f1c4", "f8c5"]
    with client.ws(white[0]) as w, client.ws(black[0]) as b:
        for ply, move in enumerate(moves):
            ack, _ = send((w, b)[ply % 2], request(game, revision, "move", {"uci": move}))
            revision = ack["revision"]
        send(w, request(game, revision, "move", {"uci": "e1g1"}), "invalid_command")
        ack, events = send(w, request(game, revision, "move", {"uci": "e1h1"}))
        assert events[0]["payload"]["san"] == "O-O"
        final, _ = send(b, request(game, ack["revision"], "resign"))
    state = snapshot(client, white[0], game, 3)
    assert state["revision"] == final["revision"]
    assert [move["ply"] for move in state["payload"]["moves"]] == [4, 5, 6, 7]
    assert state["payload"]["moves"][-1]["uci"] == "e1h1"
    data = receipt(client, white[0], game)
    assert data["variant"] == "chess960" and data["mode"] == "friend_ranked"
    assert {row["rating_revision_after"] for row in data["rating_events"]} == {2}
    assert {row["before"] for row in data["rating_events"]} == {1216, 1184}
    print("Friend Chess960 canonical castling, replay offset and the same Elo accounts after Standard")


def anchor_transaction(client, sql, white, black, binary, env):
    # The shipped catalog is practice-only. Seed an isolated authority fixture
    # to test the transaction branch without exposing a bot admission endpoint.
    game, bot = uuid4(), uuid4()
    profile = client.request("GET", "/v1/account", 200, credential=white[0])[0]
    pin = dict(settings=dict(variant="standard", start_fen="rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
                             chess960_index=None, mode="ai_ranked", time_control_id="blitz_3_2",
                             policy_version="rating-v1",
                             white=dict(id=white[1], kind="human", handle=profile["handle"]),
                             black=dict(id=str(bot), kind="bot", handle="transaction_fixture")),
               preset="Blitz3_2", random_start=None,
               accounts=[dict(id=list(bytes.fromhex(white[1].replace("-", ""))), rating=profile["rating"],
                              rated_games=profile["rated_games"], revision=profile["rating_revision"]), None],
               anchor=dict(id=list(bot.bytes), rating=1200, variant="Standard", preset="Blitz3_2",
                           qualification={"Qualified": dict(anchor=1, strength=1, evaluator=1, model=None,
                                                            book=None, runtime="Native", time=1)}))
    projection = dict(ready=[False, True], started_ms=None, offer_id=None, terminal=None)
    sql(f"""BEGIN;
        INSERT INTO chess.matches (id,mode) VALUES ('{game}','ai_ranked');
        INSERT INTO chess.match_accounts VALUES ('{game}','{white[1]}');
        INSERT INTO chess.active_ranked_locks VALUES ('{white[1]}','{game}');
        INSERT INTO chess.live_matches (game_id,reservation,projection)
          VALUES ('{game}', '{json.dumps(pin)}', '{json.dumps(projection)}');
        COMMIT""", "task22")
    assert invoke(binary, "reserve", pair(white, black), env).returncode == 1
    with client.ws(white[0]) as socket:
        ack, _ = send(socket, request(str(game), 0, "ready"))
        ack, _ = send(socket, request(str(game), ack["revision"], "move", {"uci": "e2e4"}))
        send(socket, request(str(game), ack["revision"], "move", {"uci": "e7e5"}), "invalid_command")
        send(socket, request(str(game), ack["revision"], "resign"))
    data = receipt(client, white[0], game)
    assert data["mode"] == "ai_ranked" and len(data["rating_events"]) == 1
    event = data["rating_events"][0]
    assert event["account_id"] == white[1] and event["before"] == profile["rating"]
    assert event["rated_games_after"] == event["rating_revision_after"] == 3
    expected = 1 / (1 + 10 ** ((1200 - event["before"]) / 400))
    assert event["delta"] == -int(32 * expected + 0.5)
    print("Isolated AI anchor fixture finalized over WSS in the same PostgreSQL Elo ledger and rejected client bot moves")


def terminal_rules(client, white, black, binary, env):
    game = reserve(binary, env, pair(white, black))
    revision = start(client, white[0], black[0], game)
    with client.ws(white[0]) as w, client.ws(black[0]) as b:
        send(w, request(game, revision, "claim_draw", {"proposed_uci": None}), "invalid_command")
        ack, events = send(w, request(game, revision, "offer_draw"))
        offer_id = events[0]["payload"]["offer_id"]
        revision = ack["revision"]
        for index, uci in enumerate(["g1f3", "g8f6", "f3g1", "f6g8"] * 2):
            ack, events = send((w, b)[index % 2], request(game, revision, "move", {"uci": uci}))
            revision = ack["revision"]
            if index == 1:
                assert events[-1]["kind"] == "draw_declined"
                assert events[-1]["payload"] == {"offer_id": offer_id, "reason": "move_played"}
        ack, events = send(w, request(game, revision, "claim_draw", {"proposed_uci": None}))
        assert events[-1]["payload"]["termination"] == "threefold_repetition"
        send(b, request(game, ack["revision"], "resign"), "command_conflict")
    assert receipt(client, black[0], game)["result"] == "draw"

    game = reserve(binary, env, pair(white, black, "friend_ranked"))
    revision = start(client, white[0], black[0], game)
    with client.ws(white[0]) as w, client.ws(black[0]) as b:
        for index, uci in enumerate(["f2f3", "e7e5", "g2g4", "d8h4"]):
            ack, events = send((w, b)[index % 2], request(game, revision, "move", {"uci": uci}))
            revision = ack["revision"]
        assert events[-1]["kind"] == "finished" and events[-1]["payload"]["termination"] == "checkmate"
    assert receipt(client, white[0], game)["result"] == "black_win"
    print("Live WSS draw offer decline, threefold draw claim, terminal rejection and automatic checkmate")


def main():
    binary, pg, openssl = (Path(item).resolve() for item in sys.argv[1:])
    with tempfile.TemporaryDirectory(prefix="chessrust-23-") as directory:
        root = Path(directory)
        cert, key = root / "cert.pem", root / "key.pem"
        run(openssl, "req", "-x509", "-newkey", "rsa:2048", "-noenc", "-days", "1",
            "-subj", "/CN=ChessRust Task 23 loopback", "-addext", "subjectAltName=IP:127.0.0.1",
            "-keyout", key, "-out", cert)
        with postgres(root, pg) as (_, url, sql):
            sql("CREATE ROLE task23_writer LOGIN NOSUPERUSER NOCREATEDB NOCREATEROLE")
            listen = f"127.0.0.1:{port()}"
            owner = dict(os.environ, DATABASE_URL=url("task22"))
            env = dict(os.environ, DATABASE_URL=url("task22", "task22_service"),
                       CHESSRUST_MATCH_DATABASE_URL=url("task22", "task23_writer"),
                       CHESSRUST_LISTEN=listen, CHESSRUST_ORIGIN=f"https://{listen}",
                       CHESSRUST_TLS_CERT=str(cert), CHESSRUST_TLS_KEY=str(key),
                       CHESSRUST_RECEIPT_SEED=base64.urlsafe_b64encode(os.urandom(32)).decode().rstrip("="))
            run(binary, "migrate", env=owner)
            run(binary, "migrate", env=owner)
            for role, name, flag in (("task22_service", "runtime", "runtime"),
                                     ("task23_writer", "match", "writer")):
                run(pg_bin(pg, "psql"), "-Xw", "-d", url("task22"), "-v", f"{flag}={role}", "-f",
                    f"crates/chess-server/migrations/{name}-grants.psql")
            sql("UPDATE chess.accounts SET rating=4000", "task22", "task22_service", check=False)
            sql("DELETE FROM chess.rating_events", "task22", "task23_writer", check=False)
            sql("UPDATE chess.final_receipts SET receipt='{}'", "task22", "task23_writer", check=False)
            with service(binary, env, listen) as client:
                users = [signup(client, name) for name in ("white_user", "black_user", "outside_user", "timer_user")]
                game, saved = standard(client, users, sql, binary, env, root, openssl)
                chess960(client, *users[:2], binary, env)
                pagers = [signup(client, name) for name in ("page_white", "page_black")]
                pagination(client, *pagers, binary, env)
                flagged = reserve(binary, env, pair(users[2], users[3], preset="Bullet1_0"))
                before_ready = time.monotonic()
                start(client, users[2][0], users[3][0], flagged)
                after_ready = time.monotonic()
                until = time.monotonic() + 70
                while True:
                    finish = snapshot(client, users[2][0], flagged)["payload"]["terminal"]
                    if finish:
                        break
                    assert time.monotonic() < until, "monotonic timer did not adjudicate the disconnected game"
                    time.sleep(0.1 if time.monotonic() >= after_ready + 59 else 1)
                visible = time.monotonic()
                print("Timeout visible via snapshot, ms after deadline bounded by ready handshake",
                      round((visible - after_ready - 60) * 1000, 2),
                      round((visible - before_ready - 60) * 1000, 2))
                assert finish["termination"] == "timeout" and finish["result"] == "black_win"
                assert finish["clock"]["white_ms"] == 0
                print("Disconnected bullet flag adjudicated by the actor timer")
                anchor_transaction(client, sql, *users[:2], binary, env)
                pending = reserve(binary, env, pair(*users[:2]))
                revision = start(client, users[0][0], users[1][0], pending)
                command(client, users[0][0], request(pending, revision, "move", {"uci": "e2e4"}))
                next_move = request(pending, revision + 1, "move", {"uci": "e7e5"})
                sql("ALTER ROLE task23_writer NOLOGIN", "task22")
                sql("SELECT pg_terminate_backend(pid) FROM pg_stat_activity WHERE usename='task23_writer'", "task22")
                command(client, users[1][0], next_move, "service_unavailable")
                assert client.request("GET", "/v1/account", 200, credential=users[0][0])[0]["rated_games"] == 3
                sql("ALTER ROLE task23_writer LOGIN", "task22")
                command(client, users[1][0], next_move)
                assert snapshot(client, users[0][0], pending)["payload"]["ply"] == 2
                print("Match database connections lost during an active game, account reads survived, and retry committed once")
            with service(binary, env, listen) as client:
                assert receipt(client, users[0][0], game) == saved
                recovered = snapshot(client, users[0][0], pending)["payload"]
                assert recovered["terminal"]["result"] == "aborted" and recovered["ply"] == 2
                assert receipt(client, users[0][0], pending)["rating_events"] == []
                assert sql(f"SELECT reason FROM chess.match_incidents WHERE game_id='{pending}'",
                           "task22") == "clock_continuity_lost"
                correction = dict(id=str(uuid4()), game=game, account=users[0][1],
                                  expected_revision=3, rating=1200, reason="disposable audit fixture")
                for value, code in [(correction, 0), (correction, 0), (dict(correction, rating=1201), 1)]:
                    result = invoke(binary, "correct", value, owner)
                    assert result.returncode == code, result.stderr
                assert sql("SELECT count(*) FROM chess.rating_corrections", "task22") == "1"
                assert "white_user|1200|3|4" in accounts(sql, [users[0][1]])
                assert receipt(client, users[0][0], game) == saved
                print("Restart aborted an uncertain active clock without Elo, preserved receipts and audited correction")
                terminal_rules(client, *users[2:], binary, env)


if __name__ == "__main__":
    main()
