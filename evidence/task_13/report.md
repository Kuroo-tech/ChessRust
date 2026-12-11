# Task 13 evidence

**Status `accepted-with-disabled-capabilities`.** Task 14, FSRS personal trainer and immutable review events, is eligible.

## Pre-flight and source

The implementation started on a clean `work` checkout at `e91deb0`. The audit checked Tasks 3, 4, 6, 7, 8, 9 and 10 and their dependency closure against the manifest and schema, reconstructed their original scope and spec fingerprints, and verified retained artifacts and report bytes. Missing or superseded generated artifacts were distinguished from retained artifacts. Task 12 was checked as the preservation baseline. The pre-edit Rust smoke passed 66 tests across chess-core and chess-bot. [Initial audit](logs/prerequisites.log.gz) · [Current impact](logs/prerequisite-impact.log.gz) · [Core smoke](logs/preflight-core.log.gz) · [Engine smoke](logs/preflight-bot.log.gz)

Task 13 adds one edge to the already locked Rust SHA-256 package, a Review module in chess-bot, a root-line observer in scalar search, and helpers for canonical repetition fields, compact moves, and tree binding. The scope includes the prerequisite closure, specs, full workspace and shell build inputs, the Task 12 corpus used by the benchmark and all Task 13 test inputs. Earlier evidence is unchanged. The normal scalar trace reproduced its pre-edit hash. [Scope gate](logs/scope.log.gz) · [Scalar parity](logs/scalar-unchanged.log.gz)

| Source identity | Value |
| --- | --- |
| Base commit | `e91deb02b1860d4291194ef871e35cfda98152ea1585d2d5cdc6a20d0d7e7923` |
| Source tree SHA-256 | `557ccad0d8bfad7e4c119f405520b9728144e4bcdbb7a68a92e7a6b633abd21a` |
| Patch SHA-256 | `95d5cc040991248605a7d868f878ec6e052a59f7e5a5bfab6e2e92f343d1448d` |
| Spec SHA-256 | `56e3a8bc27ec2cc99af8b958bed5a87cdff9bb402ce0ef4949abfd0f5a0de9d4` |
| Scope SHA-256 | `ba4d3b3bbac8ad511731a2d9962c62b8fd27691ce55865c731f7f28b81f00281` |

## Acceptance

| Group | Status | Verification |
| --- | --- | --- |
| 13-A | pass | Same-root exact best and played evidence, both perspectives, mate proof, thresholds and coverage. |
| 13-B | pass | Versioned immutable snapshots and tested v1 fallback. Great, Brilliant and v2 remain disabled. |
| 13-C | pass | Confident-only puzzle extraction, legal equivalents, contextual keys and idempotent provenance with no account write path. |
| 13-D | pass | Standard and Chess960 across native and real browser WASM, bounded work and interruption, release and platform regressions. |



[Command records, exit codes and SHA-256 artifact receipts](result.json)

## Review and puzzle behavior

Review replays canonical mainlines or ordered analysis branches with history. Scalar search treats each legal root move as an exact full-window candidate and retains the played line even outside MultiPV. Best and played share history, perspective, evaluator and completed root depth. White and mover scores, PV, bounds, actual search work, progress, uncertainty and accuracy coverage travel with the report. Mate outcome proof independently enumerates legal defenses and draw claims for engine-reported lines up to five plies within the remaining budget. The reported mate distance is the engine's distance. A proof establishes a forced outcome within that horizon. An unresolved mate, exhausted budget or threshold disagreement produces an unknown label and no puzzle contribution.

Quick, Standard and Deep cap each position at 40,000, 150,000 and 500,000 total nodes, depth ceilings 8, 12 and 16, and 250, 750 and 2,500 ms, respectively, using a 4 MiB single-worker search allowance. The first measurement used starting depths 3, 4 and 5 and classified 12/333 Chromium plies. Policy v1 starts at depths 2, 3 and 4 with 60% of the nodes. A loss-based label within 0.01 of a boundary requires a fresh search one depth deeper with the remaining nodes and the same exclusive deadline. The deeper pass considers MultiPV and the played move for low-loss labels. It considers all legal moves when a puzzle-producing label is at stake or the best line has a verified mate. An exactly matching best move already satisfies the Best criterion. Cancellation can interrupt a position or pause between plies. The in-process checkpoint preserves completed work, versioned evidence and the interrupted position's consumed budget. The job checks game content, ordered path, configuration and engine and model versions before continuing. Durable storage adapters and product UI are outside Task 13. [Initial Chromium measurements](logs/initial-wasm-metrics.log.gz)

WinModel v1 provides the expected-score proxy and versioned MoveClassification and ChessRust Accuracy. Great remains disabled because one independently verified only-move fixture provides too little evidence of a stable 0.12 W gap. Brilliant remains disabled because a confirmed queen offer and a capture-negative fixture do not qualify a general material-sacrifice and compensation rule. Material-aware v2 remains disabled because the available self-play corpus has 24 game groups from the same opponent-policy family and no qualified grouped holdout calibration of Brier score, log-loss and reliability. Syzygy remains disabled because no compatible licensed local tables or DTZ adapter were qualified. Scalar HCE and the v1 proxy run locally in each fallback. [Reference fixtures](logs/reference.log.gz) · [Review tests](logs/focused.log.gz)

Puzzle extraction keeps only confident Mistakes and Blunders. Exact legal candidates within 0.01 expected score are kept when they meet the same goal. A mate goal includes the proven horizon. The identity includes variant, side, castling, legal en passant, halfmove and reversible-history context, goal and policy version. Merging can add distinct source game, path, ply, played move, accepted solutions and search provenance without overwriting earlier evidence. Review and puzzles have no official Elo, server, account or network writer.

## Measured work and runtime

The release harness used two existing Task 12 games nearest 60 plies, one per variant. It compared the first 30 positions per game and profile against the unchanged scalar discovery policy and a separate deeper scalar run under the same memory cap. Counts below are descriptive for these games. Deeper best-agreement is a diagnostic reference, and tied moves can differ by best choice. Runtime samples include all plies, with a fixed-node native/WASM parity suite covering additional quiet, tactical, missed-mate and sacrifice fixtures. The browser worker loaded from loopback before network access was disabled.

| Runtime | Variant | Profile | Classified/eligible | Step p50 ms | Step p95 ms | Max nodes | Deeper best agreement | Baseline nodes/s |
| --- | --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Linux native | Standard | Quick | 31/58 | 10 | 19 | 40,000 | 24/30 | 1,165,435 |
| Linux native | Standard | Standard | 38/58 | 49 | 83 | 150,000 | 19/30 | 1,388,852 |
| Linux native | Standard | Deep | 39/58 | 154.5 | 351 | 500,000 | 22/30 | 1,373,766 |
| Linux native | Chess960 | Quick | 30/53 | 6 | 32 | 40,000 | 28/30 | 1,204,238 |
| Linux native | Chess960 | Standard | 35/53 | 42 | 81 | 150,000 | 27/30 | 1,274,701 |
| Linux native | Chess960 | Deep | 33/53 | 141 | 319 | 500,000 | 24/30 | 1,315,325 |
| Chromium WASM | Standard | Quick | 31/58 | 12.5 | 23 | 40,000 | 24/30 | 989,821 |
| Chromium WASM | Standard | Standard | 38/58 | 65.5 | 113 | 150,000 | 19/30 | 1,056,735 |
| Chromium WASM | Standard | Deep | 39/58 | 197 | 457 | 500,000 | 22/30 | 1,045,545 |
| Chromium WASM | Chess960 | Quick | 30/53 | 7 | 42 | 40,000 | 28/30 | 972,311 |
| Chromium WASM | Chess960 | Standard | 35/53 | 54 | 110 | 150,000 | 27/30 | 995,767 |
| Chromium WASM | Chess960 | Deep | 33/53 | 190 | 439 | 500,000 | 24/30 | 1,007,370 |
| Android emulator | Standard | Quick | 31/58 | 8.5 | 13 | 40,000 | 24/30 | 1,017,704 |
| Android emulator | Standard | Standard | 38/58 | 38.5 | 75 | 150,000 | 19/30 | 1,449,766 |
| Android emulator | Standard | Deep | 39/58 | 146 | 350 | 500,000 | 22/30 | 1,648,150 |
| Android emulator | Chess960 | Quick | 30/53 | 8 | 34 | 40,000 | 28/30 | 1,041,761 |
| Android emulator | Chess960 | Standard | 35/53 | 43 | 81 | 150,000 | 27/30 | 1,339,243 |
| Android emulator | Chess960 | Deep | 33/53 | 119 | 287 | 500,000 | 24/30 | 1,461,017 |

Native release measurement used a single logical CPU. Chromium ran a dedicated compat worker and recorded process high-water marks and linear memory. Android performance is emulator-only, with arm64 compilation and link checks. Wine ran the Windows GNU Rust tests. Installed Windows WebView2, physical ARM64, PWA installation and distributable-package qualification are outside Task 13. [Environment](logs/environment.log.gz) · [Native work and RSS](logs/native-metrics.log.gz) · [Chromium WASM worker](logs/browser-metrics.log.gz) · [Android emulator work](logs/android-metrics.log.gz) · [Windows tests](logs/wine.log.gz)

| Production WASM | Task 12 bytes | Task 13 bytes | Delta bytes |
| --- | ---: | ---: | ---: |
| raw | 10,944,122 | 10,946,792 | +2,670 |
| gzip | 1,167,180 | 1,167,481 | +301 |
| brotli | 567,580 | 568,354 | +774 |

The Trunk bundle exercises the preserved UI, worker and local history. The initial size check encountered Trunk's build lock. The rerun measured the distribution after removing that build-only file. The dedicated Review worker and independent Python chess reference are development-only. Task 13 introduces no shipped non-Rust logic, new rights-bearing asset, telemetry, permission, release or persistence migration. The Review worker recorded zero requests while offline. [Shipped assets before](logs/dist-before.log.gz) · [Shipped assets after](logs/dist-after.log.gz) · [Initial size-check log](logs/dist-after-first-attempt.log.gz) · [Purity](logs/purity.log.gz) · [Preserved browser](logs/preserved-browser.log.gz)

## Rollback

Revert Task 13 and rebuild the locked clients. Preserve the original recorded games, variations and historical evidence. Task 13 adds no storage migration and no rating or network writer.
