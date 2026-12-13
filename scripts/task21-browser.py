"""Exercise the production Study and Explorer in offline Chromium."""

from pathlib import Path
import runpy
import sys
from time import perf_counter
from urllib.parse import urlsplit

from playwright.sync_api import expect, sync_playwright

shared = runpy.run_path("scripts/task20-browser.py")
serve, navigate, import_pgn, move, records = (
    shared[name] for name in ("serve", "navigate", "import_pgn", "move", "records")
)

ANNOTATED = '[Event "Example with a branch"]\n[Result "1-0"]\n\n1. e4 {archived} (1. d4 d5) e5 1-0\n'
UNFINISHED = '[Event "Example in progress"]\n\n1. e4 c5 *\n'
CHESS960 = ('[Event "Indexed example"]\n[Variant "Chess960"]\n[SetUp "1"]\n'
            '[FEN "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w HAha - 0 1"]\n'
            '[Chess960Index "518"]\n\n1. e4 *\n')
CUSTOM = '[SetUp "1"]\n[FEN "4k3/8/8/8/8/8/R7/4K3 w - - 0 1"]\n\n1. Ra3 *\n'


def check_widths(page, region, output, name):
    for width in (320, 360, 390, 768, 1024, 1440):
        page.set_viewport_size({"width": width, "height": 820})
        viewport = page.evaluate("() => [document.documentElement.clientWidth, document.documentElement.scrollWidth]")
        assert viewport[1] == viewport[0] == width, (name, width, viewport)
        expect(region).to_be_visible()
        if width in (320, 1440):
            region.screenshot(path=output / f"{name}-{width}.png")
    page.set_viewport_size({"width": 640, "height": 320})
    assert page.evaluate("document.documentElement.scrollWidth") == 640
    page.set_viewport_size({"width": 320, "height": 820})


def study_workflow(page, output):
    navigate(page, "study", "#study")
    study = page.locator("#study")
    study.get_by_label("Title", exact=True).fill("Archived opening")
    study.get_by_label("Single-game PGN").fill(ANNOTATED)
    expect(study.get_by_role("button", name="Create study")).to_be_enabled()
    study.get_by_role("button", name="Create study").press("Enter")
    expect(study.locator("#study-status")).to_have_text("Study ready", timeout=15_000)
    saved_route = urlsplit(page.url).fragment
    expect(study.get_by_role("button", name="d4", exact=True)).to_be_visible()
    study.get_by_label("Study title").fill("Opening notebook")
    study.get_by_label("Tags, separated by commas").fill("repertoire, test")
    study.get_by_label("Study notes").fill("<img src=https://invalid.example/private>\nStudy text")
    study.get_by_role("button", name="Save study details").press("Enter")
    expect(study.get_by_text("Study details saved", exact=True)).to_be_visible()
    assert study.locator("img[src*='invalid.example']").count() == 0

    board = study.locator("#study-tree")
    start = board.locator('[data-square="g1"]').first
    end = board.locator('[data-square="f3"]').first
    start.press("Enter")
    end.press("Enter")
    expect(board.locator("#study-node")).to_have_text("Nf3")
    board.get_by_label("Node comment").fill("Practice branch")
    board.get_by_role("button", name="Save comment").press("Enter")
    expect(board.locator("#study-status")).to_have_text("Study saved")
    board.get_by_role("button", name="Delete branch", exact=True).press("Enter")
    board.get_by_role("button", name="Confirm delete branch").press("Enter")
    expect(board.locator("#study-node")).to_have_text("Root position")
    board.get_by_role("button", name="Undo study edit").press("Enter")
    expect(board.locator("#study-node")).to_have_text("Nf3")
    with page.expect_download() as raw:
        study.get_by_role("button", name="Export original PGN").press("Enter")
    assert Path(raw.value.path()).read_text().strip() == ANNOTATED.strip()
    with page.expect_download() as annotated:
        board.get_by_role("button", name="Export annotated PGN").press("Enter")
    annotated_text = Path(annotated.value.path()).read_text()
    assert all(word in annotated_text for word in ("Practice branch", "Nf3", "archived", "e4", "d4"))

    navigate(page, "study", "#new-study-title")
    study.get_by_label("Search titles and tags").fill("repertoire")
    study.get_by_role("button", name="Search", exact=True).press("Enter")
    study.get_by_role("link", name="Opening notebook").press("Enter")
    expect(study.get_by_label("Study notes")).to_have_value("<img src=https://invalid.example/private>\nStudy text")
    expect(study.locator("#study-node")).to_have_text("Nf3")
    check_widths(page, study, output, "study")

    navigate(page, "study", "#new-study-title")
    study.get_by_label("Title", exact=True).fill("Custom root")
    study.get_by_label("Custom FEN").fill("invalid")
    expect(study.get_by_role("button", name="Create study")).to_be_enabled()
    study.get_by_role("button", name="Create study").press("Enter")
    expect(study.get_by_text("Could not read this game", exact=False)).to_be_visible()
    study.get_by_label("Custom FEN").fill("4k3/8/8/8/8/8/R7/4K3 w - - 0 1")
    expect(study.get_by_role("button", name="Create study")).to_be_enabled()
    study.get_by_role("button", name="Create study").press("Enter")
    expect(study.locator("#study-status")).to_have_text("Study ready")
    move(study.locator("#study-tree"), "a2", "a3")
    expect(study.locator("#study-node")).to_have_text("Ra3")
    return saved_route


def explorer_workflow(page, output):
    navigate(page, "library", "#library")
    library = page.locator("#library")
    library.locator("#library-transfer summary").click()
    for name, data in (("duplicate.pgn", ANNOTATED), ("unfinished.pgn", UNFINISHED),
                       ("960.pgn", CHESS960), ("custom.pgn", CUSTOM)):
        import_pgn(library, name, data.encode(), True)
    library.get_by_role("button", name="Study game", exact=True).first.press("Enter")
    study = page.locator("#study")
    expect(study.get_by_text("Create a study from this archived game.")).to_be_visible()
    study.get_by_label("Title", exact=True).fill("From Library")
    expect(study.get_by_role("button", name="Create study")).to_be_enabled()
    study.get_by_role("button", name="Create study").press("Enter")
    expect(study.locator("#study-status")).to_have_text("Study ready")

    navigate(page, "explorer", "#explorer")
    explorer = page.locator("#explorer")
    expect(explorer.get_by_text("Local index ready", exact=False)).to_be_visible()
    expect(explorer.get_by_text("No local games match this position and source.")).to_be_visible()
    expect(explorer.get_by_role("heading", name="World Explorer")).to_be_visible()
    expect(explorer.get_by_text("No compatible licensed dataset", exact=False)).to_be_visible()
    explorer.get_by_label("Game source").select_option("imported")
    sample = explorer.locator("#explorer-sample")
    expect(sample).to_have_text("2 matching games · 1 finished")
    expect(explorer.get_by_text("White wins 1 · Draws 0 · Black wins 0 · Unfinished 1", exact=False)).to_be_visible()
    started = perf_counter()
    explorer.get_by_role("button", name="e4", exact=True).press("Enter")
    expect(explorer.get_by_role("button", name="c5", exact=True)).to_be_visible()
    page.evaluate("() => new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)))")
    print(f"Explorer move input to rendered next position and paint checkpoint {(perf_counter() - started) * 1000:.0f} ms.")
    explorer.get_by_role("button", name="Previous position").press("Enter")
    expect(sample).to_have_text("2 matching games · 1 finished")
    explorer.get_by_role("button", name="Open Chess960 start").press("Enter")
    expect(sample).to_have_text("1 matching games · 0 finished")
    explorer.get_by_label("Chess960 start number").fill("0")
    explorer.get_by_role("button", name="Open Chess960 start").press("Enter")
    expect(sample).to_have_text("0 matching games · 0 finished")
    explorer.get_by_role("button", name="Standard start").press("Enter")
    explorer.get_by_label("Game source").select_option("simulated")
    expect(explorer.get_by_text("Finished denominator", exact=False).first).to_be_visible()
    # Both actions run in one browser event task to exercise cancellation before a page returns.
    explorer.evaluate("""root => {
        const buttons = [...root.querySelectorAll('button')];
        buttons.find(b => b.textContent === 'Rebuild local index').click();
    }""")
    explorer.get_by_role("button", name="Cancel rebuild").press("Enter")
    expect(explorer.get_by_text("Index rebuild cancelled", exact=False)).to_be_visible()
    # Remove a secondary Library projection in this isolated test origin.
    # The opening index rebuild reads the canonical Game record, which stays intact.
    key = next(key for key in records(page) if key.startswith("library/"))
    page.evaluate("""async key => {
        const request = indexedDB.open('chess_rust_db');
        const db = await new Promise((resolve, reject) => {
            request.onsuccess = () => resolve(request.result);
            request.onerror = () => reject(request.error);
        });
        try {
            const transaction = db.transaction('repository', 'readwrite');
            transaction.objectStore('repository').delete(key);
            await new Promise((resolve, reject) => {
                transaction.oncomplete = resolve;
                transaction.onabort = () => reject(transaction.error);
            });
        } finally { db.close(); }
    }""", key)
    explorer.get_by_role("button", name="Rebuild local index").press("Enter")
    expect(explorer.get_by_text("Local index ready", exact=False)).to_be_visible()
    explorer.get_by_label("Game source").select_option("imported")
    expect(sample).to_have_text("2 matching games · 1 finished")
    check_widths(page, explorer, output, "explorer")


def main():
    dist, output = map(Path, sys.argv[1:])
    output.mkdir(parents=True, exist_ok=True)
    with serve(dist) as origin, sync_playwright() as runner:
        browser = runner.chromium.launch()
        print(f"Chromium {browser.version}")
        context = browser.new_context(viewport={"width": 320, "height": 820}, reduced_motion="reduce")
        requests = []
        errors = []
        context.on("request", lambda request: requests.append(request.url))
        page = context.new_page()
        page.on("pageerror", lambda error: errors.append(str(error)))
        page.goto(origin)
        expect(page.locator("#worker")).to_have_text("compat", timeout=30_000)
        assert all(url.startswith(origin) for url in requests)
        context.set_offline(True)
        offline = len(requests)
        study = study_workflow(page, output)
        explorer_workflow(page, output)
        keys = records(page)
        assert not any("receipt" in key or "rating" in key for key in keys)
        assert len(requests) == offline, requests[offline:]
        assert not errors, errors

        # The existing app shell is loaded again over loopback before checking durable IndexedDB.
        context.set_offline(False)
        page.reload()
        expect(page.locator("#worker")).to_have_text("compat", timeout=30_000)
        assert all(url.startswith(origin) for url in requests)
        context.set_offline(True)
        offline = len(requests)
        navigate(page, study, "#study")
        expect(page.locator("#study-node")).to_have_text("Nf3")
        expect(page.locator("#study-title")).to_have_value("Opening notebook")
        assert len(requests) == offline and not errors, (requests[offline:], errors)
        print("21-A/B/C/D: Study and IndexedDB reopen, exact source/variant counts, cancel and rebuild, disabled World Explorer, keyboard and six widths, zero offline requests.")
        browser.close()


if __name__ == "__main__":
    main()
