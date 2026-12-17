"""Comprehensive PT-06B & PT-05/06 qualification suite:
- 15 responsive viewports x routes (Dark + Light, en-US + vi-VN, reduced motion, 2x DPR)
- Keyboard-only navigation & dialog Escape/focus restoration
- Realistic 36-ply (18-move) tactical Game Review workflow (summary, eval graph sync, PV, retry)
- Multi-move midgame with captures & clocks
- Analysis branching + live engine search + screenshots
"""
from importlib import import_module
from pathlib import Path
import json
import re
import sys

from playwright.sync_api import expect, sync_playwright

serve = import_module("task16-browser").serve
dist = sys.argv[1]
out = Path(sys.argv[2])
shots = out / "screenshots"
logs = out / "logs"
shots.mkdir(parents=True, exist_ok=True)
logs.mkdir(parents=True, exist_ok=True)

VIEWPORTS = [
    (320, 640),
    (360, 740),
    (360, 780),
    (390, 844),
    (430, 932),
    (768, 1024),
    (1024, 768),
    (1280, 720),
    (1280, 800),
    (1366, 768),
    (1440, 900),
    (1920, 1080),
    (2560, 1440),
    (640, 320),
    (844, 390),
]

ROUTES = [
    ("home", "#home-workspace"),
    ("play", "#play-workspace"),
    ("play/local", "#local-play-workspace"),
    ("train/mate", "#trainer"),
    ("study", "#study"),
    ("explorer", "#explorer"),
    ("analysis", "#analysis"),
    ("games", "#library"),
    ("profile", "#profile-workspace"),
    ("settings", "#settings-workspace"),
]

# Original 36-ply (18-move) tactical game fixture with multiple captures & an intentional queen/piece blunder swing on move 13.
REALISTIC_36_PLY_PGN = b"""[Event "ChessRust Qualification Fixture 36-ply"]
[White "Player White"]
[Black "Player Black"]
[Result "1-0"]

1. e4 e5 2. Nf3 Nc6 3. Bc4 Bc5 4. c3 Nf6 5. d4 exd4 6. cxd4 Bb4+
7. Bd2 Bxd2+ 8. Nbxd2 d5 9. exd5 Nxd5 10. Qb3 Nce7 11. O-O O-O
12. Rfe1 c6 13. Ne4 Qd6 14. Nxd6 Nf4 15. Rxe7 Be6 16. Bxe6 Nxe6
17. Nxf7 Rxf7 18. Qxe6 Rf8 1-0
"""


def run_responsive_and_a11y(browser, url):
    report = {
        "chromium": browser.version,
        "viewport_matrix": [],
        "themes_and_locales": [],
        "dpr_2": {},
        "keyboard_and_focus": {},
        "review_36_ply": {},
        "midgame_captures": {},
        "analysis_branching": {},
    }

    # 1. 15-viewport overflow & zero-error audit across routes (Dark, en-US, reduced motion)
    ctx = browser.new_context(
        viewport={"width": 1440, "height": 900},
        locale="en-US",
        color_scheme="dark",
        reduced_motion="reduce",
    )
    page = ctx.new_page()
    errors = []
    page.on("pageerror", lambda err: errors.append(str(err)))
    page.goto(url)
    expect(page.locator("#worker")).to_have_text("compat", timeout=15000)

    for w, h in VIEWPORTS:
        page.set_viewport_size({"width": w, "height": h})
        page.wait_for_timeout(60)
        for route, selector in ROUTES:
            page.evaluate("(r) => location.hash = r", route)
            expect(page.locator(selector)).to_be_visible(timeout=10000)
            overflow = page.evaluate(
                "() => ({scrollWidth: document.documentElement.scrollWidth, innerWidth: window.innerWidth})"
            )
            assert overflow["scrollWidth"] <= overflow["innerWidth"], (w, h, route, overflow)
            if w in (390, 1440):
                page.evaluate("() => new Promise(done => requestAnimationFrame(() => requestAnimationFrame(done)))")
                page.screenshot(path=shots / f"{route.replace('/', '-')}-initial-{w}.png")
            report["viewport_matrix"].append({
                "width": w,
                "height": h,
                "route": route,
                "scrollWidth": overflow["scrollWidth"],
                "innerWidth": overflow["innerWidth"],
                "ok": True,
            })

    # Capture Light 1440 + Vietnamese 1440 + Local Play setup screenshots
    page.set_viewport_size({"width": 1440, "height": 900})
    page.evaluate("location.hash = 'play/local'")
    expect(page.locator("#local-play-workspace")).to_be_visible()
    page.screenshot(path=shots / "play-local-1440.png")

    version = json.loads(Path("src-tauri/tauri.conf.json").read_bytes())["version"]
    page.evaluate("location.hash = 'settings'")
    expect(page.locator("#app-version")).to_contain_text(version)
    expect(page.locator("#app-version")).to_contain_text("Testing release")
    page.locator("#app-version").scroll_into_view_if_needed()
    page.screenshot(path=shots / "settings-version.png")
    assert not errors, errors
    ctx.close()

    # 2. Light theme + Vietnamese locale check + Light Home screenshot
    for locale, scheme, shot_name in [
        ("en-US", "light", "home-light-1440.png"),
        ("vi-VN", "dark", "home-vi-1440.png"),
    ]:
        c = browser.new_context(viewport={"width": 1440, "height": 900}, locale=locale, color_scheme=scheme)
        p = c.new_page()
        c_errors = []
        p.on("pageerror", lambda err: c_errors.append(str(err)))
        p.goto(url)
        expect(p.locator("#worker")).to_have_text("compat", timeout=15000)
        for route, selector in ROUTES:
            p.evaluate("(r) => location.hash = r", route)
            expect(p.locator(selector)).to_be_visible(timeout=10000)
            ov = p.evaluate("() => document.documentElement.scrollWidth <= window.innerWidth")
            assert ov, (locale, scheme, route)
            if locale == "vi-VN":
                p.screenshot(path=shots / f"{route.replace('/', '-')}-vi-{scheme}.png")
        p.evaluate("location.hash = 'home'")
        expect(p.locator("#home-workspace")).to_be_visible()
        p.screenshot(path=shots / shot_name)
        report["themes_and_locales"].append({
            "locale": locale,
            "color_scheme": scheme,
            "routes_checked": len(ROUTES),
            "errors": len(c_errors),
        })
        assert not c_errors, c_errors
        c.close()

    # 3. High density emulation only. ux-layout.py separately uses chrome.tabs.setZoom.
    c_zoom = browser.new_context(
        viewport={"width": 720, "height": 450},
        device_scale_factor=2,
        locale="en-US",
        color_scheme="dark",
    )
    pz = c_zoom.new_page()
    pz.goto(url)
    expect(pz.locator("#worker")).to_have_text("compat", timeout=15000)
    for route, selector in ROUTES:
        pz.evaluate("(r) => location.hash = r", route)
        expect(pz.locator(selector)).to_be_visible(timeout=10000)
        ov = pz.evaluate("() => ({s: document.documentElement.scrollWidth, w: window.innerWidth})")
        assert ov["s"] <= ov["w"], ("zoom200", route, ov)
    report["dpr_2"] = {"viewport": "720x450@2x", "routes_checked": len(ROUTES), "overflow": False}
    c_zoom.close()

    # 4. Keyboard-only navigation + mobile sheet Escape/focus + resign confirm Escape/cancel
    ck = browser.new_context(viewport={"width": 390, "height": 844}, locale="en-US", color_scheme="dark")
    pk = ck.new_page()
    pk.goto(url)
    expect(pk.locator("#worker")).to_have_text("compat", timeout=15000)
    toggle = pk.locator("#tools-toggle")
    toggle.focus()
    pk.keyboard.press("Enter")
    expect(pk.locator("#more-tools")).to_be_visible()
    pk.keyboard.press("Escape")
    expect(pk.locator("#more-tools")).to_be_hidden()
    expect(toggle).to_be_focused()
    report["keyboard_and_focus"]["mobile_more_sheet_escape_restores_focus"] = True

    pk.evaluate("location.hash = 'play/local'")
    expect(pk.locator("#start-hotseat")).to_be_visible()
    pk.locator("#start-hotseat").focus()
    pk.keyboard.press("Enter")
    expect(pk.locator("#practice-game")).to_be_visible()
    pk.locator("#practice-game button[data-square=e2]").focus()
    pk.keyboard.press("Enter")
    pk.locator("#practice-game button[data-square=e4]").focus()
    pk.keyboard.press("Enter")
    expect(pk.locator("#practice-game .moves li")).to_have_count(1)
    pk.locator("#resign-practice").focus()
    pk.keyboard.press("Enter")
    expect(pk.locator("#confirm-end-game")).to_be_visible()
    pk.get_by_role("button", name="Keep playing").click()
    expect(pk.locator("#confirm-end-game")).to_have_count(0)
    report["keyboard_and_focus"]["keyboard_move_and_resign_cancel"] = True
    ck.close()

    # 5. Midgame with captures + two-column notation + result modal + 36-ply realistic Game Review + Analysis branching
    cr = browser.new_context(viewport={"width": 1440, "height": 900}, locale="en-US", color_scheme="dark")
    pr = cr.new_page()
    r_errors = []
    pr.on("pageerror", lambda err: r_errors.append(str(err)))
    pr.goto(url)
    expect(pr.locator("#worker")).to_have_text("compat", timeout=15000)

    # 5a. Midgame capture sequence in Local Two Players (1. e4 d5 2. exd5 Qxd5 3. Nc3 Qa5 4. d4 Nf6)
    pr.evaluate("location.hash = 'play/local'")
    pr.locator("#start-hotseat").click()
    expect(pr.locator("#practice-game")).to_be_visible()
    for a, b in [("e2", "e4"), ("d7", "d5"), ("e4", "d5"), ("d8", "d5"), ("b1", "c3"), ("d5", "a5"), ("d2", "d4"), ("g8", "f6")]:
        pr.locator(f"#practice-game button[data-square={a}]").click()
        pr.locator(f"#practice-game button[data-square={b}]").click()
    expect(pr.locator("#practice-game .moves li")).to_have_count(8)
    pr.wait_for_timeout(450)
    pr.screenshot(path=shots / "midgame-1440.png")
    pr.set_viewport_size({"width": 390, "height": 844})
    pr.wait_for_timeout(80)
    assert pr.evaluate("document.documentElement.scrollWidth <= innerWidth")
    pr.wait_for_timeout(450)
    pr.screenshot(path=shots / "midgame-390.png")
    pr.set_viewport_size({"width": 1440, "height": 900})
    pr.locator("#resign-practice").click()
    pr.locator("#confirm-end-game").click()
    expect(pr.locator("#local-verdict")).to_be_visible()
    report["midgame_captures"] = {"plies": 8, "verdict_visible": True}

    # 5b. Import 36-ply game, run full Review, inspect summary + guided moment + eval graph + PV + retry
    pr.evaluate("location.hash = 'games'")
    expect(pr.locator("#library")).to_be_visible()
    pr.locator("#library-transfer summary").click()
    pr.locator("#library").get_by_label("Preview PGN import").set_input_files(
        {"name": "tactical-36ply.pgn", "mimeType": "application/x-chess-pgn", "buffer": REALISTIC_36_PLY_PGN}
    )
    expect(pr.locator("#library-transfer-status")).to_contain_text("Preview ready")
    pr.locator("#library").get_by_role("button", name="Confirm import").click()
    expect(pr.locator("#library-transfer-status")).to_have_text("Import committed")

    pr.locator("#library .library-row-main").filter(has_text="18 moves").first.click()
    review = pr.locator("#local-review")
    expect(review.locator("#review-status")).to_have_text("Ready to review")
    review.get_by_role("button", name="Start Review").click()
    expect(review.locator("#review-status")).to_have_text("Review complete", timeout=90000)
    expect(review.locator("#review-accuracy")).to_be_visible()
    expect(review.get_by_role("button", name="Guided review")).to_be_visible()

    # Summary screenshot (at Start ply=0 so full accuracy & summary chart are shown cleanly)
    review.get_by_role("button", name="Start", exact=True).click()
    pr.wait_for_timeout(80)
    pr.wait_for_timeout(450)
    pr.screenshot(path=shots / "review-summary-1440.png")

    # Click a Key Moment button or eval graph point
    moments = review.locator(".review-moments button")
    moment_count = moments.count()
    assert moment_count >= 1, "Expected at least one key moment in 36-ply tactical game"
    moments.first.click()
    expect(review.locator("#review-evidence")).to_be_visible()
    expect(review.locator(".review-panel")).to_have_class(re.compile(r"\bguided\b"))
    coach = review.locator(".review-coach-head")
    heading = coach.inner_text()
    expect(coach).to_be_in_viewport()
    if moment_count > 1:
        review.get_by_role("button", name="Next key moment").click()
        assert coach.inner_text() != heading
        review.get_by_role("button", name="Previous key moment").click()
        assert coach.inner_text() == heading
    review.get_by_role("button", name="Summary", exact=True).click()
    expect(review.locator("#review-accuracy")).to_be_in_viewport()
    review.get_by_role("button", name="Guided review").click()
    assert coach.inner_text() == heading
    pr.wait_for_timeout(450)
    pr.screenshot(path=shots / "review-guided-1440.png")

    # Verify PV step playback & Retry button
    next_pv = review.get_by_role("button", name="Next PV move")
    if next_pv.is_visible() and next_pv.is_enabled():
        next_pv.click()
        expect(review.locator("#pv-position")).to_contain_text("PV 1")
        review.get_by_role("button", name="Previous PV move").click()

    retry_btn = review.get_by_role("button", name="Retry this move")
    retry_tested = False
    if retry_btn.is_visible() and retry_btn.is_enabled():
        retry_btn.click()
        expect(review.locator(".review-retry-banner")).to_be_visible()
        expect(review.locator(".move-note")).to_be_hidden()
        retry_tested = True

    pr.set_viewport_size({"width": 390, "height": 844})
    pr.wait_for_timeout(80)
    assert pr.evaluate("document.documentElement.scrollWidth <= innerWidth")
    expect(coach).to_be_in_viewport()
    expect(review.locator(".board")).to_be_in_viewport(ratio=0.999)
    pr.wait_for_timeout(450)
    pr.screenshot(path=shots / "review-guided-390.png")
    pr.set_viewport_size({"width": 1440, "height": 900})

    report["review_36_ply"] = {
        "plies": 36,
        "key_moments": moment_count,
        "accuracy_visible": True,
        "eval_graph_visible": review.get_by_role("img", name="Played evaluations").is_visible(),
        "retry_triggered": retry_tested,
    }

    # 5c. Analysis branching + live engine search + screenshot
    pr.evaluate("location.hash = 'analysis'")
    analysis = pr.locator("#analysis")
    expect(analysis).to_be_visible()
    for a, b in [("e2", "e4"), ("e7", "e5")]:
        analysis.locator(f"button[data-square={a}]").click()
        analysis.locator(f"button[data-square={b}]").click()
    analysis.get_by_role("button", name="Previous move").click()
    for a, b in [("c7", "c5")]:
        analysis.locator(f"button[data-square={a}]").click()
        analysis.locator(f"button[data-square={b}]").click()
    pr.locator("#play").click()
    expect(pr.locator("#search-status")).to_have_text("Analysis complete", timeout=15000)
    choices = analysis.locator(".variation-row")
    expect(choices.locator("button")).to_have_count(2)
    pr.wait_for_timeout(450)
    pr.screenshot(path=shots / "analysis-branched-1440.png")
    for san, square in [("e5", "e5"), ("c5", "c5")]:
        choices.get_by_role("button", name=san, exact=True).click()
        expect(analysis.locator(f"[data-square={square}] [data-piece]")).to_have_attribute("data-piece", "Black Pawn")
        expect(analysis.locator("#search-result")).to_have_text("")
    pr.evaluate("location.hash = 'home'")
    expect(pr.locator("#home-workspace")).to_be_visible()
    pr.go_back()
    expect(choices.get_by_role("button", name="c5")).to_have_attribute("aria-pressed", "true")
    pr.locator("#play").click()
    expect(pr.locator("#search-status")).to_have_text("Analysis complete", timeout=15000)
    report["analysis_branching"] = {
        "variation_branch_created": True,
        "engine_status": pr.locator("#search-status").inner_text(),
    }

    assert not r_errors, r_errors
    cr.close()

    (logs / "a11y-responsive.json").write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    print("Qualification completed:", json.dumps({
        "viewports_checked": len(report["viewport_matrix"]),
        "themes_and_locales": len(report["themes_and_locales"]),
        "dpr_2": report["dpr_2"],
        "keyboard_and_focus": report["keyboard_and_focus"],
        "review_36_ply": report["review_36_ply"],
        "midgame_captures": report["midgame_captures"],
        "analysis_branching": report["analysis_branching"],
    }))


with serve(dist) as url, sync_playwright() as pw:
    browser = pw.chromium.launch()
    run_responsive_and_a11y(browser, url)
    browser.close()
