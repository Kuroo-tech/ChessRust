"""Repeat the existing cancellation fixture in fresh browser contexts at idle."""
from importlib import import_module
import json
import sys

from playwright.sync_api import expect, sync_playwright

engine = import_module("task9-browser")
serve = import_module("task12-browser").serve
with sync_playwright() as runner, serve(sys.argv[1]) as origin:
    browser = runner.chromium.launch()
    samples = []
    for i in range(3):
        page = browser.new_page(viewport={"width": 320, "height": 820}, reduced_motion="reduce")
        page.add_init_script(engine.PROXY)
        page.goto(origin + "#analysis")
        expect(page.locator("#worker")).to_have_text("compat")
        page.context.set_offline(True)
        values = engine.cancel_samples(page, 30)
        print(json.dumps(values))
        samples.extend(values)
        page.close()
    for key, limit in [("ack",150),("recreate",500)]:
        summary = engine.percentiles([sample[key] for sample in samples])
        print(key, summary)
        assert summary["p95"] <= limit
    browser.close()
