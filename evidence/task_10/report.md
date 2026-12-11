# Task 10 bot policy and calibration

**Status accepted with disabled capabilities.** Standard and Chess960 bot practice use policy v1. Every measured configuration remains practice-only. Polyglot and the Maia-style prior are disabled. Task 11, Stable Bot Universe identity, avatars and personality, is next eligible.

## Pre-flight verification

The checkout started clean on work at 54960312ddcc118ff2793912e68c0708fe9d3129935d440d4e7a174b4895d5bb. The audit reconstructed the original source scope and specification fingerprints for Tasks 5–9 using the original file modes. It verified the acceptance IDs, dependency chain, reports and retained artifact hashes. Ignored historical builds for Tasks 1–5 had been superseded. The Task 9 scope fingerprint matched the pre-edit checkout. [Historical scope audit](logs/prerequisites.log) · [Pre-edit smoke](logs/smoke.log.gz)

The additive worker messages affect Task 9's scheduler and protocol. The native policy reads Task 5's existing clock and draw state. Workspace tests exercised the reducer and ranking guards. The Task 6 native/WASM replay reproduced its original 63-line hash. The only Cargo.lock change is the server test's edge to the existing bot crate. Earlier evidence was preserved. [Impact inventory](logs/source-impact.log) · [Prior scalar trace](logs/scalar-regression.log) · [Workspace tests](logs/workspace-test.log.gz)

| Identity | SHA-256 |
| --- | --- |
| Source tree | 11ad4f6cd33267521118679ad444749b24fc025b2461d32096e4dbc7b1052153 |
| Patch from base | 1ac3896e169bf9ae81935949af70aa5686ca0775a75b83fa649e5502aa3fbd4c |
| Specification | 695e1c723fa9be35b49bbc6bbcd11b231e6bbb6c583e2887767bd712a62e2f9f |
| Scope | 08e4faae228eff2ff2411dcb1aaf2afea0307a53633b355123c5eeda304a5647 |

Scope includes the prerequisite closure, canonical specification, shared build inputs, code and verification tools. The release manifest records the generated artifact hashes. [Source paths and receipts](result.json) · [Artifact manifest](logs/artifacts.log)

## Acceptance

| Group | Status | Verification |
| --- | --- | --- |
| 10-A | Pass | Tier thresholds, exact legal candidates, max drop, mate ordering, draw and resign rules, a one-node legal fallback, a timed native reducer and suppression of late worker decisions. [Workspace tests](logs/workspace-test.log.gz) · [Chromium](logs/browser.log) |
| 10-B | Pass | Compatible licensed book data and a qualified licensed Maia-style prior were unavailable. Bookless scalar search ran in both variants. The asset manifest contains neither optional asset. [Fallback traces](logs/browser.log) · [Asset manifest](logs/artifacts.log) |
| 10-C | Pass | 160 paired games and per-configuration confidence intervals support practice-only for all 40 measured cells. [Native](logs/calibration-native.log.gz) · [Chromium compat](logs/calibration-compat.log.gz) |
| 10-D | Pass | The same typed Rust decision runs in the dedicated worker and from the native server test target. The AI practice UI uses no real-person identity or external requests. [Native server test](logs/workspace-test.log.gz) · [Offline browser](logs/browser.log) |

## Policy and clocks

Policy v1 uses the canonical tier table for depth, total nodes, candidate width, temperature and max drop. It validates legal root candidates, excludes search bounds, applies max drop before sampling and breaks score ties by canonical UCI. Tactical and quiet styles adjust weights by up to 20%, with reduced bias in sparse positions and no bias in check. Winning mate lines prefer the shortest mate, centipawn lines outrank losing mate lines, and all-losing mate lines prefer the longest survival. Search uses the last complete iteration, with a verified legal partial fallback at depth zero.

The bot receives a monotonic clock and returns an earliest play time and exclusive cutoff. Native admission rechecks game ID, revision, live state and the clock before producing a reducer command. Chromium checks identity, move legality and time before the practice result is rendered. Under ten seconds, search caps depth at two, increases temperature by 0.5, and schedules 150–400 ms thinking time when the deadline permits it. Search time counts toward the schedule. No win/loss history changes the policy.

A legal saving draw claim takes precedence. The bot can accept an opponent offer with an exact non-positive assessment or forced loss. Resignation requires a seed tier target of 1000 or higher, 40 actual plies, an exact loss of at least 850 cp on three consecutive bot turns, and an opposing queen or rook. With an opponent clock of 15 seconds or less, the policy preserves a practical flag chance. The native streak follows committed turns of the same game and policy. The practice policy rejects ranked inputs. Existing ranked admission continues to require a qualified pinned anchor.

## Calibration and decision metrics

All unmeasured runtime, variant and time-control combinations remain practice-only. Each row has two fixed opening/seed pairs with colors reversed. The fixed-node cap was 8,000 with a simulated 1+0 clock. The fixed-time job window was 45 ms with a simulated 3+2 clock. Standard uses the orthodox initial position and Chess960 uses index 314. Each variant also has a material-imbalanced endgame fixture. Stockfish 17.1 used one thread and 8 MiB hash. The reference job caps were 1,600 or 8,000 nodes and 15 or 45 ms. The harness stops at 36 plies and records unfinished games separately. An expired job window leaves a match unresolved.

The 95% score intervals use 4,000 resamples of paired outcomes. In each resample, an unfinished game's possible score spans a loss to a win. The intervals describe this small diagnostic set. With two pairs per cell, nominal coverage is weak. The gate requires at least 100 resolved pairs per configuration, paired interval width at most 0.20, no adjacent inversion outside uncertainty, and the Task 24 common-scale pilot. The seed numbers are tier inputs. The report supplies zero numeric Elo anchors.

CPL compares the independent root analysis with a restricted search of the selected move, using only positions whose two reference scores are centipawns. Mate errors count missed or newly allowed reference mates. Opening diversity uses 30 seeds, and scramble timing uses the first ten. The time distribution is the scheduled delay inclusive of search. The browser trace separately measures actual delivery. No human move corpus was used.

| Runtime | Variant | Budget | Seed tier | W/D/L/U | Resolved score | Paired 95% interval |
| --- | --- | --- | ---: | --- | ---: | --- |
| native | standard | fixed-node | 600 | 0/0/1/3 | 0.00 | 0.00–1.00 |
| native | standard | fixed-time | 600 | 0/0/2/2 | 0.00 | 0.00–0.50 |
| native | standard | fixed-node | 1000 | 0/0/0/4 | — | 0.00–1.00 |
| native | standard | fixed-time | 1000 | 0/0/1/3 | 0.00 | 0.00–1.00 |
| native | standard | fixed-node | 1400 | 0/0/0/4 | — | 0.00–1.00 |
| native | standard | fixed-time | 1400 | 0/0/1/3 | 0.00 | 0.00–1.00 |
| native | standard | fixed-node | 1800 | 1/0/1/2 | 0.50 | 0.00–1.00 |
| native | standard | fixed-time | 1800 | 1/0/1/2 | 0.50 | 0.00–1.00 |
| native | standard | fixed-node | 2200 | 1/0/1/2 | 0.50 | 0.00–1.00 |
| native | standard | fixed-time | 2200 | 1/0/1/2 | 0.50 | 0.00–1.00 |
| native | chess960 | fixed-node | 600 | 0/0/2/2 | 0.00 | 0.00–0.50 |
| native | chess960 | fixed-time | 600 | 0/0/3/1 | 0.00 | 0.00–0.50 |
| native | chess960 | fixed-node | 1000 | 0/0/1/3 | 0.00 | 0.00–1.00 |
| native | chess960 | fixed-time | 1000 | 0/0/1/3 | 0.00 | 0.00–1.00 |
| native | chess960 | fixed-node | 1400 | 0/0/1/3 | 0.00 | 0.00–1.00 |
| native | chess960 | fixed-time | 1400 | 0/0/1/3 | 0.00 | 0.00–1.00 |
| native | chess960 | fixed-node | 1800 | 1/0/1/2 | 0.50 | 0.00–1.00 |
| native | chess960 | fixed-time | 1800 | 0/0/1/3 | 0.00 | 0.00–1.00 |
| native | chess960 | fixed-node | 2200 | 1/0/0/3 | 1.00 | 0.00–1.00 |
| native | chess960 | fixed-time | 2200 | 1/0/1/2 | 0.50 | 0.00–1.00 |
| compat | standard | fixed-node | 600 | 0/0/1/3 | 0.00 | 0.00–1.00 |
| compat | standard | fixed-time | 600 | 0/0/2/2 | 0.00 | 0.00–0.50 |
| compat | standard | fixed-node | 1000 | 0/0/0/4 | — | 0.00–1.00 |
| compat | standard | fixed-time | 1000 | 0/0/2/2 | 0.00 | 0.00–0.50 |
| compat | standard | fixed-node | 1400 | 0/0/0/4 | — | 0.00–1.00 |
| compat | standard | fixed-time | 1400 | 0/0/2/2 | 0.00 | 0.00–0.50 |
| compat | standard | fixed-node | 1800 | 1/0/1/2 | 0.50 | 0.00–1.00 |
| compat | standard | fixed-time | 1800 | 1/0/1/2 | 0.50 | 0.00–1.00 |
| compat | standard | fixed-node | 2200 | 1/0/1/2 | 0.50 | 0.00–1.00 |
| compat | standard | fixed-time | 2200 | 1/0/1/2 | 0.50 | 0.00–1.00 |
| compat | chess960 | fixed-node | 600 | 0/0/2/2 | 0.00 | 0.00–0.50 |
| compat | chess960 | fixed-time | 600 | 0/0/2/2 | 0.00 | 0.00–0.50 |
| compat | chess960 | fixed-node | 1000 | 0/0/1/3 | 0.00 | 0.00–1.00 |
| compat | chess960 | fixed-time | 1000 | 0/0/2/2 | 0.00 | 0.00–0.50 |
| compat | chess960 | fixed-node | 1400 | 0/0/1/3 | 0.00 | 0.00–1.00 |
| compat | chess960 | fixed-time | 1400 | 0/0/1/3 | 0.00 | 0.00–1.00 |
| compat | chess960 | fixed-node | 1800 | 1/0/1/2 | 0.50 | 0.00–1.00 |
| compat | chess960 | fixed-time | 1800 | 1/0/2/1 | 0.33 | 0.00–0.50 |
| compat | chess960 | fixed-node | 2200 | 1/0/0/3 | 1.00 | 0.00–1.00 |
| compat | chess960 | fixed-time | 2200 | 1/0/1/2 | 0.50 | 0.00–1.00 |

| Runtime | Variant | Budget | Adjacent tier inversions in observed scores |
| --- | --- | --- | --- |
| native | standard | fixed-node | None among resolved scores |
| native | standard | fixed-time | None among resolved scores |
| native | chess960 | fixed-node | None among resolved scores |
| native | chess960 | fixed-time | None among resolved scores |
| compat | standard | fixed-node | None among resolved scores |
| compat | standard | fixed-time | None among resolved scores |
| compat | chess960 | fixed-node | None among resolved scores |
| compat | chess960 | fixed-time | None among resolved scores |

| Runtime | Variant | Seed tier | Mean CPL (n) | Mate errors / 7 | First moves / 30 | Regular p50/p95 ms | Scramble p50/p95 ms |
| --- | --- | ---: | --- | ---: | ---: | --- | --- |
| native | standard | 600 | 22.4 (5) | 0 | 5 | 876.0/958 | 235.0/299 |
| native | standard | 1000 | 18.8 (5) | 0 | 4 | 941.0/1023 | 235.0/299 |
| native | standard | 1400 | 25.0 (5) | 0 | 3 | 941.0/1023 | 235.0/299 |
| native | standard | 1800 | 25.0 (5) | 0 | 3 | 941.0/1023 | 235.0/299 |
| native | standard | 2200 | 17.0 (5) | 0 | 2 | 941.0/1023 | 235.0/299 |
| native | chess960 | 600 | 43.4 (5) | 0 | 5 | 823.5/953 | 253.5/311 |
| native | chess960 | 1000 | 10.2 (5) | 0 | 4 | 888.5/1018 | 253.5/311 |
| native | chess960 | 1400 | 10.2 (5) | 0 | 3 | 888.5/1018 | 253.5/311 |
| native | chess960 | 1800 | 27.0 (5) | 0 | 3 | 888.5/1018 | 253.5/311 |
| native | chess960 | 2200 | 46.4 (5) | 0 | 2 | 888.5/1018 | 253.5/311 |
| compat | standard | 600 | 22.4 (5) | 0 | 5 | 876.0/958 | 235.0/299 |
| compat | standard | 1000 | 18.8 (5) | 0 | 4 | 941.0/1023 | 235.0/299 |
| compat | standard | 1400 | 25.0 (5) | 0 | 3 | 941.0/1023 | 235.0/299 |
| compat | standard | 1800 | 25.0 (5) | 0 | 3 | 941.0/1023 | 235.0/299 |
| compat | standard | 2200 | 17.0 (5) | 0 | 2 | 941.0/1023 | 235.0/299 |
| compat | chess960 | 600 | 43.4 (5) | 0 | 5 | 823.5/953 | 253.5/311 |
| compat | chess960 | 1000 | 10.2 (5) | 0 | 4 | 888.5/1018 | 253.5/311 |
| compat | chess960 | 1400 | 10.2 (5) | 0 | 3 | 888.5/1018 | 253.5/311 |
| compat | chess960 | 1800 | 27.0 (5) | 0 | 3 | 888.5/1018 | 253.5/311 |
| compat | chess960 | 2200 | 46.4 (5) | 0 | 2 | 888.5/1018 | 253.5/311 |

## Runtime, asset rights and rollback

The calibration ran the locked release artifacts on the same logical CPU 3 of an Intel Core i5-12450H, with scalar HCE and one search thread. Chromium 160 ran the worker. Runtime regression tests ran on CPU 1. Windows GNU policy parity ran under Wine 10, Android x86_64 ran in an Android 15 emulator, and the Android arm64 binary linked against the NDK. Physical ARM64, installed Windows WebView2, installed PWA and distributable package testing remain later milestone checks. The Task 10 scope did not exercise an official match or production database. [Environment](logs/environment.log.gz) · [Android runtime](logs/android-engine.log) · [Windows runtime](logs/windows-engine.log)

| Production bundle | Task 9 bytes | Task 10 bytes |
| --- | ---: | ---: |
| Total WASM raw | 5,730,516 | 6,744,022 |
| Total WASM gzip | 602,822 | 696,739 |
| Total WASM brotli | 317,096 | 352,382 |
| Full install Brotli | 327,174 | 362,466 |

| Chromium measurement | Task 9 | Task 10 |
| --- | ---: | ---: |
| Cold UI p95 ms | 120.1 | 112.0 |
| Cold worker p95 ms | 113.7 | 123.5 |
| Warm UI p95 ms | 62.7 | 64.9 |
| Warm worker p95 ms | 69.3 | 75.7 |
| Cancellation acknowledgment p95 ms | 44.7 | 42.3 |
| Replacement worker ready p95 ms | 251.2 | 291.3 |
| Worker memory at ready, bytes | 4,915,200 | 5,701,632 |
| Worker memory after Play, bytes | 5,701,632 | 6,488,064 |

The first Task 9 regression replay timed out in a cancellation sample while other gates were running. The isolated rerun used the unchanged harness and passed all 30 samples. [Initial diagnostic](logs/browser-regression-under-load.log)

The production Trunk build ships two separate WASM modules within allocation. The source and runtime dependency audit found no external policy engine or worker database edge. Rust owns policy, validation and timing. Shipped JavaScript consists of existing generated loader and binding code. Stockfish is GPLv3 and used only as a local development reference. AI practice emitted no network requests when run offline on its resident worker. No storage schema, account mutation, permissions, assets, tracking or private data collection were added. Revert Task 10 and rebuild the UI and worker together to roll back. [Purity audit](logs/purity.log) · [Baseline browser](logs/browser-baseline.log.gz) · [Current browser](logs/browser-regression.log.gz)
