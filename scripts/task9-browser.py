"""Exercise the actual Trunk compat worker and browser capability matrix."""

import argparse
import base64
import hashlib
import contextlib
from functools import partial
import http.server
import json
import math
from pathlib import Path
import runpy
import re
import threading
from urllib.parse import urlsplit

from game_fixture import read_game, seed_game
from playwright.sync_api import expect, sync_playwright

WIRE = runpy.run_path("scripts/task9-wire.py")
MEMORY_PEAKS = runpy.run_path("scripts/task6-browser.py")["memory_peaks"]
LOADED = "chessrust/worker/1:loaded"
HELLO = "chessrust/worker/1:hello"
READY = "chessrust/worker/1:ready:scalar-search-1:scalar-hce-1"

# The SIMD probe extracts lane zero from a v128.const. The shared probe uses
# i32.atomic.rmw.add at offset zero in an imported, one-page shared memory.
SIMD = bytes.fromhex("0061736d01000000 0105016000017f 03020100 0709010570726f62650000 "
                     "0a19011700fd0c07000000000000000000000000000000fd1b000b")
ATOMIC = bytes.fromhex("0061736d01000000 0105016000017f 020d0103656e76036d656d02030101 "
                       "03020100 0709010570726f62650000 0a0c010a0041004101fe1e02000b")
PROBE = """
onmessage = async ({data}) => {
    const simd = await WebAssembly.instantiate(Uint8Array.from(data.simd));
    const reply = {simd: simd.instance.exports.probe(), isolated: crossOriginIsolated};
    if (data.memory) {
        const atomic = await WebAssembly.instantiate(Uint8Array.from(data.atomic), {env: {mem: data.memory}});
        reply.atomic = atomic.instance.exports.probe();
    }
    postMessage(reply);
};
"""

PROXY = """
(() => {
    const NativeWorker = window.Worker;
    const lab = window.lab = {workers: [], deliver: [], hold: "", NativeWorker};
    window.Worker = new Proxy(NativeWorker, {
      construct(target, args) {
        const wire = new target(...args);
        if (!String(args[0]).includes("compat-worker")) return wire;
        const record = {start: performance.now(), posts: [], replies: [], index: lab.workers.length};
        lab.workers.push(record);
        const nativeTerminate = wire.terminate.bind(wire);
        wire.terminate = () => { record.stopped = performance.now(); nativeTerminate(); };
        const nativePost = wire.postMessage.bind(wire);
        wire.postMessage = value => { record.posts.push(value); nativePost(value); };
        const prop = Object.getOwnPropertyDescriptor(NativeWorker.prototype, 'onmessage');
        Object.defineProperty(wire, 'onmessage', {set(callback) {
          prop.set.call(wire, callback === null ? null : event => {
            const text = event.data;
            record.replies.push(text);
            if (text.includes(':ready:')) record.ready = performance.now();
            const kind = text.startsWith('{') ? JSON.parse(text).kind : text.split(':')[1];
            const deliver = (value = text) => callback.call(wire, new MessageEvent('message', {data: value}));
            record.emit = value => wire.dispatchEvent(new MessageEvent('message', {data: value}));
            if (lab.hold === kind) {
              lab.deliver.push({deliver, text, index: record.index});
            } else {
              deliver();
            }
          });
        }});
        return wire;
      }
    });
})();
"""


class Handler(http.server.SimpleHTTPRequestHandler):
    def __init__(self, *args, directory, policy="", startup_hash, peer=None):
        self.policy = policy
        self.startup_hash = startup_hash
        self.peer = peer
        super().__init__(*args, directory=directory)

    def end_headers(self):
        if self.policy:
            self.send_header("Cross-Origin-Opener-Policy", "same-origin")
            self.send_header("Cross-Origin-Embedder-Policy", self.policy)
        self.send_header("Permissions-Policy", "cross-origin-isolated=(self)")
        peer = f" {self.peer}" if self.peer else ""
        self.send_header("Content-Security-Policy",
                         f"default-src 'self'; script-src 'self' 'sha256-{self.startup_hash}' 'wasm-unsafe-eval'; "
                         f"worker-src 'self'; object-src 'none'; connect-src 'self'{peer}")
        super().end_headers()

    def do_GET(self):
        if self.path == "/favicon.ico":
            self.send_response(204)
            self.end_headers()
        elif self.path == "/.task9-probe.js":
            self.send_response(200)
            self.send_header("Content-Type", "text/javascript")
            self.end_headers()
            self.wfile.write(PROBE.encode())
        elif self.path == "/.task9-session":
            self.send_response(200)
            self.send_header("Set-Cookie", "task9=fixture; HttpOnly; SameSite=Strict; Path=/")
            self.send_header("Content-Type", "text/plain")
            self.end_headers()
            self.wfile.write(b"cookie" if self.headers.get("Cookie") == "task9=fixture" else b"new")
        else:
            super().do_GET()

    def log_message(self, *_args):
        pass


@contextlib.contextmanager
def serve(dist, policy="", peer=None):
    inline = re.findall(rb'<script type="module">(.*?)</script>', (dist / "index.html").read_bytes(), re.S)
    assert len(inline) == 1
    startup_hash = base64.b64encode(hashlib.sha256(inline[0]).digest()).decode()
    handler = partial(Handler, directory=dist, policy=policy, startup_hash=startup_hash, peer=peer)
    with http.server.ThreadingHTTPServer(("127.0.0.1", 0), handler) as server:
        thread = threading.Thread(target=server.serve_forever, daemon=True)
        thread.start()
        try:
            yield f"http://127.0.0.1:{server.server_port}"
        finally:
            server.shutdown()
            thread.join()


def status(page, value):
    expect(page.locator("#search-status")).to_have_text(value, timeout=15000)


def startup(page, url, reload=False):
    response = page.reload() if reload else page.goto(url)
    assert response and response.ok
    expect(page.locator("#worker")).to_have_text("compat", timeout=5000)
    return {kind: float(page.locator(f"#{kind}-ms").text_content()) for kind in ("ui", "worker")}


def run_jobs(page, jobs):
    return page.evaluate("""async ({jobs, hello, loaded, ready}) => {
      const url = './compat-worker_loader.js';
      const wire = new Worker(url, {type: 'module'});
      try {
        return await Promise.race([
          new Promise((resolve, reject) => {
            const bucket = [];
            let current = [];
            let step = 0;
            wire.onerror = reject;
            wire.onmessage = ({data}) => {
              if (data === loaded) wire.postMessage(hello);
              else if (data === ready) wire.postMessage(JSON.stringify(jobs[step]));
              else {
                try {
                  const message = JSON.parse(data);
                  current.push(message);
                  if (message.kind === 'progress') return;
                  bucket.push(current);
                  current = [];
                  if (++step === jobs.length) resolve(bucket);
                  else wire.postMessage(JSON.stringify(jobs[step]));
                } catch (error) { reject(error); }
              }
            };
          }),
          new Promise((_, reject) => setTimeout(() => reject(Error('worker timeout')), 12000))
        ]);
      } finally { wire.terminate(); }
    }""", {"jobs": jobs, "hello": HELLO, "loaded": LOADED, "ready": READY})


def execution_parity(page, binary):
    normal = WIRE["fixtures"]()
    malformed = [
        {**normal[0], "protocol_version": 2},
        {**normal[0], "kind": "cancel", "payload": {"unknown": True}},
        {**normal[0], "position_key": "0" * 64},
        {**normal[0], "kind": "cancel", "payload": {}},
    ]
    rows = run_jobs(page, normal + malformed)
    reference = WIRE["run_native"](binary, normal, "execute")
    cells = []
    for job, expected, received in zip(normal, reference, rows[:len(normal)], strict=True):
        for msg in received:
            WIRE["SCHEMA"].validate(msg)
            assert all(msg[key] == job[key] for key in ("request_id", "game_id", "position_key", "generation"))
        final = received[-1]
        compared = {k: v for k, v in final["payload"].items() if k != "elapsed_ms"}
        assert compared == {k: v for k, v in expected["payload"].items() if k != "elapsed_ms"}, final
        assert received[0]["kind"] == "progress" and final["kind"] == "result"
        assert compared["nodes"] <= job["payload"]["budget"]["max_nodes"]
        cells.append({"id": job["request_id"], "variant": job["payload"]["variant"],
                      "progress": len(received) - 1, **final["payload"]})
    controls = [batch[-1] for batch in rows[len(normal):]]
    for msg in controls:
        WIRE["SCHEMA"].validate(msg)
    assert [msg["payload"]["code"] for msg in controls[:3]] == [
        "unsupported_version", "invalid_payload", "invalid_position",
    ], controls
    assert controls[-1]["payload"]["outcome"] == "cancelled"
    return cells


def capability(page, worker_count):
    return page.evaluate("""async ({simd, atomic, workerCount}) => {
      const supported = crossOriginIsolated && typeof SharedArrayBuffer === 'function';
      const memory = supported ? new WebAssembly.Memory({initial: 1, maximum: 1, shared: true}) : null;
      const workers = Array.from({length: supported ? workerCount : 1}, () => new Worker('/.task9-probe.js'));
      try {
        const replies = await Promise.all(workers.map(worker => new Promise((resolve, reject) => {
          worker.onmessage = ({data}) => resolve(data);
          worker.onerror = reject;
          worker.postMessage({simd, atomic, memory});
        })));
        return {isolated: crossOriginIsolated, shared: typeof SharedArrayBuffer,
                workers: replies, total: memory ? Atomics.load(new Int32Array(memory.buffer), 0) : null};
      } finally { workers.forEach(worker => worker.terminate()); }
    }""", {"simd": list(SIMD), "atomic": list(ATOMIC), "workerCount": worker_count})


def matrix(browser, dist):
    evidence = {}
    with serve(dist) as other:
        for policy in ("", "credentialless", "require-corp"):
            with serve(dist, policy, other) as origin, browser.new_context() as context:
                page = context.new_page()
                requests = set()
                context.on("request", lambda request: requests.add(request.url))
                times = startup(page, origin + "/#analysis")
                page.locator("#play").click()
                status(page, "Analysis complete")
                assert page.locator("#search-result").text_content()
                caps = capability(page, 4)
                assert caps["isolated"] == bool(policy)
                assert all(worker["simd"] == 7 and worker["isolated"] == bool(policy)
                           for worker in caps["workers"]), caps
                assert caps["total"] == (4 if policy else None), caps
                if policy:
                    assert sorted(worker["atomic"] for worker in caps["workers"]) == [0, 1, 2, 3]
                limits = capability(page, 2) if policy else None
                if limits:
                    assert limits["total"] == 2 and sorted(w["atomic"] for w in limits["workers"]) == [0, 1]
                assert page.evaluate("""async () => {
                  const route = '/.task9-session';
                  const first = await (await fetch(route, {credentials:'same-origin'})).text();
                  const next = await (await fetch(route, {credentials:'same-origin'})).text();
                  return first === 'new' && next === 'cookie';
                }""")
                assert page.evaluate("""async origin => {
                  try { await fetch(origin + '/.task9-session', {credentials:'include'}); return false; }
                  catch (failure) { return failure instanceof TypeError; }
                }""", other)
                assert all(url.startswith((origin + "/", other + "/")) for url in requests), requests
                evidence[policy or "none"] = {"startup_ms": times, "wasm_probe": caps,
                                               "two_worker_probe": limits, "same_origin_cookie": True,
                                               "cross_origin_credentialed_fetch_blocked": True,
                                               "compat_result": page.locator("#search-result").text_content(),
                                               "requests": sorted(requests)}
    return evidence


def priority_and_watchdog(browser, origin):
    with browser.new_context() as context:
        context.add_init_script(PROXY)
        page = context.new_page()
        startup(page, origin)
        page.evaluate("lab.hold = 'result'")
        page.locator("#review").click()
        page.wait_for_function("() => lab.workers[0].replies.some(text => text.includes('\"kind\":\"progress\"'))")
        page.locator("#play").click()
        page.wait_for_function("() => lab.workers.length === 2 && lab.deliver.some(record => record.index === 1)")
        assert page.evaluate("Boolean(lab.workers[0].stopped)")
        result = page.locator("#search-result")
        assert result.text_content() == ""
        stale = page.evaluate("""() => {
          const held = lab.deliver.find(record => record.index === 1);
          const genuine = JSON.parse(held.text);
          for (const [key, value] of Object.entries({request_id:'stale', game_id:'old-game',
            position_key:'a'.repeat(64), generation:genuine.generation - 1})) {
              held.deliver(JSON.stringify({...genuine, [key]:value}));
          }
          for (const payload of [{best_move: 'e2e5'}, {nodes: 4001}, {runtime_profile: 'threads'},
                                 {eval_version: 'unapproved'}]) {
              held.deliver(JSON.stringify({...genuine, payload:{...genuine.payload, ...payload}}));
          }
          // An already queued callback from the terminated worker carries the
          // new identity here, so only the transport serial can reject it.
          lab.workers[0].emit(held.text);
          return genuine.request_id;
        }""")
        page.evaluate("new Promise(requestAnimationFrame)")
        assert result.text_content() == ""
        page.evaluate("""() => {
          lab.hold = '';
          lab.deliver.find(record => record.index === 1).deliver();
        }""")
        status(page, "Analysis complete")
        assert result.text_content()

        # Review must remain queued while an acknowledged Play job owns the link.
        page.evaluate("lab.hold = 'result'; lab.deliver.length = 0")
        page.locator("#play").click()
        page.wait_for_function("() => lab.deliver.length === 1")
        page.locator("#review").click()
        assert page.evaluate("""() => lab.workers[1].posts.filter(value =>
          value.startsWith('{') && JSON.parse(value).kind === 'search').length === 2""")
        page.evaluate("lab.deliver[0].deliver()")
        page.wait_for_function("() => lab.deliver.length === 2")
        page.evaluate("lab.deliver[1].deliver(); lab.hold = ''")
        status(page, "Deep analysis complete")

        # Hold a real result past the active deadline. The UI must fail closed,
        # terminate and then accept a fresh request on a new worker.
        page.evaluate("lab.hold = 'result'; lab.deliver.length = 0")
        page.locator("#play").click()
        page.wait_for_function("() => lab.deliver.length === 1")
        status(page, "Search timed out")
        assert page.evaluate("Boolean(lab.workers[1].stopped)")
        page.evaluate("lab.workers[1].emit(lab.deliver[0].text); lab.hold = ''")
        assert result.text_content() == ""
        page.locator("#play").click()
        status(page, "Analysis complete")
        assert page.evaluate("lab.workers.length === 3")

        # Invalidation changes the position before delivering a held result.
        page.evaluate("lab.hold = 'result'; lab.deliver.length = 0")
        page.locator("#play").click()
        page.wait_for_function("() => lab.deliver.length === 1")
        page.evaluate("""() => {
          const held = lab.deliver[0];
          held.deliver();
          const fen = document.querySelector('#position');
          fen.value = '4k3/8/8/8/8/8/8/5KR1 w G - 0 1';
          fen.dispatchEvent(new Event('input', {bubbles:true}));
          const variant = document.querySelector('#variant');
          variant.value = 'chess960';
          variant.dispatchEvent(new Event('change', {bubbles:true}));
          lab.hold = '';
        }""")
        assert result.text_content() == ""
        page.locator("#play").click()
        status(page, "Analysis complete")
        assert result.text_content()

        context.set_offline(True)
        page.locator("#play").click()
        status(page, "Analysis complete")
        assert result.text_content()
        return {"priority": "live Review worker terminated; Play completed",
                "rejected_same_link_fields_or_payloads": 8, "rejected_prior_transport": True, "request_after_preempt": stale,
                "review_queued_behind_play": True,
                "active_watchdog": "dropped late result, clean next worker",
                "position_invalidation": "old result ignored after FEN/variant edit",
                "offline_resident_search": "Chess960 under browser offline mode"}


def boot_watchdog(browser, origin):
    with browser.new_context() as context:
        context.add_init_script(PROXY + "\nlab.hold = 'ready';")
        page = context.new_page()
        page.goto(origin)
        status(page, "Worker startup timed out")
        assert page.evaluate("lab.workers.length === 1 && Boolean(lab.workers[0].stopped)")
        page.evaluate("lab.hold = ''")
        page.locator("#play").click()
        status(page, "Analysis complete")
        return {"timeout_ms": page.evaluate("lab.workers[0].stopped - lab.workers[0].start"),
                "fresh_worker_after_explicit_retry": True}


def measure_cancel(browser, origin, samples):
    with browser.new_context() as context:
        context.add_init_script(PROXY)
        page = context.new_page()
        startup(page, origin)
        return cancel_samples(page, samples)


def cancel_samples(page, samples):
    return page.evaluate("""async samples => {
          const nextFrame = () => new Promise(requestAnimationFrame);
          const until = async check => {
            const deadline = performance.now() + 4000;
            while (!check()) {
              if (performance.now() > deadline) throw Error('cancellation sample timed out');
              await nextFrame();
            }
          };
          const results = [];
          for (let i = 0; i < samples; i++) {
            const worker = lab.workers.at(-1);
            const previousReplies = worker.replies.length;
            document.querySelector('#review').click();
            await until(() => worker.replies.slice(previousReplies).some(text => text.includes('"kind":"progress"')));
            const begin = performance.now();
            document.querySelector('#stop').click();
            await until(() => ['Cancelled', 'Stopped'].includes(document.querySelector('#search-status').textContent));
            const ack = performance.now() - begin;
            await until(() => lab.workers.at(-1).index > worker.index && lab.workers.at(-1).ready);
            // A search reply over the terminated link would have remained in
            // this trace even if the UI subsequently ignored it.
            const returned = worker.replies.slice(previousReplies).some(text => text.includes('"kind":"result"'));
            if (returned) throw Error('search completed before the measured cancellation');
            results.push({ack, terminate: worker.stopped - begin, recreate: lab.workers.at(-1).ready - begin});
          }
          return results;
        }""", samples)


def percentiles(values):
    ordered = sorted(values)
    return {f"p{p}": ordered[math.ceil(len(ordered) * p / 100) - 1] for p in (50, 95)}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--dist", type=Path, default=Path("target/task9-dist"))
    parser.add_argument("--wire", type=Path, default=Path("target/release/examples/task9_wire"))
    parser.add_argument("--samples", type=int, default=30)
    args = parser.parse_args()
    with serve(args.dist) as origin, sync_playwright() as automation:
        browser = automation.chromium.launch(executable_path="/usr/bin/chromium")
        cold, warm, requests, errors = [], [], set(), []
        for index in range(args.samples):
            with browser.new_context() as context:
                context.on("request", lambda request: requests.add(request.url))
                context.on("weberror", lambda error: errors.append(str(error.error)))
                page = context.new_page()
                cold.append(startup(page, origin))
                fixture = seed_game(page)
                warm.append(startup(page, origin, reload=True))
                assert read_game(page) == fixture
                if index == 0:
                    parity = execution_parity(page, args.wire)
                    live_worker = next(worker for worker in page.workers if "compat-worker" in worker.url)
                    memory_expression = (
                        "async () => (await (await import('./compat-worker.js')).default()).memory.buffer.byteLength"
                    )
                    linear_before = live_worker.evaluate(memory_expression)
                    page.locator("#play").click()
                    status(page, "Analysis complete")
                    linear_after = live_worker.evaluate(memory_expression)
        assert not errors, errors
        assert all(url.startswith(origin + "/") for url in requests), requests
        served = sorted(urlsplit(url).path for url in requests)
        assert any(path.startswith("/chess-ui-") and path.endswith(".wasm") for path in served)
        assert "/compat-worker_bg.wasm" in served
        cancel = measure_cancel(browser, origin, args.samples)
        cancel_summary = {name: percentiles([row[name] for row in cancel])
                          for name in ("ack", "terminate", "recreate")}
        assert cancel_summary["ack"]["p95"] <= 150 and cancel_summary["recreate"]["p95"] <= 500
        result = {
            "browser": browser.version, "requests": served, "native_worker_parity": parity,
            "compat_worker_linear_bytes": {"ready": linear_before, "after_play": linear_after},
            "chromium_high_water_kib": MEMORY_PEAKS(browser.new_browser_cdp_session()),
            "startup_ms": {"cold": cold, "warm": warm},
            "startup_summary_ms": {f"{kind}_{metric}": percentiles([row[metric] for row in rows])
                                   for kind, rows in (("cold", cold), ("warm", warm))
                                   for metric in ("ui", "worker")},
            "cancel_ms": cancel, "cancel_summary_ms": cancel_summary,
            "scheduler": priority_and_watchdog(browser, origin),
            "startup_watchdog": boot_watchdog(browser, origin),
            "profiles": matrix(browser, args.dist),
        }
        browser.close()
    print(json.dumps(result, indent=2))


if __name__ == "__main__":
    main()
