# Performance engineering

The [production WASM policy](../../CONTRACTS/11-runtime-distribution.md) governs Trunk, offline PWA, native frontend and connected builds. Its [JSON input](../../CONTRACTS/wasm-budgets.json) is authoritative. The [policy revision evidence](../../evidence/product-transformation/wasm-budget/report.md) compares the same release profiles against 7e98c8f.

From the repository root run the following with fresh output directories.

```sh
trunk build --release --locked --dist target/measure-dist
trunk build account.html --release --locked --dist target/measure-account
python -B scripts/package-pwa.py target/measure-dist target/measure/site
python -B scripts/package-pwa.py target/measure-dist target/measure/connected --account target/measure-account --origin https://127.0.0.1:8443
node --test scripts/wasm-budget.test.mjs
node scripts/task1-bundles.mjs --profile=offline target/measure-dist
node scripts/task1-bundles.mjs --profile=offline target/measure/site
node scripts/task1-bundles.mjs --profile=connected target/measure/connected
```

Each command measuring files emits JSON with per-file hashes and sizes. The `full.budget` object records each applicable component and total, utilization, remaining bytes, status and raw/gzip/Brotli deltas. GitHub Actions writes the same statuses and Brotli deltas to the job summary. Preserve Warning and Critical rows in qualification reports. Investigate growth by component and import graph. An Exceeded row fails the process even when the combined package fits. The connected gate also checks the offline subset. Full install bytes remain separate from WASM totals.

Keep the accepted reference inventory immutable. Changes to the limits require prior product-owner authorization, documented impact and before/after measurements. Verify fresh builds, actual offline startup, frame and input latency, cancellation, isolation, dependency and storage gates independently. The following PT-06B measurements and verdicts remain historical.

## PT-06B

All measurements compare clean production Trunk builds (`trunk build --release --locked`) of baseline commit **`54254dc`** vs the rebuilt working tree in headless Chromium `160.0.8195.19` on Windows using `scripts/product-perf.py` (10 alternating paired contexts per variant, explicit `HeapProfiler.collectGarbage` before retained heap sampling). Raw data: [perf-paired.json](../../evidence/product-transformation/rebuild/logs/perf-paired.json).

## 1. Root-cause diagnosis of `54254dc` regression

Baseline `54254dc` mounted Play, Bot Roster, Library/Games, Analysis, and Settings views simultaneously in one document flow, instantiating multiple reactive subscriptions and eager DOM subtrees on cold startup even before navigation (`main_task_ms` median `80.37 ms`, retained JS heap `2.55 MB`). Furthermore:

- Generic `core::slice::sort` across tiny Rust/WASM slices, duplicated `serde_json::from_slice`/`to_vec` instantiations, unboxed async Futures in `chess-store::web`, and `rexie`/`idb` in `legacy_practice()` pushed `chess-ui` WASM size above the `870,400 B` (`850 KiB`) Brotli budget when adding the new UI.
- Unconditional `popstate` + `hashchange` signal updates caused double workspace remounts on programmatic navigation (`#library` / `#study`).

## 2. Optimizations applied

1. **Lazy route-aware workspace mounting** (`crates/chess-ui/src/{router.rs,web.rs}`): Persistent services (`Arena`, `Settings`, `Audio`, `CompatWorker`) stay mounted once at shell root while only the active destination renders its workspace subtree. Added equality guard in `Router::sync`.
2. **Direct `web_sys` IndexedDB migration** (`crates/chess-store/src/web.rs`): Replaced `rexie` (`0.6.2`) / `idb` (`0.6.5`) in `legacy_practice()` with direct typed `web_sys::IdbDatabase` / `PendingRequest` helpers matching `IndexedDb::read`, eliminating 68.8 KB raw / 113 functions of `rexie`+`idb` glue from WASM.
3. **Monomorphization trimming**: Replaced 6 small-slice `sort_by` calls with compact insertion sorts, consolidated JSON helpers (`chess-core`, `chess-store`), and boxed internal async boundaries (`#[inline(never)]` `Pin<Box<dyn Future>>`) in `chess-store::web`.

## 3. Paired benchmark comparison (`54254dc` vs rebuild)

| Metric (10 alternating pairs, Chromium 160) | Baseline `54254dc` Median (p95) | Rebuild Median (p95) | Delta (Median) |
|---|---:|---:|---:|
| Cold startup (`#worker` ready) | 188.00 ms (250.00 ms) | **172.00 ms** (235.00 ms) | **-8.5%** |
| Warm reload (`#worker` ready) | 109.00 ms (125.00 ms) | **78.00 ms** (94.00 ms) | **-28.4%** |
| Main-thread task CPU (`TaskDuration`) | 80.37 ms (90.98 ms) | **43.01 ms** (55.99 ms) | **-46.5%** |
| Retained JS heap (`Runtime.getHeapUsage`) | 2,553,112 B (2,555,424 B) | **2,090,008 B** (2,092,632 B) | **-18.1%** (`-463 KB`) |
| Peak JS heap (`JSHeapUsedSize`) | 6,490,770 B (7,949,580 B) | **4,536,752 B** (4,592,692 B) | **-30.1%** |
| Nav switch two-frame paint (`#games`/`#library`) | 28.75 ms (30.80 ms) | **29.15 ms** (31.90 ms) | `+0.40 ms` (~2 frames) |
| Board move two-frame paint (`e2`->`e4`) | 27.05 ms (28.00 ms) | **27.15 ms** (31.40 ms) | `+0.10 ms` (sub-2-frame) |

## 4. Production bundle comparison & budgets

Measured cleanly via `node scripts/task1-bundles.mjs` (excluding `.trunk-lock`):

| Asset / Bundle | Baseline `54254dc` | Rebuild (with CSS fix) | Budget / Status |
|---|---:|---:|---|
| `chess-ui` WASM raw / Brotli | 3,845,909 B / 806,209 B | 4,014,708 B / **862,291 B** | `<= 870,400 B` (**PASS**, +8,109 B headroom) |
| `compat-worker` WASM raw / Brotli | 6,468,506 B / 268,524 B | 6,432,661 B / **263,821 B** | `<= 768,000 B` (**PASS**, -4,703 B saved) |
| Combined WASM Brotli | 1,074,733 B | **1,126,112 B** | `<= 2,097,152 B` (**PASS**) |
| UI JS glue raw / Brotli | 72,637 B / 9,985 B | **67,273 B** / 9,443 B | `-5,364 B` raw saved |
| Stylesheet `opponents.css` raw / Brotli | 30,295 B / 6,585 B | **50,559 B** / 9,145 B | Full design system + dark/light tokens |
| PWA offline `metrics()` (`task27-browser.py`) | 0 / 60 frames > 25 ms | **0 / 60 frames > 25 ms** | `p50 16.66 ms`, cached worker `p50 141.1 ms / p95 153.1 ms` |
