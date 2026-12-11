# Task 8 evaluation qualification

**Status `accepted-with-disabled-capabilities`.** Standard and Chess960 retain `scalar-hce-1` as the complete evaluator. The bishop-pair tuning candidate failed the qualification screen. Compact NNUE remains disabled. Task 9 is the next eligible task.

## Pre-flight verification

The checkout started clean on `work` at `fad6c6c66d155fe51d365087043349de4d5303ff5e6b079ca609f124964489`. The audit verified Tasks 6 and 7 against the schema and manifest, checked their reports, prerequisite links and all retained artifacts, and reproduced both scope and specification fingerprints. Task 6 used its documented historical file modes. Task 7 reproduced under the current modes. The external Python environment passed the structural gate, and the pre-edit Rust smoke passed 53 tests. Historical generated files from the transitive dependencies were missing or superseded at their original paths. Their committed reports, hashes and retained logs passed. [Prerequisite audit](logs/prerequisite.log) · [Pre-edit smoke](logs/preflight-smoke.log.gz) · [Spec gate](logs/spec.log)

Task 8 changes three paths in the prior scope closure, `eval.rs`, `matchmaking.rs` and `search/mod.rs`. The HCE arithmetic, phase weights, PositionDelta consumer and search algorithm remain the same. The changes add evaluator selection, snapshot and anchor checks, and version metadata for cache lookup. Task 6 search and Task 5 admission tests reran on the affected code. A cross-runtime trace also reproduced the Task 7 scalar result. The spec, lockfiles, platform glue and dependency declarations are byte-identical to the parent. The result fingerprints the parent, the actual pre-commit source tree and proposed source diff. Its scope includes the prerequisite closure, new benchmark and test sources, and shared toolchain, features and build inputs. [Source fingerprints](result.json) · [Rust tests](logs/workspace-test.log.gz) · [Graphs and shipped-file audit](logs/graphs.log)

## Acceptance groups

| Group | Status | Evidence |
| --- | --- | --- |
| 08-A | Pass | A grouped CC0 screen rejected the tuned candidate. Independent tactical and match diagnostics exercised the retained baseline. [Screen](logs/tuning-final.log) · [Reference games](logs/reference.jsonl) |
| 08-B | Pass | NNUE disabled. The fallback tests exercised absent weights, corrupt bytes and an unexpected asset for scalar. [Asset review](logs/provenance.log.gz) · [Rust tests](logs/workspace-test.log.gz) |
| 08-C | Pass | Native and dedicated-worker Chromium before-and-after measurements, actual Android emulator execution, Trunk asset inventory and fixed-budget reference games. [Metrics](metrics.json) · [Android](logs/android-runtime.log) |
| 08-D | Pass | Each job fixes the evaluator before work starts and allocates a fresh TT. Both variants exercised ranked and local evaluator versions, an unavailable ranked pin, and Review cache misses when the evaluator or model identifier changes. [Rust tests](logs/workspace-test.log.gz) · [Graphs](logs/graphs.log) |

The scalar policy revision is `1` and takes no model asset. Missing and unqualified model requests select HCE before local search allocation. Asset bytes are rejected without parsing. Ranked AI selection offers practice when no eligible anchor matches the supported evaluator and model, and the immutable ranked snapshot resolves the same supported pin on subsequent turns. A mismatched pin is rejected. Review gets the complete hashable engine, evaluator, model and book tuple for its cache key. The test verifies a cache miss after a version change. Persisted Review caching and the server-rated executor have separate owning tasks.

## Benchmark and qualification

The predeclared experiment sampled 1,500 eligible games per variant from Lichess CC0 exports. The deterministic 60/20/20 split grouped all positions from each game. Canonical positions and color mirrors were checked for overlap across sets and against the separately authored tactics and paired reference trajectories. One malformed Chess960 game was skipped before sampling. The 5,679 retained positions used game outcome from the side to move as the label. The objective was mean squared error on the fixed expected-score transform `1 / (1 + 10^(-cp/400))`. Training chose a 20 cp bishop-pair term from six values including zero. Validation loss rose 0.089% in Standard and fell 0.530% in Chess960, below the preset 1% threshold in each variant. Held-out game-group bootstrap estimated a 95% loss-reduction interval of [−0.000601, +0.000689]. The candidate stayed at the screening stage. [Plan](benchmark-plan.md) · [Raw tuning metrics](logs/tuning-final.log) · [Lichess export rights](https://database.lichess.org/)

No compact weight artifact met the compatibility and provenance requirements for ChessRust. Stockfish 17.1's reference engine uses its architecture-specific small net in a dual-network evaluator with selection and rechecks. Its CC0 weight notice establishes distribution terms. This experiment did not establish a provenance-complete standalone candidate for the ChessRust evaluator. The Stockfish package ran as a development reference. NNUE asset parsing, incremental and king-bucket refresh tests, SIMD inference parity and NNUE strength measurements were inapplicable with the capability disabled. No model bytes are in the bundle. [Reference provenance](logs/provenance.log.gz) · [Stockfish 17.1 evaluator](https://github.com/official-stockfish/Stockfish/blob/sf_17.1/src/evaluate.cpp) · [Architecture history](https://official-stockfish.github.io/docs/nnue-pytorch-wiki/docs/nnue_architecture_history.html)

The baseline solved eight authored mate and queen-capture cases across both colors and variants. Stockfish agreed on all eight. Each match regime used six color-reversed opening pairs, half from each variant. The fixed-node budget was 1,200 nodes per move. The fixed-time budget was nominally 3 ms per move. Unfinished games at the 64-ply cap are recorded as unresolved. The conservative paired 95% score intervals include the full outcome range for unresolved games. [Reference results](logs/reference.jsonl) · [Sample counts and intervals](metrics.json)

| Regime | Standard W/D/L/U | Chess960 W/D/L/U | Combined 95% score interval |
| --- | --- | --- | --- |
| Fixed node | 0/0/2/4 | 0/0/5/1 | 0.00–0.97 |
| Fixed time | 0/0/2/4 | 1/0/2/3 | 0.00–1.00 |

The completed games and the sample size support no Elo estimate. The table below reports warm p50/p95 search times in milliseconds at 12,000 nodes. Desktop runs used CPU 0 on the same i5-12450H, Rust 1.100.1 locked release, one search thread, and one first run plus 30 repeats. The TT allocation was 262,120 bytes and total search reservation was 1,310,696 bytes. The 35 ms regime, completed depths, nodes, first-search times and TT hits are available with the machine-readable metrics. [Environment](logs/environment.log.gz) · [Metrics](metrics.json)

| Position | Native before | Native final | Chromium before | Chromium final | Android emulator final |
| --- | ---: | ---: | ---: | ---: | ---: |
| Standard | 5.15 / 5.44 | 5.13 / 5.74 | 7.25 / 9.90 | 8.05 / 10.10 | 5.18 / 5.94 |
| Chess960 #333 | 5.19 / 5.75 | 5.33 / 6.20 | 7.50 / 9.20 | 8.35 / 8.90 | 5.54 / 5.95 |
| Kiwipete | 5.51 / 6.42 | 5.49 / 5.85 | 7.80 / 8.60 | 8.10 / 8.70 | 5.18 / 5.71 |

All 63 trace lines matched the historical scalar, native, Chromium and Android runs. The final native probe peaked at 6,744 KiB RSS, Chromium used 5,701,632 bytes of worker linear memory, and the Android API 35 x86_64 engine probe peaked at 7,544 KiB RSS. The emulator's process launch plus zero-node search measured 3.35 / 5.70 ms p50/p95. Representative physical Android thermal/power and packaged WebView startup were **NOT RUN**. The emulator thermal service reported a simulated sensor. [Chromium worker](logs/browser.log) · [Android samples](logs/android-runtime.log) · [Probe binary sizes](logs/probe-sizes.log)

The six production Trunk files have identical hashes before and after. Total WASM size is 2,184,076 raw, 277,018 gzip and 174,331 Brotli bytes. The production Chromium smoke exercised UI, worker, and IndexedDB over loopback, yielding cold p95 of 120.20 ms for UI and 121.10 ms for the worker over 30 samples. The bundle check initially saw a generated Trunk lock file. Moving the lock out of the output directory let the existing inventory pass. [Production assets](logs/bundle.log) · [Production browser smoke](logs/production-browser.log)

## Quality, purity and rollback

All AGENTS §4 commands passed. Explicit host and WASM feature profiles, Linux Tauri checks, Windows GNU and both Android engine target checks, locked release Trunk, independent runtime probes and semantic result validation passed. The Task 8 Rust checks add three focused regression cases to the 53-test workspace baseline. The native-shell build uses the same asset hashes recorded for the release web smoke. Packaged Windows/Android, the PostgreSQL integration transaction and live server-rated AI execution belong to their owning tasks. [Command receipts and checksums](result.json) · [Explicit profiles](logs/profiles.log) · [Workspace tests](logs/workspace-test.log.gz)

Application changes are Rust-only. The development dataset, Python tooling and Stockfish executable are excluded from release artifacts. The evaluator itself performs no I/O. Browser worker requests stayed on loopback. There are no new runtime dependencies, permissions, account data or rating writes. Reverting the Task 8 commit restores the parent API and anchor-selection behavior. Rollback needs no stored data migration. [Graph and inventory](logs/graphs.log) · [Egress check](logs/browser.log)
