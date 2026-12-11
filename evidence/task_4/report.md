# Task 4 evidence

**Status `verified-local`. Next eligible task is Task 5, Clock domain, unified Elo, AI matchmaking policy.**

Task 4 adds immutable recorded games, a bounded PGN codec and independent analysis trees in `chess-core`. The stored mainline consists of a canonical initial FEN and legal UCI moves. DTO validation reconstructs the position through the shared reducer, checks result consistency and binds the record to a SHA-256 content hash. The record retains source, outcome, optional timestamps and clock samples, and official match, event and receipt references where applicable. Receipt references are historical metadata. The PGN path always creates a casual imported record.

Original export returns the exact source bytes, including BOM, CRLF, escaping and comments. Canonical export writes the immutable mainline. Annotated export uses the separate ordered tree and can promote a branch. A promoted line derives its result through legal replay, and it leaves the archived result, hash and official references intact. Comments and tag values are plain text. PGN command-like directives remain inert.

## Prerequisites and source identity

Task 3’s validator matched its source tree, scope and specification and checked its artifacts. The prerequisite chain also verified Task 2’s schema, result and original scope through its recorded audit. The initial focused smoke passed 22 tests covering Standard, all Chess960 starts and the Task 1 nested PGN probe. After the change, the scope audit reconstructed Task 3’s original fingerprint from the pre-change paths and verified the Task 2 and Task 3 artifact hashes. The Standard and Chess960 native suites passed again, and both previous Chromium WASM traces reproduced their recorded SHA-256 digests. [Initial verification](logs/prerequisite-before.log) · [Impact and scope audit](logs/prerequisite-after.log) · [Focused regression](logs/prerequisite-smoke.log) · [Prior parity trace hashes](logs/prior-parity-digests.log)

| Identity | SHA-256 |
| --- | --- |
| Task 2 result | `35b9c6888805749bb26dc2f1494af3cbb29c9ac12e508fe20fdddc21d3ac370b` |
| Task 3 result | `8e1dd2240f75d8f42a6c59d6ebb3edbeffdeba5f4604ad53d90f5d29a2ddeb6d` |
| Specification | `dc81e638a158adcbe3f5b42223bd6306f7b90a347c31c7ff7fea48e02bc0f8a9` |
| Task 4 scope | `20dfba20757e50f47a831d5876e254af40535f90855dce64add2b38b4d06d167` |
| Task 4 tree | `396b3b65cb3d456f5dc8856f06fb82637a4ef87787f04c8b0d04addb9f15f1b8` |

The checkout has no Git commit. The fingerprints cover path-sorted file modes and content digests. Scope includes the prerequisite closure, canonical specifications, shared workspace and lock inputs, and all Task 4 sources and verification tools. [Machine-readable identity](result.json)

## Acceptance

| Group | Outcome | Evidence |
| --- | --- | --- |
| 04-A | Pass | UTF-8 multigame import, exact original bytes, canonical and annotated exports, FEN and indexed setup, both variants and ordered nested variations. Independent python-chess matched original and exported legal paths, SAN, position, comments and NAGs for both variants. [Rules](logs/rules.log) · [Independent comparison](logs/reference.log) |
| 04-B | Pass | Malformed SAN/FEN, result and tag conflicts, wrong graph identity, cycles and orphans, duplicate nodes and child moves, unknown DTO keys and versions, raw inconsistencies, and oversized text, node counts and depth. Errors preserve the caller’s existing tree and give the PGN game, ply and byte offset. [Rules](logs/rules.log) |
| 04-C | Pass | Create, select, deduplicate, delete with confirmation and promote using persisted node IDs. Equal FENs from different histories retain distinct paths. An official game’s archived mainline, result, match/event/receipt references and hash survived analysis edits. [Rules](logs/rules.log) |
| 04-D | Pass | 4,096 deterministic native parser mutations exercised successful and rejected imports. Chromium WASM and native Rust produced identical PGN, DTO hashes, promoted branches and negative-case traces, including a second 512-mutation corpus. [Native fuzz and limits](logs/rules.log) · [Browser WASM](logs/parity.log) · [Locked native/WASM dependencies](logs/core-graphs.log) |

The input cap is 64 MiB and individual comments and tag strings are capped at 256 KiB. The parser tracks up to 128 nested RAV frames and charges up to 100,000 entries across a document for games, moves, annotations and tags. A tree separately enforces its 100,000-node bound. Parsing produces no partial document after an error. The archived record binds the original source and canonical data, while the analysis DTO binds the game ID and hash and persists its node IDs and cursor.

## Quality gates

All scoped gates passed with exit code 0. [Commands, exit codes and artifact hashes](result.json)

- Working-tree, staged and untracked whitespace, workspace and shell formatting, and specification schema, link and graph validation. [Diff](logs/diff.log) · [Workspace formatting](logs/fmt.log) · [Shell formatting](logs/shell-fmt.log) · [Specification](logs/spec.log)
- Locked all-target host workspace check, Clippy with `-D warnings`, workspace tests, locked client WASM check, explicit host and web feature profiles and WASM Clippy. [Check](logs/check.log) · [Clippy](logs/clippy.log) · [Tests](logs/test.log) · [Client WASM](logs/wasm-check.log) · [Feature profiles](logs/profiles.log)
- Offline host tests covered the existing redb process-kill regression. PostgreSQL integration is outside the PGN/tree slice and remained ignored by the profile command. The shell lock resolved offline. Native package SDK and runtime qualification remain under the Task 29 blockers recorded by Task 1. [Offline tests](logs/offline-tests.log) · [Shell lock](logs/shell-lock.log) · [Task 1 branch evidence](../task_1/report.md)
- Isolated Trunk release build and three cold/warm smoke pairs over the UI, real browser worker and IndexedDB. Dedicated browser harnesses ran the current and both prerequisite Rust examples as `wasm32-unknown-unknown`. [Trunk build](logs/trunk.log) · [Browser smoke](logs/browser-regression.log) · [Task 4 parity](logs/parity.log)

## Baseline and bundle

One first-run and 30 warm samples on a single logical CPU on the Cloud AMD EPYC 9V45 executor, native Rust 1.100.1 release thin LTO. The synthetic batch contains 128 short, mixed-variant games with nested RAVs, exact UTF-8 text and special moves. The measurements cover in-memory parse/replay/hashing and annotated serialization. [Environment](logs/environment.log) · [Raw timings](logs/timing.log)

The batch is 15,488 input bytes and 768 total tree nodes. Annotated export emits 16,576 bytes.

| Operation | First ms | Warm p50 ms | Warm p95 ms |
| --- | ---: | ---: | ---: |
| Import and replay | 3.045 | 2.092 | 2.219 |
| Annotated export | 0.084 | 0.068 | 0.080 |

| Release WASM | Raw bytes | gzip-9 bytes | Brotli-11 bytes |
| --- | ---: | ---: | ---: |
| UI | 383,229 | 92,320 | 70,430 |
| Worker | 1,801,486 | 184,741 | 103,763 |
| Total | 2,184,715 | 277,061 | 174,193 |

Compared with Task 3, total WASM adds 693 raw bytes and is 954 gzip bytes and 781 Brotli bytes smaller. The development-only PGN parity WASM is 3,663,450 raw bytes and sits outside the release. [Bundle and checksums](logs/bundle.log)

## Purity, rights and rollback

The production codec owns lexical bounds and grammar in Rust and uses `cozy-chess` via the canonical board for legality. The previous MIT codec remains confined to the Task 1 feasibility feature because its recursive tokenizer and permissive recovery do not enforce Task 4’s import contract. The locked graph adds existing pure-Rust Serde, Serde JSON and RustCrypto SHA-256 packages to core. SHA-256 uses the Rust implementation and neither the host nor WASM core graph enables the external assembly package. The Python reference is GPL-3.0-or-later and runs only as a development check. Both RustSec scans reported zero vulnerability advisories. The reference and parity harnesses are outside the release bundle, and browser requests remained on loopback. [Graphs](logs/core-graphs.log) · [Rights](logs/dependency-rights.log) · [Purity](logs/purity.log) · [Workspace RustSec](logs/audit.log) · [Shell RustSec](logs/audit-shell.log)

Reproduce using the [Task 1 toolchain setup](../../docs/task-1-reproduction.md), then run the commands in [result.json](result.json) under the corresponding isolated Task 4 build directories. Put a local installation of `chess==1.11.2` on `PYTHONPATH` for the independent comparison. Run `python3 scripts/task4-evidence.py validate` from the workspace root to verify both artifacts and the prerequisite references.

To roll back, reverse the six shared-path edits in the [scope audit](logs/prerequisite-after.log) and remove the listed Task 4 sources, tooling, evidence and isolated outputs. Earlier reports and original artifacts remain separately stored.
