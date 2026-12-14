"""Exercise the release bundle in actual Chromium over loopback."""
import argparse
import functools
import http.server
import json
import math
import threading
from pathlib import Path
from urllib.parse import urlsplit

from game_fixture import read_game, seed_game
from playwright.sync_api import expect, sync_playwright


class StaticHandler(http.server.SimpleHTTPRequestHandler):
    def end_headers(self):
        self.send_header("Cross-Origin-Opener-Policy", "same-origin")
        self.send_header("Cross-Origin-Embedder-Policy", "require-corp")
        self.send_header("Content-Security-Policy",
                         "default-src 'self'; script-src 'self' 'unsafe-inline' 'wasm-unsafe-eval'; "
                         "worker-src 'self'; connect-src 'self'; object-src 'none'")
        self.send_header("Cache-Control", "no-cache" if self.path == "/" else "public,max-age=600")
        super().end_headers()

    def log_message(self, *_args):
        pass


def run(browser, origin, count):
    cold, warm, requests = [], [], set()
    errors = []
    for _ in range(count):
        with browser.new_context() as context:
            context.on("request", lambda request: requests.add(request.url))
            context.on("response", lambda response: errors.append(str(response.status) + " " + response.url)
                       if response.status >= 400 else None)
            context.on("weberror", lambda error: errors.append(str(error.error)))
            page = context.new_page()

            for storage, samples in [("committed", cold), ("reopened", warm)]:
                response = page.goto(origin) if storage == "committed" else page.reload()
                assert response and response.ok
                if storage == "committed":
                    fixture = seed_game(page)
                else:
                    assert read_game(page) == fixture
                expect(page.locator("#worker")).to_have_text(
                    "standard+chess960+pgn+rav; rejected unknown version", timeout=10000)
                assert page.evaluate("crossOriginIsolated")
                sample = {name: float(page.locator(f"#{name}-ms").text_content())
                          for name in ("ui", "worker")}
                assert all(value > 0 for value in sample.values()), sample
                samples.append(sample)

    unexpected = [url for url in requests if not url.startswith(origin + "/")]
    assert not unexpected, unexpected
    assert not errors, errors
    served = sorted(urlsplit(url).path for url in requests)
    assert any("task1-worker" in path and path.endswith(".wasm") for path in served), served
    assert any("chess-ui" in path and path.endswith(".wasm") for path in served), served
    return {"cold": cold, "warm": warm, "requests": served}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--dist", type=Path, default=Path("dist"))
    parser.add_argument("--chromium", default="/usr/bin/chromium")
    parser.add_argument("--samples", type=int, default=30)
    args = parser.parse_args()
    if args.samples < 1:
        parser.error("--samples must be positive")

    handler = functools.partial(StaticHandler, directory=args.dist)
    with http.server.ThreadingHTTPServer(("127.0.0.1", 0), handler) as server:
        thread = threading.Thread(target=server.serve_forever, daemon=True)
        thread.start()
        try:
            with sync_playwright() as playwright:
                browser = playwright.chromium.launch(executable_path=args.chromium)
                origin = f"http://127.0.0.1:{server.server_port}"
                result = run(browser, origin, args.samples)
                result["browser"] = browser.version
                browser.close()
        finally:
            server.shutdown()
            thread.join()

    result["summary_ms"] = {}
    for mode in ("cold", "warm"):
        for metric in ("ui", "worker"):
            values = sorted(sample[metric] for sample in result[mode])
            result["summary_ms"][f"{mode}_{metric}"] = {
                f"p{p}": values[math.ceil(len(values) * p / 100) - 1] for p in (50, 95)
            }
    print(json.dumps(result, indent=2))


if __name__ == "__main__":
    main()
