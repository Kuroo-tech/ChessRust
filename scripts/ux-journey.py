"""Compare the same user journey across builds without mutating application state directly."""
from importlib import import_module
from pathlib import Path
import sys
from time import monotonic

from playwright.sync_api import expect, sync_playwright

fixture = import_module("task16-browser")
out = Path(sys.argv[2])
out.mkdir(parents=True, exist_ok=True)
with sync_playwright() as runner, fixture.serve(sys.argv[1]) as origin:
    browser = runner.chromium.launch()
    for w, h in [(320, 640), (390, 844), (844, 390), (1440, 900)]:
        page = browser.new_page(viewport={"width": w, "height": h}, has_touch=True)
        page.goto(origin)
        expect(page.locator("#worker")).to_have_text("compat")
        page.context.set_offline(True)
        for name, dest in [("Games", "library"), ("Puzzles", "trainer"), ("Learn", "study")]:
            if name == "Learn" and page.locator("#tools-toggle").is_visible():
                page.locator("#tools-toggle").tap()
                name = "Learn · Studies"
            start = monotonic()
            page.get_by_role("link", name=name, exact=True).tap()
            section = page.locator("#" + dest)
            expect(section).to_be_visible()
            page.evaluate("() => new Promise(done => requestAnimationFrame(() => requestAnimationFrame(done)))")
            print(w, name, "one tap to paint checkpoint, ms", round((monotonic()-start)*1000),
                  "y", round(section.bounding_box()["y"]))
            page.screenshot(path=out/f"{dest}-{w}.png")
        page.close()
    browser.close()
