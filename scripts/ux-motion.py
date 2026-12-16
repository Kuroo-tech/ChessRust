"""Production paint samples and Task 16 special-move fixtures using local Chromium."""
from importlib import import_module
from pathlib import Path
import sys

from playwright.sync_api import sync_playwright

ui = import_module("task16-browser")
dest = Path(sys.argv[3])
dest.mkdir(exist_ok=True, parents=True)
with sync_playwright() as runner, ui.serve(sys.argv[1]) as url:
    browser = runner.chromium.launch()
    with ui.transition_server(Path(sys.argv[2])) as fixture:
        ui.transitions(browser, fixture, dest)
    page = browser.new_page(viewport={"width": 390, "height": 844})
    page.goto(url + "#analysis")
    page.locator("#analysis [data-square=e2]").click()
    page.locator("#analysis .board").screenshot(path=dest/"selected.png")
    page.locator("#position").fill("7k/P7/8/8/8/8/8/7K w - - 0 1")
    for square in ("a7","a8"):
        page.locator(f"#analysis [data-square={square}]").click()
    page.screenshot(path=dest/"promotion.png")
    page.close()
    ui.metrics(browser, url + '#analysis')
    browser.close()
