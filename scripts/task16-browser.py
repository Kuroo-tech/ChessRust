"""Production Chromium viewport/interaction matrix and separately compiled move fixtures."""
from contextlib import contextmanager
import base64
import json
from pathlib import Path
import shutil
import statistics
import sys
from tempfile import TemporaryDirectory

from playwright.sync_api import expect, sync_playwright
from importlib import import_module

serve = import_module("task12-browser").serve
CHROMIUM = "/usr/bin/chromium"
GAME = "#practice-game"
BOARD = f"{GAME} [role=grid]"
WIDTHS = [320, 360, 390, 768, 1024, 1440]
HEALTH = """() => {
    const page = document.documentElement;
    const grid = document.querySelector('#practice-game .board');
    const r = grid.getBoundingClientRect();
    const box = [...grid.querySelectorAll('.square')].map(square => square.getBoundingClientRect());
    const geometry = box.every((s, i) => Math.abs(s.width - s.height) < 1
        && Math.abs(s.x - r.x - i % 8 * r.width / 8) < 1
        && Math.abs(s.y - r.y - Math.floor(i / 8) * r.height / 8) < 1);
    const controls = [...document.querySelectorAll('button, select, input:not([type=checkbox]), summary, nav a')]
       .filter(el => el.getClientRects().length && !el.closest('.board'));
    return {
        width: innerWidth, scroll: page.scrollWidth, board: [r.width, r.height],
        geometry, sizing: controls.filter(el => {
            const b = el.getBoundingClientRect();
            return b.width < 43.9 || b.height < 43.9;
        }).map(el => el.id || el.textContent),
        clipped: [...document.querySelectorAll('.clock, .identity-name, .side-panel, .player-strip')]
          .filter(el => el.scrollWidth > el.clientWidth + 1).map(el => el.textContent)
    };
}"""


def new_game(page, url):
    page.goto(url)
    expect(page.locator("#worker")).to_have_text("compat")
    page.evaluate("location.hash = 'play'")
    play = page.locator("#play-workspace")
    expect(play).to_be_visible()
    blitz = "Chớp" if page.evaluate("navigator.language.toLowerCase().startsWith('vi')") else "Blitz"
    play.get_by_role("button", name=blitz, exact=True).click()
    play.get_by_role("button", name="Porcelain Reef").click()
    play.locator("#challenge-bot").click()
    expect(page.locator(GAME)).to_be_visible(timeout=15000)
    expect(page.locator(f"{GAME} .player-strip")).to_have_count(2)


def screenshot(page, path):
    page.screenshot(path=path, full_page=False, animations="disabled")


def snapshot(page, board=BOARD):
    return page.locator(f"{board} [data-piece]").evaluate_all("""tiles => Object.fromEntries(
        tiles.map(tile => [tile.closest('button').dataset.square, tile.dataset.piece]))""")


def check_layout(page, label):
    state = page.evaluate(HEALTH)
    assert state["width"] == state["scroll"], (label, state)
    assert state["geometry"] and abs(state["board"][0] - state["board"][1]) < 1, (label, state)
    assert not state["sizing"] and not state["clipped"], (label, state)
    print(label, json.dumps(state))


def contrast(page):
    result = page.evaluate("""() => {
      const style = getComputedStyle(document.querySelector('.app'));
      const luminance = hex => {
        hex = hex.trim();
        if (hex.length === 4) hex = "#" + [...hex.slice(1)].map(c => c + c).join("");
        const channel = x => x <= .04045 ? x / 12.92 : ((x + .055) / 1.055) ** 2.4;
        const [r,g,b] = hex.trim().match(/[0-9a-f]{2}/gi).map(n => channel(parseInt(n, 16) / 255));
        return .2126*r + .7152*g + .0722*b;
      };
      const pairs = [
        ['text','canvas',4.5], ['text','surface',4.5], ['muted','surface',4.5],
        ['accent','accent-text',4.5], ['accent','surface',4.5], ['text','clock',4.5],
        ['focus','surface',3], ['focus','canvas',3], ['border','surface',3],
        ...['board-light','board-dark'].flatMap(square => [
          ['board-ink',square,4.5], ['board-mark',square,3], ['board-check',square,3]
        ])
      ];
      return pairs.map(([a,b,min]) => {
        const [x,y] = [a,b].map(v => luminance(style.getPropertyValue('--' + v))).sort((a,b) => b-a);
        return {a,b,min,value:(x+.05)/(y+.05)};
      });
    }""")
    assert all(r["value"] >= r["min"] for r in result), result
    return round(min(r["value"] for r in result if r["min"] == 4.5), 2), round(
        min(r["value"] for r in result if r["min"] == 3), 2)


def settings(page):
    page.locator("a[href='#settings']:visible").first.click()
    expect(page.locator("#settings")).to_have_attribute("open", "")


def menu(page, name, value):
    page.locator("#settings").get_by_role("combobox", name=name, exact=True).select_option(label=value.title())


def layout_matrix(browser, url, output):
    context = browser.new_context(viewport={"width": 1440, "height": 1000}, color_scheme="light")
    page = context.new_page()
    errors, external, requests = [], [], []
    page.on("pageerror", lambda err: errors.append(str(err)))
    page.on("request", lambda req: requests.append(req.url))
    page.on("request", lambda req: external.append(req.url) if not req.url.startswith(url + "/") else None)
    new_game(page, url)
    initial = snapshot(page)
    assert len(initial) == 32 and initial["a1"] == "White Rook"
    board = page.locator(BOARD)
    expect(board.get_by_role("row")).to_have_count(8)
    expect(board.get_by_role("gridcell")).to_have_count(64)
    assert board.locator(".square:has([data-square=a1])").evaluate("(e) => e.classList.contains('dark-square')")
    game_id = page.locator(GAME).get_attribute("data-game-id")
    page.evaluate("scrollTo(0, 0)")
    screenshot(page, output / "shell-desktop.png")
    settings(page)
    for theme, palette, set_name in [("light", "sage", "classic"), ("dark", "clay", "geometric")]:
        menu(page, "Theme", theme)
        menu(page, "Board palette", palette)
        menu(page, "Piece set", set_name)
        print(f"{theme}/{palette} minimum text / nontext contrast", contrast(page))
        page.evaluate("location.hash = 'game'")
        expect(page.locator(GAME)).to_be_visible()
        for width in WIDTHS:
            height = 900 if width < 720 else 1000
            page.set_viewport_size({"width": width, "height": height})
            page.locator("#practice-game").evaluate("(el) => el.scrollIntoView({block:'start'})")
            check_layout(page, f"{width}x{height} {theme}")
            screenshot(page, output / f"{width}-{theme}.png")
        page.set_viewport_size({"width": 667, "height": 375})
        page.locator(GAME).evaluate("(el) => el.scrollIntoView({block:'start'})")
        check_layout(page, f"667x375 short landscape {theme}")
        for element in page.locator(f"{GAME} .clock, {GAME} .material-score").all():
            box = element.bounding_box()
            assert box and box["y"] >= 0 and box["y"] + box["height"] <= 375, box
        screenshot(page, output / f"landscape-{theme}.png")
        settings(page)
    page.evaluate("location.hash = 'game'")
    expect(page.locator(GAME)).to_be_visible()

    page.set_viewport_size({"width": 390, "height": 844})
    page.locator(GAME).evaluate("(el) => el.scrollIntoView({block:'start'})")
    cell = lambda square: board.locator(f"[data-square={square}]")
    cell("e2").focus()
    page.keyboard.press("ArrowUp")
    expect(cell("e3")).to_be_focused()
    page.keyboard.press("ArrowDown")
    page.keyboard.press("Space")
    expect(board.locator("[aria-selected=true]")).to_have_count(1)
    expect(cell("e4")).to_have_accessible_name("e4: empty, legal target")
    assert board.locator("[tabindex='0']").count() == 1
    assert cell("e2").evaluate("(e) => e.matches(':focus-visible')")
    cdp = context.new_cdp_session(page)
    ax = cdp.send("Accessibility.getFullAXTree")["nodes"]
    assert any(node.get("role", {}).get("value") == "grid"
               and node.get("name", {}).get("value") == "Chessboard" for node in ax)
    screenshot(page, output / "keyboard.png")
    page.keyboard.press("f")
    expect(board.locator("[data-slot='0']")).to_have_attribute("data-square", "h1")
    expect(cell("e2")).to_be_focused()
    expect(cell("e4")).to_have_accessible_name("e4: empty, legal target")
    assert snapshot(page) == initial
    expect(page.locator(f"{GAME} .player-strip").first).to_have_attribute("data-color", "White")
    expect(page.locator(f"{GAME} .player-strip").last).to_have_attribute("data-color", "Black")
    page.keyboard.press("Escape")
    expect(board.locator("[aria-selected=true]")).to_have_count(0)

    # Finish live game checks including offline flip, then test editable FEN in Analysis and persistent settings.
    origin_requests = len(requests)
    context.set_offline(True)
    page.locator(GAME).get_by_role("button", name="Flip board").click()
    expect(board.locator("[data-slot='0']")).to_have_attribute("data-square", "a8")
    expect(page.locator(GAME)).to_have_attribute("data-game-id", game_id)
    assert snapshot(page) == initial
    assert len(requests) == origin_requests
    context.set_offline(False)

    page.evaluate("location.hash = 'analysis'")
    page.get_by_role("button", name="Return to active game").click()
    expect(page.locator(GAME)).to_have_attribute("data-game-id", game_id)
    page.locator("#resign-practice").click()
    page.locator("#confirm-end-game").click()
    page.evaluate("location.hash = 'analysis'")
    expect(page.locator("#analysis")).to_be_visible()
    page.locator("#position").focus()
    page.keyboard.press("End")
    page.keyboard.press("f")
    expect(page.locator("#analysis [role=grid] [data-slot='0']")).to_have_attribute("data-square", "a8")
    page.locator("#position").fill("k7/8/8/8/8/8/r7/K7 w - - 0 1")
    expect(page.locator("#analysis [data-square=a1]")).to_have_accessible_name("a1: White King, in check")
    expect(page.locator("#analysis .in-check")).to_have_count(1)
    page.locator("#position").fill("invalid")
    expect(page.get_by_text("Enter a valid FEN for this variant.")).to_be_visible()
    settings(page)
    page.get_by_label("Coordinates", exact=True).uncheck()
    expect(page.locator("#settings [role=status]")).to_have_text("")
    page.reload()
    expect(page.locator(".app")).to_have_attribute("data-theme", "dark")
    expect(page.locator(".app")).to_have_attribute("data-palette", "clay")
    page.evaluate("location.hash = 'analysis'")
    expect(page.locator("#analysis .rank").first).to_have_text("")
    settings(page)
    expect(page.get_by_role("combobox", name="Piece set")).to_have_value("Geometric")
    menu(page, "Theme", "system")
    page.emulate_media(color_scheme="dark")
    assert page.locator(".app").evaluate("(e) => getComputedStyle(e).colorScheme") == "dark"
    page.emulate_media(color_scheme="light")
    assert page.locator(".app").evaluate("(e) => getComputedStyle(e).colorScheme") == "light"
    assert not external and not errors, (external, errors)
    print("Roving focus/AX tree, live selection, canonical flip, editable FEN, persistent preferences, system theme and zero offline requests")
    context.close()


def touch_and_pen(browser, url, output, interactive_input):
    context = browser.new_context(viewport={"width": 360, "height": 780}, has_touch=True, is_mobile=True,
                                  reduced_motion="reduce")
    page = context.new_page()
    new_game(page, url)
    board = page.locator(BOARD)
    board.locator("[data-square=e2]").tap()
    expect(board.locator(".target.quiet")).to_have_count(2)
    target = board.locator("[data-square=e4]")
    box = target.bounding_box()
    cdp = context.new_cdp_session(page)
    values = dict(x=box["x"] + box["width"] / 2, y=box["y"] + box["height"] / 2,
                  button="left", clickCount=1, pointerType="pen")
    cdp.send("Input.dispatchMouseEvent", dict(type="mousePressed", **values))
    cdp.send("Input.dispatchMouseEvent", dict(type="mouseReleased", **values))
    if interactive_input:
        expect(target.locator("..")).to_have_attribute("aria-selected", "false")
        expect(page.locator(f"{GAME} .moves li").first).to_have_text("e4")
        assert "e2" not in snapshot(page)
    else:
        expect(target.locator("..")).to_have_attribute("aria-selected", "true")
        assert snapshot(page)["e2"] == "White Pawn"
        page.locator(f"{GAME} .game-advanced summary").click()
        page.locator("#practice-move").select_option("e2e4")
    expect(board.locator("[data-square=e4] [data-piece]")).to_have_attribute("data-piece", "White Pawn")
    expect(board.locator(".travel").first).to_have_css("animation-duration", "0s")
    page.locator(GAME).evaluate("(el) => el.scrollIntoView({block:'start'})")
    screenshot(page, output / "touch-pen-reduced-motion.png")
    context.close()


def zoom(playwright, url, output):
    for locale, label in (("en-US", "Flip board"), ("vi-VN", "Lật bàn cờ")):
        destination = output / locale
        destination.mkdir(exist_ok=True)
        zoom_locale(playwright, url, destination, locale, label)


def zoom_locale(playwright, url, output, locale, label):
    with TemporaryDirectory(prefix="chessrust-task16-zoom-") as temp:
        path = Path(temp)
        extension = path / "extension"
        extension.mkdir()
        (extension / "manifest.json").write_text(json.dumps({
            "manifest_version": 3, "name": "Chromium zoom fixture", "version": "1.0",
            "permissions": ["tabs"], "background": {"service_worker": "worker.js"},
        }))
        (extension / "worker.js").write_text("chrome.runtime.onInstalled.addListener(() => {});")
        context = playwright.chromium.launch_persistent_context(
            str(path / "profile"), locale=locale, executable_path=CHROMIUM, viewport={"width": 1280, "height": 1000},
            ignore_default_args=["--disable-extensions"],
            args=[f"--disable-extensions-except={extension}", f"--load-extension={extension}"])
        try:
            page = context.pages[0]
            new_game(page, url)
            worker = (context.service_workers[0] if context.service_workers
                      else context.wait_for_event("serviceworker", timeout=5000))
            actual = worker.evaluate("""async url => {
                const tab = (await chrome.tabs.query({})).find(tab => tab.url.startsWith(url));
                await chrome.tabs.setZoom(tab.id, 2);
                return await chrome.tabs.getZoom(tab.id);
            }""", url)
            assert actual == 2
            page.wait_for_function("innerWidth === 640 && devicePixelRatio === 2")
            page.locator(GAME).evaluate("(el) => el.scrollIntoView({block:'start'})")
            check_layout(page, "200% Chromium tab zoom")
            screenshot(page, output / "zoom-200.png")
            panel = page.locator(f"{GAME} .side-panel")
            panel.evaluate("""el => new Promise(resolve => {
                el.scrollIntoView({block:'start'});
                requestAnimationFrame(() => requestAnimationFrame(resolve));
            })""")
            expect(panel.get_by_role("button", name=label, exact=True)).to_be_in_viewport()
            cdp = context.new_cdp_session(page)
            png = cdp.send("Page.captureScreenshot", {"format": "png", "captureBeyondViewport": False})
            (output / "zoom-200-controls.png").write_bytes(base64.b64decode(png["data"]))
        finally:
            context.close()


@contextmanager
def transition_server(fixture):
    (fixture / "index.html").write_text("""<!doctype html><meta charset="utf-8">
    <meta name="viewport" content="width=device-width,initial-scale=1">
    <link rel="stylesheet" href="board.css">
    <script type="module">import init from './task16_transitions.js'; await init();</script>""")
    shutil.copyfile("assets/opponents.css", fixture / "board.css")
    with serve(fixture) as origin:
        yield origin


def transitions(browser, url, output):
    page = browser.new_page(viewport={"width": 800, "height": 780})
    errors = []
    page.on("pageerror", lambda err: errors.append(str(err)))
    page.goto(url)
    board = page.locator("[role=grid]")
    cell = lambda square: board.locator(f"[data-square={square}]")
    for i, (name, travelers, expected) in enumerate([
        ("standard castle", {"f1", "g1"}, {"f1":"White Rook","g1":"White King"}),
        ("stationary king", {"f1"}, {"f1":"White Rook","g1":"White King"}),
        ("stationary rook", {"g1"}, {"f1":"White Rook","g1":"White King"}),
        ("king/rook swap", {"f1","g1"}, {"f1":"White Rook","g1":"White King"}),
        ("en passant", {"d6"}, {"d6":"White Pawn"}),
        ("capture underpromotion", {"b8"}, {"b8":"White Knight"}),
    ]):
        page.locator("#fixture").select_option(str(i))
        expect(board.locator(".travel")).to_have_count(0)
        if i == 5:
            cell("a7").click()
            expect(cell("b8")).to_have_accessible_name("b8: Black Rook, legal capture")
        before = snapshot(page, ".board")
        page.evaluate("""() => {
          window.travelStarts = [];
          window.recordTravel ??= event => {
            if (event.animationName !== 'travel') return;
            const tile = event.target;
            const style = getComputedStyle(tile);
            window.travelStarts.push([tile.closest('button').dataset.square, tile.getAnimations().length,
              style.getPropertyValue('--move-x'), style.getPropertyValue('--move-y')]);
          };
          document.querySelector('.board').addEventListener('animationstart', window.recordTravel);
        }""")
        page.locator("#advance").click()
        page.wait_for_function("count => window.travelStarts.length >= count", arg=len(travelers))
        result = page.evaluate("window.travelStarts")
        assert set(x[0] for x in result) == travelers and all(x[1] > 0 for x in result), (name, result)
        assert all(x[2] and x[3] and (x[2] != "0%" or x[3] != "0%") for x in result), result
        after = snapshot(page, ".board")
        assert before != after and all(after[k] == v for k,v in expected.items()), (name, after)
        if i == 4:
            expect(cell("d5").locator(".victim")).to_have_count(1)
            assert "d5" not in after
        if i == 5:
            expect(cell("b8").locator(".victim")).to_have_count(1)
            expect(cell("b8").locator(".before-promotion")).to_have_count(1)
            page.get_by_role("button", name="Flip board").click()
            expect(board).to_have_class("board motion-off")
            assert snapshot(page, ".board") == after
            screenshot(page, output / "promotion-flipped.png")
        print(name, result, after)
    # Re-arm after a flip or resize. The in-flight presentation drops on resize.
    page.locator("#fixture").select_option("3")
    page.locator("#advance").click()
    expect(board.locator(".travel")).to_have_count(2)
    page.set_viewport_size({"width": 710, "height": 600})
    expect(board).to_have_class("board motion-off")
    assert not errors, errors
    page.close()


def metrics(browser, url):
    context = browser.new_context(viewport={"width": 1440, "height": 900})
    page = context.new_page()
    cdp = context.new_cdp_session(page)
    cdp.send("Performance.enable", {"timeDomain": "threadTicks"})
    page.add_init_script("""new MutationObserver((_, obs) => {
        if (document.querySelectorAll('#analysis .piece').length === 32) {
           requestAnimationFrame(() => requestAnimationFrame(() => window.boardPaintProxy = performance.now()));
           obs.disconnect();
        }
    }).observe(document, {childList:true, subtree:true})""")
    def read_metrics():
        return {row["name"]: row["value"] for row in cdp.send("Performance.getMetrics")["metrics"]}
    startups, cpu, heap, input_paint = [], [], [], []
    last_origin = None
    for _ in range(30):
        # Navigating to the same fragment can reuse the previous document and paint.
        if last_origin is None:
            page.goto(url)
        else:
            page.reload()
        page.wait_for_function("window.boardPaintProxy !== undefined")
        origin = page.evaluate("performance.timeOrigin")
        assert origin != last_origin
        last_origin = origin
        startups.append(page.evaluate("window.boardPaintProxy"))
        current = read_metrics()
        heap.append(current["JSHeapUsedSize"])

    page.locator("#analysis [data-square=e2]").focus()
    page.evaluate("""() => {
       window.inputPaintProxy = [];
       window.frameIntervals = [];
       window.longTasks = [];
       const tasks = new PerformanceObserver(list => window.longTasks.push(...list.getEntries().map(entry => entry.duration)));
       tasks.observe({type:'longtask', buffered:false});
       let previous;
       const frame = now => {
           if (previous !== undefined) window.frameIntervals.push(now - previous);
           previous = now;
           requestAnimationFrame(frame);
       };
       requestAnimationFrame(frame);
       document.querySelector('#analysis .board').addEventListener('keydown', event => {
           if (event.code !== 'Space') return;
           const start = performance.now();
           requestAnimationFrame(() => requestAnimationFrame(() => window.inputPaintProxy.push(performance.now()-start)));
       });
    }""")
    for count in range(1, 31):
        before = read_metrics()["TaskDuration"]
        page.keyboard.press("Space")
        page.wait_for_function("n => window.inputPaintProxy.length >= n", arg=count)
        cpu.append((read_metrics()["TaskDuration"] - before) * 1000)
    assert min(cpu) >= 0, cpu
    input_paint, intervals, long_tasks = page.evaluate("[window.inputPaintProxy, window.frameIntervals, window.longTasks]")
    print("PERFORMANCE_RAW " + json.dumps(dict(startup_ms=startups, keyboard_paint_ms=input_paint,
        keyboard_cpu_ms=cpu, heap_bytes=heap, frame_ms=intervals, long_tasks_ms=long_tasks)))
    print("FRAME_BASELINE " + json.dumps({"frames_over_25_ms": sum(ms > 25 for ms in intervals),
          "intervals": len(intervals), "input_window_long_tasks": len(long_tasks)}))
    def quantiles(x):
        return {"samples": len(x), "p50": round(statistics.median(x), 2),
                "p95": round(sorted(x)[(95 * len(x) + 99) // 100 - 1], 2)}
    print("PERFORMANCE " + json.dumps({
        "board_ready_double_raf_ms": quantiles(startups),
        "keyboard_renderer_task_cpu_ms": quantiles(cpu), "js_heap_bytes": quantiles(heap),
        "keyboard_to_double_raf_ms": quantiles(input_paint), "frame_interval_ms": quantiles(intervals),
    }))
    context.close()


if __name__ == "__main__":
    dist, fixture, output = map(Path, sys.argv[1:4])
    assert sys.argv[4:] in ([], ["--interactive-input"])
    output.mkdir(parents=True, exist_ok=True)
    with serve(dist) as url, transition_server(fixture) as fixtures, sync_playwright() as playwright:
        browser = playwright.chromium.launch(executable_path=CHROMIUM)
        print("Chromium", browser.version)
        layout_matrix(browser, url, output)
        touch_and_pen(browser, url, output, interactive_input="--interactive-input" in sys.argv)
        transitions(browser, fixtures, output)
        metrics(browser, url + "#analysis")
        browser.close()
        zoom(playwright, url, output)
