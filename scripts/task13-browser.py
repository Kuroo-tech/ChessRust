"""Run review parity and timed profiling in an offline Chromium dedicated worker."""

import hashlib
from pathlib import Path
import sys

from playwright.sync_api import sync_playwright

from runpy import run_path

serve = run_path("scripts/task12-browser.py")["serve"]

PAGE = """<!doctype html><meta charset="utf-8"><title>Review worker qualification</title>
<script type="module">
const worker = new Worker("./worker.js", {type: "module"});
window.review = command => new Promise((resolve, reject) => {
    worker.onmessage = ({data}) => data.error ? reject(new Error(data.error)) : resolve(data);
    worker.onerror = event => reject(new Error(event.message));
    worker.postMessage(command);
});
</script>
"""

WORKER = """import init, {parity, benchmark, linear_memory_bytes} from "./task13_review.js";
const ready = init();
onmessage = async ({data}) => {
    try {
        await ready;
        const output = data === "trace" ? parity() : data === "bench" ? benchmark() : "";
        postMessage({output, memory: linear_memory_bytes(),
                     resources: performance.getEntriesByType("resource").map(entry => entry.name)});
    } catch (error) {
        postMessage({error: String(error)});
    }
};
"""


def main():
    web, trace, metrics = (Path(value) for value in sys.argv[1:])
    (web / "index.html").write_text(PAGE)
    (web / "worker.js").write_text(WORKER)
    with serve(web) as origin, sync_playwright() as playwright:
        browser = playwright.chromium.launch(executable_path="/usr/bin/chromium" if Path("/usr/bin/chromium").exists() else None)
        context = browser.new_context()
        page = context.new_page()
        requests, errors, workers = [], [], []
        context.on("request", lambda request: requests.append(request.url))
        page.on("pageerror", lambda error: errors.append(str(error)))
        page.on("worker", lambda worker: workers.append(worker.url))
        page.goto(origin)
        page.wait_for_function("typeof window.review === 'function'")
        loaded = page.evaluate("window.review('ready')")
        assert workers == [origin + "/worker.js"], workers
        assert any(resource.endswith("_bg.wasm") for resource in loaded["resources"])
        request_count = len(requests)
        context.set_offline(True)
        result = page.evaluate("window.review('trace')")
        native = trace.read_text()
        assert result["output"] == native
        bench = page.evaluate("window.review('bench')")
        metrics.write_text(bench["output"])
        assert len(requests) == request_count and not errors, (requests, errors)
        assert all(url.startswith(origin + "/") for url in requests + bench["resources"])
        reference = browser.new_browser_cdp_session().send("SystemInfo.getProcessInfo")
        for process in reference["processInfo"]:
            proc = Path(f"/proc/{process['id']}/status")
            if proc.exists():
                usage = next((line for line in proc.read_text().splitlines() if line.startswith("VmHWM:")), "")
                print(process["type"], usage)
        print(f"Chromium {browser.version}, dedicated worker, {len(native.splitlines())} parity lines")
        print("trace SHA-256", hashlib.sha256(native.encode()).hexdigest())
        print("linear memory bytes", result["memory"], bench["memory"])
        print("runtime requests while offline", len(requests) - request_count)
        browser.close()


if __name__ == "__main__":
    main()
