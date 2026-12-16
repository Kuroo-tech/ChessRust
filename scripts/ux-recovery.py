"""Replay a Task 20 backup with real IndexedDB aborts and repeated FSRS corrections."""
from importlib import import_module
from pathlib import Path
import sys
from playwright.sync_api import expect, sync_playwright

ui = import_module("task20-browser")
out = Path(sys.argv[2])
out.mkdir(parents=True, exist_ok=True)
backup = Path(sys.argv[3]).resolve()
with sync_playwright() as runner, ui.serve(Path(sys.argv[1]).resolve()) as origin:
    browser = runner.chromium.launch()
    context = browser.new_context(viewport={"width": 390, "height": 844}, has_touch=True)
    page = context.new_page()
    errors, requests = [], []
    page.on("pageerror", lambda e: errors.append(str(e)))
    page.goto(origin)
    expect(page.locator("#worker")).to_have_text("compat")
    context.set_offline(True)
    page.on("request", lambda req: requests.append(req.url))
    ui.navigate(page, "library", "#library")
    library = page.locator("#library")
    library.locator("#library-transfer summary").tap()
    ui.import_pgn(library, "retain.pgn", b'[Event "Retain"]\n\n1. d4 *', True)
    before = ui.records(page)
    page.evaluate("""() => {
        const put = IDBObjectStore.prototype.put;
        window.failure = 0;
        IDBObjectStore.prototype.put = function(value, key) {
            const result = put.call(this, value, key);
            if (this.name === 'repository' && failure > 0 && --failure === 0) {
                this.transaction.abort();
            }
            return result;
        };
    }""")
    status = library.locator("#library-transfer-status")
    for i in range(11):
        library.get_by_label("Preview backup recovery").set_input_files(backup)
        expect(status).to_contain_text("Preview ready")
        if i < 10:
            page.evaluate("n => window.failure = n", i+1)
        library.get_by_role("button", name="Confirm import").click()
        if i < 10:
            expect(status).to_contain_text("Import failed")
            assert page.evaluate("failure") == 0 and ui.records(page) == before
            print("Restore aborted at write", i+1, "original keys preserved")
        else:
            expect(status).to_have_text("Import committed")
    expect(library.locator(".library-list li")).to_have_count(4)
    for w in (320,1440):
        page.set_viewport_size({"width":w,"height":820})
        library.screenshot(path=out/f"library-{w}.png")
    page.set_viewport_size({"width":390,"height":844})
    library.get_by_role("button", name="Puzzles", exact=True).tap()
    library.get_by_role("link", name=ui.re.compile("Standard puzzle")).tap()
    trainer = page.locator("#trainer")
    expect(trainer.get_by_role("heading", name="Find a verified best move")).to_be_visible()

    def events():
        return sum("fsrs_event" in key for key in ui.records(page))

    assert events() == 5
    for i in range(20):
        if i:
            trainer.get_by_role("button", name="Practice again").tap()
        for square in ("f7", "f8"):
            trainer.locator(f'[data-square="{square}"]').first.tap()
        expect(trainer.locator("#trainer-feedback")).to_contain_text("verified solution")
        grade = trainer.get_by_role("button", name="Good", exact=True)
        expect(grade).to_be_enabled()
        expect(trainer.locator(".grade").filter(has=page.get_by_role("button", name="Good", exact=True))).to_contain_text("Due ")
        if not i:
            trainer.locator(".grade").first.scroll_into_view_if_needed()
            trainer.locator(".workspace > .side-panel").screenshot(path=out/"grade.png")
        grade.evaluate("button => { button.click(); button.click() }")
        expect(trainer.locator("#trainer-status")).to_have_text("Grade saved")
        assert events() == 6 + i*2
        trainer.get_by_role("button", name="Undo latest grade").press("Enter")
        expect(trainer.locator("#trainer-status")).to_contain_text("Correction saved")
        assert events() == 7 + i*2
        print("Grade and correction", i+1, events())
    assert not any("rating" in k or "receipt" in k for k in ui.records(page))
    assert not errors and not requests, (errors, requests)
    browser.close()
