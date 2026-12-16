"""Re-run live worker checks against the current Analysis route."""
import json
import sys
from importlib import import_module
from pathlib import Path
from playwright.sync_api import sync_playwright

fixtures = import_module("task9-browser")
dist = Path(sys.argv[1])
with sync_playwright() as pw, fixtures.serve(dist) as url:
    browser = pw.chromium.launch()
    page = browser.new_page()
    fixtures.startup(page, url)
    print("parity", len(fixtures.execution_parity(page, sys.argv[2])))
    page.close()
    route = url + "/#analysis"
    print(json.dumps(fixtures.priority_and_watchdog(browser, route)))
    print(json.dumps(fixtures.boot_watchdog(browser, route)))
    print("isolation", list(fixtures.matrix(browser, dist)))
    browser.close()
