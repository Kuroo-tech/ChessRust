"""Promotion intent, modal focus and input parity on the shared production board."""
from importlib import import_module
from pathlib import Path
import sys

from playwright.sync_api import expect, sync_playwright

ui = import_module("task17-browser")
out = Path(sys.argv[2])
out.mkdir(parents=True, exist_ok=True)
with sync_playwright() as runner, ui.serve(Path(sys.argv[1])) as url:
    browser = runner.chromium.launch()
    page = browser.new_page(viewport={"width": 390, "height": 844}, has_touch=True)
    ui.setup(page,url)
    page.context.set_offline(True)
    page.set_default_timeout(5000)
    fen = "7k/P7/8/8/8/8/8/7K w - - 0 1"
    position = page.locator("#position")
    source, dest = ui.cell(page,"a7"), ui.cell(page,"a8")
    dialog = page.get_by_role("dialog", name="Promote on a8")
    choice = page.locator("#analysis").get_by_label("Auto-queen on this board")
    position.fill(fen)
    source.tap()
    dest.tap()
    expect(dialog).to_be_visible()
    assert dialog.evaluate("d => d.matches(':modal')")
    expect(dialog.get_by_role("button",name="Queen")).to_be_focused()
    page.screenshot(path=out/"modal.png")
    page.keyboard.press("Escape")
    expect(dialog).to_have_count(0)
    expect(dest).to_be_focused()
    assert ui.fen(page) == fen
    for piece in ["Queen","Rook","Bishop","Knight"]:
        position.fill(fen)
        source.click()
        dest.click()
        dialog.get_by_role("button",name=piece).click()
        ui.expect_piece(page,"a8","White "+piece)
        expect(dest).to_be_focused()
    choice.check()
    position.fill(fen)
    source.tap()
    dest.tap()
    ui.expect_piece(page,"a8","White Queen")
    expect(dialog).to_have_count(0)
    position.fill(fen)
    source.press("Enter")
    dest.press("Shift+Enter")
    dialog.get_by_role("button",name="Knight").click()
    ui.expect_piece(page,"a8","White Knight")
    position.fill(fen)
    source.click()
    dest.click(modifiers=["Shift"])
    dialog.get_by_role("button",name="Rook").click()
    ui.expect_piece(page,"a8","White Rook")
    # This fixture serves plain Trunk output. The installed PWA has its own offline reload suite.
    page.context.set_offline(False)
    page.reload()
    expect(page.locator("#worker")).to_have_text("compat")
    expect(choice).not_to_be_checked()
    print("Real modal, Escape, focus, four choices, tap auto-queen, two Shift overrides and reload passed")
    browser.close()
