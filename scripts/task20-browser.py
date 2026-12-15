"""Production Chromium workflow for Task 20. All fixtures are local synthetic games."""

from contextlib import contextmanager
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
import re
import sys
from threading import Thread
from time import perf_counter
from urllib.parse import urlsplit

from playwright.sync_api import expect, sync_playwright

STANDARD = b"""[Event "Local review fixture"]
[Result "1/2-1/2"]

1. e4 e5 2. Nf3 Nc6 3. Bb5 a6 4. Ba4 Nf6 5. O-O Be7 6. Re1 b5
7. Bb3 d6 8. c3 O-O 9. h3 Nb8 10. d4 Nbd7 1/2-1/2
"""
CASTLE = b"""[Event "Chess960 fixture"]
[Variant "Chess960"]
[SetUp "1"]
[FEN "4k3/8/8/8/8/8/8/R4KR1 w AG - 0 1"]
[Result "1/2-1/2"]

1. O-O 1/2-1/2
"""
MATE = b"""[Event "Equivalent mate fixture"]
[SetUp "1"]
[FEN "7k/5Q2/6K1/8/8/8/8/8 w - - 0 1"]
[Result "1/2-1/2"]

1. Qe6 1/2-1/2
"""


class Handler(SimpleHTTPRequestHandler):
    def log_message(self, *_args):
        pass


@contextmanager
def serve(dist):
    server = ThreadingHTTPServer(("127.0.0.1", 0), partial(Handler, directory=dist))
    thread = Thread(target=server.serve_forever, daemon=True)
    thread.start()
    try:
        yield f"http://127.0.0.1:{server.server_port}/"
    finally:
        server.shutdown()
        server.server_close()
        thread.join()


def navigate(page, fragment, selector):
    page.evaluate("(fragment) => location.hash = fragment", fragment)
    expect(page.locator(selector)).to_be_visible(timeout=10_000)


def import_pgn(library, name, data, confirm):
    library.get_by_label("Preview PGN import").set_input_files(
        {"name": name, "mimeType": "application/x-chess-pgn", "buffer": data}
    )
    expect(library.locator("#library-transfer-status")).to_contain_text("Preview ready")
    if confirm:
        library.get_by_role("button", name="Confirm import").click()
        expect(library.locator("#library-transfer-status")).to_have_text("Import committed")


def move(board, start, end):
    board.locator(f'[data-square="{start}"]').first.click()
    board.locator(f'[data-square="{end}"]').first.click()


def open_drawer(scope, selector):
    details = scope.locator(selector)
    if details.count() and details.first.get_attribute("open") is None:
        details.first.locator(":scope > summary").click()


def open_review(page, library, label):
    library.locator(".library-list li").filter(has_text=re.compile(label)).first.locator("a.library-row-main[href^='#review/']").click()
    review = page.locator("#local-review")
    expect(review.locator("#review-status")).to_have_text("Ready to review")
    return review


def reload_loopback(page, context):
    context.set_offline(False)
    page.reload()
    expect(page.locator("#worker")).to_have_text("compat", timeout=25_000)
    context.set_offline(True)


def records(page):
    return page.evaluate("""async () => {
        const request = indexedDB.open('chess_rust_db');
        const db = await new Promise((resolve, reject) => {
            request.onsuccess = () => resolve(request.result);
            request.onerror = () => reject(request.error);
        });
        try {
            const scan = db.transaction('repository').objectStore('repository').getAllKeys();
            return await new Promise((resolve, reject) => {
                scan.onsuccess = () => resolve(scan.result);
                scan.onerror = () => reject(scan.error);
            });
        } finally { db.close(); }
    }""")


def workflow(page, context, origin, output, requests, reopen=reload_loopback):
    page.goto(origin)
    expect(page.locator("#worker")).to_have_text("compat", timeout=25_000)
    context.set_offline(True)
    baseline_requests = len(requests)
    navigate(page, "library", "#library")
    library = page.locator("#library")
    transfer = library.locator("#library-transfer")
    transfer.locator("summary").click()
    import_pgn(library, "cancel.pgn", MATE, False)
    library.get_by_role("button", name="Cancel import").click()
    expect(library.get_by_role("link", name=re.compile("Imported PGN"))).to_have_count(0)
    library.get_by_label("Preview PGN import").set_input_files(
        {"name": "invalid.pgn", "mimeType": "application/x-chess-pgn", "buffer": b"1. Qz9 *"}
    )
    expect(transfer.locator("#library-transfer-status")).to_contain_text("failed")
    for name, fixture in [("standard.pgn", STANDARD), ("960.pgn", CASTLE), ("mate.pgn", MATE)]:
        import_pgn(library, name, fixture, True)

    library.get_by_role("combobox", name="Variant", exact=True).select_option("960")
    expect(library.locator(".library-list li")).to_have_count(1)
    expect(library.locator(".library-list li")).to_contain_text("Chess960")
    chess960_href = library.get_by_role("link", name=re.compile("Chess960")).get_attribute("href")
    library.get_by_role("combobox", name="Variant", exact=True).select_option("")
    expect(library.locator(".library-list li")).to_have_count(3)
    review = open_review(page, library, r"Standard.*10 moves")
    standard = page.url
    review.get_by_role("button", name="Start Review").click()
    review.get_by_role("button", name="Pause").click()
    expect(review.locator("#review-status")).to_have_text("Partial review saved", timeout=20_000)
    count = int(review.locator("progress").get_attribute("value"))
    assert 0 < count < 20, count
    reopen(page, context)
    expect(review.locator("progress")).to_have_attribute("value", str(count))
    offline_requests = len(requests)
    review_started = perf_counter()
    review.get_by_role("button", name="Resume Review").click()
    expect(review.locator("#review-status")).to_have_text("Review complete", timeout=60_000)
    expect(review.locator("progress")).to_have_attribute("value", "20")
    print(f"Quick resumed from {count}/20. Resume to completion {(perf_counter() - review_started) * 1000:.0f} ms.")
    expect(review.locator("#review-accuracy")).to_contain_text("Black")
    expect(review.locator("#review-evidence")).to_contain_text("Ply 1")
    review.get_by_role("button", name="Next ply").focus()
    page.keyboard.press("Enter")
    expect(review.locator("#review-evidence")).to_contain_text("Ply 2")
    expect(review.get_by_role("img", name="Played evaluations")).to_be_visible()
    review.get_by_role("button", name="Next PV move").click()
    review.get_by_role("button", name="Previous PV move").click()
    for width in (320, 1440):
        page.set_viewport_size({"width": width, "height": 820})
        assert page.evaluate("document.documentElement.scrollWidth <= innerWidth"), width
        review.screenshot(path=output / f"review-{width}.png")
    page.set_viewport_size({"width": 320, "height": 820})
    assert len(requests) == offline_requests

    review.get_by_role("button", name="Start", exact=True).click()
    board = review.locator("#study-tree")
    explore = board.get_by_role("button", name="Explore from this position")
    if explore.is_enabled():
        explore.click()
    open_drawer(board, ".review-study-drawer")
    open_drawer(board, ".board-tools-drawer")
    move(board, "d2", "d4")
    expect(board.locator("#study-node")).to_have_text("d4")
    board.get_by_label("Node comment").fill("Task 20 study comment")
    board.get_by_role("button", name="Save comment").click()
    expect(board.locator("#study-status")).to_have_text("Study saved")
    board.locator('[data-square="d4"]').first.click(button="right")
    board.get_by_role("button", name="Save study annotations").click()
    expect(board.locator("#study-status")).to_have_text("Study saved")
    board.get_by_role("button", name="Promote branch").click()
    expect(board.locator("#study-status")).to_have_text("Study saved")
    with page.expect_download() as annotated:
        board.get_by_role("button", name="Export annotated PGN").click()
    pgn = Path(annotated.value.path()).read_text(encoding="utf-8")
    assert "d4" in pgn and "e4" in pgn and "Task 20 study comment" in pgn and "chessrust-marks" in pgn

    assert len(requests) == offline_requests
    reopen(page, context)
    open_drawer(board, ".review-study-drawer")
    expect(board.locator("#study-node")).to_have_text("d4")
    expect(board.get_by_label("Node comment")).to_have_value("Task 20 study comment")
    expect(board.locator("svg.annotations > *")).not_to_have_count(0)
    offline_requests = len(requests)
    board.get_by_role("button", name="Delete branch", exact=True).click()
    board.get_by_role("button", name="Confirm delete branch").click()
    expect(board.locator("#study-node")).to_have_text("Root position")
    board.get_by_role("button", name="Undo study edit").click()
    expect(board.locator("#study-node")).to_have_text("d4")

    navigate(page, "library", "#library")
    original = library.locator(".library-list li").filter(has_text="10 moves")
    with page.expect_download() as raw:
        original.get_by_role("button", name="Export PGN").click()
    assert Path(raw.value.path()).read_bytes().strip() == STANDARD.strip()
    # Switch away before the in-flight frame from a separate profile can render.
    original.locator("a[href^='#review/']").first.click()
    expect(review.locator("#review-status")).to_have_text("Review complete")
    open_drawer(review, "details.review-technical:has(#review-profile)")
    review.locator("#review-profile").select_option("deep")
    expect(review.locator("#review-status")).to_have_text("Ready to review")
    review.get_by_role("button", name="Start Review").click()
    navigate(page, chess960_href, "#local-review")
    expect(review).to_have_attribute("data-game-id", chess960_href.split("/")[-1])
    expect(review.locator("#review-status")).to_have_text("Ready to review")
    chess960 = page.url
    assert chess960 != standard
    open_drawer(review, "details.review-technical:has(#review-profile)")
    review.locator("#review-profile").select_option("deep")
    expect(review.locator("#review-status")).to_have_text("Ready to review")
    review.get_by_role("button", name="Start Review").click()
    expect(review.locator("#review-status")).to_have_text("Review complete", timeout=30_000)
    review.get_by_role("button", name="Final ply").click()
    expect(review.locator("#review-evidence")).to_contain_text("Ply 1")
    open_drawer(review, ".review-study-drawer")
    expect(review.get_by_label("Archived move").locator("option").last).to_have_text("1. O-O")

    navigate(page, "library", "#library")
    review = open_review(page, library, r"Standard.*1 move")
    open_drawer(review, "details.review-technical:has(#review-profile)")
    review.locator("#review-profile").select_option("standard")
    expect(review.locator("#review-status")).to_have_text("Ready to review")
    review.get_by_role("button", name="Start Review").click()
    expect(review.locator("#review-status")).to_have_text("Review complete", timeout=30_000)
    review.get_by_role("button", name="Start", exact=True).click()
    review.get_by_role("button", name="Next ply").click()
    expect(review.locator("#review-evidence")).to_contain_text("Blunder")
    review.get_by_role("button", name="Start", exact=True).click()
    review.locator(".review-moments button").filter(has_text="Blunder").click()
    expect(review.locator("#review-evidence")).to_contain_text("Ply 1")
    expect(review.locator("#review-evidence details.review-technical")).not_to_have_attribute("open", "")
    open_drawer(review.locator("#review-evidence"), "details.review-technical")
    expect(review.locator("#review-evidence")).to_contain_text("Mate")
    expect(review.locator("#review-evidence")).to_contain_text("Cp")
    review.get_by_role("button", name="Save puzzle").click()
    expect(review.locator("#review-status")).to_have_text("Puzzle saved in Library")
    navigate(page, "library", "#library")
    library.get_by_role("button", name="Puzzles", exact=True).click()
    library.get_by_role("link", name=re.compile("Standard puzzle")).click()
    trainer = page.locator("#trainer")
    expect(trainer.get_by_role("heading", name="Find a verified best move")).to_be_visible()
    move(trainer, "f7", "e6")
    expect(trainer.locator("#trainer-feedback")).to_contain_text("misses the goal")
    trainer.get_by_role("button", name="Hint", exact=True).click()
    expect(trainer.locator("#trainer-feedback")).to_contain_text("Try the piece")
    move(trainer, "f7", "g7")
    expect(trainer.locator("#trainer-feedback")).to_contain_text("verified solution")
    trainer.get_by_role("button", name="Again", exact=True).click()
    expect(trainer.locator("#trainer-status")).to_have_text("Grade saved")
    assert sum("fsrs_event" in key for key in records(page)) == 1
    assert len(requests) == offline_requests

    reopen(page, context)
    expect(trainer.get_by_role("button", name="Undo latest grade")).to_be_enabled()
    offline_requests = len(requests)
    trainer.get_by_role("button", name="Undo latest grade").click()
    expect(trainer.locator("#trainer-status")).to_contain_text("Correction saved")
    assert sum("fsrs_event" in key for key in records(page)) == 2
    move(trainer, "f7", "f8")
    expect(trainer.locator("#trainer-feedback")).to_contain_text("verified solution")
    trainer.get_by_role("button", name="Good", exact=True).click()
    expect(trainer.locator("#trainer-status")).to_have_text("Grade saved")
    assert sum("fsrs_event" in key for key in records(page)) == 3
    expect(trainer.get_by_role("button", name="Undo latest grade")).to_be_enabled()
    for grade in ("Hard", "Easy"):
        trainer.get_by_role("button", name="Practice again").click()
        move(trainer, "f7", "f8")
        expect(trainer.locator("#trainer-feedback")).to_contain_text("verified solution")
        trainer.get_by_role("button", name=grade, exact=True).click()
        expect(trainer.locator("#trainer-status")).to_have_text("Grade saved")
    assert sum("fsrs_event" in key for key in records(page)) == 5
    assert not any("receipt" in key or "rating" in key for key in records(page))
    for width in (320, 360, 390, 768, 1024, 1440):
        page.set_viewport_size({"width": width, "height": 820})
        assert page.evaluate("document.documentElement.scrollWidth <= innerWidth"), width
    trainer.screenshot(path=output / "trainer-desktop.png")
    page.set_viewport_size({"width": 320, "height": 820})
    trainer.screenshot(path=output / "trainer-mobile.png")
    assert len(requests) == offline_requests

    navigate(page, "library", "#library")
    transfer.locator("summary").click()
    library.get_by_role("button", name="Prepare local backup").click()
    expect(transfer.locator("#library-transfer-status")).to_have_text("Backup generated")
    with page.expect_download() as backup:
        library.get_by_role("button", name="Download chessrust-backup.json").click()
    backup.value.save_as(output / "fixture-backup.json")
    assert len(requests) == offline_requests
    assert baseline_requests > 0
    return output / "fixture-backup.json"


def main():
    dist, output = (Path(value).resolve() for value in sys.argv[1:])
    output.mkdir(parents=True, exist_ok=True)
    with serve(dist) as origin, sync_playwright() as playwright:
        browser = playwright.chromium.launch()
        print(f"Chromium {browser.version}", flush=True)
        context = browser.new_context(viewport={"width": 320, "height": 820}, reduced_motion="reduce")
        requests, errors = [], []
        context.on("request", lambda request: requests.append(request.url))
        page = context.new_page()
        page.on("pageerror", lambda error: errors.append(str(error)))
        backup = workflow(page, context, origin, output, requests)
        assert not errors, errors
        with serve(dist) as restore_origin:
            restored_context = browser.new_context()
            restored_context.on("request", lambda request: requests.append(request.url))
            restored = restored_context.new_page()
            restored.goto(restore_origin)
            expect(restored.locator("#worker")).to_have_text("compat")
            restored_context.set_offline(True)
            offline_requests = len(requests)
            navigate(restored, "library", "#library")
            library = restored.locator("#library")
            library.locator("summary").click()
            library.get_by_label("Preview backup recovery").set_input_files(backup)
            expect(library.locator("#library-transfer-status")).to_contain_text("Preview ready")
            library.get_by_role("button", name="Confirm import").click()
            expect(library.locator("#library-transfer-status")).to_have_text("Import committed")
            expect(library.locator(".library-list a.library-row-main[href^='#review/']")).to_have_count(3)
            assert sum("fsrs_event" in key for key in records(restored)) == 5
            assert len(requests) == offline_requests
        assert all(
            url.startswith((origin, restore_origin))
            and (urlsplit(url).path == "/" or re.fullmatch(r"/[^/]+\.(css|js|wasm)", urlsplit(url).path))
            for url in requests
        ), requests
        print("20-A/B/C/D: review worker and checkpoint, tree round trip, equivalent mates, FSRS correction and recovery, offline with zero outbound requests.")


if __name__ == "__main__":
    main()
