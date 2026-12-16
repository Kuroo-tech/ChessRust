"""Capture the real landing view and audit the active board using Task 16 fixtures."""
import json
import sys
from importlib import import_module
from pathlib import Path
from playwright.sync_api import sync_playwright, expect

fixture = import_module("task16-browser")
out = Path(sys.argv[2])
out.mkdir(parents=True, exist_ok=True)
with sync_playwright() as pw, fixture.serve(sys.argv[1]) as url:
    browser = pw.chromium.launch()
    print(browser.version)
    page = browser.new_page(reduced_motion="reduce")
    page.goto(url)
    expect(page.locator("#worker")).to_have_text("compat")
    expect(page.locator("h1")).to_have_accessible_name("ChessRust")
    print(page.get_by_role("banner").aria_snapshot())
    for theme in ("light", "dark"):
        page.emulate_media(color_scheme=theme)
        for w, h in [(320,640),(360,740),(390,844),(768,1024),(1024,768),(1440,900),(844,390)]:
            page.set_viewport_size(dict(width=w,height=h))
            assert page.evaluate("document.documentElement.scrollWidth <= innerWidth")
            print(theme, w, fixture.contrast(page))
            page.screenshot(path=out/f"{theme}-{w}.png")
    fixture.new_game(page, url)
    for w in fixture.WIDTHS:
        page.set_viewport_size(dict(width=w,height=820))
        fixture.check_layout(page, str(w))
        print(w, json.dumps(page.evaluate(fixture.HEALTH)))
    browser.close()
