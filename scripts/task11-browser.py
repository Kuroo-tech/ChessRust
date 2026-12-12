"""Production Trunk profile/worker/state checks in a real Chromium instance."""
import functools
from contextlib import contextmanager
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
import runpy
import statistics
import sys
from threading import Thread
from time import perf_counter
from urllib.parse import urlsplit

from playwright.sync_api import expect, sync_playwright

memory_peaks = runpy.run_path("scripts/task6-browser.py")["memory_peaks"]


class AppServer(SimpleHTTPRequestHandler):
    def do_GET(self):
        if self.path.startswith("/opponents/"):
            self.path = "/index.html"
        super().do_GET()

    def log_message(self, _format, *_args):
        pass


@contextmanager
def serve(directory):
    server = ThreadingHTTPServer(("127.0.0.1", 0), functools.partial(AppServer, directory=directory))
    worker = Thread(target=server.serve_forever, daemon=True)
    worker.start()
    try:
        yield f"http://127.0.0.1:{server.server_port}"
    finally:
        server.shutdown()
        server.server_close()
        worker.join()


def startup(page, url):
    page.goto(url)
    expect(page.locator("#worker")).to_have_text("compat", timeout=10000)


def quantile(values, q):
    return round(sorted(values)[max(0, int(len(values) * q + .999) - 1)], 2)


def metrics(browser, directory):
    with serve(directory) as url:
        context = browser.new_context()
        page = context.new_page()
        startup_ms, practice_ms, heap_bytes, renderer_cpu_ms = [], [], [], []
        cdp = context.new_cdp_session(page)
        cdp.send("Performance.enable", {"timeDomain": "threadTicks"})
        process = browser.new_browser_cdp_session()
        for _ in range(30):
            before = {m["name"]: m["value"] for m in cdp.send("Performance.getMetrics")["metrics"]}
            start = perf_counter()
            startup(page, url)
            startup_ms.append((perf_counter() - start) * 1000)
            start = perf_counter()
            page.locator("#practice").click()
            expect(page.locator("#search-result")).not_to_be_empty()
            practice_ms.append((perf_counter() - start) * 1000)
            after = {m["name"]: m["value"] for m in cdp.send("Performance.getMetrics")["metrics"]}
            renderer_cpu_ms.append((after["TaskDuration"] - before["TaskDuration"]) * 1000)
            heap_bytes.append(after["JSHeapUsedSize"])
        print(f"{directory}: warm worker startup p50/p95 {statistics.median(startup_ms):.1f}/"
              f"{quantile(startup_ms, .95)} ms; practice click-to-result p95 {quantile(practice_ms, .95)} ms; "
              f"page JS heap peak sample {int(max(heap_bytes))} bytes; "
              f"main-thread task CPU p95 {quantile(renderer_cpu_ms, .95)} ms; "
              f"Chromium process VmHWM by type (KiB) {memory_peaks(process)}")
        process.detach()
        context.close()


def acceptance(browser, directory, game_lifecycle=False):
    with serve(directory) as url:
        context = browser.new_context(viewport={"width": 390, "height": 740})
        requests = []
        errors = []
        context.on("request", lambda request: requests.append(request.url))
        page = context.new_page()
        page.on("pageerror", lambda error: errors.append(str(error)))
        startup(page, url)
        expect(page.locator("#bot-roster li")).to_have_count(12)
        first = page.locator("#bot-roster li").all_text_contents()
        page.get_by_role("button", name="More opponents").click()
        second = page.locator("#bot-roster li").all_text_contents()
        assert len(set(first + second)) == 24
        expect(page.locator("#practice-rivals")).to_have_count(0)
        page.goto(url + "/opponents/unknown")
        expect(page.get_by_text("Opponent unavailable")).to_be_visible()
        startup(page, url + "/opponents/cinder-kite")
        profile = page.locator("#bot-profile")
        expect(profile.get_by_role("heading")).to_have_text("Cinder Kite")
        expect(profile).to_contain_text("Fictional AI")
        expect(profile).to_contain_text("Practice difficulty")
        expect(profile).not_to_contain_text("Elo")
        expect(profile).not_to_contain_text("Online now")
        assert profile.locator("img").evaluate("(img) => img.complete && img.naturalWidth > 0")
        avatar = profile.locator("img").get_attribute("src")
        expect(page.locator("#personal-history")).to_contain_text("No completed")
        page.locator("#favorite-bot").click()
        expect(page.locator("#favorite-bot")).to_have_text("Remove favorite")
        startup(page, url + "/opponents/cinder-kite")
        expect(page.locator("#favorite-bot")).to_have_text("Remove favorite")
        assert avatar == profile.locator("img").get_attribute("src")

        for variant in ("standard", "960"):
            page.locator("#opponent-variant").select_option(variant)
            page.locator("#opponent-time").select_option("2")
            page.locator("#opponent-color").select_option("white")
            page.locator("#challenge-bot").click()
            expect(page.locator("#arena-status")).to_have_text("Preparing direct AI challenge")
            page.locator("#cancel-opponent").click()
            expect(page.locator("#arena-status")).to_have_text("Practice cancelled")
            game = page.locator("#practice-game")
            assert not page.locator("#resign-practice").count()
            before_requests = len(requests)
            context.set_offline(True)
            page.locator("#challenge-bot").click()
            expect(page.locator("#practice-move")).to_be_visible()
            first_id = game.get_attribute("data-game-id")
            read_board = """game => Array.from(game.querySelectorAll('[data-piece]'),
                tile => [tile.closest('button').dataset.square, tile.dataset.piece])"""
            initial_board = game.evaluate(read_board)
            page.locator("#practice-move").select_option("e2e4")
            page.wait_for_function(f"""initial => {{
                const game = document.querySelector('#practice-game');
                return JSON.stringify(({read_board})(game)) !== JSON.stringify(initial)
                    && game.querySelector('#practice-move') !== null;
            }}""", arg=initial_board)
            game.get_by_role("button", name="Cinder Kite · AI").click()
            expect(game).to_have_attribute("data-game-id", first_id)
            expect(page.locator("#player-clock")).not_to_have_text("Untimed")
            page.locator("#resign-practice").click()
            if game_lifecycle:
                page.locator("#confirm-end-game").click()
            expect(page.locator("#personal-history")).to_have_text(
                "Personal practice · 1 games · 0 wins · 0 draws · 1 losses"
            )
            page.locator("#rematch-bot").click()
            expect(game).not_to_have_attribute("data-game-id", first_id)
            you = game.locator(".player-strip").filter(has_text="You")
            expect(you).to_have_attribute("data-color", "Black")
            expect(page.locator("#practice-move")).to_be_visible()
            assert len(requests) == before_requests, requests[before_requests:]
            context.set_offline(False)
            if game_lifecycle:
                page.locator("#abort-game").click()
                page.locator("#confirm-end-game").click()
                expect(page.locator("#local-verdict")).to_contain_text("Aborted")
                expect(page.locator("#local-save-status")).to_have_text("Saved on this device")
            else:
                page.locator("#cancel-opponent").click()
                expect(page.locator("#arena-status")).to_have_text("Practice cancelled")
            print(f"{variant}: offline AI worker, legal reply, profile during timed game, "
                  f"completed encounter, rematch as Black, cancel and zero requests")
        startup(page, url + "/opponents/cinder-kite")
        expect(page.locator("#favorite-bot")).to_have_text("Remove favorite")
        expect(page.locator("#personal-history")).to_contain_text("1 losses")
        page.locator("#opponent-variant").select_option("960")
        expect(page.locator("#personal-history")).to_contain_text("1 losses")
        page.get_by_role("button", name="All opponents").click()
        expect(page.locator("#practice-rivals")).to_have_text("Cinder Kite")
        page.locator("#find-opponent").click()
        expect(page.locator("#arena-status")).to_have_text("Finding a practice AI")
        expect(page.locator("#resign-practice")).to_be_visible()
        if game_lifecycle:
            page.locator("#abort-game").click()
            page.locator("#confirm-end-game").click()
        else:
            page.locator("#cancel-opponent").click()
        assert all(urlsplit(request).netloc == urlsplit(url).netloc for request in requests), requests
        assert not errors, errors
        print("24 unique handles, bundled decoded avatar, stable route/direct reload, IndexedDB favorites and "
              "variant-separated user records survive reload. Ranked Elo and online counts absent.")
        context.close()


with sync_playwright() as playwright:
    browser = playwright.chromium.launch(executable_path="/usr/bin/chromium")
    print(f"Chromium {browser.version}")
    if len(sys.argv) == 3 and sys.argv[2] != "--game-lifecycle":
        for folder in sys.argv[1:]:
            metrics(browser, Path(folder))
    else:
        acceptance(browser, Path(sys.argv[1]), "--game-lifecycle" in sys.argv)
    browser.close()
