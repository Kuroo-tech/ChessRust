"""Paired local Chromium observations. Run with two static Trunk directories."""
from importlib import import_module
from statistics import median
from time import monotonic
import json
import sys

from playwright.sync_api import expect, sync_playwright

serve = import_module("task16-browser").serve


def sample(browser, url):
    context = browser.new_context(viewport={"width": 1440, "height": 900}, locale="en-US")
    page = context.new_page()
    session = context.new_cdp_session(page)
    session.send("Performance.enable")
    start = monotonic()
    page.goto(url)
    expect(page.locator("#worker")).to_have_text("compat")
    ready = (monotonic() - start) * 1000
    metrics = {item["name"]: item["value"] for item in session.send("Performance.getMetrics")["metrics"]}
    session.send("HeapProfiler.collectGarbage")
    retained = session.send("Runtime.getHeapUsage")["usedSize"]
    start = monotonic()
    page.reload()
    expect(page.locator("#worker")).to_have_text("compat")
    warm = (monotonic() - start) * 1000
    context.set_offline(True)
    page.evaluate("""() => {
        window.inputTimes = [];
        document.addEventListener("click", e => {
            const at = e.timeStamp;
            requestAnimationFrame(() => requestAnimationFrame(() => inputTimes.push(performance.now() - at)));
        }, true);
    }""")
    times = []
    if page.locator("nav a[href='#library']").count() > 0:
        steps = [
            "nav a[href='#library']",
            "nav a[href='#opponents']",
            "#start-hotseat",
            "#practice-game button[data-square=e2]",
            "#practice-game button[data-square=e4]",
        ]
    else:
        steps = [
            "nav a[href='#games']",
            "nav a[href='#play']",
            "#play-workspace .play-mode-bar button:has-text('Local Two Players')",
            "#start-hotseat",
            "#practice-game button[data-square=e2]",
            "#practice-game button[data-square=e4]",
        ]
    for selector in steps:
        page.locator(selector).click()
        page.wait_for_function("inputTimes.length > " + str(len(times)))
        times.append(page.evaluate("inputTimes.at(-1)"))
    expect(page.locator("#practice-game .moves li").first).to_have_text("e4")
    context.close()
    return {
        "ready_ms": ready,
        "warm_reload_ms": warm,
        "main_task_ms": 1000 * metrics["TaskDuration"],
        "retained_js_bytes": retained,
        "js_heap_bytes": metrics["JSHeapUsedSize"],
        "library_two_frames_ms": times[0],
        "board_two_frames_ms": times[-1],
    }


with sync_playwright() as runner, serve(sys.argv[1]) as before, serve(sys.argv[2]) as after:
    browser = runner.chromium.launch()
    print("Chromium", browser.version)
    results = {"before": [], "after": []}
    for index in range(8):
        for label, url in [("before", before), ("after", after)][::1 if index % 2 == 0 else -1]:
            current = sample(browser, url)
            results[label].append(current)
            print(label, json.dumps(current))
    for label, runs in results.items():
        print("median", label, json.dumps({k: round(median(v[k] for v in runs), 2) for k in runs[0]}))
    browser.close()
