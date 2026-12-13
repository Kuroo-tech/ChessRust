"""Run current Task 16 layout and accessibility fixtures with Playwright's Chromium."""
from importlib import import_module
from pathlib import Path
import sys

from playwright.sync_api import sync_playwright

fixture = import_module("task16-browser")
output = Path(sys.argv[2])
output.mkdir(parents=True, exist_ok=True)
with sync_playwright() as runner, fixture.serve(sys.argv[1]) as url:
    fixture.CHROMIUM = runner.chromium.executable_path
    browser = runner.chromium.launch()
    fixture.layout_matrix(browser, url, output)
    fixture.touch_and_pen(browser, url, output, interactive_input=True)
    browser.close()
    fixture.zoom(runner, url, output)
    print("Task 16 layout, touch, pen and 200% tab zoom passed")
