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
            page.screenshot(path=out/f"{name}-{width}.png")

        capture("play")
        if "--baseline" not in sys.argv:
            for difficulty in ("Challenging", "Moderate", ""):
                page.locator("#bot-level").select_option(difficulty)
                expect(page.locator("#bot-level")).to_have_value(difficulty)
                expect(page.locator("#bot-roster button").first).to_be_visible()
            page.locator(".puzzle-link").tap()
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
            page.locator("nav a[href='#opponents']").tap()
        page.locator("#bot-roster button").first.tap()
        expect(page.locator("#bot-profile")).to_be_visible()
        capture("profile")
        page.locator("#challenge-bot").tap()
        expect(page.locator("#practice-move")).to_be_visible()
        capture("game")
        for square in ("e2", "e4"):
            page.locator(f"#practice-game button[data-square={square}]").tap()
        page.locator("#resign-practice").tap()
        page.locator("#confirm-end-game").tap()
        expect(page.locator("#local-verdict")).to_contain_text("Resignation")
        expect(page.locator("#review-game")).to_be_visible()
        page.locator("#local-verdict").scroll_into_view_if_needed()
        capture("result")
        print(width, "offline game completed")
        identity = page.locator("#practice-game").get_attribute("data-game-id")
        page.locator("#review-game").tap()
        review = page.locator("#local-review")
        expect(review).to_have_attribute("data-game-id", identity)
        expect(review.locator("#review-status")).to_have_text("Ready to review")
        review.get_by_role("button", name="Run review").tap()
        expect(review.locator("#review-status")).to_have_text("Review complete", timeout=60000)
        review.scroll_into_view_if_needed()
        capture("review")
        page.locator("nav a[href='#library']").tap()
        expect(page.locator("#library")).to_be_focused()
        capture("archive")
        page.locator("#tools-toggle").tap()
        capture("navigation")
        page.locator("#more-tools a[href='#analysis']").tap()
        expect(page.locator("#analysis")).to_be_focused()
        capture("analysis")
        page.locator(".settings-link").tap()
        expect(page.locator("#settings")).to_be_visible()
        capture("settings")
        print(width, "matching review completed, archive, navigation, analysis and settings")
        ctx.close()
        page.video.save_as(out/f"journey-{width}.webm")
    browser.close()
