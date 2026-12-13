"""Exercise the Rust storage contract in Chromium with real IndexedDB and a CDP quota."""
import json
import sys
from pathlib import Path
from runpy import run_path
from time import perf_counter, sleep
from tempfile import TemporaryDirectory

from playwright.sync_api import sync_playwright

serve = run_path("scripts/task12-browser.py")["serve"]
PAGE = """<!doctype html><meta charset="utf-8"><title>Repository conformance</title>
<script type="module">
import init, * as store from "./task15_repository.js";
await init();
window.store = store;
</script>
"""


def main():
    directory = Path(sys.argv[1])
    (directory / "index.html").write_text(PAGE)
    with serve(directory) as origin, sync_playwright() as playwright, TemporaryDirectory() as profile:
        executable = None if sys.platform == "win32" else "/usr/bin/chromium"
        context = playwright.chromium.launch_persistent_context(profile, executable_path=executable)
        hits = []
        context.on("request", lambda request: hits.append(request.url))
        page = context.pages[0]
        page.goto(origin)
        page.wait_for_function("window.store")
        context.set_offline(True)
        offline_start = len(hits)
        start = perf_counter()
        assert page.evaluate("store.run_repository()") == 1005
        elapsed = round((perf_counter() - start) * 1000, 2)
        assert page.evaluate("store.reopen_repository()") == 1005
        client = context.new_cdp_session(page)
        client.send("Storage.overrideQuotaForOrigin", {"origin": origin, "quotaSize": 3145728})
        print("Quota override:", client.send("Storage.getUsageAndQuota", {"origin": origin}))
        # Let IndexedDB refresh its cached bucket space after the override.
        sleep(35)
        quota = page.evaluate("store.quota_write()")
        assert quota == "Capacity", (quota, page.evaluate("navigator.storage.estimate()"))
        client.send("Storage.overrideQuotaForOrigin", {"origin": origin})
        assert page.evaluate("store.reopen_repository()") == 1005
        databases = page.evaluate("indexedDB.databases()")
        assert databases == [{"name": "chess_rust_db", "version": 1}], databases
        await_abort = """()=> new Promise((resolve, reject) => {
          const request = indexedDB.open('chess_rust_db', 2);
          request.onupgradeneeded = () => {
            request.result.deleteObjectStore('repository');
            request.transaction.abort();
          };
          request.onsuccess = () => reject(new Error('upgrade unexpectedly committed'));
          request.onerror = () => resolve(request.error.name);
          request.onblocked = () => reject(new Error('upgrade blocked'));
        })"""
        assert page.evaluate(await_abort) == "AbortError"
        assert page.evaluate("store.reopen_repository()") == 1005
        assert hits[offline_start:] == []
        assert all(hit.startswith(origin + "/") for hit in hits)
        context.set_offline(False)
        page.reload()
        page.wait_for_function("window.store")
        assert page.evaluate("store.reopen_repository()") == 1005
        backup = page.evaluate("store.export_history()")
        with serve(directory) as restore_origin:
            assert origin != restore_origin
            restored = context.new_page()
            restored.goto(restore_origin)
            restored.wait_for_function("window.store")
            context.set_offline(True)
            assert restored.evaluate("backup => store.import_history(backup)", backup) == 1005
            assert restored.evaluate("store.reopen_repository()") == 1005
            context.set_offline(False)
            restored.close()
        assert page.evaluate(
            "Promise.all([store.competing_write('First'), store.competing_write('Second')])"
            ".then(results => results.sort())"
        ) == ["Conflict", "committed"]
        assert page.evaluate("""async () => {
          const storage = navigator.storage;
          Object.defineProperty(storage, 'getDirectory', {
            configurable: true, value: () => Promise.reject(new DOMException('unavailable', 'NotSupportedError')),
          });
          try { return await store.derived_cache_fallback(); }
          finally { delete storage.getDirectory; }
        }""")
        assert page.evaluate("store.rich_repository()") > 256000
        assert page.evaluate("""async () => {
          const descriptor = Object.getOwnPropertyDescriptor(window, 'indexedDB');
          Object.defineProperty(window, 'indexedDB', {configurable: true, value: undefined});
          try { return await store.opened_capability(); }
          finally {
            if (descriptor) Object.defineProperty(window, 'indexedDB', descriptor);
            else delete window.indexedDB;
          }
        }""") == "RamOnly"
        await_upgrade = """()=> new Promise((resolve, reject) => {
          const request = indexedDB.open('chess_rust_db', 2);
          request.onsuccess = () => { request.result.close(); resolve(true); };
          request.onerror = () => reject(new Error(request.error.name));
        })"""
        assert page.evaluate(await_upgrade)
        assert page.evaluate("store.opened_capability()") == "Version"
        print(json.dumps({
            "chromium": page.evaluate("navigator.userAgent"), "suite_ms": elapsed, "reopened_games": 1005,
            "indexed_db": databases, "quota": "Capacity", "migration_abort": "schema 1 reopened",
            "egress": 0,
        }))
        context.close()


if __name__ == "__main__":
    main()
