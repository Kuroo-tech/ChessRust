"""Re-run the offline board interaction and arena suites in Windows Chromium."""

from importlib import import_module
from pathlib import Path
import runpy
import sys

from playwright.sync_api import sync_playwright


def board(dist):
    interaction = import_module("task17-browser")
    with sync_playwright() as runner, interaction.serve(dist) as origin:
        browser = runner.chromium.launch()
        print(f"Chromium {browser.version}")
        context = browser.new_context(viewport={"width": 1440, "height": 900})
        requests, errors = [], []
        context.on("request", lambda request: requests.append(request.url))
        page = context.new_page()
        page.on("pageerror", lambda error: errors.append(str(error)))
        interaction.setup(page, origin)
        context.set_offline(True)
        start = len(requests)
        interaction.gestures(page)
        interaction.annotations(page, context.new_cdp_session(page))
        interaction.premove(page)
        assert requests[start:] == [], requests[start:]
        context.set_offline(False)
        interaction.saved_study(context, page)
        interaction.touch(browser, origin)
        assert not errors, errors
        assert all(url.startswith(origin + "/") for url in requests), requests
        print("Board interaction passed with zero requests in disconnected play.")
        browser.close()


def arena(dist, output):
    path = Path(__file__).with_name("task18-browser.py")
    sys.argv = [str(path), str(dist), str(output)]
    runpy.run_path(str(path), run_name="__main__")


if __name__ == "__main__":
    suite, dist, output = sys.argv[1:]
    if suite == "board":
        board(Path(dist))
    elif suite == "arena":
        arena(Path(dist), Path(output))
    else:
        raise SystemExit(f"Unknown milestone Chromium suite {suite}")
