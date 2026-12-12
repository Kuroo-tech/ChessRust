"""Exercise the production corpus reader and fallback with Chromium in Playwright."""
from contextlib import contextmanager
import functools
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
import sys
from threading import Thread

from playwright.sync_api import expect, sync_playwright


class AppHandler(SimpleHTTPRequestHandler):
    def do_GET(self):
        if self.path.startswith("/opponents/"):
            self.path = "/index.html"
        super().do_GET()

    def log_message(self, *_args):
        pass


@contextmanager
def serve(dist):
    handler = functools.partial(AppHandler, directory=dist)
    server = ThreadingHTTPServer(("127.0.0.1", 0), handler)
    thread = Thread(target=server.serve_forever, daemon=True)
    thread.start()
    try:
        yield f"http://127.0.0.1:{server.server_port}"
    finally:
        server.shutdown()
        server.server_close()
        thread.join()


def start(page, url):
    page.goto(url)
    expect(page.locator("#worker")).to_have_text("compat")


def history(browser, url):
    context = browser.new_context()
    page = context.new_page()
    errors = []
    page.on("pageerror", lambda error: errors.append(str(error)))
    start(page, url)
    expect(page.locator("#simulated-games")).to_have_count(0)
    requests = []
    page.on("request", lambda request: requests.append(request.url))
    context.set_offline(True)
    page.locator("#toggle-history").click()
    expect(page.locator("#simulated-count")).to_have_text("24 simulated games")
    expect(page.locator("#simulated-games li")).to_have_count(20)
    page.get_by_role("button", name="More games").click()
    expect(page.locator("#simulated-games li")).to_have_count(4)
    page.get_by_role("button", name="Previous games").click()
    expect(page.locator("#simulated-games li")).to_have_count(20)
    for variant, count in [("standard", 16), ("960", 8)]:
        page.locator("#history-variant").select_option(variant)
        expect(page.locator("#simulated-games li")).to_have_count(count)
        page.locator("#simulated-games a").first.click()
        expect(page.locator("#simulated-replay")).to_contain_text("Simulated AI game")
        expect(page.locator("#simulated-replay")).to_contain_text("Untimed")
        expect(page.locator("#simulated-ply")).to_contain_text("Ply 0 of ")
        start_position = page.locator("#simulated-replay [data-piece]").evaluate_all("(tiles) => tiles.map(tile => [tile.closest('button').dataset.square, tile.dataset.piece])")
        page.get_by_role("link", name="Next move").click()
        expect(page.locator("#simulated-ply")).to_contain_text("Ply 1 of ")
        assert start_position != page.locator("#simulated-replay [data-piece]").evaluate_all("(tiles) => tiles.map(tile => [tile.closest('button').dataset.square, tile.dataset.piece])")
        expect(page.locator("#simulated-replay img")).to_have_count(2)
        page.get_by_text("Canonical PGN", exact=True).click()
        expect(page.locator("#simulated-replay pre")).to_contain_text('[Event "Simulated AI game"]')
        assert "[Date " not in page.locator("#simulated-replay pre").inner_text()
        if variant == "960":
            expect(page.locator("#simulated-replay pre")).to_contain_text('[Variant "Chess960"]')
        replay_url = page.url
        page.get_by_role("link", name="Back to simulated games").click()
        expect(page.locator("#simulated-games li")).to_have_count(count)
    page.goto(url + "/#simulated/99/" + "1" * 32 + "/0")
    expect(page.get_by_text("Simulated game unavailable.")).to_be_visible()
    assert requests == [], requests
    context.set_offline(False)
    start(page, replay_url)
    expect(page.locator("#simulated-ply")).to_contain_text("Ply 1 of ")
    page.locator("#simulated-replay button.identity").last.click()
    expect(page.locator("#bot-profile")).to_be_visible()
    page.locator("#history-variant").select_option("")
    expect(page.locator("#simulated-count")).to_contain_text("2 simulated games")
    expect(page.locator("#personal-history")).to_have_text("No completed personal games for this variant")
    page.locator("#favorite-bot").click()
    expect(page.locator("#favorite-bot")).to_have_text("Remove favorite")
    page.locator("#challenge-bot").click()
    expect(page.locator("#resign-practice")).to_be_enabled()
    game_id = page.locator("#practice-game").get_attribute("data-game-id")
    page.locator("#simulated-games a").first.click()
    expect(page.locator("#simulated-replay")).to_be_visible()
    assert page.locator("#practice-game").get_attribute("data-game-id") == game_id
    assert page.get_by_role("button", name="Generate more AI games").count() == 0
    if page.locator("#local-save-status").count():
        page.locator("#abort-game").click()
        page.locator("#confirm-end-game").click()
        expect(page.locator("#local-save-status")).to_have_text("Saved on this device")
    else:
        page.locator("#cancel-opponent").click()
    assert errors == [], errors
    context.close()
    print("Offline 20/4 paging, 16/8 variant filtering, canonical PGN, both replays, missing revision, direct reload, opponent navigation and practice preserved. Zero history requests.")


def corrupt(browser, url, manifest_hash):
    context = browser.new_context()
    page = context.new_page()
    marker = manifest_hash.strip().encode()
    hits = []

    def damage(route):
        response = route.fetch()
        body = response.body()
        assert body.count(marker) == 1
        replacement = (b"1" if marker.startswith(b"0") else b"0") + marker[1:]
        hits.append(route.request.url)
        route.fulfill(response=response, body=body.replace(marker, replacement, 1))

    page.route("**/chess-ui-*_bg.wasm", damage)
    start(page, url + "/opponents/cinder-kite")
    page.locator("#toggle-history").click()
    expect(page.get_by_text("Simulated history is unavailable.", exact=False)).to_be_visible()
    expect(page.locator("#simulated-games")).to_have_count(0)
    expect(page.locator("#personal-history")).to_have_text("No completed personal games for this variant")
    page.locator("#favorite-bot").click()
    expect(page.locator("#favorite-bot")).to_have_text("Remove favorite")
    page.locator("#challenge-bot").click()
    expect(page.locator("#resign-practice")).to_be_enabled()
    page.locator("#resign-practice").click()
    if page.locator("#local-save-status").count():
        page.locator("#confirm-end-game").click()
    expect(page.locator("#personal-history")).to_contain_text("1 losses")
    assert len(hits) == 1
    context.close()
    print("A corrupted manifest checksum in the production WASM triggers the reader fallback while favorites and completed practice records still save.")


if __name__ == "__main__":
    with serve(Path(sys.argv[1])) as server, sync_playwright() as playwright:
        browser = playwright.chromium.launch(executable_path="/usr/bin/chromium")
        print(f"Chromium {browser.version}")
        history(browser, server)
        corrupt(browser, server, Path("assets/bot-corpus/v1/manifest.sha256").read_text())
        browser.close()
