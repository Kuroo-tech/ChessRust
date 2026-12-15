"""Local TLS fixtures only. Each run owns a new disposable browser profile."""
from contextlib import contextmanager
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from importlib import import_module
import base64
import hashlib
import json
from pathlib import Path
import shutil
import socket
import ssl
import subprocess
import sys
from tempfile import TemporaryDirectory
from threading import Thread

from game_fixture import read_game, seed_game
from playwright.sync_api import sync_playwright, expect

pack = import_module("package-pwa")
review = import_module("task20-browser")
study = import_module("task21-browser")
engine = import_module("task9-browser")
site = Path(sys.argv[1])
output = site.parent
CSP = ("default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; worker-src 'self'; "
       "style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; connect-src 'self'; "
       "manifest-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'none'")


class Static(BaseHTTPRequestHandler):
    def log_message(self, *_):
        pass

    def do_GET(self):
        host = self.server
        path = self.path
        host.requests.append(path)
        name = 'index.html' if path == '/' else path[1:]
        private = path in ('/api/session', '/api/game', '/export', '/provider', '/index.html?private')
        if private or path in ('/allowed', '/denied'):
            data, mime = b'fixture', 'text/plain'
        elif path == '/probe':
            data, mime = b'<!doctype html>', 'text/html'
        elif name in host.files:
            data, mime = host.files[name], pack.MIME[Path(name).suffix]
            if host.broken and name.endswith('.wasm'):
                data = data[:-1] + bytes([data[-1] ^ 1])
        else:
            self.send_error(404)
            return
        self.send_response(200)
        self.send_header("Content-Type", mime)
        self.send_header("Cache-Control", "private, no-store" if private else "no-store")
        self.send_header("X-Content-Type-Options", "nosniff")
        if path == "/allowed":
            self.send_header("Access-Control-Allow-Origin", host.allowed)
        if path != "/probe":
            self.send_header("Content-Security-Policy", CSP)
        if host.mode:
            self.send_header("Cross-Origin-Opener-Policy", "same-origin")
            self.send_header("Cross-Origin-Embedder-Policy", host.mode)
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)


@contextmanager
def server(tls, mode):
    with ThreadingHTTPServer(("127.0.0.1", 0), Static) as host:
        host.socket = tls.wrap_socket(host.socket, server_side=True)
        host.url = f"https://127.0.0.1:{host.server_port}"
        host.mode, host.broken, host.requests = mode, False, []
        host.files = {p.name: p.read_bytes() for p in site.iterdir()}
        def resume():
            host.socket = tls.wrap_socket(socket.socket(), server_side=True)
            host.server_bind()
            host.server_activate()
            host.thread = Thread(target=host.serve_forever, daemon=True)
            host.thread.start()

        def disconnect():
            host.shutdown()
            host.thread.join()
            host.server_close()

        host.disconnect, host.resume = disconnect, resume
        host.thread = Thread(target=host.serve_forever, daemon=True)
        host.thread.start()
        try:
            yield host
        finally:
            host.shutdown()
            host.thread.join()


def launch(runner, profile, host, offline=False):
    context = runner.chromium.launch_persistent_context(profile, locale="en-US", args=["--ignore-certificate-errors-spki-list=" + pin],
        reduced_motion="reduce", viewport={"width": 320, "height": 820}, offline=offline)
    context.set_default_timeout(12000)
    context.add_init_script(engine.PROXY)
    errors = []
    context.on("weberror", lambda event: errors.append(str(event.error)))
    context.on("request", lambda req: errors.append(req.url) if not req.url.startswith(host.url + "/") else None)
    return context, errors


def load(page, host, route="/", cached=True):
    page.goto("about:blank")
    response = page.goto(host.url + route)
    assert response.ok and response.from_service_worker == cached, (response.status,response.from_service_worker,cached,host.requests,cache_paths(page))
    expect(page.locator("#worker")).to_have_text("compat", timeout=15000)
    assert page.evaluate("crossOriginIsolated") == bool(host.mode)
    assert page.workers[-1].evaluate("crossOriginIsolated") == bool(host.mode)
    return page.evaluate("lab.workers[0].ready")


def install(page, host, locale="en-US"):
    ms = load(page, host, cached=False)
    page.locator("#install").click()
    expect(page.locator("#install-status")).to_have_text({"en-US": "Offline copy installed", "vi-VN": "Đã cài bản ngoại tuyến"}[locale], timeout=10000)
    print("installed", host.mode or "compat", "first connected ms", ms)


def cache_paths(page):
    return page.evaluate("""async () => {
        const result = {};
        for (const key of await caches.keys()) {
            const cache = await caches.open(key);
            result[key] = (await cache.keys()).map(r => r.url.slice(location.origin.length)).sort();
        }
        return result;
    }""")


def matrix(runner, tls, temp, mode):
    with server(tls, mode) as host, server(tls, mode) as other:
        context, errors = launch(runner, temp / (mode or "compat"), host)
        page = context.pages[0]
        install(page, host)
        load(page, host)
        initial = cache_paths(page)
        assert [v for v in initial.values() if v] == [sorted('/'+n for n in host.files if n != 'sw.js')]
        for path in ['/api/session', '/api/game', '/export', '/provider', '/index.html?private']:
            assert page.evaluate("async p => (await fetch(p)).text()", path) == "fixture"
        assert cache_paths(page) == initial
        assert not errors, errors
        other.allowed = host.url
        page.goto(host.url + "/probe")
        assert page.evaluate("crossOriginIsolated") == bool(mode)
        assert page.evaluate("""async origin => {
            const allowed = await (await fetch(origin+'/allowed')).text();
            const denied = await fetch(origin+'/denied').then(()=>false,()=>true);
            const opaque = await fetch(origin+'/denied',{mode:'no-cors'}).then(r=>r.type,()=> 'blocked');
            return [allowed,denied,opaque];
        }""", other.url) == ['fixture', True, 'blocked' if mode == 'require-corp' else 'opaque']
        context.set_offline(True)
        load(page, host)
        assert await_failure(page, '/api/session') and await_failure(page, '/unknown')
        expect(page.get_by_text("Browser storage can be cleared", exact=False)).to_be_visible()
        # Losing a cached module must fail closed even with a reachable server.
        context.set_offline(False)
        wasm = next("/" + name for name in host.files if name.endswith(".wasm"))
        assert page.evaluate("""async path => {
            const cache = await caches.open((await caches.keys()).find(k => k.startsWith("chessrust-core-")));
            return cache.delete(path);
        }""", wasm)
        hits = host.requests.count(wasm)
        assert await_failure(page, wasm) and host.requests.count(wasm) == hits
        print("Isolation, private cache exclusions, CORS, offline worker and lost module passed", mode or "compat")
        context.close()


def await_failure(page, path):
    return page.evaluate("p=>fetch(p).then(()=>false,()=>true)", path)


def installed_app(runner, profile, host, locale):
    """Exercise Chromium's actual app registry in an isolated disposable profile."""
    def browser(offline):
        return runner.chromium.launch_persistent_context(
            profile, channel="chromium", offline=offline, locale=locale,
            headless="headed" not in sys.argv,
            args=["--ignore-certificate-errors-spki-list=" + pin])

    app = {"manifestId": host.url + "/"}
    context = browser(False)
    try:
        page = context.pages[0]
        page.add_init_script(engine.PROXY)
        install(page, host, locale)
        load(page, host)
        fixture = seed_game(page, locale)
        session = context.new_cdp_session(page)
        assert not session.send("Page.getInstallabilityErrors")["installabilityErrors"]
        session.send("PWA.install", app)
        session.send("PWA.changeAppUserSettings", {**app, "displayMode": "standalone"})
        print("Installed", context.browser.version, session.send("PWA.getOsAppState", app))
    finally:
        context.close()
    host.disconnect()
    context = browser(True)
    session = context.new_cdp_session(context.pages[0])
    try:
        with context.expect_page(timeout=15000) as pending:
            target = session.send("PWA.launch", app)["targetId"]
        window = pending.value
        window.wait_for_load_state()
        assert window.url == host.url + "/"
        assert session.send("Target.getTargetInfo", {"targetId":target})["targetInfo"]["url"] == host.url + "/"
        expect(window.locator("#worker")).to_have_text("compat", timeout=15000)
        assert read_game(window) == fixture, locale
        print("Registered app cold launch without HTTPS listener, worker and database ready",
              window.evaluate("performance.now()"), "ms, standalone media query",
              window.evaluate("matchMedia('(display-mode: standalone)').matches"))
        if "headed" in sys.argv:
            window.screenshot(path=output / "headed-content.png")
            assert window.evaluate("matchMedia('(display-mode: standalone)').matches")
    finally:
        session.send("PWA.uninstall", app)
        context.close()



def main():
    with TemporaryDirectory() as directory, sync_playwright() as runner:
        temp = Path(directory)
        key, cert = temp / "key.pem", temp / "cert.pem"
        openssl = shutil.which("openssl") or "C:/Program Files/Git/usr/bin/openssl.exe"
        subprocess.run([openssl, "req", "-x509", "-newkey", "rsa:2048",
                        "-nodes", "-subj", "/CN=127.0.0.1", "-days", "1", "-keyout", key, "-out", cert],
                       check=True, capture_output=True)
        global pin
        public = subprocess.check_output([openssl, "pkey", "-in", key,
                                          "-pubout", "-outform", "DER"])
        pin = base64.b64encode(hashlib.sha256(public).digest()).decode()
        tls = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
        tls.load_cert_chain(cert, key)
        if "installed" in sys.argv:
            for locale in ("en-US", "vi-VN"):
                with server(tls, "require-corp") as host:
                    installed_app(runner, temp / locale, host, locale)
            return
        for mode in ("credentialless", "require-corp", ""):
            matrix(runner, tls, temp, mode)
        with server(tls, "require-corp") as host:
            offline_suite(runner, temp, host)

def reopen(page, _context):
    assert page.reload().from_service_worker
    expect(page.locator("#worker")).to_have_text("compat")


def exercise(page, host):
    page.evaluate("location.hash = 'profile'")
    page.locator("#toggle-history").click()
    games = page.locator("#simulated-games li")
    expect(games).to_have_count(20)
    games.first.locator(".game-participants button").first.click()
    route = page.url.removeprefix(host.url)
    assert route.startswith("/opponents/")
    load(page, host, route)
    expect(page.locator("#bot-profile h3")).to_be_visible()
    page.locator("#play-workspace").get_by_role("button", name="White", exact=True).click()
    page.locator("#challenge-bot").click()
    page.locator("#practice-game .game-advanced summary").click()
    page.locator("#practice-move").select_option("e2e4")
    expect(page.locator("#practice-game .moves li")).to_have_count(2, timeout=15000)
    page.locator("#resign-practice").click()
    page.locator("#confirm-end-game").click()
    page.evaluate("location.hash = 'profile'")
    page.get_by_role("button", name="Browse personal games").click()
    expect(page.locator("#practice-totals")).to_contain_text("1 games")
    expect(page.locator("#ranked-totals")).to_contain_text("No signed ranked history")
    print("Offline corpus, deep navigation, real AI move, finalization, unrated statistics passed")


def updates(context, page, host, temp):
    context.set_offline(False)
    original = host.files
    source = temp / "trunk"
    dist_source = output.with_name(output.name + "-dist")
    if not dist_source.exists():
        dist_source = output.parent / "task27-dist"
    shutil.copytree(dist_source, source, ignore=shutil.ignore_patterns(".stage"))
    index = source / "index.html"
    index.write_bytes(index.read_bytes().replace(b"<title>ChessRust", b"<title>Update fixture"))
    second = temp / "next"
    pack.package(source, second)
    host.files = {p.name: p.read_bytes() for p in second.iterdir()}
    first = cache_paths(page)
    host.broken = True
    page.evaluate("""() => navigator.serviceWorker.getRegistration().then(r=>r.onupdatefound = () => {
            const w = r.installing;
            w.onstatechange = () => document.body.dataset.install = w.state;
        })""")
    page.locator("#install").click()
    expect(page.locator("body")).to_have_attribute("data-install","redundant",timeout=15000)
    assert cache_paths(page) == first
    host.broken = False
    tab = context.new_page()
    load(tab, host)
    expect(tab).to_have_title("ChessRust")
    page.evaluate("location.hash = 'play/local'")
    page.locator("#local-play-workspace").get_by_role("button", name="Chess960", exact=True).click()
    page.locator("#start-hotseat").click()
    expect(page.locator("#install-status")).to_contain_text("deferred")
    tab.locator("#install").click()
    expect(tab.locator("#install-status")).to_contain_text("waiting", timeout=15000)
    tab.close()
    page.locator("#practice-game .game-advanced summary").click()
    page.locator("#practice-move").select_option(index=1)
    expect(page.locator("#practice-game .moves li")).to_have_count(1)
    expect(page.locator("#install")).to_be_disabled()
    page.locator("#resign-practice").click()
    page.locator("#confirm-end-game").click()
    expect(page.locator("#local-save-status")).to_have_text("Saved on this device")
    expect(page.locator("#install-status")).to_contain_text("waiting")
    review.navigate(page, "library", "#library")
    page.locator("#library-transfer summary").click()
    page.evaluate("""() => {
        window.transitions = [];
        new MutationObserver(() => transitions.push(document.querySelector('#install-status').textContent))
          .observe(document.querySelector('#install-status'),{subtree:true,childList:true,characterData:true});
    }""")
    library = page.locator("#library")
    review.import_pgn(library, "test.pgn", review.MATE, False)
    expect(page.locator("#install")).to_be_disabled()
    library.get_by_role("button", name="Confirm import").click()
    expect(page.locator("#library-transfer-status")).to_have_text("Import committed")
    assert page.evaluate("transitions.some(t=>t.includes('deferred'))")
    page.evaluate("transitions.length=0")
    library.get_by_role("button", name="Prepare local backup").click()
    expect(page.locator("#library-transfer-status")).to_have_text("Backup generated")
    assert page.evaluate("transitions.some(t=>t.includes('deferred'))")
    before = review.records(page)
    assert before and not any("rating" in k or "receipt" in k for k in before)
    expect(page).to_have_title("ChessRust")
    sentinel = context.new_page()
    page.close()
    sentinel.wait_for_timeout(800)
    page = context.new_page()
    load(page, host)
    expect(page).to_have_title("Update fixture")
    assert len([v for v in cache_paths(page).values() if v]) == 2
    assert review.records(page) == before
    host.files = original
    page.locator("#install").click()
    expect(page.locator("#install-status")).to_contain_text("waiting", timeout=15000)
    page.close()
    sentinel.wait_for_timeout(800)
    context.set_offline(True)
    load(sentinel, host)
    expect(sentinel).to_have_title("ChessRust")
    assert review.records(sentinel) == before
    print("Digest failure, two tabs, Chess960 game, import, backup, activation, rollback, populated DB passed")


def offline_suite(runner, temp, host):
    profile = temp / "offline"
    context, errors = launch(runner, profile, host)
    print("Chromium", context.browser.version)
    page = context.pages[0]
    install(page, host)
    fixture = seed_game(page)
    print("Storage estimate", page.evaluate("navigator.storage.estimate()"))
    assert not errors, errors
    context.close()
    host.disconnect()
    start = len(host.requests)
    context, errors = launch(runner, profile, host, True)
    page = context.pages[0]
    cold = load(page, host)
    assert read_game(page) == fixture
    print("Cold offline process restart ms", cold)
    route = study.study_workflow(page, output)
    study.explorer_workflow(page, output)
    load(page, host, "/#" + route)
    expect(page.locator("#study-title")).to_have_value("Opening notebook")
    load(page, host)
    exercise(page, host)
    assert not errors and host.requests[start:] == [], (errors, host.requests[start:])
    print("Offline Study and Explorer passed, zero origin requests")
    host.resume()
    updates(context, page, host, temp)
    assert not errors, errors
    context.close()
    context, errors = launch(runner, temp / "review", host)
    page = context.pages[0]
    install(page, host)
    context.set_offline(True)
    host.disconnect()
    start = len(host.requests)
    requests = []
    context.on("request", lambda req: requests.append(req.url))
    review.workflow(page, context, host.url + "/", output, requests, reopen)
    assert not errors and host.requests[start:] == [], (errors, host.requests[start:])
    print("Offline Review, Trainer, grade recovery and backup passed")
    host.resume()
    metrics(context, page, host)
    assert not errors, errors
    assert all(path == "/" or path[1:] in host.files for path in host.requests), set(host.requests)
    print("Loopback only, exact static paths", sorted(set(host.requests)))
    context.close()


def metrics(context, page, host):
    samples = {}
    for offline in (False, True):
        context.set_offline(offline)
        if offline:
            host.disconnect()
        values = [load(page, host) for _ in range(30)]
        samples["offline" if offline else "connected"] = values
        print("cached worker ready ms", offline, engine.percentiles(values))
        assert engine.percentiles(values)["p95"] <= 1000
    session = context.new_cdp_session(page)
    session.send("Performance.enable")
    page.evaluate("location.hash = 'analysis'")
    page.locator("#play").click()
    expect(page.locator("#search-status")).to_have_text("Analysis complete", timeout=10000)
    search = page.evaluate("""() => JSON.parse(lab.workers[0].replies.find(r=>r.includes('"kind":"result"'))).payload""")
    print("Search", search, "nps", search["nodes"] * 1000 / search["elapsed_ms"])
    samples.update(page.evaluate("""async () => {
        const frame = () => new Promise(requestAnimationFrame);
        const paint=[], frames=[];
        const select = document.querySelector('#variant');
        for(let i=0;i<30;i++){
            const previous = await frame();
            const begin = performance.now();
            select.selectedIndex = (i+1)%2;
            select.dispatchEvent(new Event("change",{bubbles:true}));
            const first = await frame();
            const second = await frame();
            frames.push(first-previous,second-first);
            paint.push(performance.now()-begin);
        }
        return {paint,frames};
    }"""))
    cancels = engine.cancel_samples(page, 30)
    for key in ["ack", "terminate", "recreate"]:
        samples[key] = [item[key] for item in cancels]
    print("CDP", {m["name"]: m["value"] for m in session.send("Performance.getMetrics")["metrics"]
                  if m["name"] in ("TaskDuration", "JSHeapUsedSize", "Nodes")})
    print("Frame intervals over 25 ms", sum(t > 25 for t in samples["frames"]), "/", len(samples["frames"]))
    print("ms", json.dumps(samples))
    summary = {key: engine.percentiles(values) for key, values in samples.items()}
    print("Summary ms", json.dumps(summary))
    for key, limit in [("paint", 100), ("ack", 150), ("recreate", 500)]:
        assert summary[key]["p95"] <= limit, key



if __name__ == "__main__":
    main()
