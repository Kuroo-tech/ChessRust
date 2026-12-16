"""Exercise the production offline arena in Chromium with real workers, clocks and IndexedDB."""
from contextlib import contextmanager
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
import os
from pathlib import Path
import re
from runpy import run_path
import sys
from threading import Thread
from time import monotonic
from urllib.parse import urlsplit

from playwright.sync_api import expect, sync_playwright

DIST = Path(sys.argv[1]).resolve()
CAPTURES = Path(sys.argv[2])
GAME = "#practice-game"
MOVES = GAME + " .moves li"
BOARD = GAME + " .board"
SPEC = run_path("tools/check_spec.py")
EXPORT = "export-bundle.v1.schema.json"
RECORD = SPEC["validators"][EXPORT].evolve(schema={
    "$ref": SPEC["schemas"][EXPORT]["$id"] + "#/$defs/record"
})

OBSERVE = """
window.audit = {workers: [], botFrames: [], searches: 0, audio: [], vibrations: [], failFinalize: false};
const workerClass = window.Worker;
window.Worker = class extends workerClass {
    constructor(...args) {
        super(...args);
        audit.workers.push(this);
        this.addEventListener('message', ({data}) => {
            if (typeof data === 'string' && data.includes('"bot_decision"'))
                audit.botFrames.push([performance.now(), data]);
        });
    }
    postMessage(data, ...args) {
        if (typeof data === 'string' && /"(bot_turn|search)"/.test(data)) audit.searches++;
        return super.postMessage(data, ...args);
    }
};
const put = IDBObjectStore.prototype.put;
IDBObjectStore.prototype.put = function(value, key) {
    const result = put.call(this, value, key);
    if (audit.failFinalize && this.name === 'repository' && String(key).startsWith('record/game/')) {
        audit.failFinalize = false;
        this.transaction.abort();
    }
    return result;
};
if (typeof Navigator.prototype.vibrate === 'function') {
    const vibrate = Navigator.prototype.vibrate;
    Navigator.prototype.vibrate = function(pattern) {
        audit.vibrations.push(pattern);
        return vibrate.call(this, pattern);
    };
}
const NativeAudio = window.AudioContext;
window.AudioContext = class extends NativeAudio {
    constructor(...args) {
        super(...args);
        audit.audio.push(['created', performance.now(), navigator.userActivation.hasBeenActive]);
    }
    createOscillator() {
        const oscillator = super.createOscillator();
        const start = oscillator.start;
        const disconnect = oscillator.disconnect;
        oscillator.start = function(...args) {
            audit.audio.push(['start', performance.now()]);
            return start.apply(this, args);
        };
        oscillator.disconnect = function(...args) {
            audit.audio.push(['disconnect', performance.now()]);
            return disconnect.apply(this, args);
        };
        return oscillator;
    }
};
"""

DB = """async () => {
    const db = await new Promise((resolve, reject) => {
        const request = indexedDB.open('chess_rust_db');
        request.onsuccess = () => resolve(request.result);
        request.onerror = () => reject(request.error);
    });
    const transaction = db.transaction('repository');
    const rows = await new Promise((resolve, reject) => {
        const store = transaction.objectStore('repository');
        const keys = store.getAllKeys();
        const values = store.getAll();
        values.onsuccess = () => resolve(keys.result.map((key, i) => [key, values.result[i]]));
        values.onerror = () => reject(values.error);
    });
    db.close();
    return Object.fromEntries(rows.filter(([k]) => k.startsWith('record/'))
                                 .map(([k,v]) => [k, JSON.parse(v)]));
}"""


@contextmanager
def release_server(broken=None):
    requests = []
    assets = {"/" + path.relative_to(DIST).as_posix() for path in DIST.rglob("*") if path.is_file()}

    class Handler(SimpleHTTPRequestHandler):
        def do_GET(self):
            path = urlsplit(self.path).path
            requests.append(path)
            if path == broken:
                if path.endswith(".wasm"):
                    self.send_error(404)
                else:
                    self.send_response(200)
                    self.send_header("Content-Type", "text/javascript")
                    self.end_headers()
                    self.wfile.write(b"throw Error('Test module startup failure');")
                return
            if path.startswith("/opponents/"):
                self.path = "/index.html"
            super().do_GET()

        def log_message(self, *_args):
            pass

    server = ThreadingHTTPServer(("127.0.0.1", 0), partial(Handler, directory=DIST))
    thread = Thread(target=server.serve_forever, daemon=True)
    thread.start()
    try:
        yield f"http://127.0.0.1:{server.server_port}"
    finally:
        server.shutdown()
        server.server_close()
        thread.join()
        assert set(requests) <= (assets | {"/"}), sorted(set(requests) - assets - {"/"})


def monitored(browser, url, width=390):
    context = browser.new_context(viewport={"width": width, "height": 800})
    context.add_init_script(OBSERVE)
    requests = []
    allowed = {"", "/", "/index.html"} | {
        "/" + path.relative_to(DIST).as_posix() for path in DIST.rglob("*") if path.is_file()
    }

    def record(request):
        requests.append(request.url)

    context.on("request", record)

    def egress():
        unauthorized = [target for target in requests if (
            urlsplit(target).netloc != urlsplit(url).netloc or urlsplit(target).path not in allowed
        )]
        assert unauthorized == [], unauthorized
        return len(requests)

    return context, egress


def open_game(page, url):
    page.on("dialog", lambda dialog: dialog.accept())
    page.goto(url)
    expect(page.locator("#worker")).to_have_text("compat", timeout=10_000)


def game_id(page):
    value = page.locator(GAME).get_attribute("data-game-id")
    assert value is not None and len(value) == 32
    return value


def open_advanced(page):
    adv = page.locator("#practice-game details.game-advanced")
    expect(adv).to_be_visible()
    if adv.first.get_attribute("open") is None:
        adv.first.locator("summary").click()


def open_setup(page, local=True, time=None, variant=None, color=None):
    page.evaluate(f"location.hash = '{'play/local' if local else 'play'}'")
    scope = page.locator("#local-play-workspace" if local else "#play-workspace")
    expect(scope).to_be_visible()
    if variant is not None:
        label = "Chess960" if variant == "960" else "Standard"
        scope.get_by_role("button", name=label, exact=True).click()
    if color is not None:
        scope.get_by_role("button", name=color.title(), exact=True).click()
    if time == "0":
        scope.get_by_role("button", name="Bullet", exact=True).click()
    elif time == "2":
        scope.get_by_role("button", name="Blitz", exact=True).click()


def save_done(page):
    open_advanced(page)
    expect(page.locator("#local-save-status")).to_have_text("Saved on this device")


def saved_game(page, match_id):
    rows = page.evaluate(DB)
    assert f"record/active_game/{match_id}" not in rows
    record = rows[f"record/game/{match_id}"]
    assert record["id"] == match_id
    assert not any("receipt" in key or "rating" in key for key in rows)
    return record["data"]


def legal_move(page, uci=None):
    open_advanced(page)
    control = page.locator("#practice-move")
    expect(control).to_be_visible()
    if uci is None:
        uci = control.locator("option").nth(1).get_attribute("value")
    control.select_option(uci)


def finish(page, action, verdict):
    page.locator(action).click()
    page.locator("#confirm-end-game").click()
    expect(page.locator("#local-verdict")).to_contain_text(verdict)


def open_review(page, match_id):
    expect(page.locator("#review-game")).to_have_attribute("href", f"#review/{match_id}")
    page.locator("#review-game").click()
    expect(page.locator("#local-review")).to_have_attribute("data-game-id", match_id)
    expect(page.locator("#local-review")).to_contain_text(re.compile(r"\b\d+ moves?"))
    page.evaluate("location.hash = 'game'")


def hotseat(browser, url):
    context, egress = monitored(browser, url)
    page = context.new_page()
    errors = []
    page.on("pageerror", lambda error: errors.append(str(error)))
    open_game(page, url)
    initial_assets = egress()
    context.set_offline(True)
    assert page.evaluate("audit.audio.length") == 0
    open_setup(page, local=True, time="2")
    page.locator("#start-hotseat").click()
    expect(page.locator("#player-clock")).to_have_class("clock active-clock")
    match_id = game_id(page)
    save_done(page)
    expect(page.locator(GAME + " .player-strip")).to_have_count(2)
    page.locator(GAME + " .identity").first.click()
    expect(page.get_by_role("dialog", name="Player profile")).to_be_visible()
    before = page.locator("#player-clock").inner_text()
    expect(page.locator("#player-clock")).not_to_have_text(before)
    page.get_by_role("button", name="Close profile").click()
    page.locator(GAME).get_by_role("button", name="Zen mode").click()
    expect(page.locator("#player-clock")).to_be_visible()
    expect(page.locator("#opponent-clock")).to_be_visible()
    page.locator(GAME).get_by_role("button", name="Exit Zen").click()
    cdp = context.new_cdp_session(page)
    cdp.send("Performance.enable", {"timeDomain": "threadTicks"})
    metrics_before = {item["name"]: item["value"] for item in cdp.send("Performance.getMetrics")["metrics"]}
    started = page.evaluate("performance.now()")
    for square in ("f2", "f3"):
        page.locator(f"{BOARD} [data-square={square}]").click()
    expect(page.locator(MOVES)).to_have_count(1)
    input_ms = page.evaluate("start => performance.now() - start", started)
    legal_move(page, "e7e5")
    page.locator(GAME).get_by_role("button", name="Start position").click()
    expect(page.locator(f"{BOARD} [data-square=f2] [data-piece]")).to_have_attribute("data-piece", "White Pawn")
    page.locator("#return-live").click()
    expect(page.locator(f"{BOARD} [data-square=f3] [data-piece]")).to_have_attribute("data-piece", "White Pawn")
    expect(page.locator("#abort-game")).to_have_count(0)
    page.evaluate("location.hash = 'analysis'")
    expect(page.get_by_text("Finish the active game before using Analysis.")).to_be_visible()
    expect(page.locator("#analysis, #search-result, #play, #practice")).to_have_count(0)
    page.get_by_role("button", name="Return to active game").click()
    expect(page.locator(GAME)).to_have_attribute("data-game-id", match_id)
    assert page.evaluate("audit.searches") == 0
    page.evaluate("location.hash = 'review/' + '" + match_id + "'")
    expect(page.locator("#local-review")).to_contain_text("Finish the active game")
    page.evaluate("location.hash = 'game'")
    legal_move(page, "g2g4")
    page.evaluate("audit.failFinalize = true")
    legal_move(page, "d8h4")
    expect(page.locator("#local-verdict")).to_contain_text("Black won")
    expect(page.locator("#local-verdict")).to_contain_text("Checkmate")
    expect(page.locator("#retry-save")).to_be_visible()
    rows = page.evaluate(DB)
    assert f"record/active_game/{match_id}" in rows and f"record/game/{match_id}" not in rows
    expect(page.locator("#review-game")).to_have_count(0)
    page.locator("#retry-save").click()
    save_done(page)
    data = saved_game(page, match_id)
    assert len(data["moves"]) == 4
    assert all(move["provenance"] == "Human" for move in data["moves"])
    open_review(page, match_id)
    expect(page.locator("#retry-save")).to_have_count(0)
    page.wait_for_function("""() => audit.audio.filter(x=>x[0]==='start').length > 0
        && audit.audio.filter(x=>x[0]==='start').length === audit.audio.filter(x=>x[0]==='disconnect').length""")
    audio = page.evaluate("audit.audio")
    assert audio[0][0] == "created" and audio[0][2]
    assert page.evaluate("audit.vibrations.length") == 0
    page.evaluate("location.hash = 'settings'")
    page.get_by_role("checkbox", name="Mute game sounds").check()
    page.get_by_role("slider", name="Volume").press("Home")
    before_audio = page.evaluate("audit.audio.length")
    vibration = page.get_by_role("checkbox", name="Vibration")
    vibration_available = vibration.is_enabled()
    if vibration_available:
        vibration.check()
    open_setup(page, local=True, variant="960")
    page.locator("#start-hotseat").click()
    expect(page.locator(GAME)).not_to_have_attribute("data-game-id", match_id)
    second = game_id(page)
    assert second != match_id
    legal_move(page)
    page.locator("#undo-move").click()
    expect(page.locator(MOVES)).to_have_count(0)
    legal_move(page)
    legal_move(page)
    page.locator("#offer-draw").click()
    page.locator("#accept-draw").click()
    expect(page.locator("#local-verdict")).to_contain_text("Draw")
    expect(page.locator("#local-verdict")).to_contain_text("Agreed draw")
    save_done(page)
    data = saved_game(page, second)
    assert data["variant"] == "Chess960" and data["indexed_start"] is not None
    assert len(data["moves"]) == 2
    assert not any(entry[0] == "start" for entry in page.evaluate("audit.audio")[before_audio:])
    assert bool(page.evaluate("audit.vibrations.length")) == vibration_available
    open_review(page, second)
    page.locator("#rematch-bot").click()
    expect(page.locator(GAME)).not_to_have_attribute("data-game-id", second)
    third = game_id(page)
    assert third not in (match_id, second)
    finish(page, "#abort-game", "Aborted")
    save_done(page)
    saved_game(page, third)
    assert egress() == initial_assets
    assert not errors, errors
    page.locator(GAME).screenshot(path=CAPTURES / "chess960-end.png")
    metrics_after = {item["name"]: item["value"] for item in cdp.send("Performance.getMetrics")["metrics"]}
    cdp.detach()
    cpu_ms = (metrics_after["TaskDuration"] - metrics_before["TaskDuration"]) * 1000
    print(f"18-A/B/D: Standard mate; Chess960 draw and fresh-ID abort; actual atomic IDB abort/retry;"
          f" history, no hotseat assistance, gesture audio and cleanup, opt-in vibration available={vibration_available}, Zen clocks.")
    print(f"Hotseat sample: input to observed move {input_ms:.1f} ms, main-thread task CPU {cpu_ms:.1f} ms,"
          f" JS heap sample {int(metrics_after['JSHeapUsedSize'])} bytes from Chromium CDP.")
    context.close()


def practice(browser, url, variant, color):
    context, egress = monitored(browser, url, width=768)
    page = context.new_page()
    open_game(page, url)
    open_setup(page, local=False, time="2", variant=variant, color=color)
    initial_assets = egress()
    context.set_offline(True)
    intro = page.evaluate("""() => new Promise(resolve => {
        const observer = new MutationObserver(() => {
            const intro = document.querySelector('#match-intro');
            if (intro) {
                observer.disconnect();
                const text = intro.textContent;
                document.querySelector('#cancel-opponent').click();
                resolve(text);
            }
        });
        observer.observe(document.body, {childList: true, subtree: true});
        document.querySelector('#find-opponent').click();
    })""")
    assert "vs" in intro, intro
    expect(page.locator(GAME)).to_have_count(0)
    page.locator("#find-opponent").click()
    expect(page.locator(GAME)).to_be_visible(timeout=10_000)
    open_advanced(page)
    expect(page.locator("#practice-move")).to_be_visible(timeout=10_000)
    match_id = game_id(page)
    expect(page.locator(GAME + " .player-strip").filter(has_text="You")).to_have_attribute("data-color", color.title())
    save_done(page)
    active = page.evaluate(DB)[f"record/active_game/{match_id}"]
    RECORD.validate(active)
    assert active["data"]["practice"]["human"] == color.title()
    assert active["data"]["practice"]["opponent"]["game_id"] == match_id
    before = page.locator(MOVES).count()
    start = page.evaluate("performance.now()")
    legal_move(page)
    expect(page.locator(MOVES)).to_have_count(before + 2, timeout=10_000)
    end = page.evaluate("performance.now()")
    frames = page.evaluate("audit.botFrames")
    assert frames and end - start >= 250, (frames, start, end)
    # Reinject a genuine old worker frame while the new request is active.
    legal_move(page)
    page.evaluate("""() => audit.workers.at(-1).dispatchEvent(
        new MessageEvent('message', {data: audit.botFrames.at(-1)[1]}))""")
    page.wait_for_timeout(100)
    expect(page.locator(MOVES)).to_have_count(before + 3, timeout=200)
    expect(page.locator(MOVES)).to_have_count(before + 4, timeout=10_000)
    finish(page, "#resign-practice", "Resignation")
    save_done(page)
    data = saved_game(page, match_id)
    assert sum(move["provenance"] == "Bot" for move in data["moves"]) >= 2
    assert data["metadata"]["participants"][0 if color == "black" else 1]["kind"] == "Bot"
    open_review(page, match_id)
    assert egress() == initial_assets
    print(f"18-A/C: {variant} practice as {color}, real worker and timed delay {end-start:.1f} ms,"
          " stale reply ignored, immutable unrated finish and exact Review.")
    context.close()


def recovery(browser, url):
    context, egress = monitored(browser, url)
    first, other = context.new_page(), context.new_page()
    open_game(first, url)
    open_setup(first, local=True, time="2")
    first.locator("#start-hotseat").click()
    legal_move(first, "e2e4")
    save_done(first)
    match_id = game_id(first)
    open_game(other, url)
    open_setup(other, local=True)
    context.set_offline(True)
    original_clock = first.locator("#opponent-clock")
    before_background = original_clock.inner_text()
    lifecycle = context.new_cdp_session(first)
    lifecycle.send("Page.setWebLifecycleState", {"state": "frozen"})
    other.wait_for_timeout(1_600)
    lifecycle.send("Page.setWebLifecycleState", {"state": "active"})
    expect(original_clock).not_to_have_text(before_background)
    expect(original_clock).to_have_class("clock active-clock")
    lifecycle.detach()
    other.locator(f"[data-recover-id='{match_id}']").click()
    expect(other.locator("#arena-status")).to_have_text("This game is open in another window")
    expect(other.locator(GAME)).to_have_count(0)
    first.close()
    other.wait_for_function(
        "id => navigator.locks.query().then(q => !q.held.some(l => l.name === `chessrust/active/${id}`))",
        arg=match_id,
        timeout=5_000,
    )
    other.locator(f"[data-recover-id='{match_id}']").click()
    expect(other.locator("#resume-game")).to_be_visible()
    assert game_id(other) == match_id
    expect(other.locator(MOVES)).to_have_count(1)
    assert other.locator(".active-clock").count() == 0
    before = other.locator("#opponent-clock").inner_text()
    other.wait_for_timeout(1_100)
    expect(other.locator("#opponent-clock")).to_have_text(before)
    other.locator(GAME).screenshot(path=CAPTURES / "recovery-paused.png")
    other.locator("#resume-game").click()
    expect(other.locator("#opponent-clock")).to_have_class("clock active-clock")
    legal_move(other, "e7e5")
    save_done(other)
    # Reload the document and warm the release worker over loopback; play stays offline.
    context.set_offline(False)
    other.reload()
    expect(other.locator("#worker")).to_have_text("compat")
    context.set_offline(True)
    open_setup(other, local=True)
    other.locator(f"[data-recover-id='{match_id}']").click()
    expect(other.locator("#resume-game")).to_be_visible()
    expect(other.locator(MOVES)).to_have_count(2)
    assert other.locator(".active-clock").count() == 0
    other.locator("#resume-game").click()
    finish(other, "#resign-practice", "Black won")
    save_done(other)
    assert len(saved_game(other, match_id)["moves"]) == 2
    open_review(other, match_id)
    egress()
    print("18-B/C: background freeze charges real elapsed time; two tabs contend and release offline; the same saved ID returns paused after close and reload.")
    context.close()


def actual_flag(browser, url):
    context, egress = monitored(browser, url)
    page = context.new_page()
    open_game(page, url)
    initial_assets = egress()
    context.set_offline(True)
    open_setup(page, local=True, time="0")
    start = monotonic()
    page.locator("#start-hotseat").click()
    match_id = game_id(page)
    page.locator(GAME).get_by_role("button", name="Zen mode").click()
    expect(page.locator(".clock-state.urgent").first).to_be_visible(timeout=60_000)
    expect(page.locator("#player-clock")).to_be_in_viewport(ratio=0.999)
    page.screenshot(path=CAPTURES/"critical.png")
    expect(page.locator("#player-clock")).to_have_text("0:00.0", timeout=15_000)
    expect(page.locator("#player-clock")).to_have_class("clock")
    seconds = monotonic() - start
    assert seconds >= 60, seconds
    page.locator(GAME).get_by_role("button", name="Exit Zen").click()
    expect(page.locator("#local-verdict")).to_contain_text("Black won")
    expect(page.locator("#local-verdict")).to_contain_text("Time expired")
    save_done(page)
    assert saved_game(page, match_id)["moves"] == []
    assert egress() == initial_assets
    print(f"18-B/D: one-minute real elapsed Chromium flag while in Zen, {seconds:.2f}s from click.")
    context.close()


def degrade(browser, missing):
    with release_server(missing) as url:
        context, egress = monitored(browser, url)
        page = context.new_page()
        page.goto(url)
        page.evaluate("location.hash = 'analysis'")
        expect(page.locator("#search-status")).to_contain_text("Worker failed")
        open_setup(page, local=False, color="black")
        page.locator("#find-opponent").click()
        expect(page.locator("#arena-status")).to_contain_text("AI worker unavailable", timeout=10_000)
        expect(page.locator(MOVES)).to_have_count(0)
        finish(page, "#abort-game", "Aborted")
        save_done(page)
        context.set_offline(True)
        open_setup(page, local=True)
        page.locator("#start-hotseat").click()
        legal_move(page, "e2e4")
        finish(page, "#resign-practice", "White won")
        save_done(page)
        egress()
        print(f"18-C/D: real failure loading {missing}; explicit failure and working hotseat fallback.")
        context.close()


with sync_playwright() as playwright:
    chromium = os.environ.get("CHESSRUST_CHROMIUM")
    browser = playwright.chromium.launch(executable_path=chromium if chromium else None)
    print(f"Chromium {browser.version}")
    with release_server() as local:
        checks = sys.argv[3:] or ["hotseat", "practice", "recovery", "flag", "degrade"]
        if "hotseat" in checks:
            hotseat(browser, local)
        if "practice" in checks:
            for variant in ("standard", "960"):
                for color in ("white", "black"):
                    practice(browser, local, variant, color)
        if "recovery" in checks:
            recovery(browser, local)
        if "flag" in checks:
            actual_flag(browser, local)
        if "degrade" in checks:
            for asset in ("/compat-worker_loader.js", "/compat-worker_bg.wasm"):
                degrade(browser, asset)
    browser.close()
    print("All exercised paths completed with zero unauthorized browser requests.")
