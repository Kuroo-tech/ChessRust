"""Compare the native Rust trace with the same code running in Chromium WASM."""

import hashlib
import http.server
from pathlib import Path
import subprocess
import sys
import threading

from playwright.sync_api import sync_playwright


def main():
    native, web = sys.argv[1:]
    web = Path(web)
    native_trace = subprocess.check_output([native], text=True)
    (web / "index.html").write_text("""<!doctype html><title>Chess960 parity fixture</title>
<script type="module">
import init, { parity } from "./task3_parity.js";
await init();
document.body.textContent = parity();
</script>
""")

    class Handler(http.server.SimpleHTTPRequestHandler):
        def __init__(self, *args, **kwargs):
            super().__init__(*args, directory=web, **kwargs)

        def do_GET(self):
            if self.path == "/favicon.ico":
                self.send_response(204)
                self.end_headers()
            else:
                super().do_GET()

    with http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler) as server:
        thread = threading.Thread(target=server.serve_forever)
        thread.start()
        try:
            with sync_playwright() as playwright:
                browser = playwright.chromium.launch(executable_path="/usr/bin/chromium" if Path("/usr/bin/chromium").exists() else None)
                page = browser.new_page()
                requests, errors = [], []
                page.on("request", lambda request: requests.append(request.url))
                page.on("pageerror", lambda error: errors.append(str(error)))
                page.on("response", lambda response: errors.append(response.url) if response.status >= 400 else None)
                origin = f"http://127.0.0.1:{server.server_port}"
                page.goto(origin + "/")
                page.wait_for_function("document.body.textContent.includes('malformed rights Err(InvalidFen)')")
                wasm_trace = page.locator("body").text_content()
                assert not errors, errors
                assert all(url.startswith(origin + "/") for url in requests), requests
                assert any(url.endswith("_bg.wasm") for url in requests), requests
                assert native_trace == wasm_trace, (native_trace, wasm_trace)
                print(f"Chromium {browser.version} | wasm32-unknown-unknown | loopback requests only")
                print(f"{len(wasm_trace.splitlines())} identical lines | sha256 "
                      f"{hashlib.sha256(wasm_trace.encode()).hexdigest()}")
                print(wasm_trace, end="")
                browser.close()
        finally:
            server.shutdown()
            thread.join()


if __name__ == "__main__":
    main()
