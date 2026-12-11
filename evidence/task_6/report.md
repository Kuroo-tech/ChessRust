# Task 6 evidence

**Status `verified-local`. Task 7, benchmark-gated modern search, is next.**

Task 6 adds one scalar Rust search API in `chess-bot`. A caller supplies a standalone position, a replayed variation, or an authoritative game snapshot, plus a budget and a monotonic clock and cancellation callback. The same API returned identical results for an authoritative snapshot and a replay of the same path. The production worker handshake is still exercised as a regression fixture. Task 9 owns production search delivery. The evaluator is scalar HCE and search uses baseline alpha-beta. [Search](../../crates/chess-bot/src/search/mod.rs) · [Focused tests](logs/final-scalar-tests.log)

## Prerequisites and source

The pre-task source is commit `41e61a34a4307a101865c15bd9ac4046ceff00d93832fd87d0a3e523390feacf`. The audit validated all four prerequisite results against the schema and manifest, checked their reports and retained artifact hashes, and reconstructed the original scope fingerprints from the historical path inventories and permission modes. The Cloud checkout set every file to mode 0600. Restoring mode 0644 on the tracked specification and its tools reproduced the historical Task 5 scope and specification fingerprints. The current specification SHA-256 is `dc81e638a158adcbe3f5b42223bd6306f7b90a347c31c7ff7fea48e02bc0f8a9`. The focused native smoke passed 42 tests before editing. [Historical audit](logs/prerequisite-integrity.log) · [Focused smoke](logs/prerequisite-smoke.log) · [Source fingerprints](result.json)

Historical generated artifacts under ignored `target/` and `dist/` directories were absent from the fresh checkout. The audit lists the missing paths. Fresh native and Chromium builds reproduced each of the four historical parity trace digests before Task 6 edits. The same digests reproduced after the edits. The final impact audit checks the prerequisite reports and their chain, unchanged specification and lockfiles, four shared source edits, and Task 6 additions. [Pre-change parity](logs/prerequisite-browser.log) · [Post-change parity](logs/prerequisite-after-browser.log) · [Trace comparison](logs/prerequisite-after-traces.log) · [Scope impact](logs/impact.log)

## Acceptance

| Group | Result | Evidence |
| --- | --- | --- |
| 06-A | Pass | Typed mate and centipawn scoring, terminal precedence, forced quiet check evasion, legal unique exact MultiPV, deterministic partial fallback, cancellation and deadline. [Focused tests](logs/final-scalar-tests.log) · [Reference](logs/baseline-reference.log) |
| 06-B | Pass | TT exact/lower/upper cutoffs, mate normalization, history-sensitive full keys, collision replacement, threefold claims and fivefold termination, exact node caps, memory caps, and full/delta/rollback parity over seeded games, Chess960 castles, EP and promotions. [Focused tests](logs/final-scalar-tests.log) |
| 06-C | Pass | Identical native and dedicated-worker Chromium WASM traces. Independent python-chess legality checks for 64 positions, including exact legal sets, PV replays and special moves. Stockfish 17.1 agreed with four tactical fixtures and played both colors in paired Standard and Chess960 diagnostics. [Browser and raw samples](logs/browser-scalar-final.log) · [Reference](logs/baseline-reference.log) · [Native raw samples](logs/native-metrics-final.log) |
| 06-D | Pass | One synchronous Rust search and evaluator, canonical board adjudication, injected control, and no search-time I/O. Authoritative game and variation inputs use the same search entry point. [Focused tests](logs/final-scalar-tests.log) · [Purity](logs/purity-final.log) · [Target graphs](logs/graphs.log) |

The four fixed-seed Stockfish games used 1,200 nodes per move, one thread, and a 16-ply diagnostic cap. All four reached the cap with PGN result `*`. The sample measures interoperability. [Reference transcript](logs/baseline-reference.log) · [Reference versions and file hashes](logs/reference-tools.log)

## Search and evaluator behavior

- Scalar negamax with alpha-beta runs iterative deepening. The root searches every legal candidate with a full window, retains the top legal unique candidates, and publishes results after the whole iteration. Quiescence searches captures and promotions, and considers every legal evasion in check. Terminal and repetition checks precede static evaluation and TT cutoffs. Threefold and 50-move claims are optional draw actions. Fivefold and 75-move draws are automatic and checkmate takes precedence.
- One node means one search entry, including quiescence, terminal and TT-hit entries and each attempted root iteration. The initial legal fallback and terminal classification are setup. A node-limit interruption consumes exactly the requested allowance when it reaches that limit. A stopped depth-zero search returns its canonical legal fallback with an empty line list. The 128-ply stop discards that iteration. The adapter supplies an absolute monotonic deadline. The engine samples before entry, after each root child, and before returning.
- Centipawns are signed from the root side to move. Mate specifies the absolute mating side and distance in plies, and shorter winning mates sort ahead of longer ones. A TT entry stores a normalized mate distance from its own position, its depth, bound, age, and preferred legal-ordering move. The per-job table checks the full stored key, including variant-aware legal-EP repetition identity, the halfmove clock, and a digest of the reversible path. Repetition compares bitboard identity on a position-hash match. An irreversible pawn or capture transition resets the reversible-path digest.
- The search uses one worker and one TT within the requested budget. The 1 MiB base reserve covers bounded move/PV storage and scratch and call stack budget. The TT allocation is separately reported and capped at 16 MiB. Caller-owned state and host process memory are outside the engine reservation.
- HCE uses original integer material and piece-square terms tapered by phase, doubled and isolated pawn penalties, passed pawns, pseudo-mobility, and king shelter. Search uses full scalar leaf evaluation over existing bitboards with compact 16-bit moves and copy-make. The on-demand `PositionDelta` derives removed and added colored pieces from bitboard differences and includes king, rights, EP, side, halfmove and hash context. Delta application and rollback update the additive material, piece-square and phase terms. Structure and king safety are evaluated from the corresponding board. [Scalar evaluator](../../crates/chess-bot/src/eval.rs) · [Search snapshot and delta](../../crates/chess-core/src/search_position.rs)

## Quality gates

The final locked workspace formatting, all-target check, Clippy with `-D warnings`, tests, client WASM check, and explicit host/web profiles passed. The focused chess-bot suite passed 15 tests, including 12 Task 6 cases. The explicit host profile ran the redb process-kill tests. PostgreSQL runtime and native packages are covered by their existing owning tasks. The `chess-store` manifest warning for its existing unused `chess-core` dependency remains. [Diff](logs/final-diff.log) · [Formatting](logs/final-fmt.log) · [Check](logs/final-check.log) · [Clippy](logs/final-clippy.log) · [Tests](logs/final-test.log) · [WASM](logs/final-wasm-check.log) · [Profiles](logs/final-profiles.log) · [Spec](logs/spec.log)

The Trunk release build and the preserved Chromium UI, worker and IndexedDB regression passed. The earlier prerequisite verifier attempted to locate Task 1’s report checksum in its own result. The final verifier follows the recorded dependency chain. An initial WASM benchmark-only clock binding triggered the purity gate and was replaced with the existing JavaScript system bindings. A workspace test overlapped an API edit and observed mixed source. The final runs passed on the completed source. [Trunk](logs/final-trunk.log) · [UI regression](logs/final-browser-regression.log) · [Final purity](logs/purity-final.log) · [Raw outcomes](result.json)

## Baseline metrics

Release thin LTO, Rust 1.100.1, Linux 6.18.64, `x86_64-unknown-linux-gnu` and Chromium 156 `wasm32-unknown-unknown` on a Codex Cloud Intel Xeon Platinum 8573C VM with five available logical CPUs. Each run used one pinned logical CPU, one search worker, MultiPV 1, depth cap 9, and a 256 KiB TT allocation rounded down to whole entries. Each fixture and mode records its first sample and 30 repeats in the same process. The baseline runs followed the build and test commands. The earlier samples overlapped a build and remain in the raw logs. The timing includes search setup, TT allocation, search and result conversion. Chromium executes inside a real dedicated worker. Fixed-node runs allow 12,000 nodes. Fixed-time runs have a 35 ms deadline and a 500,000-node ceiling. [Environment](logs/environment.log) · [Native raw samples](logs/native-metrics-final.log) · [WASM raw samples](logs/browser-scalar-final.log)

| Runtime | Fixture | Budget | Completed depth | Nodes | p50 ms | p95 ms | p50 NPS |
| --- | --- | --- | ---: | ---: | ---: | ---: | ---: |
| Native | standard | fixed-node | 3 | 12,000 | 7.496 | 9.562 | 1,600,808 |
| Native | standard | fixed-time | 4 | 37,205–58,199 | 34.997 | 35.005 | 1,544,366 |
| Native | kiwipete | fixed-node | 0 | 12,000 | 7.815 | 9.254 | 1,535,512 |
| Native | kiwipete | fixed-time | 0 | 47,568–54,009 | 34.997 | 35.086 | 1,468,554 |
| Native | chess960-333 | fixed-node | 3 | 12,000 | 7.538 | 8.228 | 1,591,846 |
| Native | chess960-333 | fixed-time | 4 | 48,865–57,486 | 34.997 | 35.018 | 1,547,912 |
| WASM | standard | fixed-node | 3 | 12,000 | 13.450 | 53.700 | 892,206 |
| WASM | standard | fixed-time | 3–4 | 18,275–39,339 | 35.000 | 35.200 | 994,772 |
| WASM | kiwipete | fixed-node | 0 | 12,000 | 12.300 | 16.900 | 975,674 |
| WASM | kiwipete | fixed-time | 0 | 28,209–37,587 | 35.000 | 35.000 | 987,557 |
| WASM | chess960-333 | fixed-node | 3 | 12,000 | 11.200 | 15.300 | 1,071,429 |
| WASM | chess960-333 | fixed-time | 4 | 26,911–38,755 | 35.000 | 35.000 | 1,036,886 |

Kiwipete exhausted the baseline budgets during the first iteration on both runtimes and returned a legal fallback. The longest 35 ms sample took 47.728 ms native and 35.500 ms in Chromium. The clock check stopped the search when the executor next sampled the deadline. The engine reserved 1,310,696 bytes per job, including 262,120 bytes of TT entries. Native peak RSS was 8,448 KiB. WASM linear memory was 5,701,632 bytes after the worker benchmark. Separate Chromium browser and renderer high-water marks were 134,244 KiB and 95,552 KiB. [Native measurements](logs/native-metrics-final.log) · [Browser measurements](logs/browser-scalar-final.log)

| Artifact | Raw bytes | gzip-9 bytes | Brotli-11 bytes |
| --- | ---: | ---: | ---: |
| Native scalar probe executable | 5,221,992 | 560,952 | 274,915 |
| Scalar worker probe WASM | 3,998,286 | 298,852 | 92,245 |
| Scalar worker probe bindings | 13,905 | 3,672 | 3,233 |
| Production Trunk UI WASM | 383,229 | 92,320 | 70,430 |
| Production Trunk worker WASM | 1,801,503 | 184,735 | 103,816 |
| Production Trunk total WASM | 2,184,732 | 277,055 | 174,246 |

The scalar probe measures the executable search and its development harness. The production Trunk total changed by +17 raw, −4 gzip and −137 Brotli bytes from Task 5. SHA-256 hashes and the committed command receipts identify the measured artifacts. [Scalar artifact sizes](logs/baseline-size.log) · [Production bundle sizes](logs/final-bundle.log)

## Purity, rights and rollback

Task 6 adds no production dependency, model, book, asset, transport or permission. The existing MIT-licensed cozy-chess bitboards provide move legality and board hashing. Engine decisions run in Rust and the scalar worker test served only loopback content. python-chess 1.11.2 and Stockfish 17.1 are GPL-licensed development references run outside the release. Fixtures contain public-domain chess positions and synthetic move sequences. The workspace advisory audit passed with the existing maintenance warning. [Dependency graphs](logs/graphs.log) · [Reference provenance](logs/reference-tools.log) · [Advisory audit](logs/workspace-audit.log) · [Offline host checks](logs/offline-host.log)

Use the existing [toolchain setup](../../docs/task-1-reproduction.md) and the recorded command receipts to reproduce the build and checks. The report and raw logs are hashed in the machine-readable result. The result records the tested working-tree identity and its parent commit because the final commit includes the evidence itself. Revert the Task 6 commit to roll back the implementation and evidence, then remove its ignored build directories as needed. [Validated result](result.json)
