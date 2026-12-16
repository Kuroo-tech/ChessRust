"""Verify the production universe against Chromium, the real worker and IndexedDB."""

from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
import sys
from threading import Thread
from urllib.parse import urlsplit

from playwright.sync_api import expect, sync_playwright


class AppHandler(SimpleHTTPRequestHandler):
    def do_GET(self):
        if urlsplit(self.path).path.startswith("/opponents/"):
            self.path = "/index.html"
        super().do_GET()

    def log_message(self, *_args):
        pass


def explore(page, context, origin, requests, screenshots):
    page.goto(origin + "/#profile")
    expect(page.locator("#worker")).to_have_text("compat", timeout=20_000)
    page.locator("#toggle-history").focus()
    start_requests = len(requests)
    context.set_offline(True)
    page.keyboard.press("Enter")
    games = page.locator("#simulated-games li")
    expect(games).to_have_count(20)
    page.get_by_role("button", name="More games", exact=True).click()
    expect(games).to_have_count(4)
    page.get_by_role("button", name="Previous games", exact=True).click()
    expect(games).to_have_count(20)

    a = games.first.locator(".game-participants button").first.inner_text()
    games.first.get_by_role("button", name=a, exact=True).click()
    expect(page.locator("#bot-profile h3")).to_have_text(a)
    page.locator(".bot-hero-facts summary").click()
    expect(page.locator("#profile-corpus-totals")).to_contain_text("Simulated AI corpus")
    page.evaluate("location.hash='personal-statistics'")
    expect(page.locator("#practice-totals")).to_have_text("0 games · 0 wins · 0 draws · 0 losses")
    page.locator("#toggle-history").click()
    games.first.get_by_role("link").click()
    replay = page.locator("#simulated-replay")
    expect(replay).to_be_visible()
    expect(replay.locator("img")).to_have_count(2)
    page.get_by_role("link", name="Next move").click()
    expect(page.locator("#simulated-ply")).to_contain_text("Ply 1 of")
    replay.get_by_role("button", name="Flip board").click()
    first_replay = page.url
    players = replay.locator("button.identity")
    b = next(button for button in players.all() if a not in button.inner_text())
    name_b = b.locator(".identity-name").inner_text().split(" · AI")[0]
    b.click()
    expect(page.locator("#bot-profile h3")).to_have_text(name_b)
    page.go_back()
    assert page.url == first_replay
    expect(replay.get_by_role("button", name="Flip board")).to_have_attribute("aria-pressed", "true")
    expect(page.locator("#simulated-ply")).to_contain_text("Ply 1 of")
    page.go_forward()
    expect(page.locator("#bot-profile h3")).to_have_text(name_b)
    page.evaluate("location.hash='simulated'")
    expect(games).to_have_count(20)
    for game in games.all():
        names = game.locator(".game-participants button").all_inner_texts()
        if a not in names:
            c = next(name for name in names if name != name_b)
            game.get_by_role("link").click()
            break
    else:
        raise AssertionError("The corpus did not supply a second opponent")
    replay.locator("button.identity").filter(has_text=c).click()
    expect(page.locator("#bot-profile h3")).to_have_text(c)
    profile_url = page.url
    page.locator("#favorite-bot").click()
    expect(page.locator("#favorite-bot")).to_have_text("Favorited")
    page.locator("#rival-bot").click()
    expect(page.locator("#rival-bot")).to_have_text("Rival marked")
    page.get_by_role("button", name="Bullet", exact=True).click()
    page.locator("#challenge-bot").click()
    game = page.locator("#practice-game")
    expect(game).to_be_visible()
    expect(game.locator("button.identity").filter(has_text=c)).to_be_visible()
    clock = game.locator("#player-clock")
    before = clock.inner_text()
    game.locator("button.identity").filter(has_text=c).click()
    expect(page.locator(".local-quick-sheet")).to_be_visible()
    expect(page.locator(".profile-clock")).to_contain_text("Clock running")
    sheet = page.locator(".local-quick-sheet").bounding_box()
    for timer in game.locator("#player-clock, #opponent-clock").all():
        rect = timer.bounding_box()
        assert rect["y"] + rect["height"] <= sheet["y"] or rect["y"] >= sheet["y"] + sheet["height"]
    page.screenshot(path=str(screenshots / "mobile-live-profile.png"))
    expect(clock).not_to_have_text(before, timeout=4_000)
    assert page.evaluate("window.task19Searches") == 0
    page.keyboard.press("Escape")
    expect(page.locator(".local-quick-sheet")).to_have_count(0)
    game.locator('[data-square="e2"]').click()
    game.locator('[data-square="e4"]').click()
    expect(game.locator(".moves li").first).to_contain_text("e4")
    expect(game.locator(".moves li")).to_have_count(2, timeout=15_000)
    page.locator("#resign-practice").click()
    page.locator("#confirm-end-game").click()
    expect(page.locator("#local-save-status")).to_have_text("Saved on this device")
    page.evaluate("location.hash='personal-statistics'")
    expect(page.locator("#practice-totals")).to_have_text("1 games · 0 wins · 0 draws · 1 losses")
    expect(page.locator(".practice-breakdown")).to_contain_text("Standard · 1+0 · White")
    expect(page.locator("#ranked-totals")).to_contain_text("No signed ranked history")
    assert page.evaluate(r"""async () => {
        const open = indexedDB.open("chess_rust_db");
        const db = await new Promise((resolve, reject) => {
            open.onsuccess = () => resolve(open.result);
            open.onerror = () => reject(open.error);
        });
        try {
            const read = db.transaction("repository").objectStore("repository").getAllKeys();
            const keys = await new Promise((resolve, reject) => {
                read.onsuccess = () => resolve(read.result);
                read.onerror = () => reject(read.error);
            });
            return keys.filter(key => String(key).startsWith("record/game/")).length === 1 &&
                !keys.some(key => /^record\/(server_receipt|rating_snapshot)\//.test(key));
        } finally { db.close(); }
    }""")
    page.locator("#personal-games").get_by_role("link").click()
    expect(page.locator("#personal-replay")).to_be_visible()
    page.locator("#personal-replay").get_by_role("link", name="Next move").click()
    expect(page.locator("#personal-ply")).to_contain_text("Ply 1 of")
    personal_url = page.url
    page.locator("#personal-replay button.identity").filter(has_text=c).click()
    expect(page.locator("#bot-profile h3")).to_have_text(c)
    assert page.url == profile_url
    page.go_back()
    expect(page.locator("#personal-ply")).to_contain_text("Ply 1 of")
    assert page.url == personal_url
    assert len(requests) == start_requests, requests[start_requests:]
    assert page.evaluate("document.documentElement.scrollWidth === innerWidth")
    page.screenshot(path=str(screenshots / "mobile-personal-replay.png"))
    page.go_forward()
    page.evaluate("location.hash='personal-statistics'")
    expect(page.locator("#personal-games")).to_be_visible()
    before = page.evaluate("history.length")
    page.locator("#personal-games").get_by_role("button", name=c, exact=True).click()
    expect(page).to_have_url(profile_url)
    assert page.evaluate("history.length") == before + 1
    page.locator("#personal-history").wait_for(state="attached")

    page.set_viewport_size({"width": 1024, "height": 800})
    page.get_by_role("button", name="Chess960", exact=True).click()
    page.get_by_role("button", name="Untimed", exact=True).click()
    ids = set()
    page.locator("#challenge-bot").click()
    for number in range(2, 22):
        expect(game).to_be_visible()
        ident = game.get_attribute("data-game-id")
        assert ident and ident not in ids
        ids.add(ident)
        page.locator("#resign-practice").click()
        page.locator("#confirm-end-game").click()
        expect(page.locator("#local-save-status")).to_have_text("Saved on this device")
        if number < 21:
            page.go_back()
            expect(page).to_have_url(profile_url)
            page.locator("#challenge-bot").click()
            expect(game).not_to_have_attribute("data-game-id", ident)
    page.evaluate("location.hash='personal-statistics'")
    expect(page.locator("#practice-totals")).to_contain_text("21 games")
    expect(page.locator("#personal-games li")).to_have_count(20)
    page.get_by_role("button", name="More personal games").click()
    expect(page.locator("#personal-games li")).to_have_count(1)
    expect(page.locator("#personal-games")).to_contain_text("Standard")
    page.locator("#personal-variant").select_option("960")
    expect(page.locator("#practice-totals")).to_contain_text("20 games")
    expect(page.locator("#personal-games li")).to_have_count(20)
    page.locator("#personal-time").select_option("0")
    expect(page.locator("#practice-totals")).to_contain_text("0 games")
    assert len(requests) == start_requests, requests[start_requests:]

    context.set_offline(False)
    page.goto(personal_url)
    expect(page.locator("#personal-ply")).to_contain_text("Ply 1 of")
    page.goto(profile_url)
    expect(page.locator("#favorite-bot")).to_have_text("Favorited")
    expect(page.locator("#rival-bot")).to_have_text("Rival marked")
    page.goto(origin + "/#" + urlsplit(personal_url).fragment)
    expect(page.locator("#personal-ply")).to_contain_text("Ply 1 of")
    page.locator("#personal-replay").get_by_role("link", name="Back to personal games").click()
    expect(page.locator("#personal-games li")).to_have_count(20)
    page.goto(origin + "/#practice/missing")
    expect(page.get_by_text("Saved practice game unavailable.")).to_be_visible()
    page.goto(first_replay)
    expect(page.locator("#simulated-ply")).to_contain_text("Ply 1 of")
    page.goto(origin + "/opponents/unknown")
    expect(page.get_by_text("Opponent unavailable")).to_be_visible()
    page.goto(origin + "/#simulated/99/" + "1" * 32 + "/0")
    expect(page.get_by_text("Simulated game unavailable.")).to_be_visible()
    print(f"19-A/B/C/D: 20+4 corpus and 20+1 practice pages, {a} → game → {name_b} → game → {c}, "
          "cursor/orientation/back/forward, saved practice replay, persistence, challenge, "
          "running clock, keyboard, 320px mobile, missing routes and zero offline requests.")


def main():
    dist = Path(sys.argv[1]).resolve()
    screenshots = Path(sys.argv[2])
    screenshots.mkdir(parents=True, exist_ok=True)
    server = ThreadingHTTPServer(("127.0.0.1", 0), partial(AppHandler, directory=dist))
    thread = Thread(target=server.serve_forever, daemon=True)
    thread.start()
    origin = f"http://127.0.0.1:{server.server_port}"
    try:
        with sync_playwright() as playwright:
            browser = playwright.chromium.launch()
            print(f"Chromium {browser.version}")
            context = browser.new_context(viewport={"width": 320, "height": 800}, reduced_motion="reduce")
            context.add_init_script("""window.task19Searches = 0;
                const post = Worker.prototype.postMessage;
                Worker.prototype.postMessage = function(data, ...args) {
                    if (typeof data === "string" && /"(search|bot_turn)"/.test(data)) task19Searches++;
                    return post.call(this, data, ...args);
                };""")
            requests, errors = [], []
            context.on("request", lambda request: requests.append(request.url))
            page = context.new_page()
            page.on("pageerror", lambda error: errors.append(str(error)))
            explore(page, context, origin, requests, screenshots)
            assert errors == [], errors
            assets = {"/" + file.name for file in dist.iterdir() if file.is_file() and file.suffix in {".css", ".js", ".wasm"}}
            assert all(url.startswith(origin + "/") and (
                urlsplit(url).path in {"/", "/index.html"}
                or urlsplit(url).path.startswith("/opponents/")
                or urlsplit(url).path in assets
            ) for url in requests), requests
            browser.close()
    finally:
        server.shutdown()
        server.server_close()
        thread.join()


if __name__ == "__main__":
    main()
