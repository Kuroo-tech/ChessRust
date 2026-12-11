# Task 9 adaptive runtime and worker protocol

**Status `accepted-with-disabled-capabilities`.** Compat is the shipped single-worker scalar WASM profile. SIMD128, WASM threads and native acceleration remain disabled. Task 10 is next eligible.

## Pre-flight verification

The checkout started clean on `work` at `b33045cbabdd14005c32099175f217f8d012ada3da6e9eb8b50c01fc1bf496e7`. The audit validated Tasks 6–8 and their dependency links, reports, retained artifact hashes and original scope/specification fingerprints. Task 6 reproduced under its documented historical file modes. The three engine paths changed by Task 8 matched the recorded impact. The pre-edit Rust smoke passed 56 tests. Specification checks and all Chromium tests used the external Python environment at `/home/ubuntu/Projects/chessrust-venv/bin/python`. [Prerequisite audit](logs/prerequisite.log) · [Pre-edit smoke](logs/smoke-preflight.log.gz) · [Pre-edit spec check](logs/spec-preflight.log)

Task 9 changes the locked UI dependency edges and the core, engine, UI and build paths that consume the wire protocol. It adds serde's raw-payload feature to the existing serde_json dependency and introduces no package version. The engine still uses `scalar-search-1` and `scalar-hce-1`. Re-running the Task 6 native/WASM regression reproduced all 63 historical lines. Task 8 ranked pins and cache namespace tests passed again under the workspace gate. The result scope includes the prerequisite closure, shared build inputs, and the added protocol, worker, UI and verification sources. [Scope and receipts](result.json) · [Scalar regression](logs/scalar-regression.log)

## Acceptance groups

| Group | Status | Evidence |
| --- | --- | --- |
| 09-A | Pass | Real Chromium worker handshake, live cancellation, Play priority, stale transport/identity rejection, startup and active watchdogs. The schema corpus passed 39 positive, 81 structural negative, five raw malformed/duplicate/oversize and seven semantic negative cases. [Browser traces](logs/chromium.log) · [Wire tests](logs/wire.log) |
| 09-B | Pass | Seventeen fixed-node fixtures matched between the native Rust reference and Chromium worker apart from elapsed time. All 17 also matched the x86_64 Android emulator's native scalar executable. Optional profiles disabled after browser capability probes. [Browser traces](logs/chromium.log) · [Android engine](logs/android-engine.log) |
| 09-C | Pass | Separate release modules and independent Cargo graphs. The measured six-file bundle fit each WASM allocation. The browser exercised IndexedDB and completed a Chess960 job on its resident worker in offline mode. [Bundle](logs/artifacts.log) · [UI graph](logs/graph-ui.log) · [Worker graph](logs/graph-worker.log) |
| 09-D | Pass | Compat ran without COOP/COEP and under `credentialless` and `require-corp`. Same-origin cookie handling worked and credentialed cross-origin reading failed. [Isolation matrix](logs/chromium.log) · [Purity](logs/purity.log) |

## Protocol and runtime

The Rust adapter accepts closed v1 search, progress, result, error and cancel messages. It caps the encoded input at 1 MiB, requires explicit nulls for nullable schema fields, rejects unknown and duplicate keys, and enforces safe integer ranges. A three-frame bootstrap confirms protocol, engine and evaluator versions before the first job. Search identity hashes the variant, canonical initial FEN and complete canonical UCI history. The worker replays the legal path and rejects continuation after an automatic terminal position. The UI checks the active transport and all four identity fields, expected profile and engine versions, monotonic progress, deadline, legal results and PVs before publishing an answer. The UI shows a search suggestion for the entered FEN. Game commands, Review classification and ranked execution remain in their owning tasks.

The scheduler has one active job and one pending slot each for Play and Review. Play interrupts active Review and is picked first from the waiting slots. Search replacement and position edits invalidate the active identity. Stop uses worker termination, then creates a new worker. A typed cancel message is best effort on the old transport, and browser termination is the cancellation boundary for synchronous search. A 2.5 s startup watchdog and a 10 s upper job watchdog apply. The UI and worker sample browser monotonic time translated by `performance.timeOrigin`. The remaining time decreases during startup and replay, timed results arriving after the cutoff are discarded, and an expired job is never retried implicitly. [Runtime scenarios](logs/chromium.log)

The compat worker uses one search and a fresh TT per job. Requests with thread caps of 1, 2 and 4 produced identical fixed-node results. A one-node job returned exactly one visited node and a legal partial fallback. The 17 cross-runtime fixtures covered both variants, orthodox and overlapping Chess960 castling, en passant, all four capture promotions, repetition and mate. The matched fixtures used a 3,200-node limit, depth cap 4 and a 1,310,720-byte memory cap. [Wire and budget tests](logs/wire.log) · [Cross-runtime fixtures](logs/chromium.log)

## Runtime profile and isolation matrix

| Browser policy | SIMD128 module | Shared atomic Wasm probe | Shipped search |
| --- | --- | --- | --- |
| No COOP/COEP | Instantiated and executed | Shared buffer unavailable | Compat |
| COOP same-origin + COEP credentialless | Instantiated and executed | Four-worker and two-worker probes passed | Compat |
| COOP same-origin + COEP require-corp | Instantiated and executed | Four-worker and two-worker probes passed | Compat |

The SIMD probe executed a vector instruction in a real worker. The shared Wasm probe used one memory page and an atomic increment to confirm that all four workers, and separately both workers in the two-worker case, operated on the same buffer. These were development capability probes. Neither is a search engine performance result. No SIMD search kernel, aggregate shared search or packaged native engine bridge qualified. Compat remained selected in every matrix cell, including the unisolated build. The two-worker capability case ran in desktop Chromium. The Android emulator ran the native scalar protocol tests. Android Chrome remained at first-run setup, so Android browser/WebView testing and physical thermal work are **NOT RUN**. [Probe logs](logs/chromium.log) · [Android engine](logs/android-engine.log) · [COEP semantics](https://developer.mozilla.org/en-US/docs/Web/HTTP/Reference/Headers/Cross-Origin-Embedder-Policy)

The actual app traffic was limited to its loopback static assets. Isolation tests used a separate loopback origin to confirm the cross-origin denial and a local fixture to check same-origin HttpOnly cookie handling. The harness used a hash for Trunk's generated inline startup, local worker sources and exact test origins, with no CORS or Origin override. The account and game service integration remains in its owning tasks. Offline evidence covers browser search on the resident worker with networking disabled and local startup from bundled assets. Installed service-worker caching belongs to Task 27. [Browser requests and session fixtures](logs/chromium.log)

## Startup, cancellation and bundle

Thirty cold samples, 30 warm samples and 30 in-flight Review cancellations ran on CPU 0 of an Intel Core i5-12450H with Chromium 160.0.8195.19 and the locked release build. The old Task 8 feasibility bundle was exercised on the same host as a reference. Its probe and headers differ from the current unisolated worker test, so the startup comparison is descriptive. The current compat worker reserved 4,915,200 bytes of linear memory after bootstrap and 5,701,632 bytes after a Play search. [Environment](logs/environment.log.gz) · [Current measurements](logs/chromium.log) · [Task 8 browser reference](logs/legacy-ui-browser.log)

| Measurement | p50 ms | p95 ms |
| --- | ---: | ---: |
| Cold UI | 99.50 | 110.10 |
| Cold worker ready | 88.40 | 113.10 |
| Warm UI | 47.80 | 59.20 |
| Warm worker ready | 60.60 | 67.90 |
| UI cancellation observed | 31.40 | 48.10 |
| Termination issued | 0.00 | 0.20 |
| Replacement worker ready | 196.40 | 261.60 |

Cancellation samples started after progress. The harness observed termination, rejected results from the retired transport and awaited the replacement handshake. It measured acknowledgement at the next observed UI update. The boot watchdog fired at about 2,513 ms during a delayed handshake. The active watchdog test withheld an actual worker reply and verified retirement, stale rejection and recovery on a fresh request. [Raw samples and scenarios](logs/chromium.log)

| Shipped file | Raw bytes | Gzip bytes | Brotli bytes |
| --- | ---: | ---: | ---: |
| `chess-ui-72e20acc5ef338c_bg.wasm` | 1,569,189 | 255,441 | 180,131 |
| `chess-ui-ac84fa651605dcd9.js` | 43,566 | 7,793 | 6,712 |
| `compat-worker_bg.wasm` | 4,161,327 | 347,381 | 136,965 |
| `compat-worker.js` | 12,131 | 3,254 | 2,896 |
| `compat-worker_loader.js` | 51 | 67 | 55 |
| `index.html` | 869 | 558 | 415 |
| Total WASM | 5,730,516 | 602,822 | 317,096 |
| Full install | 5,787,133 | 614,494 | 327,174 |

The Brotli allocations used 175.91 of 850 KiB for UI, 133.75 of 750 KiB for the compat worker and 0 of 448 KiB for other mandatory WASM. Relative to Task 8's feasibility bundle, total Brotli WASM increased by 142,765 bytes. Every file is included once, and no model, corpus, second engine or optional binary is shipped. [Asset hashes and sizes](logs/artifacts.log) · [Task 8 asset reference](logs/legacy-artifacts.log)

## Quality, purity and rollback

All AGENTS §4 commands, explicit host/Web/WASM profiles, Linux Tauri all-target checking with the measured assets, Windows GNU and both Android engine target checks, locked production Trunk, and semantic result validation passed. The schema parity corpus is included in CI. Pure Rust owns request validation and engine execution. JavaScript in shipping files consists of generated Trunk/wasm-bindgen code. There are no new account requests, rating effects, data permissions or stored-schema changes. Reverting Task 9 and rebuilding both Trunk modules restores the Task 8 entry point. [Command receipts](result.json) · [Purity and local assets](logs/purity.log)
