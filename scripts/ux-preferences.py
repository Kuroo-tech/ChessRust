"""Exercise preference recovery, localized reset and rendered contrast in Chromium."""
from importlib import import_module
import sys

from playwright.sync_api import expect, sync_playwright

ui = import_module("task16-browser")


def luminance(rgb):
    def linear(value):
        n = int(value) / 255
        return n / 12.92 if n <= .04045 else ((n + .055) / 1.055) ** 2.4
    return sum(linear(v) * w for v, w in zip(rgb[4:-1].split(","), [.2126, .7152, .0722], strict=True))


def contrast(page):
    page.evaluate("location.hash = 'play'")
    expect(page.locator("#find-opponent")).to_be_visible()
    pairs = page.evaluate("""() => {
      const read = (selector, prop) => getComputedStyle(document.querySelector(selector))[prop];
      const surface = read('.app-header','backgroundColor');
      const actual = {
        link: [read('nav a','color'),surface],
        word: [read('h1 span','color'),surface],
        action: [read('#find-opponent','color'),read('#find-opponent','backgroundColor')],
        field: [read('#play-workspace .seg-btn','color'),read('#play-workspace .seg-btn','backgroundColor')],
        border: [read('#play-workspace .seg-btn','borderTopColor'),surface],
        focus: [read('nav a','outlineColor'),surface]
      };
      const probe = document.createElement('span');
      document.querySelector('.app').append(probe);
      for(const role of ['danger','info','success','warning','muted']) {
        probe.style.color = 'var(--'+role+')';
        actual[role] = [getComputedStyle(probe).color,surface];
      }
      probe.remove();
      return actual;
    }""")
    for name, pair in pairs.items():
        lo, hi = sorted(map(luminance, pair))
        ratio = (hi + .05) / (lo + .05)
        print(name, pair, round(ratio, 2))
        assert ratio >= (3 if name in ("focus", "border") else 4.5)


with sync_playwright() as pw, ui.serve(sys.argv[1]) as url:
    browser = pw.chromium.launch()
    for locale, scheme, reset in [("en-US", "light", "Reset display"), ("vi-VN", "dark", "Đặt lại hiển thị")]:
        page = browser.new_page(locale=locale, color_scheme=scheme, viewport={"width": 390, "height": 844})
        page.goto(url)
        expect(page.locator("#worker")).to_have_text("compat")
        page.keyboard.press("Tab")
        expect(page.locator("header a:visible").first).to_be_focused()
        contrast(page)
        ui.new_game(page, url)
        game = page.locator(ui.GAME)
        initial = ui.snapshot(page)
        identity = game.get_attribute("data-game-id")
        page.locator("a[href='#settings']:visible").first.click()
        expect(page.locator("#settings")).to_have_attribute("open","")
        page.evaluate("""() => {
          const put = IDBObjectStore.prototype.put;
          IDBObjectStore.prototype.put = function(...args) {
            const result = put.apply(this,args);
            if(this.name === 'repository' && String(args[1]).includes('display_preferences')) {
              IDBObjectStore.prototype.put = put;
              this.transaction.abort();
            }
            return result;
          };
        }""")
        palette_label = "Bảng màu bàn cờ" if locale == "vi-VN" else "Board palette"
        palette_value = "Đất nung" if locale == "vi-VN" else "Clay"
        page.locator("#settings").get_by_role("combobox", name=palette_label, exact=True).select_option(label=palette_value)
        expect(page.locator(".app")).to_have_attribute("data-palette","clay")
        save_label = "Lưu tùy chọn hiện tại" if locale == "vi-VN" else "Save current preferences"
        page.get_by_role("button", name=save_label).click(timeout=5000)
        expect(page.locator("#settings [role=status]")).to_have_text("")
        theme_label = "Giao diện" if locale == "vi-VN" else "Theme"
        next_theme = ("Sáng" if scheme == "dark" else "Tối") if locale == "vi-VN" else ("Light" if scheme == "dark" else "Dark")
        page.locator("#settings").get_by_role("combobox", name=theme_label, exact=True).select_option(label=next_theme)
        page.set_viewport_size({"width": 844, "height": 390})
        page.evaluate("location.hash = 'game'")
        expect(game).to_have_attribute("data-game-id", identity)
        assert ui.snapshot(page) == initial
        page.locator("a[href='#settings']:visible").first.click()
        expect(page.locator("#settings [role=status]")).to_have_text("")
        page.reload()
        expect(page.locator(".app")).to_have_attribute("data-palette","clay")
        expect(page.locator("#settings")).to_have_attribute("open","")
        page.get_by_text(reset,exact=True).click()
        page.locator("#settings details button").click()
        expect(page.locator(".app")).to_have_attribute("data-palette","sage")
        expect(page.locator("#settings [role=status]")).to_have_text("")
        page.reload()
        expect(page.locator("#worker")).to_have_text("compat")
        expect(page.locator(".app")).to_have_attribute("data-theme","system")
        expect(page.locator(".app")).to_have_attribute("data-palette","sage")
        print(locale, "abort, retry, rotate, reload and preference reset passed")
        page.close()
    browser.close()
