import os,subprocess,sys,tempfile,time,pathlib
from playwright.sync_api import sync_playwright,expect
exe=pathlib.Path("src-tauri/target/debug/chessrust-native.exe").resolve()
assert exe.exists()
with sync_playwright() as runner:
    for phase in ("save","reopen"):
        folder=pathlib.Path(tempfile.mkdtemp(prefix="chessrust-verify-"))
        env=dict(os.environ,WEBVIEW2_USER_DATA_FOLDER=str(folder),
                 WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS="--remote-debugging-port=0 --lang=en-US")
        proc=subprocess.Popen([exe],env=env,creationflags=subprocess.CREATE_NO_WINDOW)
        try:
            for _ in range(100):
                assert proc.poll() is None
                files=list(folder.rglob("DevToolsActivePort"))
                if files:break
                time.sleep(.2)
            assert files,"WebView2 debug channel unavailable"
            port=int(files[0].read_text().splitlines()[0])
            browser=runner.chromium.connect_over_cdp(f"http://127.0.0.1:{port}")
            page=browser.contexts[0].pages[0]
            page.set_default_timeout(8000)
            page.on("pageerror",lambda e:print(str(e)[:120]))
            print(phase,page.url, browser.version)
            expect(page.locator("#worker")).to_have_text("compat",timeout=15000)
            if phase=="save":
                page.locator("#start-hotseat").evaluate("e=>e.click()")
                page.locator("#practice-move").select_option("e2e4")
                expect(page.locator("#local-save-status")).to_have_text("Saved on this device")
                game=page.locator("#practice-game").get_attribute("data-game-id")
                assert game
            else:
                page.locator(f'[data-recover-id="{game}"]').evaluate("e=>e.click()")
                expect(page.locator("#resume-game")).to_be_attached()
                expect(page.locator("#practice-game .moves")).to_contain_text("e4")
                print("Fresh WebView profile, same redb game ID, paused e4")
            assert not page.evaluate("async()=> (await indexedDB.databases()).some(x=>x.name==='chess_rust_db')")
            browser.close()
        finally:
            if proc.poll() is None:proc.terminate()
            proc.wait(timeout=10)
