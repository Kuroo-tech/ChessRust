"""Development-only WebView2 exercise. Requires an isolated dev repository."""
from contextlib import contextmanager
import os
import http.client
import json
import socket
from pathlib import Path
import re
import runpy
import subprocess
import sys
import tempfile
import time

from playwright.sync_api import expect, sync_playwright

FIXTURE = Path(os.getenv("CHESSRUST_BACKUP_FIXTURE", "target/task29/fixture-backup.json"))


@contextmanager
def launch(runner, executable, samples=None):
    # Only the test process gets a loopback debugger. Never configure the package with it.
    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as profile, socket.socket() as sink:
        # Reserve a non-listening port before WebView2 starts. Never change host networking.
        sink.bind(("127.0.0.1", 0))
        proxy = f"127.0.0.1:{sink.getsockname()[1]}"
        netlog = Path(profile) / "net.json"
        # Server images can omit DevToolsActivePort. Probe a test-only loopback endpoint.
        with socket.socket() as debug:
            debug.bind(("127.0.0.1", 0))
            port = debug.getsockname()[1]
        env = dict(os.environ, WEBVIEW2_USER_DATA_FOLDER=profile,
                   WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=(
                       f"--remote-debugging-port={port} --lang=en-US --disable-background-networking --disable-quic "
                       f'--proxy-server=http://{proxy} --proxy-bypass-list=<-loopback> '
                       f'--host-resolver-rules="MAP * ~NOTFOUND" --log-net-log="{netlog}"'))
        start = time.monotonic()
        process = subprocess.Popen([executable], env=env)
        try:
            while True:
                code = process.poll()
                if code is not None or time.monotonic() - start >= 25:
                    raise RuntimeError(f"WebView2 unavailable, exit={code}, "
                                       f"profile={(Path(profile) / 'EBWebView').exists()}, "
                                       f"netlog={netlog.exists()}")
                endpoint = http.client.HTTPConnection("127.0.0.1", port, timeout=1)
                try:
                    endpoint.request("GET", "/json/version")
                    response = endpoint.getresponse()
                    if response.status == 200:
                        info = json.loads(response.read())
                        assert "webSocketDebuggerUrl" in info
                        break
                except (OSError, http.client.HTTPException):
                    pass
                finally:
                    endpoint.close()
                time.sleep(.1)
            browser = runner.chromium.connect_over_cdp(f"http://127.0.0.1:{port}")
            context = browser.contexts[0]
            page = context.pages[0] if context.pages else context.wait_for_event("page", timeout=10000)
            page.on("console", lambda msg: print(msg.type, msg.text[:300]))
            page.on("pageerror", lambda error: print("page error", error))
            print(browser.version, page.url)
            page.set_default_timeout(10000)
            expect(page.locator("#worker")).to_have_text("compat", timeout=15000)
            assert page.evaluate("""async () => {
                const raw = await window.__TAURI_INTERNALS__.invoke('local_repository', {
                    payload: JSON.stringify({ action: 'capability' })
                });
                const parsed = JSON.parse(raw);
                return parsed.result === 'capability' && parsed.data === 'durable';
            }""")
            elapsed = round((time.monotonic() - start) * 1000, 2)
            print("Ready including harness ms", elapsed)
            if samples is not None:
                samples.append(elapsed)
            assert page.url == "http://tauri.localhost/"
            assert page.evaluate(r"""() => performance.getEntriesByType('resource')
                .every(e => /^(http:\/\/(tauri|ipc)\.localhost\/|blob:|data:)/.test(e.name))""")
            page.context.set_offline(True)
            assert page.evaluate("""async () => {
                for (const [cmd, args] of [['read_task1_probe', {}], ['local_repository',{payload:'{}'}],
                     ['plugin:fs|read_file',{}]]) {
                    try { await window.__TAURI_INTERNALS__.invoke(cmd, args); return false; }
                    catch (_) {}
                }
                return true;
            }""")
            print("Removed probe, malformed request and filesystem IPC rejected")
            page.native_process_id = process.pid
            yield page
        finally:
            if process.poll() is None:
                process.kill()
            process.wait(timeout=10)
        for _ in range(50):
            if netlog.exists() and netlog.read_bytes().rstrip().endswith(b"}"):
                break
            time.sleep(.1)
        trace = json.loads(netlog.read_bytes())
        assert proxy in trace["constants"]["clientInfo"]["command_line"]
        types = trace["constants"]["logEventTypes"]
        endpoints = [event["params"]["address"] for event in trace["events"]
                     if event["type"] == types["TCP_CONNECT_ATTEMPT"] and "address" in event.get("params", {})]
        assert all(address == proxy for address in endpoints), "Unexpected TCP destination"
        print("Prelaunch proxy verified, WebView TCP attempts outside reserved port: 0, blocked:", len(endpoints))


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
            expect(page.locator("#worker")).to_have_text("compat")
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
        with web["serve"](Path(os.environ.get("CHESSRUST_TEST_DIST", "target/task29-dist"))) as origin:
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
        library.get_by_label("Preview backup recovery").set_input_files(FIXTURE)
        status = library.locator("#library-transfer-status")
        expect(status).to_contain_text("Preview ready")
        library.get_by_role("button", name="Confirm import").click()
        expect(status).to_have_text("Import committed")
        expect(library.get_by_role("link", name=re.compile("Imported PGN"))).to_have_count(3)
        print("Offline IndexedDB backup recovered in Windows redb")
        library.get_by_role("link", name=re.compile(r"Standard.*10 moves")).click()
        review = page.locator("#local-review")
        expect(review.locator("#review-status")).to_have_text("Review complete")
        expect(review).to_contain_text("All moves reviewed (20)")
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
        with tempfile.TemporaryDirectory() as temp:
            session = page.context.new_cdp_session(page)
            session.send("Browser.setDownloadBehavior", {"behavior":"allow", "downloadPath":temp})
            study.get_by_role("button", name="Export original PGN").press("Enter")
            original = Path(temp) / "original.pgn"
            for _ in range(100):
                if original.exists():
                    break
                page.wait_for_timeout(100)
            assert original.read_text().strip() == web["ANNOTATED"].strip()
            web["navigate"](page, "study", "#new-study-title")
            study.get_by_label("Title", exact=True).fill("Custom root")
            field = study.get_by_label("Custom FEN")
            field.fill("invalid")
            study.get_by_role("button", name="Create study").click()
            expect(study.get_by_text("Could not read this game", exact=False)).to_be_visible()
            field.fill("4k3/8/8/8/8/8/R7/4K3 w - - 0 1")
            study.get_by_role("button", name="Create study").click()
            expect(study.locator("#study-status")).to_have_text("Study ready")
            tree = study.locator("#study-tree")
            web["move"](tree, "a2", "a3")
            expect(study.locator("#study-node")).to_have_text("Ra3")
            tree.get_by_role("button", name="Export annotated PGN").press("Enter")
            archive = Path(temp) / "study.pgn"
            for _ in range(100):
                if archive.exists():
                    break
                page.wait_for_timeout(100)
            assert '[FEN "4k3/8/8/8/8/8/R7/4K3 w - - 0 1"]' in archive.read_text()
            print("Original PGN round trip and custom FEN in annotated export verified")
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


def premove(executable):
    with sync_playwright() as runner, launch(runner, executable) as page:
        page.set_viewport_size({"width": 1440, "height": 900})
        runpy.run_path("scripts/task17-browser.py")["premove"](page)
        print("Native premove execution and Escape cancellation passed")


def board(executable):
    checks = runpy.run_path("scripts/task17-browser.py")
    with sync_playwright() as runner, launch(runner, executable) as page:
        page.set_viewport_size({"width": 1440, "height": 900})
        page.evaluate("location.hash = 'analysis'")
        expect(page.locator("#analysis .board")).to_be_visible()
        checks["open_drawer"](page.locator("#analysis"), ".board-tools-drawer")
        checks["gestures"](page)
        checks["annotations"](page, page.context.new_cdp_session(page))


def picker(executable, automated=False):
    """Select target/task29/fixture-backup.json in the Windows Open dialog."""
    with sync_playwright() as runner, launch(runner, executable) as page:
        page.evaluate("location.hash='library'")
        library = page.locator("#library")
        library.locator("#library-transfer summary").click()
        field = library.get_by_label("Preview backup recovery")
        if automated:
            with page.expect_file_chooser() as selected:
                field.click()
            selected.value.set_files({"name": "broken.json", "mimeType": "application/json", "buffer": b"{"})
            expect(library.locator("#library-transfer-status")).to_contain_text("Import preview failed")
            expect(library.get_by_role("button", name="Confirm import")).to_have_count(0)
            with page.expect_file_chooser() as selected:
                field.click()
            selected.value.set_files(FIXTURE)
        else:
            field.click(timeout=120000)
        expect(library.locator("#library-transfer-status")).to_contain_text("Preview ready", timeout=120000)
        expect(field).to_have_value("")
        print("Playwright chooser" if automated else "System picker", "backup preview ready, no commit requested")


def system_picker(executable):
    with sync_playwright() as runner, launch(runner, executable) as page:
        page.evaluate("location.hash='library'")
        library = page.locator("#library")
        library.locator("#library-transfer summary").click()
        field = library.get_by_label("Preview backup recovery")
        # Let the real system picker own these requests even under CDP.
        session = page.context.new_cdp_session(page)
        session.send("Page.setInterceptFileChooserDialog", {"enabled": False})
        page.evaluate("""() => ['cancel','change','input'].forEach(e => document.addEventListener(e, ev => console.log('picker ' + e + ' ' + ev.target.type),true))""")
        for selection in ([], ["-FileName", str(FIXTURE)]):
            args = ["pwsh", "-NoProfile", "-File", "scripts/windows-picker.ps1",
                    "-Application", str(page.native_process_id), *selection]
            with subprocess.Popen(args) as dialog:
                try:
                    field.click(timeout=22000)
                    assert dialog.wait(timeout=25) == 0
                finally:
                    if dialog.poll() is None:
                        dialog.kill()
            expect(field).to_have_value("")
            if selection:
                expect(library.locator("#library-transfer-status")).to_have_text("Preview ready. Existing conflicts will be kept.")
            else:
                expect(library.get_by_role("button", name="Confirm import")).to_have_count(0)
        print("Installed common picker cancellation and backup preview passed")


def journey(executable):
    with sync_playwright() as runner, launch(runner, executable) as page:
        page.locator("#home-play-local").click()
        page.locator("#start-hotseat").click()
        game = page.locator("#practice-game")
        expect(game.locator(".clock")).to_have_count(2)
        for square in ("e2", "e4", "d7", "d5", "e4", "d5"):
            game.locator(f"[data-square={square}]").click()
        expect(game.locator(".moves li")).to_have_count(3)
        summary = game.locator(".game-advanced summary")
        summary.press("Enter")
        for move in ("d8d5", "g1f3"):
            game.locator("#practice-move").select_option(move)
            expect(game.locator("#practice-move")).to_be_visible()
        expect(game.locator(".moves li")).to_have_count(5)
        summary.press("Space")
        expect(game.locator("#practice-move")).to_be_hidden()
        print("Keyboard move list stayed open through Qxd5 and Nf3")
        cdp = page.context.new_cdp_session(page)
        win = cdp.send("Browser.getWindowForTarget")["windowId"]
        for width, height in ((1280, 720), (900, 900)):
            cdp.send(
                "Browser.setWindowBounds",
                {"windowId": win, "bounds": {"width": width, "height": height}},
            )
            page.wait_for_function(
                "([w,h]) => Math.abs(innerWidth-w) <= 2 && Math.abs(innerHeight-h) <= 2",
                arg=[width, height],
            )
            expect(game.locator(".board")).to_be_in_viewport(ratio=0.999)
            for clock in game.locator(".clock").all():
                expect(clock).to_be_in_viewport(ratio=0.999)
            print(
                "window bounds",
                cdp.send("Browser.getWindowBounds", {"windowId": win}),
                page.evaluate("[innerWidth,innerHeight]"),
            )
        for width, height in ((1280, 720), (768, 1024), (390, 844)):
            page.set_viewport_size(dict(width=width, height=height))
            expect(game.locator(".board")).to_be_in_viewport(ratio=0.999)
            for clock in game.locator(".clock").all():
                expect(clock).to_be_in_viewport(ratio=0.999)
            page.wait_for_timeout(450)
            page.screenshot(path=f"target/windows-{width}.png")
        game.locator("#resign-practice").click()
        game.locator("#confirm-end-game").click()
        ident = game.get_attribute("data-game-id")
        game.locator("#review-game").click()
        expect(page.locator("#local-review")).to_have_attribute("data-game-id", ident)
        page.get_by_role("button", name="Start Review").click()
        expect(page.locator("#review-status")).to_have_text("Review complete", timeout=45000)
        print("Windows WebView2 local game, captures, resizing viewport, redb review passed")


def lifecycle(executable):
    version = json.loads(Path("src-tauri/tauri.conf.json").read_bytes())["version"]
    with sync_playwright() as runner:
        with launch(runner, executable) as page:
            page.evaluate("location.hash='settings'")
            expect(page.locator("#app-version")).to_contain_text(version)
            expect(page.locator("#account-link, a[href*='account.html'], a[href*='online.html']")).to_have_count(0)
            page.evaluate("location.hash='play/local'")
            page.locator("#local-play-workspace").get_by_role("button", name="Chess960", exact=True).click()
            page.locator("#start-hotseat").click()
            game = page.locator("#practice-game")
            game.locator(".game-advanced summary").click()
            game.locator("#practice-move").select_option(index=1)
            expect(game.locator(".moves li")).to_have_count(1)
            game.locator("#resign-practice").click()
            game.locator("#confirm-end-game").click()
            expect(game.locator("#local-save-status")).to_have_text("Saved on this device")
        with launch(runner, executable) as page:
            page.evaluate("location.hash='library'")
            expect(page.locator("#library .library-list li").filter(has_text="Chess960").first).to_be_visible()
            page.evaluate("location.hash='play/local'")
            page.locator("#start-hotseat").click()
            for square in ("e2", "e4"):
                page.locator(f"#practice-game button[data-square={square}]").click()
            expect(page.locator("#practice-game .moves li")).to_have_count(1)
            print("Killing with one unfinalized ply")
        with launch(runner, executable) as page:
            page.evaluate("location.hash='library'")
            expect(page.locator("#library .library-list li").filter(has_text="Chess960").first).to_be_visible()
            print("App relaunched with last finalized Chess960 intact after midgame process death")
            page.evaluate("location.hash='play'")
            page.locator("#play-workspace").get_by_role("button", name="Blitz", exact=True).click()
            page.locator("#play-workspace").locator('.bot-card[aria-label="Porcelain Reef"]').click()
            page.locator("#challenge-bot").click()
            game = page.locator("#practice-game")
            game.locator(".game-advanced summary").click()
            game.locator("#practice-move").select_option(index=1)
            expect(game.locator(".moves li")).to_have_count(2, timeout=15000)
            game.locator("#resign-practice").click()
            game.locator("#confirm-end-game").click()
            expect(game.locator("#local-save-status")).to_have_text("Saved on this device")
            print("Computer practice and offline persistence passed")


def cold(executable):
    samples = []
    with sync_playwright() as runner:
        for _ in range(30):
            with launch(runner, executable, samples) as page:
                page.evaluate("location.hash='library'")
                expect(page.locator("#library .library-list li").filter(has_text="Chess960").first).to_be_visible()
    print("Fresh profile ms", samples)
    print("Summary ms", json.dumps(runpy.run_path("scripts/task9-browser.py")["percentiles"](samples)))


if __name__ == "__main__":
    suite = {"system_picker": system_picker, "lifecycle": lifecycle, "grade": grade, "portable": portable, "recover": recover, "play": run,
             "premove": premove, "board": board, "journey": journey, "cold": cold, "picker": picker,
             "chooser": lambda path: picker(path, automated=True)}
    suite[sys.argv[2] if len(sys.argv) > 2 else "play"](Path(sys.argv[1]).resolve(strict=True))
