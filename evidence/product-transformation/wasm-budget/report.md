# Owner-authorized WASM policy revision · 16 December 2026

The accepted reference is 7e98c8f. Before changing limits we ran the old checker on the retained offline and connected outputs and rebuilt both with locked production Trunk. The [PT-07 inventory](../pt07/bundles.json) supplies the immutable reference. This revision changes measurement and qualification tooling. It adds no production dependency, module, feature, deployment or PT-08 work.

## Production sizes in bytes

Each delta compares Brotli quality 11 with the accepted checkpoint. Raw and gzip level 9 deltas were also zero. Each maximum is inclusive. Current definitions live in [§11.3](../../../CONTRACTS/11-runtime-distribution.md) and the [policy input](../../../CONTRACTS/wasm-budgets.json). This table records the particular decision made for this revision.

| Component or profile | Previous cap | Revised cap | Raw | Gzip | Brotli | Used | Remaining | Delta | State |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---|
| UI | 870,400 | 1,310,720 | 4,032,664 | 1,190,150 | 866,574 | 66.11% | 444,146 | 0 | Healthy |
| Engine worker | 768,000 | 768,000 | 6,432,661 | 617,225 | 263,821 | 34.35% | 504,179 | 0 | Healthy |
| Account | 458,752 | 458,752 | 239,589 | 98,925 | 82,858 | 18.06% | 375,894 | 0 | Healthy |
| Future multiplayer | None | 524,288 | — | — | — | — | — | — | Absent |
| Offline WASM | 2,097,152 | 2,097,152 | 10,465,325 | 1,807,375 | 1,130,395 | 53.90% | 966,757 | 0 | Healthy |
| Connected WASM | 2,097,152 | 3,145,728 | 10,704,914 | 1,906,300 | 1,213,253 | 38.57% | 1,932,475 | 0 | Healthy |

The former shared allowance was enforced as an account cap in PT-07. The former aggregate cap applied to both packages. Under the old policy the UI used 99.56% with 3,826 bytes left. The new UI cap adds 440,320 bytes of capacity. The account module stays independently initialized and adds 82,858 Brotli bytes of mandatory WASM to a connected install. The complete install including JS, CSS, manifests, icons and worker is 1,176,479 bytes Brotli offline and 1,267,678 connected. Only the WASM files count toward the WASM limits.

## Gate inventory and decision

* Contracts 11 and 12 own distribution and runtime gates. Tasks 9, 27 and 30 and the UX-10 checklist now refer to the policy. The task manifest, DAG, acceptance IDs and seven schemas remain unchanged. Structural QA checks the new policy alongside the specification.
* The Node checker preserves Trunk inventory and import validation, packaged manifest hashes and ablation comparisons. It identifies each module, reports raw/gzip/Brotli, deltas, utilization and headroom, and checks the offline subset even in a connected release. The classifier uses exact byte comparisons. Warning begins at 80%, Critical begins at 95%, and Exceeded begins strictly above 100%. CI retains the job summary and fails on Exceeded. Tests cover all boundaries, malformed inventories, duplicate modules, profile drift and an actual over-limit CLI invocation.
* The Task 9, 10, 17 and 19–23 evidence scripts, Task 20 and 21 PowerShell gates and UX qualification script previously duplicated or disagreed about the limits. They now consume the common result or propagate its exit code. Task 17 had compared all install assets to the WASM total. It now reports the install separately. The old six-file Task 9 count now includes the shared stylesheet. Task 1, 16, 27 and 29 summaries carry the current utilization. Historical measurements, including the failed size experiment, remain under their original rules.
* Web CI runs the size tests and checks raw Trunk, packaged offline and packaged connected artifacts. Native CI checks the embedded frontend. The manual Task 29 workflow checks the offline frontend before packaging. Server and security jobs keep their independent authority and production-graph checks. Task 12's compressed corpus/asset budget, native IPC frame bound, engine memory and storage limits are separate and unchanged.
* Retain the real production baselines and investigate growth and initialization independently. Future increases require a separate explicit owner decision. Roll back this revision by reverting the policy and checker together and requalifying under the former limits. There is no data migration.

## Reproduction and runtime

The [production inventories](bundles.json), [job summary](job-summary.md), [commands](commands.json) and [local logs](checks.txt) cover old and new measurements. The host was Windows 11 Pro, Core i5-12450H, 32 GiB, rustc 1.100.1, Node 26.15.0 and Chromium 160. Use the [build and measurement commands](../../../docs/product-transformation/performance.md). The exact origin for packaging was loopback HTTPS on port 8443. The live account test pinned a disposable origin and certificate. The original commands used PowerShell and the logged durations round to seconds. The summary step captured GITHUB_STEP_SUMMARY to a local file. The [validation script](validation-script.txt) ran from target/bdvalidate.py against the staged source and the recorded target outputs.

| Metric | Before | Revised | Unchanged requirement |
|---|---:|---:|---|
| Cached offline readiness p95 | 383.31 ms | 376.04 ms | ≤1,000 ms desktop |
| Input to paint p95 | 34.61 ms | 34.54 ms | ≤100 ms |
| Cancellation acknowledgement p95 | 39.23 ms | 34.12 ms | ≤150 ms |
| Worker recreation p95 | 220.29 ms | 220.82 ms | ≤500 ms |
| Frame interval p95 | 16.67 ms | 16.67 ms | 60 Hz reference |
| Cold offline process restart | 482.90 ms | 434.38 ms | Single observation |
| Four simultaneous reloads p95 | 550.69 ms | 354.47 ms | Separate contention probe |

Each primary latency series used 30 samples. Both frame checks had zero intervals above 25 ms over 60 frames. An additional installed standalone launch without the server reached the worker and database in 617.05 ms. The separate arena smoke observed a full two-click move through Playwright in 184.7 ms. That single sample includes two locator actions and a move-list assertion. The paint threshold applies to the dedicated 30-sample paint series.

In the first eight pairs median reload moved from 203 to 210.5 ms and main-thread CPU from 246.30 to 262.28 ms. To investigate, repeat both path orders and keep all runs. Across [32 alternating pairs](performance.json), median reload was 203.5 versus 203.0 ms and main-thread time 240.20 versus 240.00 ms. Median retained JS heap was 2,118,968 versus 2,116,410 bytes. The maximum observed JS heap sample moved from 3,153,076 to 3,154,912 bytes. These samples do not establish the peak memory of a whole device. Median board interaction over two frames was 33.45 versus 33.20 ms. All 14 offline and 19 connected files matched the reference SHA-256 inventory. Both measurements used the same product bytes. Host load varied, including other concurrent checks. No speedup is claimed.

Retain the [original 1,046.3 ms p95 miss](../refinement/report.md) and [PT-07 simultaneous-load outliers](../pt07/report.md). These remain scheduling and slow-tail risks. The separate probes here include one and four tabs, 30 alternating blocks and 120 independent time origins per package. They do not recreate all past load conditions. No runtime threshold was changed.

## Evidence impact under §12.4

The [scope record](scope.json) identifies the exact tested staged tree by baseline commit plus binary diff hash, paths and new scope and specification fingerprints. The check excluded evidence from content identity. It compared all 25 retained originals, their historical specifications, artifacts, manifest IDs and linked prerequisite hashes. The PT-07 verifier ran on the unmodified accepted checkout before policy edits. Its 17 supplemental prerequisite results and 68 consumed acceptance groups were checked with their original source and evidence, along with the PT-07 artifact hashes. The original specification digest begins 5ec15d3d. The new digest begins 1e486452. All historical scopes differ. They remain historical. The revised measurements and reruns here supply new evidence for the affected budget boundary only.

* Tasks 1 and 9 and all client build consumers share the new production gate. The browser, PWA, distribution and Task 29 frontend checks require fresh size results. Task 30 must use the new offline and connected reports on final artifacts. Native package and full release qualification are still outstanding.
* No runtime code, pinned dependency, release profile, schema, protocol or permission changed. The graphs for 11 profiles were identical before and after. The production union covers 483 package identities. The offline UI excludes chess-connect. The separate account graph excludes chess-bot, chess-store and server dependencies. No startup account request occurred. The existing rsa lockfile finding remains inactive in these graphs. Keep the live CI security check and the [prior advisory analysis](../pt07/report.md).
* Host checks, strict Clippy, 93 workspace tests, native store, explicit WASM profiles, actual startup, watchdog, geometry, 150 viewport checks, accessibility, Review, Analysis, Study, 20 review cycles, offline storage and update rollback ran locally. The first arena invocation failed structural QA while its newly linked report was still being written. The same suite passed after the report existed. The failure log remains in the command history.
* Real PostgreSQL and TLS/WSS tests covered auth, rejection, revocation, recovery, server clocks, both variants, rollback, restart, receipts and independent ratings. Those results provide regression coverage for the existing implementation. No staging or public service was enabled. The separate Task 29 manual packaging workflow, native Linux GUI and physical Android were not run. Browser layout results confer no native platform qualification.

See the [revision result and artifact hashes](result.json). The next product package requires separate authorization. PT-08 remains unstarted.
