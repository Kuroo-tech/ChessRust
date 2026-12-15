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
    library.get_by_label("Xem trước nhập PGN").set_input_files(
        {"name": "cycle.pgn", "mimeType": "application/x-chess-pgn", "buffer": ui.STANDARD}
    )
    expect(library.locator("#library-transfer-status")).to_contain_text("Bản xem trước sẵn sàng")
    library.get_by_role("button", name="Xác nhận nhập").click()
    expect(library.locator("#library-transfer-status")).to_have_text("Đã ghi dữ liệu nhập")
    library.locator(".library-list a[href^='#review/']").first.click()
    review = page.locator("#local-review")
    expect(review.locator("#review-status")).to_have_text("Sẵn sàng phân tích")
    status = review.locator("#review-status")

    def press(name):
        review.get_by_role("button", name=name, exact=True).click()

    def cancel(button):
        if button == "Phân tích lại từ đầu":
            tech = review.locator("details.review-technical:has(#review-profile)")
            if tech.get_attribute("open") is None:
                tech.locator("> summary").click()
        review.get_by_role("button", name=button, exact=True).evaluate("b => b.click()")
        page.wait_for_function("""() => {
            const b = [...document.querySelectorAll('#local-review button')]
                .find(b => b.textContent === 'Tạm dừng');
            if (!b || b.disabled) return false;
            b.click(); return true;
        }""")
        expect(status).to_have_text("Đã lưu phân tích một phần", timeout=15000)
        return int(review.locator("#review-coverage").inner_text().split()[0])

    for index in range(20):
        first = cancel("Phân tích lại từ đầu" if index else "Bắt đầu xem lại")
        start = perf_counter()
        resumed = cancel("Tiếp tục phân tích")
        assert first < resumed < 20
        print(index+1, first, resumed, round((perf_counter()-start)*1000, 1), "ms to saved partial")
    press("Tiếp tục phân tích")
    expect(status).to_have_text("Phân tích hoàn tất", timeout=30000)
    expect(review.locator(".review-coach-head")).to_be_visible()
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
    press("Chạy biến")
    expect(progress).to_contain_text("PV 1 /")
    if review.get_by_role("button", name="Tạm dừng").is_enabled():
        press("Tạm dừng")
        page.wait_for_timeout(1100)
        expect(progress).to_contain_text("PV 1 /")
    press("Dừng")
    expect(progress).to_contain_text("PV 0 /")
    press("Chạy biến")
    press("Nước sau")
    page.wait_for_timeout(1050)
    expect(progress).to_contain_text("PV 0 /")
    expect(review.locator(".review-coach-head")).to_contain_text("Đen")
    expect(review.locator(".review-graph .current")).to_have_count(1)
    review.locator("#review-evidence details.review-technical summary").click()
    evidence = review.locator("#review-evidence details.review-technical").inner_text()
    assert not any(token in evidence for token in ("Exact", "None", "Upper", "Lower", "EngineReported")), evidence
    review.locator("#review-evidence").screenshot(path=out/"vi.png")
    review.locator(".review-graph circle").first.click()
    expect(review.locator(".review-coach-head")).to_contain_text("Trắng")
    expect(review.get_by_label("Nước đã lưu")).to_have_value("1")
    assert original == snapshot()
    press("Chạy biến")
    tech = review.locator("details.review-technical:has(#review-profile)")
    if tech.get_attribute("open") is None:
        tech.locator("> summary").click()
    profile = review.locator("#review-profile")
    profile.select_option("deep")
    expect(status).to_have_text("Sẵn sàng phân tích")
    expect(progress).to_have_count(0)
    profile.select_option("quick")
    expect(status).to_have_text("Phân tích hoàn tất")
    page.wait_for_timeout(1050)
    expect(progress).to_contain_text("PV 0 /")
    assert not errors and not requests, (errors, requests)
    print("20 cycles, both movers, line reset, Quick/Deep/Quick, graph seek, accuracy and stored rows preserved")
    browser.close()
