# Task 18 evidence

Status **verified-local**. Base work commit `479e733a16cdcb335c7b09c29fa9ec8e35e352fc9f2b50e54d7b17100f1d95aa`.

The pre-edit checkout was clean. The historical audit followed the direct Tasks 5, 9, 10, 11, 15, 16 and 17 receipts and their dependency chain. It verified accepted statuses, acceptance IDs, report bytes, prerequisite hashes and retained artifact hashes. It reconstructed the historical file membership, modes and scope and specification hashes. Task 17 matched the clean checkout exactly. Earlier mismatches reflect intervening task changes and are listed in the original audit. The pre-edit Standard, Chess960 and Task 5 policy smoke passed 28 tests. Production Task 17 Chromium practice reproduced both variants and both colors. [Historical audit](logs/preflight.log.gz)

The current scope covers the prerequisite closure, canonical inputs, the full locked client and shell workspaces, source, assets and development tools. The storage contract and closed export schema add a backward-compatible optional practice pin. The repository, UI orchestration and browser adapter changed. Current gates exercise the rules, clock, worker policy, both storage adapters and board interaction where they meet the new arena. Prior evidence remains at its original source identity.

Scope SHA-256 `a8b866d5d910f9bc565768b7fc864e293c905674ff623efe4908ab5f2fae696d`. Specification SHA-256 `ba83121394d1fa2f5bb9fd2c9e4562d3e6a2968245783c733f0f00acb2cceca5`. Tree and diff identities are in [the result](result.json).

## Acceptance

- **18-A pass**. Real offline Standard and Chess960 sessions reached canonical final outcomes. AI games covered White and Black. Hotseat had no worker searches, and local records created no receipts or Elo writes.
- **18-B pass**. A one-minute real flag, background projection, paused reload and tab recovery, an aborted IndexedDB finalization, same-payload retry and idempotent redb replay exercised the clock and storage boundary.
- **18-C pass**. Cancelable intro, profile clock continuity, replay cursor, rematch ID, premove, stale worker frame, actual worker failure and exact finished-ID Review route exercised the shared arena.
- **18-D pass**. Gesture-created Web Audio, mute, volume, node cleanup, feature-detected opt-in vibration, Zen clocks and responsive Chromium exercised real browser APIs. Browser play produced zero unauthorized requests.

## Gates and artifacts

Exact commands, exit codes, durations and evidence links are in [the result](result.json). The test profiles cover the host workspace, explicit browser crate and worker, real Trunk build, native redb, Linux Tauri IPC, GNU Windows and both Android Rust client targets. The PostgreSQL regression used a disposable local database. Task 18's gameplay runtime is Chromium. Device package qualification belongs to its release task.

The same production bundle profile changed from 16,354,295 to 17,514,443 raw bytes, from 1,946,722 to 2,059,884 gzip bytes, and from 990,222 to 1,048,115 Brotli bytes. [Task 17 bundle](logs/sizes-before.log.gz) · [Task 18 bundle](logs/sizes-after.log.gz)

The Chromium build requests loopback release assets to load or reload the document. Play runs with Chromium's network offline. Cold offline installation is a separate PWA qualification. Worker failure and missing release assets leave hotseat available. A failed transaction retains the last committed snapshot and the active document can retry the pending write. Browser lock ownership reduces conflicts between tabs and repository revisions determine commits.

The Rust UI uses browser Web Locks, Web Audio and optional vibration as local platform services. The browser invokes no account or rating writes. The arena reuses bundled avatars and keeps gameplay and profile data on the device. The WebAssembly graphs and shipped import inventory are retained with the purity audit.

**Rollback.** Revert the Task 18 commit. Finalized Game records still use V1. Finish or retain a backup of active practice games before using the earlier client, whose closed snapshot decoder predates the practice pin.

**Next offline task.** Task 19 is eligible.
