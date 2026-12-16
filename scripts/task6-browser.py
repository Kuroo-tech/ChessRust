"""Run the scalar search in a Chromium dedicated worker and compare the native trace."""

import argparse
import hashlib
import http.server
from pathlib import Path
import subprocess
import threading

from playwright.sync_api import sync_playwright


PAGE = """<!doctype html><title>Task 6 scalar worker fixture</title>
<script type="module">
const worker = new Worker("./worker.js", { type: "module" });
window.work = (samples) => new Promise((resolve, reject) => {
    worker.onmessage = event => resolve(event.data);
    worker.onerror = event => reject(new Error(event.message));
    worker.postMessage(samples);
});
</script>
"""
WORKER = """import init, { parity, benchmark, linear_memory_bytes } from "./task6_scalar.js";
const ready = init();
onmessage = async ({ data }) => {
    await ready;
    const value = data === 0 ? parity() : benchmark(data);
    const resources = performance.getEntriesByType("resource").map(entry => entry.name);
    postMessage({ value, resources, bytes: linear_memory_bytes() });
};
"""


def memory_peaks(session):
    peaks = {}
    for process in session.send("SystemInfo.getProcessInfo")["processInfo"]:
        status = Path(f"/proc/{process['id']}/status")
        if not status.is_file():
            continue
        fields = dict(line.split(":", 1) for line in status.read_text().splitlines())
        if "VmHWM" in fields:
            kind = process["type"]
            peaks[kind] = max(peaks.get(kind, 0), int(fields["VmHWM"].split()[0]))
    return peaks


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("native")
    parser.add_argument("web", type=Path)
    parser.add_argument("--samples", type=int, default=30)
    args = parser.parse_args()
    (args.web / "index.html").write_text(PAGE)
    (args.web / "worker.js").write_text(WORKER)
    native_trace = subprocess.check_output([args.native], text=True)

    class Handler(http.server.SimpleHTTPRequestHandler):
        def __init__(self, *request, **kwargs):
            super().__init__(*request, directory=args.web, **kwargs)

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
                session = browser.new_browser_cdp_session()
                page = browser.new_page()
                page.set_default_timeout(120_000)
                requests, errors, workers = [], [], []
                page.on("worker", lambda worker: workers.append(worker.url))
                page.on("request", lambda request: requests.append(request.url))
                page.on("pageerror", lambda error: errors.append(str(error)))
                page.on("response", lambda response: errors.append(response.url) if response.status >= 400 else None)
                origin = f"http://127.0.0.1:{server.server_port}"
                page.goto(origin + "/")
                page.wait_for_function("typeof window.work === 'function'")
                wasm = page.evaluate("samples => Promise.race([window.work(samples), new Promise((_, reject) => setTimeout(() => reject(Error('worker timed out')), 110_000))])", 0)
                assert wasm["value"] == native_trace, (native_trace, wasm["value"])
                assert workers == [origin + "/worker.js"], workers
                assert any(url.endswith("_bg.wasm") for url in wasm["resources"]), wasm["resources"]
                assert all(url.startswith(origin + "/") for url in wasm["resources"]), wasm["resources"]
                assert not errors, errors
                print(f"Chromium {browser.version} | dedicated WASM worker | scalar trace")
                print(f"{len(native_trace.splitlines())} lines identical | SHA-256 {hashlib.sha256(native_trace.encode()).hexdigest()}")
                print(native_trace, end="")
                print(f"WASM linear bytes after parity: {wasm['bytes']}")
                if args.samples:
                    bench = page.evaluate("samples => Promise.race([window.work(samples), new Promise((_, reject) => setTimeout(() => reject(Error('worker timed out')), 110_000))])", args.samples)
                    assert len(bench["value"].splitlines()) == 1 + 6 * (args.samples + 1)
                    print(f"WASM linear bytes after benchmark: {bench['bytes']}")
                    print(f"Chromium process high-water marks in KiB by type: {memory_peaks(session)}")
                    print(bench["value"], end="")
                assert not errors, errors
                assert all(url.startswith(origin + "/") for url in requests), requests
                print(f"Page requests loopback only ({len(requests)}). Worker module and WASM served on loopback.")
                browser.close()
        finally:
            server.shutdown()
            thread.join()


if __name__ == "__main__":
    main()
