# Task 7 evidence

**All five modern-search candidates stay disabled.** The production search API, `scalar-search-1`, scalar evaluator, dependency graph and engine byte source are unchanged from Task 6. The two compressed patches contain development-only experiments and their Rust fixtures. Applying a patch to a disposable checkout makes the alternatives selectable one at a time. The normal `search()` entry point still selects scalar in the patched run. Remove the patch to roll back the experiment.

## Source and prerequisite

The checkout started clean on `work` at `34fc7e0a2dcf39505a67da2c5530276f94c0c9aa49e0bd12019f1d442b9a9d16`. Task 6's schema, acceptance IDs, prerequisite chain, report and all 118 artifact hashes passed. All bytes and scope membership matched, and both Task 6 fingerprints were reproduced using the historical file permissions. This checkout uses different POSIX modes, which are included in the new local source identity. The source diff in the result fingerprints the two replay and summary scripts against Task 6. The experiment patches are hashed evidence and have no build or packaging path. Preflight passed the spec checker, 53 workspace tests, the five-crate WASM check, and a real Playwright launch from the external Python environment. [Prerequisite audit](logs/prerequisite.log) · [Task 6 evidence](../task_6/report.md)

## Local scalar baseline

Ubuntu 26.04.1 LTS, Intel Core i5-12450H, CPU 0 affinity, powersave governor, Rust 1.100.1, locked release profile, Chromium 160.0.8195.19, one search thread and a 262,120-byte TT. Each row uses one first sample plus 30 subsequent samples. These runs preceded the candidate edits. The Task 6 Xeon timings were excluded from performance comparisons. [Environment](logs/environment.log.gz) · [Raw native samples](logs/scalar-native.csv) · [Raw Chromium samples](logs/scalar-browser.log)

| Fixture | Native 12k-node p50 / p95 | Native median NPS | Chromium 12k-node p50 / p95 | Chromium median NPS |
|---|---:|---:|---:|---:|
| Standard | 4.790 / 4.865 ms | 2,505,195 | 6.600 / 8.000 ms | 1,818,182 |
| Chess960 #333 | 4.885 / 4.980 ms | 2,456,426 | 6.800 / 7.000 ms | 1,764,706 |
| Kiwipete | 5.109 / 5.182 ms | 2,348,769 | 7.300 / 7.600 ms | 1,643,836 |

Fixed-time samples used a 35 ms deadline. Detailed depth, nodes, TT hits, first-sample latency and status are in the machine-readable results. The scalar worker matched all 63 native trace lines, including the Task 6 historical trace hash. [Metrics](metrics.json)

## Candidate results

Each candidate ran 12 color-reversed opening pairs in each regime, six Standard and six Chess960, for 240 games across the five candidates. W/D/L/U is from the candidate's perspective, and U is unresolved at 96 plies. The predeclared two-sided 95% screening interval spans the full Elo range in every cell, including uncertainty from unfinished games. No strength estimate or non-inferiority claim is supported. [Predeclared plan](benchmark-plan.md) · [Raw matches](logs/matches.csv) · [Intervals and per-variant totals](metrics.json)

| Candidate | Fixed-node W/D/L/U | Fixed-time W/D/L/U | Decision |
|---|---:|---:|---|
| PVS | 8/0/4/12 | 5/1/7/11 | Inconclusive. Native fixed-node p95 improved by at most 2% against the scalar control in the same ablation build. |
| Aspiration | 7/0/5/12 | 4/1/6/13 | Inconclusive. Native p95 rose on all three fixtures. |
| Ordering, SEE, history and killer | 9/0/5/10 | 3/0/7/14 | Rejected for latency. Kiwipete native p95 rose from 5.276 ms to 13.900 ms and Chromium p95 rose from 8.300 ms to 22.900 ms. |
| LMR | 6/0/6/12 | 6/2/6/10 | Disabled. Native Kiwipete p95 increased about 18%. Reductions were sparse at these budgets and strength was inconclusive. |
| NMP | 6/0/6/12 | 6/2/5/11 | Inconclusive. The short latency samples took no null probes. A dedicated non-PV probe executed and verified a cutoff in both variants on native and WASM. |

The ablation engine's reported search reservation was 1,310,696 bytes across all candidates and scalar. The combined candidate harness peaked at 7,256 KiB native RSS versus 6,720 KiB for the earlier scalar harness. Chromium worker linear memory was 6,029,312 bytes for the combined candidate module versus 5,701,632 bytes for the scalar module. Renderer high-water marks were 164,968 KiB and 161,020 KiB, respectively. These process peaks cover whole harness runs. Candidate-by-candidate process deltas cannot be isolated from them. The recorded binary sizes cover the development examples. The production build has neither example. [Native ablation samples](logs/candidate-native.csv) · [Browser ablation samples](logs/candidate-browser.log) · [Probe sizes](logs/probe-sizes.jsonl)

## Acceptance

| Group | Result | Evidence |
|---|---|---|
| 07-A | Pass | Both variants exercised mate, zugzwang, quiet check evasion, castling, EP and promotion. Tests covered aspiration fail-low and fail-high retries and node abort, PVS verification and TT bounds, NMP non-PV and material guards, synthetic history isolation, and guarded LMR. Live cancellation and deadline fixtures returned bounded partial results. |
| 07-B | Pass | Separate scalar-versus-candidate ablations and paired results for both variants and both budgets. All five decisions are recorded above. |
| 07-C | Pass | Local cold and warm latency, depth, nodes, reservations and process memory recorded. No candidate meets the strength or performance rules, so the verified scalar fallback ships. |
| 07-D | Pass | One versioned search contract and unchanged production defaults. The scalar trace matched 63 lines, the original candidate trace matched 90 lines, and supplemental selective probes matched 94 lines including active LMR and verified NMP cutoffs in both variants. |

PVS used a first full-width move and retried interior scout improvements. Aspiration used 24 and 96 centipawn windows before a full-window fallback. Ordering used bounded legal capture exchanges for ranking only, plus killers and side history. LMR gated reductions on a late quiet move outside the PV, depth, both check states, TT-move exclusion and draw guards. NMP gated probes on a non-PV ordinary score window, depth, legal move count, check, material and reversible history. It bypassed the legal TT and draw-claim path in the synthetic subtree and required a verification search on the legal node. Selective fixture scores make no full-width proof claim. [Correctness log](logs/candidate-tests.log.gz) · [Selective parity](logs/selective-browser.log) · [Replay script](../../scripts/task7-replay.sh)

## Runtime and rollback

The gates directory contains the command, exit status, duration and captured output for each final verification. Locked release Trunk built successfully and the Chromium production fixture exercised the worker and IndexedDB over loopback. The original bundle inventory rejected Trunk 0.22.2's zero-byte build lock. The unchanged checker passed after the lock was moved out of the asset directory. The Linux Tauri all-targets check initially reported the missing expected frontend directory, then passed with the same measured frontend assets at `dist/`. Windows GNU and both Android engine target checks passed. Windows MSVC and packaged native runtimes were outside this search slice. The production search performs no I/O and no application dependencies, runtime exceptions, user data, external endpoints, ratings, fixtures with external rights, or packaged assets were added. The opening suite is generated from the existing rules and fixed numeric seeds. A real PostgreSQL transaction and packaged Windows or Android runtime are outside this search slice and were not run. Task 8 remains a separate task.

To repeat the experiment, copy the two Task 7 scripts and evidence patches to a disposable checkout of the Task 6 commit. Run the replay script with `scalar`, `ablation` and `selective` in that order and summarize the raw output with the summary script. The replay script restores the scalar source on exit from either patched stage. [Final gates](gates) · [Summary script](../../scripts/task7-summary.py)
