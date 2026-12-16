"""Record a clean accountless session against a local production build."""
from importlib import import_module
from pathlib import Path
import sys
from time import monotonic

from playwright.sync_api import sync_playwright, expect

out = Path(sys.argv[2])
out.mkdir(parents=True, exist_ok=True)
with sync_playwright() as runner, import_module("task16-browser").serve(sys.argv[1]) as url:
    browser = runner.chromium.launch()
    print(browser.version)
    for width, height, theme in [(390, 844, "dark"), (1440, 900, "light")]:
        ctx = browser.new_context(viewport=dict(width=width, height=height), has_touch=True,
                                  color_scheme=theme, record_video_dir=out, locale="en-US")
        page = ctx.new_page()
        errors = []
        page.on("pageerror", lambda err: errors.append(str(err)))
        start = monotonic()
        page.goto(url)
        expect(page.locator("#worker")).to_have_text("compat", timeout=15000)
        print(width, "navigation to worker ready ms", round((monotonic()-start)*1000))
        page.context.set_offline(True)

        def capture(name):
            assert not errors, errors
            assert page.evaluate("document.documentElement.scrollWidth <= innerWidth")
            page.evaluate("() => Promise.all(document.getAnimations().filter(a => a.playState === 'running' && a.effect.getTiming().iterations === 1).map(a => a.finished.catch(() => {})))")
            page.screenshot(path=out/f"{name}-{width}.png")

        expect(page.locator("#home-workspace")).to_be_visible()
        capture("home")

        page.locator("#home-play-computer").tap()
        play = page.locator("#play-workspace")
        expect(play).to_be_visible()
        capture("play")

        if "--baseline" not in sys.argv:
            for difficulty in ("Challenging", "Moderate", "All levels"):
                play.get_by_role("button", name=difficulty, exact=True).tap()
                expect(page.locator("#bot-roster button").first).to_be_visible()
            page.locator("nav a[href='#train/mate']").tap()
            for number, move in enumerate(("a1a8", "g1g7", "g5f7")):
                board = page.locator("#trainer .board")
                expect(board).to_be_visible()
                if number == 0:
                    for square in ("a1", "a2"):
                        board.locator(f"button[data-square={square}]").tap()
                    expect(page.locator("#mate-feedback")).to_contain_text("escape")
                    page.locator("#trainer").get_by_text("Hint", exact=True).tap()
                    expect(page.locator("#mate-feedback")).to_contain_text("rook")
                capture(f"mate{number}")
                for square in (move[:2], move[2:]):
                    board.locator(f"button[data-square={square}]").tap()
                expect(page.locator("#mate-feedback")).to_have_text("Checkmate!")
                page.locator("#next-mate").tap()
            page.locator("nav a[href='#play']").tap()

        expect(page.locator("#bot-roster button").first).to_be_visible()
        page.locator("#bot-roster button").first.tap()
        expect(page.locator("#bot-profile")).to_be_visible()
        capture("profile")

        page.locator("#challenge-bot").tap()
        expect(page.locator("#practice-game [role=grid]")).to_be_visible(timeout=15000)
        expect(page.locator("#practice-game .board")).to_be_in_viewport(ratio=0.999)
        capture("game")

        # Play a short multi-ply opening against the computer (d2-d4 is always legal after any Black ply 1 reply)
        for idx, (from_sq, to_sq) in enumerate([("e2", "e4"), ("d2", "d4")], start=1):
            for sq in (from_sq, to_sq):
                page.locator(f"#practice-game button[data-square={sq}]").tap()
            expect(page.locator("#practice-game .moves li")).to_have_count(idx * 2, timeout=15000)

        page.locator("#resign-practice").tap()
        page.locator("#confirm-end-game").tap()
        expect(page.locator("#local-verdict")).to_contain_text("Resignation", timeout=10000)
        expect(page.locator("#review-game")).to_be_visible()
        capture("result-initial")
        page.locator("#local-verdict").scroll_into_view_if_needed()
        capture("result-scrolled")
        print(width, "offline game completed")

        identity = page.locator("#practice-game").get_attribute("data-game-id")
        page.locator("#review-game").tap()
        review = page.locator("#local-review")
        expect(review).to_have_attribute("data-game-id", identity)
        expect(review.locator("#review-status")).to_have_text("Ready to review")
        review.get_by_role("button", name="Start Review").tap()
        expect(review.locator("#review-status")).to_have_text("Review complete", timeout=60000)
        capture("review-initial")
        review.get_by_role("button", name="Guided review").click()
        expect(review.locator("#review-evidence")).to_be_visible()
        capture("review-guided")

        page.locator("nav a[href='#games']").tap()
        expect(page.locator("#library")).to_be_focused()
        capture("archive")

        if page.locator("#tools-toggle").is_visible():
            page.locator("#tools-toggle").tap()
            capture("navigation")
            page.locator("#more-tools a[href='#analysis']").tap()
        else:
            page.locator("nav a[href='#analysis']").tap()
            capture("navigation")

        expect(page.locator("#analysis")).to_be_focused()
        page.locator("#play").tap()
        expect(page.locator("#search-status")).to_have_text("Analysis complete", timeout=15000)
        capture("analysis")

        page.locator("a[href='#settings']:visible").first.tap()
        expect(page.locator("#settings")).to_be_visible()
        capture("settings")
        print(width, "matching review completed, archive, navigation, analysis and settings")
        ctx.close()
        page.video.save_as(out/f"journey-{width}.webm")
    browser.close()
