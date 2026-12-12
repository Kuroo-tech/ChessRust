# Task 19 evidence

**Status `verified-local`.** Windows native host, release Trunk, and Chromium.

## Prerequisites and scope

The preflight checkout was clean on `work` at `1c08223dc11945f11df75f57c15777995fbcd33ccd06535c58ea839c1d1a77a8` with `core.autocrlf=false`.
The original historical audit verified the direct dependencies and their receipt chain. Task 18's file bytes, scope membership, and fingerprints matched using its recorded historical file modes. Focused native smoke exercised Task 11 bot selection, Task 12 corpus replay, Task 17 board input, plus redb profile persistence and Task 18 atomic recovery. [Historical receipt recheck](logs/audit.log.gz)

The implementation uses the bundled corpus index, the stored practice encounter and canonical game records, and the read-only signed ranked history projection. The current offline preview has no provisioned account or pinned server key, so Chromium displays the empty ranked state. The Windows redb fixture exercises real signatures and account attribution, including exclusion of an unrelated account and a bot identity. Review, Trainer, Study, backup and online screens are outside this slice.

The changed shared inputs are the backward-compatible optional portable rival field, its Rust validation, the UI/repository consumers, and Windows release inputs. Older backups can open with an empty marked-rival set. The current schema QA, portable fixture, native redb, WASM fixture and Chromium gates recheck the impacted paths. Prior receipts retain their original identities.

- Scope SHA-256 `844b5c86baacded491bde1154a994f8ad623937ee387d11f721683ebd691a656`
- Specification SHA-256 `9adcd553dd8cee6ea0d9d92c2eb50296d5f97f7e5585a82c3de187d62e441933`

## Acceptance

- **19-A pass**. Roster identities, actual corpus and practice counts, signed participant attribution and no local score writes.
- **19-B pass**. Chromium traversed three bots, two corpus replays, a local game, browser back and forward, reload and missing routes.
- **19-C pass**. Chromium persisted favorite and rival independently and launched a timed challenge with a real offline bot reply.
- **19-D pass**. The production release exercised page size 20, keyboard, 320px layout and zero requests during the offline sequence.

## Build and runtime

- baseline-bundle. UI WASM 12,320,344 raw, 1,602,489 gzip, 861,391 Brotli bytes.
- bundle. UI WASM 3,408,313 raw, 901,640 gzip, 639,106 Brotli bytes.

Exact commands, durations, exit codes, artifact hashes and the host/WASM gate mapping are in [the task result](result.json). Shell compilation used the MSVC target and the generated production Trunk frontend supplied through `TAURI_CONFIG`. Linux native packaging and Android runtime were outside this Windows browser slice. Native Linux/Android SDK execution was not run here. The Task 19 shell metadata build needed the existing project icon wrapped in a Windows ICO resource.

The client uses the existing Rust worker, board, Repository and receipt verification. No new runtime dependencies, remote assets, or transport permissions were introduced. No external data or asset rights changed. The ICO wraps the existing bundled PNG bytes. Test instrumentation and compression measurement are development-only.

Rollback can restore the previous build and use original game records. Export or retain profiles with marked rival data before downgrading to a binary that predates the optional field.

Task 20 is eligible.
