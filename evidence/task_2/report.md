# Task 2 evidence

**Status `verified-local`. Next eligible task is Task 3, Chess960 first-class rules, indexed starts and castling.**

Task 2 adds the Standard board and revisioned game reducer to `chess-core`. It wraps the existing `cozy-chess` backend with typed castling and promotion, bounded FEN/UCI/SAN validation, full-width counters, collision-checked repetition identity, immutable finalized history, and injected monotonic clock samples. Standard UCI uses the king’s destination for castling. SAN input must round-trip to canonical spelling. Adapters supply game IDs and time; Standard transitions consume no randomness.

## Prerequisite and source identity

Before coding, the Task 1 validator passed the result schema, all four acceptance IDs, artifact hashes and scope identity. The native rule and PGN smoke passed with the original Standard, Chess960 and PGN fixtures. The final check rehashed Task 1’s report, result and original artifacts. Reversing the module declarations and probe import alias in `chess-core/src/lib.rs` reproduced Task 1’s original scope fingerprint, and the preserved fixtures passed again on current source. The rebuilt UI and worker also passed three cold/warm Chromium smoke pairs with the existing IndexedDB and worker handshake. [Pre-change receipt](logs/prerequisite.log) · [Final integrity and scope diff](logs/prerequisite-integrity.log) · [Native smoke](logs/task1-smoke.log) · [Browser smoke](logs/browser-regression.log)

| Identity | SHA-256 |
| --- | --- |
| Task 1 result | `d73a23e059f3c62e91f5d5ce4f801cbfdd1dfd1fd403e81ae89296abd802381c` |
| Task 1 report | `76ea6aba4bba73c7e5b5eb03800103dcc5ae955338c33612d7da1269fc9b8209` |
| Specification | `dc81e638a158adcbe3f5b42223bd6306f7b90a347c31c7ff7fea48e02bc0f8a9` |
| Task 1 scope before Task 2 | `62fc56f3616ffb40454c309f3cf583a94b0fbf586bd974d9a68e0332ac87e886` |
| Task 2 scope | `ce96dfb39032465320abed189f8ef1de4c5176f185752a7608f6226015a993d1` |
| Task 2 tree | `04c366ff4c0b0c7bff35b9a0ff3a33e79a2aa5e87241f9a73d1f208c7cf5f2b9` |

The checkout has no Git commit yet. The source identity uses the canonical sorted POSIX path, file mode and SHA-256 list over the actual workspace files. Scope contains the Task 1 dependency closure, Task 2 rules and verification inputs, locked workspace profiles and specification. Evidence, generated output and presentation README are outside the scope fingerprint. [Machine-readable identity](result.json)

## Acceptance

| Group | Outcome | Evidence |
| --- | --- | --- |
| 02-A | Pass | Standard legality and published Perft vectors for the start position, Kiwipete and positions 3 and 4. Probes cover both castling directions and colors, rights loss, attacked transit, legal and pinned en passant, captures, and all four promotions for both colors. [Native fixtures](logs/standard.log) · [Independent reference](logs/reference.log) |
| 02-B | Pass | Mate/stalemate, material and sealed-pawn dead positions, threefold and 50-move claims from current and proposed moves, fivefold and 75-move automatic draws, mate precedence, terminal immutability, flags and late commands. Both colors cover no-mate, possible-mate and unresolved flag outcomes. [Reducer tests](logs/standard.log) |
| 02-C | Pass | Seed `8938c6cbf2d84db7` replayed 3,530 plies and checked FEN, SAN/UCI, history, counters and repetition. Negative cases cover malformed and oversize input, wrong game ID, stale revision, clock/counter overflow, lost clock continuity and illegal rollback. [Property and negative tests](logs/standard.log) |
| 02-D | Pass | Native and Chromium `wasm32-unknown-unknown` produced 28 identical trace lines, including 512 seeded replay plies, counters, FEN/SAN/UCI, repetition hashes, typed errors and clock outcomes. Independently, python-chess matched all 30,357 legal moves across 1,017 positions, including SAN and successor FEN. [Browser parity](logs/parity.log) · [Independent comparison](logs/reference.log) · [Core dependency graph](logs/wasm-feature-tree.log) |

Timeout adjudication uses material and sealed-pawn proofs for impossibility, and a verified cooperative legal continuation for possibility. The witness search examines up to 12 plies with at most 96 candidates kept per ply. If it finds neither proof, the finalized game records `AdjudicationUncertain` with result `Unfinished`. That outcome carries no score. Running positions with no dead-position certificate remain playable. This conservative coverage leaves some rare mating-possibility cases unresolved.

## Quality gates

The current-source commands passed with exit code 0. The first workspace test attempt overlapped an API edit and built against mixed source revisions. The final default, feature-profile and offline test runs passed on the completed source. The earlier command transcript is retained. [Earlier test transcript](logs/pre-final/test.log) · [Actual command records and checksums](result.json)

- Working-tree and cached diff checks, plus whitespace checks for new implementation files in the unborn checkout. Workspace and native-shell formatting checks. [Diff](logs/final-diff.log) · [Workspace formatting](logs/fmt.log) · [Shell formatting](logs/shell-fmt.log)
- Locked workspace check for all targets, Clippy with `-D warnings`, and workspace tests. Cargo continued to report the pre-existing unused `chess-core` manifest dependency in `chess-store`. [Check](logs/check.log) · [Clippy](logs/clippy.log) · [Tests](logs/test.log)
- Locked client WASM check, explicit Task 1 host and web feature profiles, WASM Clippy, and an offline repeat of the host tests. The native redb process-kill regression passed in the feature profile. [WASM check](logs/wasm-check.log) · [Explicit profiles](logs/profile-gates.log) · [Offline host tests](logs/offline-tests.log)
- Trunk release build to an isolated output directory, Chromium UI/worker regression and independent Task 2 WASM execution. Existing PostgreSQL integration is ignored by the feature-profile command and was outside this rules task. Native SDK and package qualification remain under the Task 1 branch blockers for Task 29. [Release build](logs/trunk.log) · [Browser regression](logs/browser-regression.log) · [Prior Task 1 branch evidence](../task_1/report.md)
- Specification structure, links, schema fixtures, source purity, and workspace lock audit. The cached RustSec audit reported zero vulnerability advisories and the pre-existing unmaintained `paste` warning. [Spec check](logs/spec.log) · [Purity](logs/purity.log) · [RustSec](logs/audit.log)

## Performance baseline

Native `x86_64-unknown-linux-gnu`, Rust 1.100.1, release thin LTO, one benchmark thread on the Cloud virtualized AMD EPYC 9V45 executor with five available vCPUs. First sample and 30 warm samples were timed separately for each fixture. Leaf nodes were counted in bulk from generated legal moves. These numbers measure move generation and traversal. [Environment](logs/environment.log) · [Raw timings](logs/perft-timing.log)

| Fixture | Depth | Nodes | First ms | Warm p50 ms | Warm p95 ms | Nodes/s at p50 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Standard start | 4 | 197,281 | 2.773 | 1.937 | 2.203 | 101,833,910 |
| Kiwipete | 3 | 97,862 | 1.842 | 0.641 | 0.717 | 152,772,596 |

The independent reference reproduced standard start depths 1–4 as 20, 400, 8,902 and 197,281, and Kiwipete depths 1–3 as 48, 2,039 and 97,862. [Published Perft fixtures](https://www.chessprogramming.org/Perft_Results) · [Reference run](logs/reference.log)

| Release WASM | Raw bytes | gzip-9 bytes | Brotli-11 bytes |
| --- | ---: | ---: | ---: |
| UI | 382,525 | 93,277 | 71,003 |
| Worker | 1,801,497 | 184,738 | 103,968 |
| Total | 2,184,022 | 278,015 | 174,971 |

Compared with Task 1, total WASM changed by +1,777 raw bytes, −79 gzip bytes and −56 Brotli bytes. The Task 2 example and independent reference are absent from the release bundle. [Bundle metrics and hashes](logs/bundle.log)

## Purity, privacy and rollback

The Standard graph contains `cozy-chess 0.3.4` and `cozy-chess-types 0.2.2`, under the prior MIT inventory. Its reducer performs no I/O and adds no dependency or runtime exception. The test-only python-chess 1.11.2 reference is GPL-3.0-or-later and runs externally in development. The Chromium runs observed only loopback same-origin requests. FEN and move input limits apply before parsing, and recorded tests use public or seeded synthetic positions. [Task 1 inventory](../task_1/deps/inventory.json) · [Core graph](logs/wasm-feature-tree.log) · [Browser traffic](logs/browser-regression.log)

To reproduce, use the toolchain and Cloud setup from [Task 1](../../docs/task-1-reproduction.md), then run the exact commands in [result.json](result.json). Set `CARGO_TARGET_DIR` to the corresponding Task 2 build directory under `target/` and add a local installation of `chess==1.11.2` to `PYTHONPATH` for the reference command. Run `python3 scripts/task2-evidence.py validate` from the repository root to verify schema, manifest, report, source identity and artifact integrity.

To roll back, remove the Task 2 scope additions listed in the [scope audit](logs/prerequisite-integrity.log), reverse the Task 2 module wiring in `chess-core/src/lib.rs`, and remove Task 2 evidence and generated output. Task 1 evidence and original build artifacts are stored separately.
