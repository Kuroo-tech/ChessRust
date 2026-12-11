# Task 3 evidence

**Status `verified-local`. Next eligible task is Task 4, GameRecord, PGN/FEN and immutable Variation Tree.**

Chess960 uses the same canonical position and game reducer as Standard. Indexed starts retain the Scharnagl index, selection provenance, initial position and rules version. The initial position retains castling rook identities and serializes to Shredder-FEN. An injected PRNG can select an index uniformly via rejection sampling. The caller selects the variant at the FEN boundary, including for index 518. Custom FEN starts remain casual.

Castling keeps the king and rook origins in the typed move. The validated geometry exposes both destination squares for a single atomic transition, including when either piece stays on its starting square. Standard UCI targets the king destination, and UCI_Chess960 targets the rights-bearing rook origin. SAN uses `O-O` and `O-O-O`. X-FEN side symbols select the outermost rook on that side of the king. An inner rights-bearing rook requires its file letter, and competing rights for the same side are rejected.

## Prerequisite and source identity

Before implementation, the Task 2 result validated against its schema and manifest. Its report, artifacts, tree, specification and scope fingerprints matched the workspace. The focused native smoke passed 12 Standard tests and the two Task 1 rule and PGN probes. The post-change audit verified the same Task 2 artifacts and reconstructed the original scope hash from its captured path digests and file modes. Only `chess-core/src/lib.rs`, `position.rs` and `game.rs` changed inside Task 2’s scope. The impacted Standard and PGN gates were rerun, and the Task 2 parity trace reproduced its original SHA-256. [Before implementation](logs/prerequisite-before.log) · [Scope and prerequisite audit](logs/prerequisite-after.log) · [Current smoke](logs/prerequisite-smoke.log) · [Standard trace comparison](logs/standard-trace-unchanged.log)

| Identity | SHA-256 |
| --- | --- |
| Task 2 result | `35b9c6888805749bb26dc2f1494af3cbb29c9ac12e508fe20fdddc21d3ac370b` |
| Task 2 scope | `ce96dfb39032465320abed189f8ef1de4c5176f185752a7608f6226015a993d1` |
| Specification | `dc81e638a158adcbe3f5b42223bd6306f7b90a347c31c7ff7fea48e02bc0f8a9` |
| Task 3 scope | `799dc6c70e5a755b8b609c2d054b6a170beaf9a41d40826ff63292fcf29b80e3` |
| Task 3 tree | `6051874c6268dd751dca6af6a32f2bf1a3045531ba3c6bdeaac77600ee3bf7d8` |

The checkout has no Git commit. The scope includes the full prerequisite closure, specifications, locked workspace inputs and the Task 3 source, fixtures and runners. Path-sorted canonical JSON records file modes and content SHA-256 digests. [Machine-readable source identity](result.json)

## Acceptance

| Group | Outcome | Evidence |
| --- | --- | --- |
| 03-A | Pass | All 960 unique arrangements matched the independent reference by index, Shredder-FEN and legal move set. Tests checked mirrored ranks, pawn ranks, bishop colors, king between rooks, range bounds and seeded selection provenance. [Rules](logs/rules.log) · [Independent reference](logs/reference.log) |
| 03-B | Pass | Both wings and colors covered king-only, rook-only, crossing, exchange and occupied target origins. Blocked or attacked paths, pinned rooks, rights loss and same-target castle/ordinary intent were checked. The independent reference covered 2,016 castling geometry and attack positions. [Rules](logs/rules.log) · [Independent reference](logs/reference.log) |
| 03-C | Pass | The published Standard and Chess960 vectors, en passant, underpromotion, full-width counters, strict parser errors and seeded legal replay passed. Rust replay tests covered 1,099 Standard and 1,135 Chess960 plies. The reference matched 15,257 Standard and 55,870 Chess960 UCI, SAN and successor FEN results. [Rules](logs/rules.log) · [Independent reference](logs/reference.log) |
| 03-D | Pass | Position and history keys distinguish Chess960 index 518 from the Standard board. Ordered replay keys distinguish transpositions; undo restores the preceding key. Native Rust and Chromium WASM produced 972 identical lines over all indexed starts, scripted cases and 320 replay plies. [Rules](logs/rules.log) · [Browser WASM](logs/parity.log) · [Standard parity](logs/standard-parity.log) |

## Quality gates

All scoped commands passed with exit code 0. Commands, durations, output hashes, and environment are in the result. [Command records](result.json)

- Working-tree, staged and untracked whitespace, workspace and shell formatting, and specification schema, links and DAG. [Diff](logs/diff.log) · [Workspace formatting](logs/fmt.log) · [Shell formatting](logs/shell-fmt.log) · [Spec](logs/spec.log)
- Locked host workspace all-target check, Clippy with `-D warnings`, and workspace tests. Cargo still emits the Task 2 manifest warning for the unused `chess-core` dependency in `chess-store`. [Check](logs/check.log) · [Clippy](logs/clippy.log) · [Tests](logs/test.log)
- Locked client WASM check, explicit host and web feature matrices and WASM Clippy, and offline host tests. The native redb process-kill test passed with the host profile. PostgreSQL runtime is outside this rules task and the feature-profile command left its integration test ignored. Native package SDK and runtime qualification remain under the Task 29 blockers recorded by Task 1. [Client WASM](logs/wasm-check.log) · [Feature profiles](logs/profiles.log) · [Offline tests](logs/offline-tests.log) · [Task 1 branch evidence](../task_1/report.md)
- Trunk release build, three cold/warm Chromium smoke pairs over the existing UI, worker and IndexedDB fixture, and dedicated browser WASM runs of both variant probes. [Build](logs/trunk.log) · [Browser smoke](logs/browser-regression.log) · [Browser WASM](logs/parity.log)

## Performance

On the same Cloud VM, the preserved Task 2 release executable and Task 3 release executable were measured on one logical CPU. Both used Rust 1.100.1, native `x86_64-unknown-linux-gnu`, one thread and thin LTO. Each row measures one first run and 30 warm samples. Bulk counting at the leaf measures move generation and traversal. [Environment](logs/environment.log) · [Task 2 baseline samples](logs/baseline.log) · [Task 3 samples](logs/perft-timing.log)

| Build and fixture | Depth | Nodes | First ms | Warm p50 ms | Warm p95 ms |
| --- | ---: | ---: | ---: | ---: | ---: |
| Task 2 Standard start | 4 | 197,281 | 2.545 | 1.898 | 2.274 |
| Task 3 Standard start | 4 | 197,281 | 2.789 | 1.546 | 1.853 |
| Task 2 Standard Kiwipete | 3 | 97,862 | 1.260 | 0.632 | 0.688 |
| Task 3 Standard Kiwipete | 3 | 97,862 | 1.033 | 0.510 | 0.538 |
| Task 3 Chess960 position 333 | 4 | 287,739 | 2.744 | 2.544 | 2.738 |
| Task 3 Chess960 position 404 | 4 | 890,435 | 6.408 | 6.160 | 6.736 |

The independent reference reproduced the published Chess960 depth-four vectors for positions 333, 404, 789 and 726 at 287,739, 890,435, 408,207 and 763,454 nodes. [Published Chess960 vectors](https://docs.rs/crate/cozy-chess/0.3.4/source/src/board/movegen/tests.rs) · [Published Standard vectors](https://www.chessprogramming.org/Perft_Results) · [Independent run](logs/reference.log)

| Release WASM | Raw bytes | gzip-9 bytes | Brotli-11 bytes |
| --- | ---: | ---: | ---: |
| UI | 382,525 | 93,277 | 71,003 |
| Worker | 1,801,497 | 184,738 | 103,971 |
| Total | 2,184,022 | 278,015 | 174,974 |

Compared with the Task 2 bundle, total WASM has the same raw and gzip byte counts and adds 3 Brotli bytes. [Bundle report and hashes](logs/bundle.log)

## Purity, privacy and rollback

The locked core graph uses the existing MIT `cozy-chess` and `cozy-chess-types` crates. No runtime dependency, FFI exception, telemetry, account rating logic or variant-specific Elo was added. The external python-chess 1.11.2 reference is GPL-3.0-or-later and development-only. The parity examples, generated harnesses and reference stay outside the release bundle. Browser smoke and parity used loopback resources only. The cached workspace RustSec audit reported zero vulnerability advisories and the existing `paste` maintenance warning. [Core graphs](logs/core-graphs.log) · [License metadata](logs/dependency-rights.log) · [Purity](logs/purity.log) · [RustSec](logs/audit.log)

To reproduce, use the toolchain and Cloud setup from [Task 1](../../docs/task-1-reproduction.md) and the exact commands in [result.json](result.json). Build into the isolated Task 3 target directories and add a local installation of `chess==1.11.2` to `PYTHONPATH` for the independent reference. Run `python3 scripts/task3-evidence.py validate` from the repository root to verify the evidence.

To roll back, revert the Task 3 changes to the three shared source paths listed in the [scope audit](logs/prerequisite-after.log). Remove the listed Task 3-only sources, tooling, evidence and isolated build outputs. Task 1 and Task 2 records and original artifacts are independent of the Task 3 build directories.
