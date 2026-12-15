"""Offline navigation through the real Leptos view and browser history."""
from importlib import import_module
from pathlib import Path
import sys
from time import monotonic

from playwright.sync_api import sync_playwright, expect

ui = import_module("task16-browser")
out = Path(sys.argv[2])
out.mkdir(parents=True, exist_ok=True)
with sync_playwright() as runner, ui.serve(sys.argv[1]) as url:
    browser = runner.chromium.launch()
    for w, h in [(320, 640), (390, 844), (844, 390), (1440, 900)]:
        page = browser.new_page(viewport={"width":w,"height":h}, has_touch=True)
        page.goto(url)
        expect(page.locator("#worker")).to_have_text("compat")
        errors = []
        page.on("pageerror", lambda exc: errors.append(str(exc)))
        page.context.set_offline(True)
        nav = page.locator("nav")
        destinations = [("Games", "library"), ("Puzzles", "trainer")]
        if w >= 900:
            destinations.append(("Learn", "study"))
        for label, dest in destinations:
            start = monotonic()
            nav.get_by_role("link", name=label).tap()
            target = page.locator("#"+dest)
            expect(target).to_be_focused()
            expect(target).to_be_in_viewport()
            assert page.evaluate("document.documentElement.scrollWidth <= innerWidth")
            print(w,label,"one tap to focused view, ms",round((monotonic()-start)*1000))
            page.screenshot(path=out/f"{dest}-{w}.png")
        more = nav.get_by_role("button", name="More")
        if more.is_visible():
            more.click()
            expect(page.locator("#more-tools")).to_be_visible()
            page.wait_for_function("history.state === 'chessrust-tools'")
            page.go_back()
            expect(page.locator("#more-tools")).to_be_hidden()
            expect(page.locator("#trainer")).to_be_visible()
            more.click()
            page.wait_for_function("history.state === 'chessrust-tools'")
            page.keyboard.press("Escape")
            page.wait_for_function("history.state !== 'chessrust-tools'")
            expect(more).to_be_focused()
            more.click()
            page.locator("#more-tools a").first.click()
            expect(page.locator("#analysis")).to_be_focused()
            expect(page.locator("#more-tools")).to_be_hidden()
            page.go_back()
            expect(page.locator("#trainer")).to_be_focused()
        nav.get_by_role("link", name="Play").click()
        page.locator("#play-workspace").get_by_role("button", name="Local Two Players").click()
        page.locator("#local-play-workspace").get_by_role("button", name="Blitz", exact=True).click()
        page.locator("#start-hotseat").click()
        game = page.locator(ui.GAME)
        expect(game).to_be_visible()
        identity = game.get_attribute("data-game-id")
        before = page.locator("#player-clock").inner_text()
        nav.get_by_role("link", name="Games").click()
        expect(page.locator("#library")).to_be_focused()
        page.go_back()
        expect(game).to_have_attribute("data-game-id", identity)
        expect(page.locator("#player-clock")).not_to_have_text(before)
        expect(page.locator("#opponent-clock")).to_be_in_viewport()
        assert not errors, errors
        page.close()
    browser.close()
