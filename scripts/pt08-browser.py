"""PT-08 production clients on a disposable TLS origin. Never target an external service."""
import base64
from concurrent.futures import ThreadPoolExecutor
import hashlib
from jsonschema import Draft202012Validator, FormatChecker
from importlib import import_module
import os
from pathlib import Path
import secrets
import subprocess
import sys
import tempfile
import time
from playwright.sync_api import expect, sync_playwright

foundation = import_module("task22-server")
game = import_module("task23-server")
package = import_module("package-pwa").package


request_schema, reply_schema = [
    Draft202012Validator(game.wire.schema["$defs"][name], format_checker=FormatChecker())
    for name in ("lobbyRequest", "lobbyReply")
]


def control(client, sql):
    a, b, stranger = [game.signup(client, n)[0] for n in ("coral", "indigo", "slate")]
    guest = client.sign("/v1/guest", {}, 201, native=True)[0]
    config = dict(variant="Chess960", preset="Blitz3_2", ranked=True)

    def post(user, action, status=200, **args):
        body = dict(action=action, **args)
        assert request_schema.is_valid(body) == (status != 400)
        result = client.request("POST", "/v1/lobby", status, body, credential=user)[0]
        if status == 200:
            assert reply_schema.is_valid(result)
        return result

    post(a, "queue", 400, **config, pool="daily")
    post(a, "queue", 400, **config, bot=True)
    post(a, "queue", 400, **config, opponent="computer")
    post(guest, "queue", 403, **config)
    cookie, _ = client.sign("/v1/guest", {}, 201)
    client.request("POST", "/v1/lobby", 403, {"action": "status"}, credential=cookie)
    client.request("POST", "/v1/lobby", 403, {"action": "status"}, credential=a, origin=False)
    waiting = post(a, "queue", **config)
    post(a, "queue", 409, **config)
    post(stranger, "cancel", 409, generation=waiting["generation"])
    assert post(a, "status") == waiting
    with ThreadPoolExecutor(2) as pool:
        cancel = pool.submit(post, a, "cancel", generation=waiting["generation"])
        other = pool.submit(post, b, "queue", **config)
        x, y = cancel.result(), other.result()
    if x["state"] == "game":
        assert x["game_id"] == y["game_id"]
        game.command(client, a, game.request(x["game_id"], 0, "abort"))
    else:
        assert x["state"] == "idle" and y["state"] == "waiting"
        post(b, "cancel", generation=y["generation"])
    room = post(a, "create", **config)
    assert len(room["code"]) == 43 and post(a, "status")["code"] is None
    post(a, "join", 409, code=room["code"], **config)
    post(b, "join", 404, code=secrets.token_urlsafe(32), **config)
    post(b, "join", 404, code=room["code"], **(config | {"ranked": False}))
    post(a, "cancel", generation=room["generation"])
    post(b, "join", 404, **config, code=room["code"])
    room = post(a, "create", **config)
    sql("UPDATE chess.tickets SET expires_at=now()", "task22")
    post(b, "join", 404, **config, code=room["code"])
    room = post(a, "create", **config)
    with ThreadPoolExecutor(2) as pool:
        first, second = pool.map(lambda _: post(b, "join", **config, code=room["code"]), range(2))
    assert first == second and first["state"] == "game"
    post(stranger, "join", 404, **config, code=room["code"])
    key = first["game_id"]
    assert post(a, "queue", **config)["game_id"] == key
    white, black = (b, a) if first["white"] else (a, b)
    revision = game.start(client, white, black, key)
    client.request("GET", f"/v1/games/{key}/snapshot", 404, credential=stranger)
    resign = game.request(key, revision, "resign")
    game.command(client, white, resign)
    game.command(client, white, resign, "duplicate")
    assert sql(f"SELECT count(*) FROM chess.rating_events WHERE game_id='{key}' AND pool='chess960'", "task22") == "2"
    print("Admission, CSRF, self/stranger, stale and concurrent cancellation, room expiry/revocation, duplicate join, ranked Chess960 and idempotent finalization")
    casual = config | {"ranked": False, "variant": "Standard"}
    post(guest, "queue", **casual)
    assigned = post(stranger, "queue", **casual)
    key = assigned["game_id"]
    white, black = (stranger, guest) if assigned["white"] else (guest, stranger)
    revision = game.start(client, white, black, key)
    move = game.request(key, revision, "move", {"uci": "e2e4"})
    game.command(client, white, move)
    game.command(client, white, move, "duplicate")
    game.command(client, black, game.request(key, revision, "resign"), "resync_required")
    game.command(client, black, game.request(key, revision + 1, "offer_draw"))
    game.command(client, white, game.request(key, revision + 2, "accept_draw", {"offer_id": f"{key}-{revision+2}"}))
    end = game.snapshot(client, guest, key)["payload"]
    assert end["terminal"]["result"] == "draw" and end["ply"] == 1
    assert sql(f"SELECT count(*) FROM chess.rating_events WHERE game_id='{key}'", "task22") == "0"
    print("Guest + account casual, duplicate/stale commands, server draw, zero competitive writes")


    # Advance only the disposable ticket timestamp to exercise both wait bands.
    left, right = [game.signup(client, n)[0] for n in ("lime_24", "amber_24")]
    sql("INSERT INTO chess.pool_ratings(account_id,pool,rating,peak) SELECT id,'bullet',1350,1350 FROM chess.accounts WHERE handle='lime_24'", "task22")
    ranked = dict(variant="Standard", preset="Bullet1_0", ranked=True)
    for gap, seconds in [(150, 11), (350, 31)]:
        sql(f"UPDATE chess.pool_ratings SET rating={1200+gap},peak={1200+gap} WHERE pool='bullet' AND account_id=(SELECT id FROM chess.accounts WHERE handle='lime_24')", "task22")
        post(left, "queue", **ranked)
        assert post(right, "queue", **ranked)["state"] == "waiting"
        sql(f"UPDATE chess.tickets SET created_at=now()-interval '{seconds} seconds'", "task22")
        current = post(right, "status")
        assert current["state"] == "game"
        game.command(client, left, game.request(current["game_id"], 0, "abort"))
    for _ in range(3):
        room = post(left, "create", **config)
        assignment = post(right, "join", code=room["code"], **config)
        key = assignment["game_id"]
        w, b = (right, left) if assignment["white"] else (left, right)
        revision = game.start(client, w, b, key)
        game.command(client, w, game.request(key, revision, "resign"))
    assert int(sql("SELECT max(short_resignations) FROM chess.repeated_resignations", "task22")) >= 3
    room = post(left, "create", **config)
    post(right, "join", 409, code=room["code"], **config)
    post(left, "cancel", generation=room["generation"])
    post(left, "queue", **config)
    assert post(right, "queue", **config)["state"] == "waiting"
    assert sql("SELECT count(*) FROM chess.tickets", "task22") == "2"
    print("Public wait bands at 150 and 350 Elo, explicit abort, operator review signal and shared five-game cap")


def exercise(browser, origin, sql, output):
    pages = []
    errors = []
    for name, locale, width, height in (("rook_test", "en-US", 1280, 860), ("file_test", "vi-VN", 390, 844)):
        size = dict(width=width, height=height)
        ctx = browser.new_context(locale=locale, viewport=size, has_touch=width < 500)
        ctx.on("weberror", lambda e: errors.append(e.error.name))
        p = ctx.new_page()
        p.set_default_timeout(12000)
        p.goto(origin + "/account.html")
        p.click("#create")
        p.fill("#handle", name)
        p.fill("#password", secrets.token_urlsafe(24))
        p.press("#password", "Enter")
        p.click("#saved")
        p.wait_for_selector('a[href="/online.html"]')
        # Start recording only after the recovery code has been removed.
        state = ctx.storage_state()
        ctx.close()
        ctx = browser.new_context(locale=locale, viewport=size, has_touch=width < 500,
                                  storage_state=state, record_video_dir=output, record_video_size=size)
        ctx.on("weberror", lambda e: errors.append(e.error.name))
        p = ctx.new_page()
        p.on("pageerror", lambda e: print("Page error", e.name))
        p.on("response", lambda r: print("HTTP", r.status, r.request.method) if r.status >= 400 else None)
        p.set_default_timeout(12000)
        p.goto(origin + "/online.html")
        p.wait_for_selector("#queue")
        assert p.evaluate("document.documentElement.scrollWidth <= innerWidth")
        p.screenshot(path=output / f"{locale}-queue.png")
        p.check("#ranked")
        pages.append(p)
    a, b = pages
    a.click("#queue")
    a.click("#cancel")
    a.click("#queue")
    a.wait_for_selector("#waiting")
    b.click("#queue")
    for p in pages:
        p.wait_for_selector("#ready")
        p.wait_for_selector('#online-state[data-live="true"]')
    white, black = sorted(pages, key=lambda p: p.get_attribute("#phase", "data-side") != "White")
    white.click("#ready")
    black.wait_for_selector("#phase[data-ply='0']")
    expect(black.locator("#phase")).to_contain_text("Match found" if black == a else "Đã tìm thấy")
    expect(white.locator("#ready")).to_have_count(0)
    black.click("#ready")
    for p in pages:
        p.wait_for_selector("#resign")
        assert p.locator(".player-strip").count() == 2
        assert p.locator(".board [role=gridcell]").count() == 64
        assert p.locator("#player-clock").inner_text()
        assert p.evaluate("document.documentElement.scrollWidth <= innerWidth")
        board = p.locator(".board").bounding_box()
        assert board and board["width"] >= 300 and abs(board["width"] - board["height"]) < 1, board
    def play(p, uci, ply):
        for square in (uci[:2], uci[2:]):
            target = p.locator(f'button[data-square="{square}"]')
            if p == b:
                target.tap()
            else:
                target.click()
        for page in pages:
            page.wait_for_selector(f'#phase[data-ply="{ply}"]')
    play(white, "f2f3", 1)
    white.reload()
    white.wait_for_selector('#phase[data-ply="1"]')
    white.context.set_offline(True)
    white.wait_for_selector('#online-state[data-live="false"]')
    for square in ["g2", "g4"]:
        white.click(f'button[data-square="{square}"]')
    assert white.get_attribute("#phase", "data-ply") == "1"
    for square in ["e7", "e5"]:
        black.click(f'button[data-square="{square}"]')
    black.wait_for_selector('#phase[data-ply="2"]')
    time.sleep(.3)
    start = time.monotonic()
    white.context.set_offline(False)
    white.wait_for_selector('#phase[data-ply="2"]')
    white.wait_for_selector('#online-state[data-live="true"]')
    print(f"Browser reload, offline interruption and resynchronization {(time.monotonic()-start)*1000:.1f}ms")
    for p, label in zip(pages, ["desktop", "mobile"]):
        p.screenshot(path=output / f"{label}-game.png")
    play(white, "g2g4", 3)
    play(black, "d8h4", 4)
    for p, label in zip(pages, ["desktop", "mobile"]):
        expect(p.locator("#rating")).to_contain_text("rook_test")
        expect(p.locator("#rating")).to_contain_text("file_test")
        p.screenshot(path=output / f"{label}-result.png")
        p.reload()
        expect(p.locator("#rating")).to_contain_text("rook_test")
    assert sql("SELECT count(*) FROM chess.rating_events WHERE pool='rapid'", "task22") == "2"
    print("Two cookie sessions, EN mouse, VI touch, checkmate, both receipt deltas and durable result")
    states = [p.context.storage_state() for p in pages]
    for p, label in zip(pages, ["desktop", "mobile"]):
        video = p.video
        p.context.close()
        video.save_as(output / f"{label}.webm")
        video.delete()
    assert not errors, errors

    # Exercise invitations without capturing a code in videos or screenshots.
    contexts = [browser.new_context(storage_state=state) for state in states]
    host, visitor = [ctx.new_page() for ctx in contexts]
    for p in [host, visitor]:
        p.goto(origin + "/online.html")
        p.click("#again")
        p.click("#friend")
        p.select_option("#variant", "960")
        p.click("#blitz_3_2")
    host.click("#create-room")
    code = host.input_value("#room-code")
    assert len(code) == 43 and code not in host.url
    visitor.fill("#invite", code)
    visitor.click("#join")
    for p in (host, visitor):
        p.wait_for_selector("#ready")
        assert code not in p.url and "Chess960" in p.inner_text(".game-meta")
    host.click("#ready")
    expect(host.locator("#ready")).to_have_count(0)
    visitor.click("#ready")
    host.wait_for_selector("#resign")
    visitor.wait_for_selector("#resign")
    # Introduce a response delay at the browser boundary, leaving server time untouched.
    def delay(route):
        time.sleep(.4)
        route.continue_()
    host.route("**/snapshot?*", delay)
    visitor.click("#resign")
    visitor.click("#confirm-resign")
    host.reload()
    for p in (host, visitor):
        p.wait_for_selector("#again")
        assert p.inner_text("#rating") == "Casual"
        p.click("#again")
        p.click("#public")
        # The reloaded host starts with default preferences. Explicitly match terms.
        p.select_option("#variant", "standard")
        p.click("#rapid_10_0")
        p.click("#queue")
    for p in (host, visitor):
        p.wait_for_selector("#ready")
    host.click("#ready")
    expect(host.locator("#ready")).to_have_count(0)
    visitor.click("#ready")
    host.wait_for_selector("#resign")
    visitor.wait_for_selector("#resign")
    sql("DELETE FROM chess.sessions WHERE account_id=(SELECT id FROM chess.accounts WHERE handle='rook_test')", "task22")
    host.click("#resign")
    host.click("#confirm-resign")
    expect(host.locator("#notice")).to_contain_text("Session expired", timeout=15000)
    assert sql("SELECT count(*) FROM chess.seats WHERE active", "task22") == "2"
    sql("UPDATE chess.sessions SET expires_at=now() WHERE account_id=(SELECT id FROM chess.accounts WHERE handle='file_test')", "task22")
    visitor.reload()
    expect(visitor.locator("#notice")).to_contain_text("Session expired")
    visitor.goto(origin + "/#settings")
    visitor.click("#install")
    expect(visitor.locator("#install-status")).to_have_text("Offline copy installed", timeout=25000)
    assert visitor.evaluate("""async () => (await Promise.all((await caches.keys()).map(async key =>
        (await (await caches.open(key)).keys()).every(r => !new URL(r.url).pathname.startsWith('/v1/'))))).every(Boolean)""")
    visitor.context.set_offline(True)
    assert visitor.reload().from_service_worker
    expect(visitor.locator("#worker")).to_have_text("compat")
    for ctx in contexts:
        ctx.close()
    print("Browser Chess960 invitation, delayed result, active revocation/expiry, offline recovery after connected failure")


def saturate(client, sample, loaded):
    from itertools import islice
    from threading import Event
    from collections import Counter
    config = dict(variant="Standard", preset="Bullet1_0", ranked=False)
    def post(user, action, status=200, **fields):
        return client.request("POST", "/v1/lobby", status, dict(action=action, **fields), credential=user)[0]
    users = [client.sign("/v1/guest", {}, 201, native=True)[0] for _ in range(10)]
    a, b, *traffic = users
    post(a, "queue", **config)
    seat = post(b, "queue", **config)
    key = seat["game_id"]
    revision = game.start(client, b if seat["white"] else a, a if seat["white"] else b, key)
    done = Event()
    def pressure(user):
        # Isolated public pools so the extra tickets cannot pair.
        preset = ["Blitz3_0", "Blitz3_2", "Blitz5_0", "Blitz5_3", "Rapid10_0", "Rapid10_5", "Rapid15_10", "Rapid30_0"][traffic.index(user)]
        counts = Counter()
        while not done.is_set() and counts.total() < 70:
            reply = post(user, "status", (200, 429))
            counts[reply.get("state", reply.get("error"))] += 1
            if reply.get("state") == "idle":
                post(user, "queue", (200, 429), **(config | {"preset": preset}))
        return counts
    with ThreadPoolExecutor(8) as pool, client.ws(a) as one, client.ws(b) as two:
        jobs = [pool.submit(pressure, user) for user in traffic] if loaded else []
        players = [two, one] if seat["white"] else [one, two]
        try:
            for i, uci in enumerate(islice(import_module("deadline-load").journal(), 60)):
                frame = game.request(key, revision, "move", {"uci": uci})
                t = time.perf_counter()
                ack, _ = game.send(players[i % 2], frame)
                sample.append((time.perf_counter() - t) * 1000)
                revision = ack["revision"]
        finally:
            done.set()
        print("Concurrent admissions", sum((j.result() for j in jobs), Counter()))
    game.command(client, a, game.request(key, revision, "resign"))


def percentiles(label, values):
    data = sorted(values)
    print(label, len(values), "p50/p95/p99 ms", *(round(data[(len(data)*n-1)//100], 3) for n in (50,95,99)))


def main():
    binary, pg, openssl, dist, account, online, output = map(Path, sys.argv[1:])
    binary = binary.resolve()
    output.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="chessrust-pt08-") as temp:
        root = Path(temp)
        cert, key = root / "cert.pem", root / "key.pem"
        foundation.run(openssl, "req", "-x509", "-newkey", "rsa:2048", "-noenc", "-days", "1",
                       "-subj", "/CN=ChessRust loopback", "-addext", "subjectAltName=IP:127.0.0.1",
                       "-keyout", key, "-out", cert)
        public = subprocess.check_output([openssl, "pkey", "-in", key, "-pubout", "-outform", "DER"])
        pin = base64.b64encode(hashlib.sha256(public).digest()).decode()
        with foundation.postgres(root, pg) as (pg, url, sql):
            sql("CREATE ROLE task23_writer LOGIN NOSUPERUSER NOCREATEDB NOCREATEROLE")
            listen = f"127.0.0.1:{foundation.port()}"
            origin = "https://" + listen
            env = dict(os.environ, DATABASE_URL=url("task22", "task22_service"),
                       CHESSRUST_MATCH_DATABASE_URL=url("task22", "task23_writer"),
                       CHESSRUST_LISTEN=listen, CHESSRUST_ORIGIN=origin,
                       CHESSRUST_TLS_CERT=str(cert), CHESSRUST_TLS_KEY=str(key),
                       CHESSRUST_RECEIPT_SEED=secrets.token_urlsafe(32))
            foundation.run(binary, "migrate", env=env | {"DATABASE_URL": url("task22")})
            for role, name, flag in (("task22_service", "runtime", "runtime"),
                                     ("task23_writer", "match", "writer")):
                foundation.run(foundation.pg_bin(pg, "psql"), "-Xw", "-d", url("task22"), "-v", f"{flag}={role}",
                               "-f", f"crates/chess-server/migrations/{name}-grants.psql")
            if os.getenv("PT08_TIMING"):
                for loaded in [False, True]:
                    sample, trace = [], []
                    with foundation.service(binary, env, listen, timings=trace) as client:
                        saturate(client, sample, loaded)
                    assert len(trace) == len(sample) == 60
                    print("Saturated" if loaded else "Idle")
                    percentiles("WSS request to ACK", sample)
                    for index, name in enumerate(("Ingress to actor", "Actor to durable", "DB commit", "Actor to ACK", "Last timer wake lag")):
                        percentiles(name, [row[index] / (1 if index == 0 else 1000) for row in trace])
                return
            if not os.getenv("PT08_API_ONLY"):
                package(dist, root / "site", account, origin, online)
                env["CHESSRUST_SITE"] = str(root / "site")
            with foundation.service(binary, env, listen) as client:
                control(client, sql)
                if "CHESSRUST_SITE" not in env:
                    return
                with sync_playwright() as pw:
                    browser = pw.chromium.launch(args=["--ignore-certificate-errors-spki-list=" + pin])
                    try:
                        exercise(browser, origin, sql, output)
                    except Exception:
                        for ctx in browser.contexts:
                            for p in ctx.pages:
                                if p.url.endswith("/online.html"):
                                    print("Notice", p.locator("#notice").text_content(timeout=1000))
                        raise
                    finally:
                        browser.close()
            with foundation.service(binary, env, listen):
                assert sql("SELECT count(*) FROM chess.seats WHERE active", "task22") == "0"
                assert sql("SELECT count(*) FROM chess.match_incidents WHERE reason='clock_continuity_lost'", "task22") == "1"
                print("Restart closed the disconnected game with a clock-continuity incident")


if __name__ == "__main__":
    main()
