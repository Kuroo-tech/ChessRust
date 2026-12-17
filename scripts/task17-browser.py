"""Real Chromium board interactions against the production Trunk build."""
import hashlib
from importlib import import_module
import json
from pathlib import Path
import statistics
import subprocess
import sys

from playwright.sync_api import expect, sync_playwright

serve = import_module("task12-browser").serve
ANALYSIS = "#analysis"
PRACTICE = "#practice-game"
REPLAY = "#simulated-replay"
START = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1"


def cell(page, square, area=ANALYSIS):
    return page.locator(f"{area} button[data-square={square}]")


def xy(locator):
    box = locator.bounding_box()
    assert box
    return box["x"] + box["width"] / 2, box["y"] + box["height"] / 2


def fen(page):
    return page.locator("#position").input_value()


def open_drawer(scope, selector):
    details = scope.locator(selector)
    expect(details.first).to_be_visible()
    if details.first.get_attribute("open") is None:
        details.first.locator(":scope > summary").click()


def setup(page, url):
    page.goto(url)
    expect(page.locator("#worker")).to_have_text("compat")
    if "#" not in url:
        page.evaluate("location.hash = 'analysis'")
    if page.locator("#analysis").count():
        open_drawer(page.locator("#analysis"), ".analysis-tools-details")
        open_drawer(page.locator("#analysis"), ".board-tools-drawer")
        page.locator("#analysis .board").scroll_into_view_if_needed()


def drag(page, start, end, button="left", release=True):
    page.mouse.move(*start)
    page.mouse.down(button=button)
    page.mouse.move(*end, steps=4)
    if release:
        page.mouse.up(button=button)


def expect_piece(page, square, piece, area=ANALYSIS):
    expect(cell(page, square, area).locator("[data-piece]")).to_have_attribute("data-piece", piece)


def gestures(page):
    board = page.locator("#analysis .board")
    page.locator("#position").fill(START)
    cell(page, "e2").click()
    expect(cell(page, "e2").locator("..")).to_have_attribute("aria-selected", "true")
    assert fen(page) == START
    cell(page, "e4").dblclick()
    expected = "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq e3 0 1"
    expect(page.locator("#position")).to_have_value(expected)
    expect_piece(page, "e4", "White Pawn")

    resets = page.locator("#position")
    resets.fill(START)
    start = xy(cell(page, "e2"))
    finish = xy(cell(page, "e4"))
    drag(page, start, finish, release=False)
    expect(board.locator(".drag-ghost")).to_have_count(1)
    assert fen(page) == START
    assert page.evaluate("""() => {
        const board = document.querySelector('#analysis .board');
        return board.hasPointerCapture(1);
    }""")
    page.mouse.up()
    expect(resets).to_have_value(expected)
    expect(board.locator(".drag-ghost")).to_have_count(0)

    for cancel in ("outside", "lostpointercapture", "blur", "pointercancel"):
        resets.fill(START)
        # Keep input coordinates grounded in the current scroll position.
        board.scroll_into_view_if_needed()
        start = xy(cell(page, "e2"))
        finish = xy(cell(page, "e4"))
        if cancel == "outside":
            drag(page, start, (4, finish[1]))
        else:
            drag(page, start, finish, release=False)
            if cancel == "lostpointercapture":
                board.evaluate("board => board.releasePointerCapture(1)")
                page.mouse.move(finish[0] + 1, finish[1])
            elif cancel == "blur":
                page.evaluate("window.dispatchEvent(new Event('blur'))")
            elif cancel == "pointercancel":
                board.dispatch_event("pointercancel", {"pointerId": 1, "pointerType": "mouse"})
            page.mouse.up()
        assert fen(page) == START, cancel
        expect(board.locator(".drag-ghost")).to_have_count(0)

    cell(page, "e2").focus()
    page.keyboard.press("Enter")
    page.keyboard.press("ArrowUp")
    page.keyboard.press("ArrowUp")
    page.keyboard.press("Space")
    expect(resets).to_have_value(expected)
    expect(cell(page, "e4")).to_be_focused()

    resets.fill("7k/P7/8/8/8/8/8/7K w - - 0 1")
    cell(page, "a7").click()
    cell(page, "a8").click()
    expect(page.get_by_role("button", name="Queen", exact=True)).to_be_focused()
    assert fen(page) == "7k/P7/8/8/8/8/8/7K w - - 0 1"
    page.get_by_role("button", name="Knight", exact=True).click()
    expect_piece(page, "a8", "White Knight")
    expect(cell(page, "a8")).to_be_focused()

    resets.fill("k7/8/8/3pP3/8/8/8/7K w - d6 0 2")
    cell(page, "e5").click()
    cell(page, "d6").click()
    expect(resets).to_have_value("k7/8/3P4/8/8/8/8/7K b - - 0 2")
    page.locator("#variant").select_option("chess960")
    for setup_fen, king, rook in (
        ("k7/8/8/8/8/8/8/6KR w H - 0 1", "g1", "h1"),
        ("k7/8/8/8/8/8/8/4KR2 w F - 0 1", "e1", "f1"),
        ("k7/8/8/8/8/8/8/5KR1 w G - 0 1", "f1", "g1"),
    ):
        resets.fill(setup_fen)
        cell(page, king).click()
        expect(cell(page, rook)).to_have_accessible_name("h1: White Rook, castle target" if rook == "h1"
            else f"{rook}: White Rook, castle target")
        cell(page, rook).click()
        expect(resets).to_have_value("k7/8/8/8/8/8/8/5RK1 b - - 1 1")
    page.locator("#variant").select_option("standard")
    print("17-A production mouse click/double-click, captured drag, outside/lost capture/blur/cancel, "
          "keyboard, promotion focus, en passant, and three Chess960 castles")


def annotations(page, session):
    page.locator("#position").fill(START)
    board = page.locator("#analysis .board")
    board.scroll_into_view_if_needed()
    cell(page, "a3").click(button="right")
    mark = board.locator("[data-mark-from=a3][data-mark-to=a3]")
    expect(mark).to_have_count(1)
    mark_x = mark.get_attribute("cx")
    page.locator("#analysis .flip-board").click()
    assert mark.get_attribute("cx") != mark_x
    session.send("Emulation.setPageScaleFactor", {"pageScaleFactor": 2})
    assert page.evaluate("visualViewport.scale") == 2
    expect(mark).to_have_count(1)
    session.send("Emulation.setPageScaleFactor", {"pageScaleFactor": 1})
    page.locator("#analysis .flip-board").click()
    expect(mark).to_have_attribute("cx", mark_x)
    board.scroll_into_view_if_needed()
    start, end = xy(cell(page, "e2")), xy(cell(page, "e4"))
    drag(page, start, end, "right")
    arrow = board.locator("[data-mark-from=e2][data-mark-to=e4]")
    expect(arrow).to_have_count(1)
    drag(page, start, end, "right")
    expect(arrow).to_have_count(0)
    page.keyboard.down("Alt")
    drag(page, start, end)
    page.keyboard.up("Alt")
    expect(arrow).to_have_count(1)
    tool = page.locator(ANALYSIS).get_by_role("combobox", name="Board tool")
    tool.select_option("arrow")
    page.locator(ANALYSIS).get_by_role("combobox", name="Mark color").select_option("Blue")
    cell(page, "e2").focus()
    page.keyboard.press("Enter")
    cell(page, "e4").focus()
    page.keyboard.press("Space")
    expect(arrow).to_have_count(2)
    assert fen(page) == START
    page.locator(ANALYSIS).get_by_role("button", name="Clear marks").click()
    expect(board.locator("[data-mark-from]")).to_have_count(0)
    tool.select_option("move")
    drag(page, xy(cell(page, "e2")), xy(cell(page, "e4")))
    expect_piece(page, "e4", "White Pawn")
    print("17-B production right mark/arrow, Alt draw, color control, keyboard draw, flip, zoom, toggle, clear")


def touch(browser, url):
    context = browser.new_context(viewport={"width": 390, "height": 800}, is_mobile=True, has_touch=True)
    page = context.new_page()
    setup(page, url)
    cell(page, "e2").tap()
    cell(page, "e4").tap()
    expect_piece(page, "e4", "White Pawn")
    page.locator("#position").fill(START)
    session = context.new_cdp_session(page)
    board = page.locator("#analysis .board")

    def slide():
        board.scroll_into_view_if_needed()
        x, y = xy(cell(page, "e2"))
        to_x, to_y = xy(cell(page, "e4"))
        session.send("Input.dispatchTouchEvent", {"type": "touchStart", "touchPoints": [{"x": x, "y": y}]})
        session.send("Input.dispatchTouchEvent", {"type": "touchMove", "touchPoints": [{"x": to_x, "y": to_y}]})
        session.send("Input.dispatchTouchEvent", {"type": "touchEnd", "touchPoints": []})

    slide()
    expect_piece(page, "e4", "White Pawn")
    page.locator("#position").fill(START)
    open_drawer(page.locator("#analysis"), ".board-tools-drawer")
    page.locator(ANALYSIS).get_by_role("combobox", name="Board tool").select_option("arrow")
    slide()
    expect(board.locator("[data-mark-from=e2][data-mark-to=e4]")).to_have_count(1)
    assert fen(page) == START
    page.locator(ANALYSIS).get_by_role("combobox", name="Board tool").select_option("square")
    cell(page, "d3").tap()
    expect(board.locator("[data-mark-from=d3][data-mark-to=d3]")).to_have_count(1)
    context.close()
    print("17-A/B real Chromium touch taps and CDP touch drag, distinct Draw arrow and Mark square modes")


def premove(page):
    page.evaluate("location.hash = 'play'")
    play = page.locator("#play-workspace")
    play.get_by_role("button", name="Blitz", exact=True).click()
    play.locator('.bot-card[aria-label="Porcelain Reef"]').click()
    page.locator("#challenge-bot").click()
    expect(page.locator(PRACTICE)).to_be_visible(timeout=15000)
    open_drawer(page.locator(PRACTICE), ".board-tools-drawer")
    open_drawer(page.locator(PRACTICE), "details.game-advanced")
    expect(page.locator("#practice-move")).to_be_visible()
    scope = page.locator(PRACTICE)
    scope.get_by_role("checkbox", name="Enable premove").check()
    scope.locator(".board").scroll_into_view_if_needed()
    spots = {s: xy(cell(page, s, PRACTICE)) for s in ("e2", "e4", "g1", "f3")}
    for square in spots:
        page.mouse.click(*spots[square])
    expect(scope.locator(".moves li").nth(2)).to_have_text("Nf3")
    expect_piece(page, "f3", "White Knight", PRACTICE)
    expect(scope.locator(".moves li", has_text="Nf3")).to_have_count(1)
    expect(scope.locator(".premove-target")).to_have_count(0)
    expect(page.locator("#practice-move")).to_be_visible()
    scope.locator(".board").scroll_into_view_if_needed()
    for square in ("b1", "c3", "a2", "a3"):
        page.mouse.click(*xy(cell(page, square, PRACTICE)))
    expect(scope.locator(".premove-target[data-square=a3]")).to_have_count(1)
    page.keyboard.press("Escape")
    expect(scope.locator(".premove-target")).to_have_count(0)
    expect(page.locator("#practice-move")).to_be_visible()
    expect_piece(page, "a2", "White Pawn", PRACTICE)
    expect(scope.locator(".moves li")).to_have_count(6)
    assert scope.get_by_role("button", name="Save study annotations").count() == 0
    if page.locator("#local-save-status").count():
        page.locator("#resign-practice").click()
        page.locator("#confirm-end-game").click()
        expect(page.locator("#local-save-status")).to_have_text("Saved on this device")
    else:
        page.locator("#cancel-opponent").click()
    print("17-C production timed AI practice queued a mouse move, then played it once after the worker reply")


def saved_study(context, page):
    page.evaluate("location.hash = 'profile'")
    page.locator("#toggle-history").click()
    page.locator("#simulated-games a").first.click()
    scope = page.locator(REPLAY)
    expect(scope).to_be_visible()
    open_drawer(scope, ".board-tools-drawer")
    root_url = page.url
    start_square = cell(page, "a3", REPLAY)
    start_square.click(button="right")
    expect(scope.locator("[data-mark-from=a3]")).to_have_count(1)
    page.reload()
    expect(scope).to_be_visible()
    open_drawer(scope, ".board-tools-drawer")
    expect(scope.locator("[data-mark-from=a3]")).to_have_count(0)
    start_square.click(button="right")
    requests = []
    check = lambda request: requests.append(request.url)
    page.on("request", check)
    context.set_offline(True)
    scope.get_by_role("button", name="Save study annotations").click()
    expect(scope.get_by_text("Study annotations saved", exact=True)).to_be_visible()
    scope.get_by_role("link", name="Next move").click()
    expect(scope.locator("[data-mark-from=a3]")).to_have_count(0)
    scope.get_by_role("link", name="Previous move").click()
    expect(scope.locator("[data-mark-from=a3]")).to_have_count(1)
    assert requests == [], requests
    page.remove_listener("request", check)
    context.set_offline(False)
    setup(page, root_url)
    expect(scope).to_be_visible()
    open_drawer(scope, ".board-tools-drawer")
    expect(scope.locator("[data-mark-from=a3]")).to_have_count(1)
    scope.get_by_role("button", name="Clear marks").click()
    scope.get_by_role("button", name="Save study annotations").click()
    expect(scope.get_by_text("Study annotations saved", exact=True)).to_be_visible()
    page.reload()
    expect(scope.get_by_text("Loading study annotations", exact=True)).to_have_count(0)
    expect(scope.locator("[data-mark-from=a3]")).to_have_count(0)
    print("17-B/D explicit study save, canonical squares bound to the replay node, offline IndexedDB, "
          "reload, clear and resave; transient marks disappeared on reload")


def parity(browser, directory, native):
    expected = subprocess.check_output([native], text=True)
    with serve(directory) as url:
        page = browser.new_page()
        page.goto(url)
        actual = page.evaluate("""async url => {
            const module = await import(url + '/task17_trace.js');
            await module.default();
            return module.reducer_trace();
        }""", url)
        page.close()
    assert expected == actual + "\n", (expected, actual)
    print("17-C/D native and Chromium WASM trace SHA-256", hashlib.sha256(expected.encode()).hexdigest())
    print(actual)


def metrics(browser, url):
    context = browser.new_context(viewport={"width": 1440, "height": 900})
    page = context.new_page()
    setup(page, url)
    session = context.new_cdp_session(page)
    session.send("Performance.enable", {"timeDomain": "threadTicks"})
    query = lambda: {value["name"]: value["value"] for value in session.send("Performance.getMetrics")["metrics"]}
    measurements = {"keyboard_double_raf_ms": [], "keyboard_renderer_cpu_ms": [], "js_heap_bytes": []}
    cell(page, "e2").focus()
    for _ in range(30):
        page.evaluate("""() => {
            window.nextInput = new Promise(resolve => {
                addEventListener('keydown', () => {
                    const start = performance.now();
                    requestAnimationFrame(() => requestAnimationFrame(() => resolve(performance.now() - start)));
                }, {capture: true, once: true});
            });
        }""")
        before = query()
        page.keyboard.press("Space")
        measurements["keyboard_double_raf_ms"].append(page.evaluate("window.nextInput"))
        after = query()
        measurements["keyboard_renderer_cpu_ms"].append((after["TaskDuration"] - before["TaskDuration"]) * 1000)
        measurements["js_heap_bytes"].append(after["JSHeapUsedSize"])
        page.keyboard.press("Escape")
    context.close()
    return {name: {"samples": len(samples), "p50": round(statistics.median(samples), 2),
                   "p95": round(sorted(samples)[28], 2)}
            for name, samples in measurements.items()}


def main(dist, baseline, bindings, native):
    with sync_playwright() as playwright, serve(dist) as url:
        browser = playwright.chromium.launch(executable_path="/usr/bin/chromium")
        print(f"Chromium {browser.version}")
        context = browser.new_context(viewport={"width": 1440, "height": 900})
        page = context.new_page()
        errors = []
        external = []
        context.on("request", lambda request: external.append(request.url)
                   if not request.url.startswith(url + "/") else None)
        page.on("pageerror", lambda error: errors.append(str(error)))
        setup(page, url)
        gestures(page)
        annotations(page, context.new_cdp_session(page))
        touch(browser, url)
        premove(page)
        saved_study(context, page)
        assert not errors and not external, (errors, external)
        context.close()
        parity(browser, bindings, native)
        with serve(baseline) as baseline_url:
            print("METRICS " + json.dumps({"task16": metrics(browser, baseline_url), "task17": metrics(browser, url)}))
        browser.close()


if __name__ == "__main__":
    main(Path(sys.argv[1]), Path(sys.argv[2]), Path(sys.argv[3]), sys.argv[4])
