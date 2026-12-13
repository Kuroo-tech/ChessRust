"""Check keyboard tree navigation, a Chess960 branch and annotated PGN reimport."""
from importlib import import_module
from pathlib import Path
import sys
from playwright.sync_api import expect, sync_playwright

ui = import_module("task21-browser")
out = Path(sys.argv[2])
out.mkdir(parents=True, exist_ok=True)
with sync_playwright() as runner, ui.serve(Path(sys.argv[1]).resolve()) as origin:
    browser = runner.chromium.launch()
    context = browser.new_context(reduced_motion="reduce", viewport={"width": 320, "height": 820})
    page = context.new_page()
    page.goto(origin)
    expect(page.locator("#worker")).to_have_text("compat")
    requests, errors = [], []
    page.on("request", lambda req: requests.append(req.url))
    page.on("pageerror", lambda e: errors.append(str(e)))
    context.set_offline(True)
    study = page.locator("#study")
    board = study.locator("#study-tree")

    def create(title, pgn):
        ui.navigate(page, "study", "#new-study-title")
        study.get_by_label("Title", exact=True).fill(title)
        study.get_by_label("Single-game PGN").fill(pgn)
        study.get_by_role("button", name="Create study").press("Enter")
        expect(study.locator("#study-status")).to_have_text("Study ready")

    def jump(label):
        board.get_by_role("button", name=label, exact=True).press("Enter")
        expect(board.get_by_role("heading", name="Variation tree")).to_be_focused()

    create("Chess960 opening", ui.CHESS960)
    jump("e4")
    ui.move(board, "c7", "c5")
    expect(board.locator("#study-node")).to_have_text("c5")
    ui.move(board, "g1", "f3")
    expect(board.locator("#study-node")).to_have_text("Nf3")
    jump("e4")
    expect(board.locator("#study-node")).to_have_text("e4")
    summary = board.locator(".continuations summary")
    summary.press("Enter")
    expect(board.locator(".study-children")).to_be_hidden()
    summary.press("Enter")
    expect(board.locator(".study-children")).to_be_visible()
    for width in (320, 1440):
        page.set_viewport_size({"width": width, "height": 820})
        board.locator(".continuations").scroll_into_view_if_needed()
        assert page.evaluate("document.documentElement.scrollWidth <= innerWidth")
        page.screenshot(path=out/f"path-{width}.png")
    jump("c5")
    jump("Nf3")
    with page.expect_download() as annotated:
        board.get_by_role("button", name="Export annotated PGN").click()
    with page.expect_download() as original:
        study.get_by_role("button", name="Export original PGN").click()
    assert Path(original.value.path()).read_text().strip() == ui.CHESS960.strip()
    pgn = Path(annotated.value.path()).read_text(encoding="utf8")
    assert "c5" in pgn and "Nf3" in pgn
    create("Reopened", pgn)
    for move in ("e4", "c5", "Nf3"):
        jump(move)
    expect(board.locator("#study-node")).to_have_text("Nf3")
    assert not errors and not requests, (errors, requests)
    print("Chess960 legal branch, ancestor focus, collapse, original preserved, annotated reimport, no egress")
    browser.close()
