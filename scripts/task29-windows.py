"""Development-only WebView2 exercise. Requires an isolated dev repository."""
from contextlib import contextmanager
import os
from pathlib import Path
import re
import runpy
import subprocess
import sys
import tempfile
import time

from playwright.sync_api import expect, sync_playwright


@contextmanager
def launch(runner, executable):
    # Only the test process gets a loopback debugger. Never configure the package with it.
    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as profile:
        env = dict(os.environ, WEBVIEW2_USER_DATA_FOLDER=profile,
                   WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS="--remote-debugging-port=0 --disable-background-networking")
        start = time.monotonic()
        process = subprocess.Popen([executable], env=env)
        try:
            port = Path(profile) / "EBWebView" / "DevToolsActivePort"
            while not port.exists():
                assert process.poll() is None and time.monotonic() - start < 25
                time.sleep(.1)
            browser = runner.chromium.connect_over_cdp("http://127.0.0.1:" + port.read_text().splitlines()[0])
            context = browser.contexts[0]
            page = context.pages[0] if context.pages else context.wait_for_event("page", timeout=10000)
            page.on("console", lambda msg: print(msg.type, msg.text[:300]))
            page.on("pageerror", lambda error: print("page error", error))
            print(browser.version, page.url)
            page.set_default_timeout(10000)
            expect(page.locator("#storage")).to_have_text("durable", timeout=15000)
            expect(page.locator("#worker")).to_have_text("compat", timeout=15000)
            print("Ready including harness ms", round((time.monotonic() - start) * 1000))
            assert page.url == "http://tauri.localhost/"
            assert page.evaluate("""async () => {
                for (const [cmd, args] of [['read_task1_probe', {}], ['local_repository',{payload:'{}'}],
                     ['plugin:fs|read_file',{}]]) {
                    try { await window.__TAURI_INTERNALS__.invoke(cmd, args); return false; }
                    catch (_) {}
                }
                return true;
            }""")
            print("Removed probe, malformed request and filesystem IPC rejected")
            yield page
        finally:
            if process.poll() is None:
                process.kill()
            process.wait(timeout=10)


def run(executable):
    with sync_playwright() as runner:
        with launch(runner, executable) as page:
            page.locator("#toggle-history").click()
            page.locator("#simulated-games li").first.locator(".game-participants button").first.click()
            page.locator("#opponent-color").select_option("white")
            page.locator("#challenge-bot").click()
            page.locator("#practice-move").select_option("e2e4")
            expect(page.locator("#practice-game .moves li")).to_have_count(2, timeout=15000)
            page.locator("#resign-practice").click()
            page.locator("#confirm-end-game").click()
            expect(page.locator("#ranked-totals")).to_contain_text("No signed ranked history")
            print("Standard AI practice completed without ranked history")
            page.go_back()
            expect(page.locator("#storage")).to_have_text("durable")
            page.locator("#opponent-variant").select_option("960")
            page.locator("#start-hotseat").click()
            page.locator("#practice-move").select_option(index=1)
            expect(page.locator("#practice-game .moves li")).to_have_count(1)
            page.locator("#resign-practice").click()
            page.locator("#confirm-end-game").click()
            expect(page.locator("#local-save-status")).to_have_text("Saved on this device")
            print("Chess960 committed, terminating process")
        with launch(runner, executable) as page:
            page.evaluate("location.hash='library'")
            library = page.locator("#library")
            expect(library.locator(".library-list li").filter(has_text="Chess960").first).to_be_visible()
            library.locator("#library-transfer summary").click()
            library.get_by_role("button", name="Prepare local backup").click()
            expect(library.locator("#library-transfer-status")).to_have_text("Backup generated")
            print("Library reopened after kill with fresh WebView profile, backup generated")


def portable(executable):
    web = runpy.run_path("scripts/task20-browser.py")
    with sync_playwright() as runner, tempfile.TemporaryDirectory() as temp:
        backup = Path(temp) / "chessrust-backup.json"
        with launch(runner, executable) as page:
            web["navigate"](page, "library", "#library")
            library = page.locator("#library")
            expect(library.locator(".library-list li").filter(has_text="Chess960").first).to_be_visible()
            library.locator("#library-transfer summary").click()
            library.get_by_role("button", name="Prepare local backup").click()
            expect(library.locator("#library-transfer-status")).to_have_text("Backup generated")
            session = page.context.new_cdp_session(page)
            session.send("Browser.setDownloadBehavior", {"behavior":"allow", "downloadPath":temp})
            library.get_by_role("button", name="Download chessrust-backup.json").click()
            for _ in range(100):
                if backup.exists():
                    break
                page.wait_for_timeout(100)
            print("Native backup bytes", backup.stat().st_size)
        with web["serve"](Path("target/task29-dist")) as origin:
            browser = runner.chromium.launch()
            context = browser.new_context()
            page = context.new_page()
            page.goto(origin)
            expect(page.locator("#worker")).to_have_text("compat")
            context.set_offline(True)
            web["navigate"](page, "library", "#library")
            library = page.locator("#library")
            library.locator("#library-transfer summary").click()
            library.get_by_label("Preview backup recovery").set_input_files(backup)
            expect(library.locator("#library-transfer-status")).to_contain_text("Preview ready")
            library.get_by_role("button", name="Confirm import").click()
            expect(library.locator("#library-transfer-status")).to_have_text("Import committed")
            expect(library.locator(".library-list li").filter(has_text="Chess960").first).to_be_visible()
            print("Native redb to offline IndexedDB restore passed")
            browser.close()


def recover(executable):
    web = runpy.run_path("scripts/task21-browser.py")
    with sync_playwright() as runner, launch(runner, executable) as page:
        urls = set()
        page.on("request", lambda request: urls.add(request.url))
        page.context.set_offline(True)
        web["navigate"](page, "library", "#library")
        library = page.locator("#library")
        library.locator("#library-transfer summary").click()
        library.get_by_label("Preview backup recovery").set_input_files("target/task29/fixture-backup.json")
        status = library.locator("#library-transfer-status")
        expect(status).to_contain_text("Preview ready")
        library.get_by_role("button", name="Confirm import").click()
        expect(status).to_have_text("Import committed")
        expect(library.get_by_role("link", name=re.compile("Imported PGN"))).to_have_count(3)
        print("Offline IndexedDB backup recovered in Windows redb")
        library.get_by_role("link", name=re.compile(r"Standard.*20 plies")).click()
        review = page.locator("#local-review")
        expect(review.locator("#review-status")).to_have_text("Review complete")
        review.get_by_role("button", name="Next ply").click()
        expect(review.locator("#review-evidence")).to_contain_text("Ply 1")
        print("Recovered Review navigable")
        web["navigate"](page, "library", "#library")
        web["navigate"](page, "study", "#study")
        study = page.locator("#study")
        study.get_by_label("Title", exact=True).fill("Archived opening")
        study.get_by_label("Single-game PGN").fill(web["ANNOTATED"])
        study.get_by_role("button", name="Create study").click()
        expect(study.locator("#study-status")).to_have_text("Study ready", timeout=15000)
        expect(study.get_by_role("button", name="d4", exact=True)).to_be_visible()
        assert all(url.startswith(("http://tauri.localhost/", "http://ipc.localhost/", "blob:", "data:")) for url in urls)
        print("Study branch recovered, observed request origins restricted to local data", len(urls))


def grade(executable):
    web = runpy.run_path("scripts/task20-browser.py")
    with sync_playwright() as runner, launch(runner, executable) as page:
        page.context.set_offline(True)
        web["navigate"](page, "library", "#library")
        library = page.locator("#library")
        library.get_by_role("button", name="Puzzles", exact=True).click()
        library.get_by_role("link", name=re.compile("Standard puzzle")).first.click()
        trainer = page.locator("#trainer")
        expect(trainer.get_by_role("heading", name="Find a verified best move")).to_be_visible()
        web["move"](trainer, "f7", "g7")
        expect(trainer.locator("#trainer-feedback")).to_contain_text("verified solution")
        expect(trainer.get_by_role("button", name="Again", exact=True)).to_be_disabled()
        trainer.get_by_role("button", name="Good", exact=True).click()
        expect(trainer.locator("#trainer-status")).to_have_text("Grade saved")
        print("Recovered puzzle solved and grade saved offline after process kill")


if __name__ == "__main__":
    suite = {"grade": grade, "portable": portable, "recover": recover, "play": run}
    suite[sys.argv[2] if len(sys.argv) > 2 else "play"](Path(sys.argv[1]).resolve(strict=True))
