"""Production Chromium checks for the offline Bot Universe."""
from contextlib import contextmanager
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
import json
from pathlib import Path
from runpy import run_path
import sys
from threading import Thread
from time import perf_counter
from urllib.parse import urlsplit

from playwright.sync_api import expect, sync_playwright

DIST = Path(sys.argv[1]).resolve()
SCREENSHOTS = Path(sys.argv[2])
SPEC = run_path("tools/check_spec.py")
EXPORT = "export-bundle.v1.schema.json"
RECORD = SPEC["validators"][EXPORT].evolve(schema={
    "$ref": SPEC["schemas"][EXPORT]["$id"] + "#/$defs/record"
})
MANIFEST = json.loads(Path("assets/bot-corpus/v1/manifest.json").read_text())
GAMES = [entry.get("summary", entry) for entry in MANIFEST["games"]]


@contextmanager
def serve():
    server_requests = []
    static = {"/" + path.name for path in DIST.iterdir() if path.is_file()}

    class Handler(SimpleHTTPRequestHandler):
        def do_GET(self):
            path = urlsplit(self.path).path
            server_requests.append(path)
            if path.startswith("/opponents/"):
                self.path = "/index.html"
            super().do_GET()

        def log_message(self, *_args):
            pass

    with ThreadingHTTPServer(("127.0.0.1", 0), partial(Handler, directory=DIST)) as server:
        worker = Thread(target=server.serve_forever, daemon=True)
        worker.start()
        try:
            yield f"http://127.0.0.1:{server.server_port}"
        finally:
            server.shutdown()
            worker.join()
    assert all(path in static or path == "/" or path.startswith("/opponents/") for path in server_requests)


def expect_profile(page, name):
    expect(page.locator("#bot-profile").get_by_role("heading")).to_have_text(name)
    expect(page.locator("#bot-profile")).to_contain_text("Fictional AI")
    expect(page.locator("#bot-profile")).to_contain_text("Configured repertoire")
    expect(page.locator("#bot-profile")).to_contain_text("Anchor unavailable")
    expect(page.locator("#bot-profile")).not_to_contain_text("Elo")
    assert page.locator("#bot-profile img").evaluate("img => img.complete && img.naturalWidth > 0")


def open_release(page, url):
    page.goto(url)
    expect(page.locator("#worker")).to_have_text("compat", timeout=12_000)


def history_fixture(browser, url):
    context = browser.new_context(viewport={"width": 390, "height": 844})
    page = context.new_page()
    errors, requests = [], []
    page.on("pageerror", lambda error: errors.append(str(error)))
    context.on("request", lambda request: requests.append(request.url))
    open_release(page, url)
    assert MANIFEST["source"] == "Simulated AI game"
    unique = set(page.locator("#bot-roster li button").all_text_contents())
    page.get_by_role("button", name="More opponents").click()
    unique.update(page.locator("#bot-roster li button").all_text_contents())
    assert len(unique) == 24
    page.get_by_role("button", name="Previous opponents").click()
    warm_requests = len(requests)
    context.set_offline(True)
    page.locator("#toggle-history").click()
    expect(page.locator("#simulated-count")).to_have_text(f"{len(GAMES)} simulated games")
    expect(page.locator("#simulated-games li")).to_have_count(20)
    page.get_by_role("button", name="More games", exact=True).click()
    expect(page.locator("#simulated-games li")).to_have_count(len(GAMES) - 20)
    page.get_by_role("button", name="Previous games", exact=True).click()
    page.get_by_role("button", name="Cinder Kite", exact=True).first.click()
    expect_profile(page, "Cinder Kite")
    profile_a = page.url
    cinder = list(b"ChessRust-bot-\x00\x01")
    actual = [entry for entry in GAMES if cinder in entry["bots"]]
    wins = draws = losses = 0
    for entry in actual:
        result = entry["outcome"]["result"]
        if result == "Draw":
            draws += 1
        elif entry["bots"][0 if result["Win"] == "White" else 1] == cinder:
            wins += 1
        else:
            losses += 1
    expect(page.locator("#simulated-count")).to_have_text(
        f"{len(actual)} simulated games · {wins} wins · {draws} draws · {losses} losses"
    )
    expect(page.locator("#personal-history")).to_contain_text("No completed personal games")
    page.locator("#favorite-bot").click()
    expect(page.locator("#favorite-bot")).to_have_text("Remove favorite")
    page.locator("#track-rival").click()
    expect(page.locator("#track-rival")).to_have_text("Untrack rival")
    persisted = page.evaluate("""async () => {
        const db = await new Promise((resolve, reject) => {
            const open = indexedDB.open('chess_rust_db');
            open.onsuccess = () => resolve(open.result);
            open.onerror = () => reject(open.error);
        });
        try {
            const row = await new Promise((resolve, reject) => {
                const get = db.transaction('repository').objectStore('repository').get('record/setting/rival_bots');
                get.onsuccess = () => resolve(get.result);
                get.onerror = () => reject(get.error);
            });
            return JSON.parse(row);
        } finally { db.close(); }
    }""")
    RECORD.validate(persisted)
    assert persisted["data"] == {"key": "rival_bots", "value": [cinder]}
    bot_games = page.locator("#simulated-games li")
    assert bot_games.count() >= 2
    selected_variant = "standard" if "Standard" in bot_games.first.inner_text() else "960"
    page.locator("#history-variant").select_option(selected_variant)
    player_names = bot_games.first.locator("button").all_text_contents()
    bot_b = next(name for name in player_names if name != "Cinder Kite")
    first_game = bot_games.first.locator("a")
    first_game.focus()
    first_game.press("Enter")
    expect(page.locator("#simulated-ply")).to_contain_text("Ply 0 of")
    page.locator("#simulated-replay").get_by_role("button", name="Flip board").click()
    expect(page.locator("#simulated-replay [data-slot='0']")).to_have_attribute("data-square", "h1")
    page.get_by_role("link", name="Next move").click()
    expect(page.locator("#simulated-ply")).to_contain_text("Ply 1 of")
    replay_a = page.url
    page.locator("#simulated-replay").get_by_role("button", name=f"{bot_b} · AI", exact=True).click()
    expect_profile(page, bot_b)
    candidate = next(row for row in page.locator("#simulated-games li").all()
                     if "Cinder Kite" not in row.locator("a").inner_text())
    bot_c = next(name for name in candidate.locator("button").all_text_contents()
                 if name not in (bot_b, "Cinder Kite"))
    candidate.locator("a").click()
    page.locator("#simulated-replay").get_by_role("button", name=f"{bot_c} · AI", exact=True).click()
    expect_profile(page, bot_c)
    profile_c = page.url
    page.go_back()
    expect(page.locator("#simulated-ply")).to_contain_text("Ply 0 of")
    page.go_back()
    expect_profile(page, bot_b)
    page.go_back()
    expect(page).to_have_url(replay_a)
    expect(page.locator("#simulated-ply")).to_contain_text("Ply 1 of")
    expect(page.locator("#simulated-replay [data-slot='0']")).to_have_attribute("data-square", "h1")
    page.go_back()
    expect(page).to_have_url(profile_a)
    expect(page.locator("#history-variant")).to_have_value(selected_variant)
    expect(first_game).to_be_focused()
    page.go_forward()
    expect(page).to_have_url(replay_a)
    expect(page.locator("#simulated-ply")).to_contain_text("Ply 1 of")
    page.locator("#simulated-replay").get_by_role("button", name="Cinder Kite · AI", exact=True).click()
    expect(page).to_have_url(profile_a)
    expect(page.locator("#bot-profile")).to_have_count(1)
    assert len(requests) == warm_requests, requests[warm_requests:]

    context.set_offline(False)
    open_release(page, profile_c)
    expect_profile(page, bot_c)
    context.set_offline(True)
    page.locator("#opponent-time").select_option("2")
    page.locator("#challenge-bot").click()
    expect(page.locator("#practice-game")).to_be_visible()
    live = page.locator("#practice-game")
    game_id = live.get_attribute("data-game-id")
    live.get_by_role("button", name=f"{bot_c} · AI", exact=True).click()
    expect(page.get_by_role("dialog", name="Player profile")).to_contain_text(bot_c)
    timer = page.locator("#player-clock")
    before = timer.inner_text()
    expect(timer).not_to_have_text(before)
    page.get_by_role("button", name="Open bot profile").click()
    expect(live).to_have_attribute("data-game-id", game_id)
    expect(page.locator("#challenge-bot")).to_be_disabled()
    expect(page.locator("#search-result")).to_be_empty()
    page.locator("#resign-practice").click()
    page.locator("#confirm-end-game").click()
    expect(page.locator("#local-save-status")).to_have_text("Saved on this device")

    context.set_offline(False)
    open_release(page, f"{url}/opponents/{bytes(cinder).hex()}")
    expect_profile(page, "Cinder Kite")
    expect(page.locator("#favorite-bot")).to_have_text("Remove favorite")
    expect(page.locator("#track-rival")).to_have_text("Untrack rival")
    page.get_by_role("button", name="All opponents").click()
    expect(page.locator("#tracked-rivals")).to_contain_text("Cinder Kite")
    page.get_by_role("button", name="Cinder Kite", exact=True).first.click()
    context.set_offline(True)
    assert page.evaluate("document.documentElement.scrollWidth === innerWidth")
    page.set_viewport_size({"width": 320, "height": 900})
    assert page.evaluate("document.documentElement.scrollWidth === innerWidth")
    page.locator("#bot-profile").screenshot(path=SCREENSHOTS / "bot-profile.png")
    assert not errors, errors
    assert all(urlsplit(target).netloc == urlsplit(url).netloc for target in requests)
    context.close()
    print(f"19-A/B/C/D: 24 roster bots and corpus pages 20/{len(GAMES)-20}; Cinder Kite → {bot_b} → {bot_c}, cycle and back/forward, stable ply/orientation/filter/focus, persisted favorite/rival, direct challenge, live clock, keyboard and 320px.")


def saved_fixture(browser, url):
    context = browser.new_context(viewport={"width": 960, "height": 900})
    page = context.new_page()
    traffic = []
    context.on("request", lambda request: traffic.append(request.url))
    open_release(page, url + "/opponents/cinder-kite")
    start_traffic = len(traffic)
    context.set_offline(True)
    ids = set()
    for index in range(22):
        page.locator("#opponent-variant").select_option("standard" if index < 21 else "960")
        page.locator("#opponent-time").select_option("2" if index < 21 else "")
        if index:
            old_id = page.locator("#practice-game").get_attribute("data-game-id")
        page.locator("#challenge-bot").click()
        if index:
            expect(page.locator("#practice-game")).not_to_have_attribute("data-game-id", old_id)
        expect(page.locator("#resign-practice")).to_be_visible()
        if index in (0, 21):
            page.locator("#practice-move").select_option("e2e4")
            expect(page.locator("#practice-game .moves li")).to_have_count(2, timeout=10_000)
            expect(page.locator("#practice-move")).to_be_visible()
        ids.add(page.locator("#practice-game").get_attribute("data-game-id"))
        page.locator("#resign-practice").click()
        page.locator("#confirm-end-game").click()
        expect(page.locator("#local-save-status")).to_have_text("Saved on this device")
    assert len(ids) == 22
    page.locator("#toggle-saved-history").click()
    rows = page.locator("#saved-games li")
    expect(rows).to_have_count(20)
    first = set(rows.locator("a").evaluate_all("(links) => links.map(link => link.getAttribute('href'))"))
    page.locator("#saved-next").click()
    expect(rows).to_have_count(2)
    rest = set(rows.locator("a").evaluate_all("(links) => links.map(link => link.getAttribute('href'))"))
    assert not first & rest and {path.split("/")[-2] for path in first | rest} == ids
    page.locator("#saved-variant").select_option("960")
    expect(rows).to_have_count(1)
    expect(rows.first).to_contain_text("Chess960")
    page.locator("#saved-time").select_option("2")
    expect(rows).to_have_count(0)
    page.locator("#saved-time").select_option("untimed")
    expect(rows).to_have_count(1)
    target = rows.first.locator("a")
    path = target.get_attribute("href")
    started = perf_counter()
    target.click()
    expect(page.locator("#saved-ply")).to_contain_text("Ply 0 of 2")
    latency_ms = (perf_counter() - started) * 1000
    expect(page.locator("#saved-replay")).to_contain_text("Practice")
    page.locator("#saved-replay").get_by_role("link", name="Next move").click()
    expect(page.locator("#saved-ply")).to_contain_text("Ply 1 of 2")
    expect(page.locator("#saved-replay [data-square='e4'] [data-piece]")).to_have_attribute("data-piece", "White Pawn")
    assert page.url.partition("#")[2].split("/")[-2] == path.split("/")[-2]
    page.locator("#saved-replay").get_by_role("button", name="Cinder Kite · AI").click()
    expect_profile(page, "Cinder Kite")
    page.get_by_role("button", name="Show statistics").click()
    expect(page.locator("#statistics-breakdown")).to_contain_text("21 losses")
    expect(page.locator("#statistics-breakdown")).to_contain_text("Chess960")
    expect(page.locator("#statistics-head-to-head")).to_contain_text("22 losses")
    expect(page.locator("#training-counts")).to_have_text("Practice puzzles · 0 due · 0 new")
    page.locator("#personal-statistics").screenshot(path=SCREENSHOTS / "personal-statistics.png")
    page.locator("#statistics-source").select_option("ranked")
    expect(page.get_by_text("No games in this selection.")).to_be_visible()
    page.evaluate("location.hash = '#saved/' + '0'.repeat(32) + '/0'")
    expect(page.get_by_text("Saved game unavailable.", exact=True)).to_be_visible()
    assert len(traffic) == start_traffic, traffic[start_traffic:]
    context.close()
    print(f"19-A/D: 22 independently finalized practice IDs, 20/2 saved pagination, variant/time filters, actual Chess960 replay, 22 head-to-head losses and empty Ranked selection. Saved replay click-to-visible {latency_ms:.1f} ms.")


SCREENSHOTS.mkdir(parents=True, exist_ok=True)
with serve() as url, sync_playwright() as playwright:
    browser = playwright.chromium.launch(executable_path="/usr/bin/chromium")
    print(f"Chromium {browser.version}")
    cases = sys.argv[3:] or ["history", "saved"]
    if "history" in cases:
        history_fixture(browser, url)
    if "saved" in cases:
        saved_fixture(browser, url)
    browser.close()
print("Zero unauthorized browser requests during the exercised offline flows.")
