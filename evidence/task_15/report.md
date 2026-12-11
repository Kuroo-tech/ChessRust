# Task 15 evidence

**Status `accepted-with-disabled-capabilities`.** All four acceptance groups passed. Task 16 is eligible.

## Pre-flight

The branch was clean at `d5ee6588070968f11be26ade8c47e02f480acea519b2c909fb6a2710026f6c2a`. The historical audit validated prerequisite results and reports for Tasks 4, 5, 11, 12, 13 and 14 through their dependency closure. It checked preserved log hashes and reconstructed historical specification and scope hashes. The preflight log enumerates changed historical inputs. Task 14's pre-edit scope matched exactly. The focused records, opponent profiles, Review and trainer smoke passed. [Historical audit](logs/preflight.log.gz) · [Focused smoke](logs/smoke.log.gz)

| Source input | SHA-256 |
| --- | --- |
| Working tree | `ec58f7cb5b37408dc2bc83aa350bd1c39f2649e583e1c72bf07b979757e1cfdb` |
| Tracked and new source patch | `8623f0b0a7986370aac61b2865c1c3daba9d0375d26fc51c984285f7051267ca` |
| Specification | `992473d2d286339128b7a0f9ac6d5426fec78afd86d52377900c1a6a3aa9d060` |
| Scope | `52e128f6e80c05557c2ecd6c4b98931496afaedeabfec41c35f633e1c363ba7d` |

The scope includes prerequisite source closure, client and shell dependencies, gate scripts, specification and new source inputs. Prior task evidence remains intact. [Command records and artifact hashes](result.json)

## Acceptance

| Group | Status | Verification |
| --- | --- | --- |
| 15-A | pass | Shared redb and IndexedDB runtime contract, revision conflict, duplicate and process kill. |
| 15-B | pass | Exact Review resume, signed transcripts, explicit graph copies, multipart budget admission and atomic restore. |
| 15-C | pass | 1,005 library games, cache-only eviction, actual quota and disk-full recovery. |
| 15-D | pass | Synthetic migration rollback, IndexedDB cache fallback, native IPC bounds and emulator runtime. Physical Android is deferred to Task 29. |

The storage implementations share compare-and-swap logic and portable validation. The Linux redb test uses SIGKILL on both sides of immediate commit and a size-limited temporary filesystem for ENOSPC. The Chromium driver tests the schema 1 database, a strict write hint, origin transfer, quota recovery and browser reopen. The result records each actual exit code. Physical Android durability is deferred to Task 29.

A restored Review checkpoint retains the search and model versions, ordered path, completed evidence, puzzle provenance and interrupted search charge. The test resumes a restored job and its pre-export counterpart with the same clock samples and compares their complete checkpoint state. A missed-mate fixture also preserves its original puzzle provenance. [Shared runtime](logs/rich.log.gz) · [Chromium](logs/browser.log.gz)

The history cache verifies the signed transcript digest, game membership, start and finish, canonical SAN and UCI, clock state and exact historical Elo formula. The client treats all rating events as read-only history. Human and AI fixtures use synthetic signing keys and an explicitly pinned synthetic anchor. They do not qualify a live service or bot. Signed mismatches in move evidence and the anchor are rejected. [Portable contract](../../SCHEMAS/README.md)

An explicit local copy keeps the original record and remaps the incoming game, tree, Study, puzzle and FSRS graph. Copied review and attempt IDs are distinct. Correction targets are rewritten and tie ordering is preserved for deterministic schedule replay. Official histories cannot be copied into a different game identity. Multipart export emits one bounded part at a time and only returns a manifest when the source generation stays stable. Restore admits the manifest before opening parts and rejects oversized, partial or corrupt input without changing live state. Callers can choose a smaller complete subset if the restore budget is insufficient. [DTO parity](logs/schema-parity.log.gz)

Plain backups contain private local history and require user-controlled handling. OPFS is disabled pending qualification and its derived-cache fallback uses IndexedDB. Future peer records are rejected. The Task 15 source adds no shipped non-Rust application logic, rights-bearing asset, public service, signing key or telemetry.


## Production WASM footprint

| Encoding | Task 14 bytes | Task 15 bytes |
| --- | ---: | ---: |
| raw | 11,044,049 | 12,661,621 |
| gzip | 1,192,958 | 1,522,919 |
| brotli | 587,115 | 784,956 |

[Task 14 bundle inventory](logs/sizes-before.log.gz) · [Task 15 bundle inventory](logs/sizes-after.log.gz)


## Rollback

Keep the original legacy practice database and current redb or browser data. Export recoverable snapshots before switching builds if needed. Revert the Task 15 working-tree changes without deleting or downgrading a database. The older practice screen will continue reading its original data.
