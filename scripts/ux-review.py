"""Exercise live review checkpoint cancellation, localized evidence and line playback."""
from importlib import import_module
from pathlib import Path
import sys
from time import perf_counter

from playwright.sync_api import expect, sync_playwright

ui = import_module("task20-browser")
out = Path(sys.argv[2])
out.mkdir(parents=True, exist_ok=True)
with sync_playwright() as runner, ui.serve(Path(sys.argv[1]).resolve()) as origin:
    browser = runner.chromium.launch()
    context = browser.new_context(locale="vi-VN", reduced_motion="reduce",
                                  viewport={"width": 390, "height": 844})
    page = context.new_page()
    errors, requests = [], []
    page.on("pageerror", lambda e: errors.append(str(e)))
    page.goto(origin)
    expect(page.locator("#worker")).to_have_text("compat")
    context.set_offline(True)
    context.on("request", lambda req: requests.append(req.url))
    ui.navigate(page, "library", "#library")
    library = page.locator("#library")
    library.locator("#library-transfer summary").click()
    ui.import_pgn(library, "cycle.pgn", ui.STANDARD, True)
    review = ui.open_review(page, library, r"Standard.*20 plies")
    status = review.locator("#review-status")

    def press(name):
        review.get_by_role("button", name=name, exact=True).click()

    def cancel(button):
        review.get_by_role("button", name=button, exact=True).evaluate("b => b.click()")
        page.wait_for_function("""() => {
            const b = [...document.querySelectorAll('#local-review button')]
                .find(b => b.textContent === 'Cancel review');
            if (b.disabled) return false;
            b.click(); return true;
        }""")
        expect(status).to_have_text("Partial review saved", timeout=15000)
        return int(review.locator("#review-coverage").inner_text().split()[0])

    for index in range(20):
        first = cancel("Start fresh review" if index else "Run review")
        start = perf_counter()
        resumed = cancel("Resume review")
        assert first < resumed < 20
        print(index+1, first, resumed, round((perf_counter()-start)*1000, 1), "ms to saved partial")
    press("Resume review")
    expect(status).to_have_text("Review complete", timeout=30000)
    press("Next ply")
    expect(review.locator(".move-note")).to_contain_text("Mức giảm")
    def snapshot():
        rows = page.evaluate("""async () => {
            const db = await new Promise((resolve, reject) => {
                const r = indexedDB.open("chess_rust_db");
                r.onsuccess = () => resolve(r.result);
                r.onerror = () => reject(r.error);
            });
            try {
                const r = db.transaction("repository").objectStore("repository").getAll();
                return await new Promise((resolve, reject) => {
                    r.onsuccess = () => resolve(JSON.stringify(r.result));
                    r.onerror = () => reject(r.error);
                });
            } finally { db.close() }
        }""")
        assert len(rows) > 100
        return ui.records(page), rows, review.locator("#review-accuracy").inner_text()

    original = snapshot()
    progress = review.locator("#pv-position")
    press("Play line")
    expect(progress).to_contain_text("PV 1 /")
    if review.get_by_role("button", name="Pause line").is_enabled():
        press("Pause line")
        page.wait_for_timeout(1100)
        expect(progress).to_contain_text("PV 1 /")
    press("Stop line")
    expect(progress).to_contain_text("PV 0 /")
    press("Play line")
    press("Next ply")
    page.wait_for_timeout(1050)
    expect(progress).to_contain_text("PV 0 /")
    expect(review.locator("#review-evidence h4")).to_contain_text("Black")
    expect(review.locator(".review-graph .current")).to_have_count(1)
    review.locator("#review-evidence summary").click()
    review.locator("#review-evidence").screenshot(path=out/"vi.png")
    review.locator(".review-graph circle").first.click()
    expect(review.locator("#review-evidence h4")).to_contain_text("White")
    expect(review.get_by_label("Archived move")).to_have_value("1")
    assert original == snapshot()
    press("Play line")
    profile = review.locator("#review-profile")
    profile.select_option("deep")
    expect(status).to_have_text("Ready to review")
    expect(progress).to_have_count(0)
    profile.select_option("quick")
    expect(status).to_have_text("Review complete")
    page.wait_for_timeout(1050)
    expect(progress).to_contain_text("PV 0 /")
    assert not errors and not requests, (errors, requests)
    print("20 cycles, both movers, line reset, Quick/Deep/Quick, graph seek, accuracy and stored rows preserved")
    browser.close()
