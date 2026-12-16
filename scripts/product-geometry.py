"""Measure the untouched game viewport and real moves before any scroll helper."""

import json
import sys
from importlib import import_module
from pathlib import Path

from playwright.sync_api import expect, sync_playwright

sizes = [
    (320, 640),
    (360, 740),
    (390, 844),
    (430, 932),
    (640, 320),
    (844, 390),
    (768, 1024),
    (1024, 768),
    (1280, 720),
    (1366, 768),
    (1440, 900),
    (1920, 1080),
    (2560, 1440),
]
measure = """async () => {
    await new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)));
    const root = document.querySelector('#practice-game');
    const board = root.querySelector('.board').getBoundingClientRect();
    const v = visualViewport;
    const clipped = [];
    for (const el of root.querySelectorAll('.player-strip,.identity-name,.clock,.square button')) {
        const r = el.getBoundingClientRect();
        if (!r.width || !r.height || r.top < v.offsetTop - .5 || r.left < v.offsetLeft - .5 ||
            r.bottom > v.height + v.offsetTop + .5 || r.right > v.width + v.offsetLeft + .5 ||
            !el.contains(document.elementFromPoint(r.x+r.width/2,r.y+r.height/2)) ||
            el.scrollWidth > el.clientWidth+1)
            clipped.push(el.dataset.square || el.className);
    }
    return {board:[board.x,board.y,board.width,board.height], clipped, scrollY,
        width:document.documentElement.scrollWidth, squares:root.querySelectorAll('.square button').length};
}"""
out = Path(sys.argv[2])
out.mkdir(exist_ok=True, parents=True)
baseline = "--baseline" in sys.argv


def audit(page, locale, theme, w, h, state):
    info = page.evaluate(measure)
    print(json.dumps(dict(locale=locale, theme=theme, w=w, h=h, state=state, **info)), flush=True)
    _x, _y, a, b = info["board"]
    if not baseline:
        assert not info["clipped"] and not info["scrollY"] and info["width"] <= w, info
        assert info["squares"] == 64 and abs(a - b) < 1 and a >= 160, info
    return info["board"]


with sync_playwright() as pw, import_module("task16-browser").serve(sys.argv[1]) as url:
    browser = pw.chromium.launch()
    for locale, theme, blitz in [("en-US", "dark", "Blitz"), ("vi-VN", "light", "Chớp")]:
        page = browser.new_page(
            locale=locale, color_scheme=theme, has_touch=True, viewport={"width": 390, "height": 844}
        )
        page.goto(url + "#play/local")
        expect(page.locator("#worker")).to_have_text("compat")
        page.context.set_offline(True)
        page.get_by_role("button", name=blitz, exact=True).click()
        page.locator("#start-hotseat").click()
        game = page.locator("#practice-game")
        expect(game.locator(".clock")).to_have_count(2)

        w, h = 390, 844
        initial = audit(page, locale, theme, w, h, "start")
        page.screenshot(path=out / f"{locale}-start.png")
        for move in ["e2e4", "d7d5", "e4d5", "d8d5"]:
            for sq in [move[:2], move[2:]]:
                game.locator(f"button[data-square={sq}]").tap()
            position = audit(page, locale, theme, w, h, move)
            if not baseline:
                assert initial == position, (initial, position)
        expect(game.locator(".moves li")).to_have_count(4)
        for w, h in sizes:
            page.set_viewport_size({"width": w, "height": h})
            audit(page, locale, theme, w, h, "capture")
            page.screenshot(path=out / f"{locale}-{w}.png")
        if not baseline:
            # A display-only text stress case after the real-game measurements.
            page.locator(".identity-name").first.evaluate(
                "n => n.textContent = 'Nguyễn Hoàng Minh Phương Alexandra'"
            )
            for w, h in [(320, 640), (640, 320), (1280, 720)]:
                page.set_viewport_size({"width": w, "height": h})
                audit(page, locale, theme, w, h, "long-name-fixture")
            page.screenshot(path=out / f"{locale}-long.png")
            ids = {game.get_attribute("data-game-id")}
            for _ in range(2):
                page.locator("#resign-practice").click()
                page.locator("#confirm-end-game").click()
                expect(page.locator("#review-game")).to_have_attribute(
                    "href", "#review/" + game.get_attribute("data-game-id")
                )
                prior = game.get_attribute("data-game-id")
                page.locator("#rematch-bot").click()
                expect(game).not_to_have_attribute("data-game-id", prior)
                expect(game.locator(".moves li")).to_have_count(0)
                ids.add(game.get_attribute("data-game-id"))
            assert len(ids) == 3
        page.context.close()
    browser.close()
