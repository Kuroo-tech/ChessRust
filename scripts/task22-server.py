"""Windows Task 22 integration with an isolated PostgreSQL cluster and loopback TLS."""
import asyncio
from concurrent.futures import ThreadPoolExecutor
from contextlib import contextmanager
import base64
import hashlib
import http.client
import json
import os
from pathlib import Path
import socket
import ssl
import subprocess
import sys
import tempfile
import threading
import time
from uuid import uuid4

from jsonschema import Draft202012Validator
from playwright.sync_api import sync_playwright
from websockets.asyncio.client import connect as async_connect
from websockets.exceptions import ConnectionClosed, InvalidStatus


def port():
    with socket.socket() as listener:
        listener.bind(("127.0.0.1", 0))
        return listener.getsockname()[1]


def run(*args, **kwargs):
    result = subprocess.run(args, check=False, capture_output=True, text=True, **kwargs)
    if result.returncode:
        raise RuntimeError(f"{Path(args[0]).name} exited {result.returncode}: {result.stderr.strip()}")
    return result.stdout.strip()


def pg_bin(pg, name):
    return pg / (name + (".exe" if os.name == "nt" else ""))


@contextmanager
def postgres(directory, pg):
    cluster = directory / "cluster"
    db_port = port()
    run(pg_bin(pg, "initdb"), "-D", cluster, "-U", "task22_owner", "--auth-host=trust",
        "--auth-local=trust", "--no-locale", "-E", "UTF8")
    pg_opts = f"-h 127.0.0.1 -p {db_port}" if os.name == "nt" else f"-h 127.0.0.1 -p {db_port} -k {directory}"
    with (directory / "pg_ctl.log").open("wb") as log:
        subprocess.run([pg_bin(pg, "pg_ctl"), "-D", cluster, "-l", directory / "postgres.log", "-o",
                        pg_opts, "-w", "start"],
                       check=True, stdout=log, stderr=log)
    try:
        def url(db, user="task22_owner"):
            return f"postgresql://{user}@127.0.0.1:{db_port}/{db}?sslmode=disable"

        def sql(statement, db="postgres", user="task22_owner", check=True):
            result = subprocess.run(
                [pg_bin(pg, "psql"), "-XAtw", "-v", "ON_ERROR_STOP=1", "-d", url(db, user), "-c", statement],
                check=False, capture_output=True, text=True,
            )
            if check:
                assert result.returncode == 0, result.stderr
                return result.stdout.strip()
            assert result.returncode != 0

        print(sql("SELECT version()"))
        sql("CREATE ROLE task22_service LOGIN NOSUPERUSER NOCREATEDB NOCREATEROLE")
        sql("CREATE DATABASE task22")
        yield pg, url, sql
    finally:
        run(pg_bin(pg, "pg_ctl"), "-D", cluster, "-m", "fast", "-w", "stop")


_LOOP_LOCK = threading.Lock()
_LOOP = None


def _ws_loop():
    global _LOOP
    with _LOOP_LOCK:
        if _LOOP is None:
            loop = asyncio.new_event_loop()
            ready = threading.Event()
            threading.Thread(
                target=lambda: (asyncio.set_event_loop(loop), ready.set(), loop.run_forever()),
                daemon=True,
            ).start()
            ready.wait()
            _LOOP = loop
        return _LOOP


class _PingWaiter:
    def __init__(self, future):
        self._future = future

    def wait(self, timeout=None):
        try:
            return bool(self._future.result(timeout=timeout))
        except TimeoutError:
            return False


class _AsyncWsAdapter:
    """Single-threaded asyncio TLS 1.3 WebSocket adapter for synchronous callers."""

    def __init__(self, url, **kwargs):
        self._connector = async_connect(url, **kwargs)
        self._loop = _ws_loop()
        self._ws = None

    def __enter__(self):
        self._ws = asyncio.run_coroutine_threadsafe(self._connector.__aenter__(), self._loop).result(timeout=12)
        return self

    def __exit__(self, exc_type, exc, tb):
        if self._ws is not None:
            try:
                asyncio.run_coroutine_threadsafe(self._ws.close(), self._loop).result(timeout=5)
            except Exception:
                pass
            self._ws = None

    @property
    def subprotocol(self):
        return self._ws.subprotocol

    def ping(self, data=None):
        async def _ping():
            waiter = await self._ws.ping(data)
            await waiter
            return True

        return _PingWaiter(asyncio.run_coroutine_threadsafe(_ping(), self._loop))

    def send(self, frame):
        asyncio.run_coroutine_threadsafe(self._ws.send(frame), self._loop).result(timeout=6)

    def recv(self, timeout=None):
        async def _recv():
            if timeout is None:
                return await self._ws.recv()
            return await asyncio.wait_for(self._ws.recv(), timeout=timeout)

        return asyncio.run_coroutine_threadsafe(_recv(), self._loop).result()


class Client:
    def __init__(self, cert, listen):
        self.listen = listen
        self.url = "https://" + listen
        self.tls = ssl.create_default_context(cafile=cert)

    def request(self, method, path, status, data=None, credential=None, *, origin=True, csrf=None, native=False):
        headers = {}
        if origin is not False:
            headers["Origin"] = self.url if origin is True else origin
        if credential:
            transport, value = credential
            headers[transport] = value
        if csrf:
            headers["X-CSRF-Token"] = csrf
        if native:
            headers["X-ChessRust-Session"] = "native"
        if data is not None:
            headers["Content-Type"] = "application/json"
            data = data if isinstance(data, str) else json.dumps(data)
        connection = http.client.HTTPSConnection(self.listen, timeout=8, context=self.tls)
        try:
            connection.request(method, path, body=data, headers=headers)
            response = connection.getresponse()
            body = response.read()
            expected = status if isinstance(status, tuple) else (status,)
            assert response.status in expected, (method, path, response.status, expected)
            assert response.getheader("Cache-Control") == "no-store"
            cookie = response.getheader("Set-Cookie")
            return json.loads(body) if body else {}, cookie
        finally:
            connection.close()

    def sign(self, path, payload, expected=200, *, native=False, credential=None):
        result, cookie = self.request("POST", path, expected, payload, credential, native=native)
        if expected >= 400:
            assert cookie is None
            assert list(result) == ["error"]
            return
        if native:
            assert cookie is None and len(result["token"]) == 43 and result["csrf_token"] is None
            return ("Authorization", "Bearer " + result["token"]), result
        assert all(item in cookie for item in ("Secure", "HttpOnly", "SameSite=Strict", "Path=/"))
        assert "token" not in result and len(result["csrf_token"]) == 43
        return ("Cookie", cookie.split(";", 1)[0]), result

    def ws(self, credential, origin=True, suffix="", protocol="chessrust.v1"):
        return _AsyncWsAdapter(
            "wss://" + self.listen + "/v1/ws" + suffix,
            origin=self.url if origin is True else origin,
            ssl=self.tls, additional_headers=[credential] if credential else None,
            subprotocols=[protocol] if protocol else None, proxy=None,
            open_timeout=6, close_timeout=2,
        )


@contextmanager
def service(binary, env, listen, *, timings=None):
    process = subprocess.Popen([binary, "serve"], env=env, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
    client = Client(env["CHESSRUST_TLS_CERT"], listen)
    try:
        until = time.monotonic() + 12
        while True:
            if process.poll() is not None:
                raise RuntimeError(process.stderr.read())
            try:
                client.request("GET", "/health", 204)
                break
            except OSError:
                if time.monotonic() > until:
                    raise
                time.sleep(0.1)
        client.request("GET", "/ready", 204)
        yield client
    finally:
        process.terminate()
        process.wait(timeout=8)
        errors = process.stderr.read()
        if timings is not None:
            for line in errors.splitlines():
                fields = line.split()
                assert len(fields) == 6 and fields[0] == "timing"
                timings.append(tuple(map(int, fields[1:])))
            errors = ""
        output = process.stdout.read() + errors
        assert output.strip() == f"ready:{listen}", "unexpected server log"


def browser(client, spki):
    with sync_playwright() as runner:
        browser = runner.chromium.launch(args=["--ignore-certificate-errors-spki-list=" + spki])
        # Run the fixture from a real loopback document so Chromium assigns the
        # connection's address space. Bypass the API's document CSP for this test script.
        context = browser.new_context(bypass_csp=True)
        page = context.new_page()
        socket_errors = []
        page.on("console", lambda message: socket_errors.append(message.text)
                if message.type == "error" and message.text.startswith("WebSocket connection") else None)
        assert page.goto(client.url + "/v1/account").status == 401
        result = page.evaluate("""async () => {
            const signup = await fetch('/v1/signup', {
                method: 'POST', headers: {'Content-Type': 'application/json'},
                body: JSON.stringify({handle: 'browser_user', password: 'browser-test-password'})
            });
            const data = await signup.json();
            const me = await fetch('/v1/account');
            const noCsrf = await fetch('/v1/logout', {method: 'POST'});
            const opened = await new Promise((resolve) => {
                const ws = new WebSocket(location.origin.replace('https:', 'wss:') + '/v1/ws', 'chessrust.v1');
                const timer = setTimeout(() => resolve(false), 5000);
                ws.onopen = () => { clearTimeout(timer); ws.close(); resolve(true); };
                ws.onerror = () => { clearTimeout(timer); resolve(false); };
            });
            const open = document.cookie === '' && localStorage.length === 0 && sessionStorage.length === 0;
            const logout = await fetch('/v1/logout', {method: 'POST', headers: {'X-CSRF-Token': data.csrf_token}});
            return [signup.status, 'token' in data, me.status, noCsrf.status, opened, open, logout.status];
        }""")
        assert result == [201, False, 200, 403, True, True, 204], (result, socket_errors)
        browser.close()
    print("Chromium secure HttpOnly cookie, CSRF rejection, credential-free browser storage and WSS")


def socket_rejected(client, credential, status, **kwargs):
    try:
        with client.ws(credential, **kwargs):
            raise AssertionError("unexpected WSS upgrade")
    except InvalidStatus as failure:
        assert failure.response.status_code == status


def socket_closed(client, credential, code, frame=None):
    with client.ws(credential) as ws:
        try:
            if frame is not None:
                ws.send(frame)
            ws.recv(timeout=5)
            raise AssertionError("expected bounded WSS rejection")
        except ConnectionClosed as closed:
            # A message-size violation may drop the transport without a close frame.
            assert (closed.rcvd.code if closed.rcvd else 1006) in code


def exercise(client, sql):
    alice = {"handle": "Alice_One", "password": "first-test-passphrase"}
    client.request("POST", "/v1/signup", 403, alice, origin=False)
    client.request("POST", "/v1/signup", 403, alice, origin="https://other.invalid")
    client.request("POST", "/v1/signup", 400, dict(alice, rating=4000))
    client.request("POST", "/v1/signup", 400, dict(alice, handle="Ａlice_One"))
    client.request("POST", "/v1/signup", 400, dict(alice, password="x" * 4096))
    primary, signup = client.sign("/v1/signup", alice, 201)
    client.sign("/v1/signup", dict(alice, handle="ALICE_ONE"), 409)
    profile, _ = client.request("GET", "/v1/account", 200, credential=primary)
    assert profile == {"id": profile["id"], "handle": "alice_one", "ratings": [
        dict(pool=pool, initial=1200, rating=1200, peak=1200, rated_games=0, rating_revision=0,
             wins=0, draws=0, losses=0, provisional=True)
        for pool in ("blitz", "bullet", "chess960", "daily", "rapid")]}
    alice_id = profile["id"]
    assert sql("SELECT (password_hash LIKE '$argon2id$%m=19456,t=2,p=1$%') AND octet_length(recovery_hash)=32 "
               "FROM chess.accounts WHERE handle='alice_one'", "task22") == "t"
    assert sql("SELECT bool_and(octet_length(token_hash)=32 AND octet_length(csrf_hash)=32) FROM chess.sessions", "task22") == "t"
    client.request("POST", "/v1/logout", 403, credential=primary)
    client.request("POST", "/v1/logout", 403, credential=primary, csrf=signup["csrf_token"], origin="https://other.invalid")

    registered, _ = client.sign("/v1/login", alice, credential=primary)
    client.request("GET", "/v1/account", 401, credential=primary)
    user, _ = client.sign("/v1/login", alice, native=True)
    cookie = ("Cookie", "__Host-chessrust=" + user[1].split()[1])
    client.request("GET", "/v1/account", 401, credential=cookie)
    guest, _ = client.sign("/v1/guest", {}, 201, native=True)
    client.request("GET", "/v1/account", 403, credential=guest)
    assert sql("SELECT count(*) FROM chess.accounts", "task22") == "1"
    assert sql("SELECT expires_at-now() BETWEEN interval '13 min' AND interval '15 min' "
               "FROM chess.sessions WHERE guest_id IS NOT NULL", "task22") == "t"

    game = str(uuid4())
    fen = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1"
    snapshot = dict(
        match=dict(variant="standard", start_fen=fen, chess960_index=None, mode="public_ranked",
                   time_control_id="blitz", policy_version="1",
                   white=dict(id=alice_id, kind="human", handle="alice_one"),
                   black=dict(id=str(uuid4()), kind="human", handle="fixture_peer")),
        clock=dict(kind="realtime", status="paused", active_side=None, white_ms=180000,
                   black_ms=180000, correspondence_due_at=None),
        state="waiting", position_fen=fen, ply=0, white_ready=False, black_ready=False,
        draw_offer_id=None, moves=[], page_from_ply=0, next_from_ply=None, terminal=None,
    )
    event = dict(protocol_version=1, message_type="event", game_id=game, revision=0,
                 seq=0, kind="snapshot", payload=snapshot)
    receipt = dict(schema_version=1, key_id="fixture", game_id=game, mode="public_ranked",
                   variant="standard", chess960_index=None, start_fen=fen, time_control_id="blitz",
                   policy_version="1", transcript_sha256="0" * 64, result="aborted", termination="fixture",
                   rating_status="unrated", rating_events=[], committed_at="2026-01-01T00:00:00Z", signature="A" * 86)
    for name, record in (("online-protocol", event), ("match-receipt", receipt)):
        schema = json.loads(Path(f"SCHEMAS/{name}.v1.schema.json").read_text(encoding="utf-8"))
        Draft202012Validator(schema).validate(record)
    # The migration owner seeds synthetic read fixtures. There is no runtime publication path.
    sql(f"INSERT INTO chess.matches(id, mode) VALUES ('{game}', 'public_ranked'); "
        f"INSERT INTO chess.match_accounts VALUES ('{game}', '{alice_id}'); "
        f"INSERT INTO chess.active_ranked_locks VALUES ('{alice_id}', '{game}'); "
        f"INSERT INTO chess.snapshot_pages VALUES ('{game}', 0, '{json.dumps(event)}'); "
        f"INSERT INTO chess.final_receipts VALUES ('{game}', '{json.dumps(receipt)}')", "task22")
    resource_fixtures = {"snapshot": event, "receipt": receipt}
    for resource in ("snapshot", "receipt"):
        path = f"/v1/games/{game}/{resource}"
        client.request("GET", path, 401)
        client.request("GET", path, 403, credential=guest)
        content, _ = client.request("GET", path, 200, credential=user)
        assert content == resource_fixtures[resource]
        client.request("GET", f"/v1/games/{uuid4()}/{resource}", 404, credential=user)
    outsider, _ = client.sign("/v1/signup", dict(alice, handle="other_user"), 201, native=True)
    client.request("GET", f"/v1/games/{game}/receipt", 404, credential=outsider)
    client.request("GET", f"/v1/games/{game}/snapshot?from_ply=9007199254740992", 400, credential=user)
    client.request("GET", f"/v1/games/{game}/snapshot?from_ply=1", 404, credential=user)
    client.request("DELETE", "/v1/account", 409, {"password": alice["password"]}, credential=user)
    sql(f"INSERT INTO chess.active_ranked_locks VALUES ('{alice_id}', '{game}')", "task22", check=False)
    sql("UPDATE chess.accounts SET rating=4000", "task22", "task22_service", check=False)
    sql("INSERT INTO chess.game_events VALUES (gen_random_uuid(),1,1,'{}')", "task22", "task22_service", check=False)
    sql("CREATE TABLE chess.forbidden(x int)", "task22", "task22_service", check=False)
    sql(f"BEGIN; INSERT INTO chess.game_events VALUES ('{game}',1,1,'{{}}'); ROLLBACK", "task22")
    assert sql("SELECT count(*) FROM chess.game_events", "task22") == "0"

    socket_rejected(client, user, 403, origin=None)
    socket_rejected(client, user, 403, origin="https://other.invalid")
    socket_rejected(client, user, 400, suffix="?session=ignored")
    socket_rejected(client, user, 400, protocol="unsupported")
    socket_rejected(client, None, 401)
    with client.ws(user) as ws:
        assert ws.subprotocol == "chessrust.v1"
        assert ws.ping(b"test").wait(timeout=5)
        time.sleep(16)
        assert ws.ping(b"after server heartbeat").wait(timeout=5)
    template = {"protocol_version": 1, "message_type": "command", "command_id": "integration",
                "game_id": game, "expected_revision": 0, "kind": "move", "payload": {"uci": "e2e4"}}
    socket_closed(client, user, {1008}, json.dumps(template))
    socket_closed(client, user, {1007}, json.dumps(dict(template, payload={"uci": "e2e4", "clock": 0})))
    socket_closed(client, user, {1007}, json.dumps(dict(template, expected_revision=2**53)))
    socket_closed(client, user, {1002}, json.dumps(dict(template, protocol_version=2)))
    socket_closed(client, user, {1003}, b"binary")
    socket_closed(client, user, {1006, 1009}, "x" * (64 * 1024 + 1))

    recover = {"handle": alice["handle"], "recovery_code": signup["recovery_code"],
               "new_password": "second-test-passphrase"}
    client.sign("/v1/recover", dict(recover, recovery_code="A" * 43), 401, native=True)

    def reset():
        body, _ = client.request("POST", "/v1/recover", (200, 401), recover, native=True)
        return 401 if "error" in body else 200

    with client.ws(registered) as ws, ThreadPoolExecutor(2) as workers:
        outcomes = [workers.submit(reset) for _ in range(2)]
        assert sorted(future.result() for future in outcomes) == [200, 401]
        ws.send(json.dumps(template))
        try:
            ws.recv(timeout=5)
            raise AssertionError("revoked socket still active")
        except ConnectionClosed as closed:
            assert closed.rcvd and closed.rcvd.code == 1008
    client.sign("/v1/recover", recover, 401, native=True)
    client.request("GET", "/v1/account", 401, credential=user)
    client.sign("/v1/login", alice, 401, native=True)
    alice["password"] = recover["new_password"]
    user, _ = client.sign("/v1/login", alice, native=True)
    another, _ = client.sign("/v1/login", alice, native=True)
    client.request("POST", "/v1/sessions/revoke", 204, credential=user)
    client.request("GET", "/v1/account", 401, credential=another)
    user, _ = client.sign("/v1/login", alice, native=True)
    sql(f"DELETE FROM chess.active_ranked_locks WHERE account_id='{alice_id}'", "task22")
    client.request("DELETE", "/v1/account", 204, {"password": alice["password"]}, credential=user)
    assert sql(f"SELECT handle IS NULL AND password_hash IS NULL AND recovery_hash IS NULL AND deleted_at IS NOT NULL "
               f"AND rating=1200 FROM chess.accounts WHERE id='{alice_id}'", "task22") == "t"
    client.request("GET", "/v1/account", 401, credential=user)
    for _ in range(10):
        client.sign("/v1/login", dict(alice, handle="limited_user"), 401)
    client.sign("/v1/login", dict(alice, handle="limited_user"), 429)
    print("Auth, PG least privilege and rollback, account ACLs, revocation, WSS protocol bounds and rate limits")
    return outsider


def upgrade_fixture(sql):
    sql("CREATE DATABASE legacy")
    migrations = Path("crates/chess-server/migrations")
    for version in ("0001_foundation", "0002_live_authority"):
        sql((migrations / f"{version}.up.sql").read_text(), "legacy")
    account, game = uuid4(), uuid4()
    sql(f"""
        INSERT INTO chess.accounts(id,handle,password_hash,recovery_hash,rating,rated_games,rating_revision)
        VALUES ('{account}','legacy_user','fixture',decode(repeat('00',32),'hex'),1216,1,1);
        INSERT INTO chess.matches(id,mode) VALUES ('{game}','ai_ranked');
        INSERT INTO chess.match_accounts VALUES ('{game}','{account}');
        INSERT INTO chess.active_ranked_locks VALUES ('{account}','{game}');
        INSERT INTO chess.rating_events VALUES ('{game}','{account}',1,jsonb_build_object('after',1216));
        INSERT INTO chess.final_receipts VALUES ('{game}', json_build_object('policy_version','rating-v1')::text);
    """, "legacy")
    snapshot = """SELECT rating, rated_games, accounts.rating_revision, event, receipt FROM chess.accounts
        JOIN chess.rating_events e ON e.account_id=accounts.id JOIN chess.final_receipts USING(game_id)"""
    previous = sql(snapshot, "legacy")
    migration = (migrations / "0003_pools.up.sql").read_text()
    sql(migration, "legacy", check=False)
    assert sql("SELECT to_regclass('chess.pool_ratings') IS NULL", "legacy") == "t"
    sql("DELETE FROM chess.active_ranked_locks", "legacy")
    sql(migration, "legacy")
    assert previous == sql(snapshot, "legacy")
    assert sql("SELECT pool IS NULL FROM chess.rating_events", "legacy") == "t"
    assert sql("SELECT count(*) FROM chess.pool_ratings", "legacy") == "0"
    print("v1 upgrade refused active locks, preserved legacy rows and left all pools unseeded")


def main():
    binary, pg, openssl = map(Path, sys.argv[1:])
    binary = binary.resolve()
    with tempfile.TemporaryDirectory(prefix="chessrust-task22-test-") as temporary:
        directory = Path(temporary)
        cert, key = directory / "cert.pem", directory / "key.pem"
        run(openssl, "req", "-x509", "-newkey", "rsa:2048", "-noenc", "-days", "1",
            "-subj", "/CN=ChessRust Task 22 loopback", "-addext", "subjectAltName=IP:127.0.0.1",
            "-keyout", key, "-out", cert)
        public_der = subprocess.check_output([openssl, "pkey", "-in", key, "-pubout", "-outform", "DER"])
        spki = base64.b64encode(hashlib.sha256(public_der).digest()).decode("ascii")
        with postgres(directory, pg) as (pg, url, sql):
            upgrade_fixture(sql)
            listen = f"127.0.0.1:{port()}"
            env = os.environ | {"CHESSRUST_LISTEN": listen, "CHESSRUST_ORIGIN": "https://" + listen,
                                "CHESSRUST_TLS_CERT": str(cert), "CHESSRUST_TLS_KEY": str(key)}

            def database(db, user="task22_owner"):
                return env | {"DATABASE_URL": url(db, user)}

            run(binary, "migrate", env=database("task22"))
            run(binary, "migrate", env=database("task22"))
            run(pg_bin(pg, "psql"), "-Xw", "-d", url("task22"), "-v", "runtime=task22_service", "-f",
                "crates/chess-server/migrations/runtime-grants.psql")
            assert subprocess.run([binary, "serve"], env=database("task22"), capture_output=True).returncode == 1
            with service(binary, database("task22", "task22_service"), listen) as client:
                outsider = exercise(client, sql)
                cookie, issued = client.sign("/v1/guest", {}, 201)
                path = "/v1/session"
                for origin in (False, "https://example.invalid"):
                    client.request("POST", path, 403, {}, cookie, origin=origin)
                client.request("POST", path, 401, {}, ("Cookie", "; ".join([cookie[1]] * 2)))
                client.request("POST", path, 400, {"token": "invalid"}, cookie)
                native, _ = client.sign("/v1/guest", {}, 201, native=True)
                client.request("POST", path, 401, {}, native)
                for _ in range(2):
                    restored, replacement = client.request("POST", path, 200, {}, cookie)
                    assert replacement is None and set(restored) == {"csrf_token", "handle", "expires_in"}
                    assert restored["handle"] is None and 0 < restored["expires_in"] <= 900
                    assert restored["csrf_token"] == issued["csrf_token"]
                client.request("POST", "/v1/logout", 204, {}, cookie, csrf=issued["csrf_token"])
                client.request("POST", path, 401, {}, cookie)
                print("Cookie resume, origin, duplicates, bearer rejection, CSRF stability and revocation")
                browser(client, spki)
            with service(binary, database("task22", "task22_service"), listen) as client:
                client.request("GET", "/v1/account", 200, credential=outsider)
            dump = directory / "backup.dump"
            run(pg_bin(pg, "pg_dump"), "-Fc", "-f", dump, url("task22"))
            sql("CREATE DATABASE restored")
            run(pg_bin(pg, "pg_restore"), "--exit-on-error", "--single-transaction", "-d", url("restored"), dump)
            with service(binary, database("restored", "task22_service"), listen) as client:
                client.request("GET", "/v1/account", 200, credential=outsider)
            run(binary, "revert", env=database("restored"))
            assert sql("SELECT to_regnamespace('chess') IS NULL", "restored") == "t"
            sql("CREATE SCHEMA chess", "restored")
            failure = subprocess.run([binary, "migrate"], env=database("restored"), capture_output=True)
            assert failure.returncode == 1
            assert sql("SELECT count(*) FROM public._sqlx_migrations", "restored") == "0"
            sql("DROP SCHEMA chess", "restored")
            run(binary, "migrate", env=database("restored"))
            assert sql("SELECT version FROM public._sqlx_migrations ORDER BY version", "restored") == "1\n2\n3\n4"
            print("Real pg_dump/pg_restore, process restarts, failed migration rollback, revert and reapply")


if __name__ == "__main__":
    main()
