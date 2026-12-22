"""Exercise local archive filters offline against a release Trunk build."""
from importlib import import_module
import os
from pathlib import Path
import sys

from playwright.sync_api import expect, sync_playwright

ui = import_module("task20-browser")
pgn = """[White "Minh"]
[Black "Hà"]
[Result "1-0"]

1. e4 1-0

[White "Hà"]
[Black "Minh"]
[Result "0-1"]

1. d4 0-1

[White "An"]
[Black "Hà"]

1. c4 *

[White "Hà"]
[Black "An"]
[Result "1/2-1/2"]

1. Nf3 1/2-1/2""".encode()

with sync_playwright() as pw, ui.serve(Path(sys.argv[1]).resolve()) as origin:
    browser = pw.chromium.launch(executable_path=os.getenv("CHROMIUM_PATH"))
    for locale, width in [("en-US", 1280), ("vi-VN", 320)]:
        page = browser.new_page(locale=locale, viewport={"width": width, "height": 860})
        errors = []
        page.on("pageerror", lambda error: errors.append(str(error)))
        page.goto(origin)
        expect(page.locator("#worker")).to_have_text("compat")
        page.context.set_offline(True)
        page.on("request", lambda req: errors.append(req.url))
        ui.navigate(page, "library", "#library")
        library = page.locator("#library")
        library.locator("#library-transfer summary").click()
        if locale == "en-US":
            ui.import_pgn(library, "archive.pgn", pgn, True)
        else:
            library.get_by_label("Xem trước nhập PGN").set_input_files(
                {"name": "archive.pgn", "mimeType": "application/x-chess-pgn", "buffer": pgn}
            )
            expect(library.locator("#library-transfer-status")).to_contain_text("Bản xem trước sẵn sàng")
            library.get_by_role("button", name="Xác nhận nhập").click()
            expect(library.locator("#library-transfer-status")).to_have_text("Đã ghi dữ liệu nhập")
        rows = library.locator(".library-list .library-row-main")
        expect(rows).to_have_count(4)
        player = library.locator("#library-player")
        side = library.locator("#library-side")
        result = library.locator("#library-result")
        player.fill("  mIN  ")
        expect(rows).to_have_count(2)
        side.select_option("white")
        expect(rows).to_have_count(1)
        expect(rows).to_contain_text("Minh vs Hà")
        result.select_option("black")
        expect(library.locator(".empty-library")).to_be_visible()
        side.select_option("black")
        expect(rows).to_contain_text("Hà vs Minh")
        player.fill(" HÀ ")
        player.press("Enter")
        expect(library.locator(".empty-library")).to_be_visible()
        result.select_option("unfinished")
        expect(rows).to_contain_text("An vs Hà")
        side.select_option("white")
        result.select_option("draw")
        expect(rows).to_contain_text("Hà vs An")
        player.fill("missing")
        library.locator('button[type="reset"]').click()
        expect(rows).to_have_count(4)
        expect(player).to_have_value("")
        expect(side).to_have_value("")
        expect(result).to_have_value("")
        assert page.evaluate("document.documentElement.scrollWidth <= innerWidth")
        result.select_option("white")
        expect(rows).to_have_count(1)
        expect(rows).to_contain_text("Minh vs Hà")
        rows.click()
        expect(page.locator("#local-review")).to_be_visible()
        assert not errors, errors
        print(locale, width, "offline search, color, results, reset and review passed")
        page.context.close()
    browser.close()
