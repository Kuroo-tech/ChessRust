"""Assert offline-only availability against the actual unqualified checkout."""
from importlib import import_module
from pathlib import Path
import sys
from playwright.sync_api import expect, sync_playwright

ui = import_module("task16-browser")
out = Path(sys.argv[2])
out.mkdir(parents=True, exist_ok=True)
with sync_playwright() as runner, ui.serve(sys.argv[1]) as url:
    browser = runner.chromium.launch()
    for locale, label in [("en-US", "Online play"), ("vi-VN", "Chơi trực tuyến")]:
        page = browser.new_page(locale=locale)
        page.goto(url)
        expect(page.locator("#worker")).to_have_text("compat")
        errors, requests = [], []
        page.on("request", lambda req: requests.append(req.url))
        page.on("pageerror", lambda err: errors.append(str(err)))
        page.context.set_offline(True)
        home = page.locator("#home-workspace")
        expect(home.get_by_role("button", name=label, exact=True)).to_have_count(0)
        expect(home.locator("#home-solve-puzzle")).to_have_attribute("href", "#train/mate")
        page.evaluate("location.hash = 'play'")
        play = page.locator("#play-workspace")
        expect(play.get_by_role("button", name=label, exact=True)).to_have_count(0)
        expect(play.locator("#find-opponent")).to_be_enabled()
        for width in (320, 1440):
            page.set_viewport_size({"width":width,"height":820})
            assert page.evaluate("document.documentElement.scrollWidth <= innerWidth")
            play.screenshot(path=out/f"availability-{locale}-{width}.png")
        print(locale, play.aria_snapshot())
        expect(page.locator("#practice-game")).to_have_count(0)
        expect(page.locator("#match-intro")).to_have_count(0)
        page.evaluate("location.hash = 'play/local'")
        local_setup = page.locator("#local-play-workspace")
        expect(local_setup.get_by_role("button", name=label, exact=True)).to_have_count(0)
        local_setup.locator("#start-hotseat").click()
        expect(page.locator("#practice-game")).to_be_visible()
        assert not errors and not requests, (errors, requests)
        print(locale, "No online action. Accountless local game started. Zero offline requests.")
        page.close()
    browser.close()
