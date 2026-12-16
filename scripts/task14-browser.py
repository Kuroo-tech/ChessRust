"""Run the Task 14 Rust parity probe in a real offline Chromium worker."""
from hashlib import sha256
import json
from math import ceil
from pathlib import Path
from runpy import run_path
import statistics
import sys

from playwright.sync_api import sync_playwright

serve = run_path("scripts/task12-browser.py")["serve"]

PAGE = """<!doctype html><meta charset="utf-8"><title>Trainer qualification</title>
<script type="module">
const worker = new Worker("./worker.js", {type: "module"});
window.trainer = command => new Promise((resolve, reject) => {
    worker.onmessage = ({data}) => data.error ? reject(new Error(data.error)) : resolve(data);
    worker.onerror = event => reject(new Error(event.message));
    worker.postMessage(command);
});
</script>
"""

WORKER = """import init, {run_trainer_suite, measure_trainer} from "./task14_trainer.js";
const ready = init();
onmessage = async ({data}) => {
    try {
        const {memory} = await ready;
        const start = performance.now();
        const samples = [];
        let output = data === "suite" ? run_trainer_suite() : "";
        if (data === "bench") {
            for (let i = 0; i < 31; i++) {
                const sample = performance.now();
                output = measure_trainer();
                samples.push(performance.now() - sample);
            }
        }
        postMessage({output, samples, elapsed: performance.now() - start, memory: memory.buffer.byteLength,
                     resources: performance.getEntriesByType("resource").map(entry => entry.name)});
    } catch (error) {
        postMessage({error: String(error)});
    }
};
"""


def main():
    web, trace = (Path(arg) for arg in sys.argv[1:])
    native = trace.read_text().strip()
    (web / "index.html").write_text(PAGE)
    (web / "worker.js").write_text(WORKER)

    with serve(web) as origin, sync_playwright() as p:
        browser = p.chromium.launch(executable_path="/usr/bin/chromium" if Path("/usr/bin/chromium").exists() else None)
        print(f"Chromium {browser.version}, worker trace SHA-256 {sha256(native.encode()).hexdigest()}")
        for zone in ("America/New_York", "Pacific/Auckland"):
            context = browser.new_context(timezone_id=zone)
            requests, errors, workers = [], [], []
            context.on("request", lambda request: requests.append(request.url))
            page = context.new_page()
            page.on("pageerror", lambda error: errors.append(str(error)))
            page.on("worker", lambda worker: workers.append(worker.url))
            page.goto(origin)
            page.wait_for_function("typeof window.trainer === 'function'")
            loaded = page.evaluate("window.trainer('ready')")
            assert workers == [origin + "/worker.js"], workers
            assert any(url.endswith("_bg.wasm") for url in loaded["resources"])
            request_count = len(requests)
            context.set_offline(True)
            suite = page.evaluate("window.trainer('suite')")
            assert suite["output"] == native
            assert len(json.loads(suite["output"])) == 448
            bench = page.evaluate("window.trainer('bench')")
            assert json.loads(bench["output"]) == [10_000, 5_000, 50]
            assert requests[request_count:] == errors == []
            assert all(url.startswith(origin + "/") for url in requests + bench["resources"])
            assert bench["resources"] == loaded["resources"]
            warm = bench["samples"][1:]
            print(json.dumps({
                "timezone": zone, "parity_ms": suite["elapsed"],
                "first_bench_ms": bench["samples"][0], "warm_ms": warm,
                "p50_ms": statistics.median(warm),
                "p95_ms": sorted(warm)[ceil(0.95 * len(warm)) - 1],
                "linear_memory_bytes": bench["memory"], "offline_requests": 0,
            }))
            context.close()
        browser.close()


if __name__ == "__main__":
    main()
