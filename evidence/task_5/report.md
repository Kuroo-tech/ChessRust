# Task 5 evidence

**Status `verified-local`. Next eligible task is Task 6, Scalar bitboard engine and PositionDelta baseline.**

Task 5 adds the shared clock and retry policy, pure unified Elo proposals, seeded AI selection, and human-only queue selection. Ranked reservations pin the game, seats, initial position, format, time control, rating-policy version, pre-match account snapshots and any qualified bot anchor and policy versions. A proposal uses the matched finalized reducer record and leaves account state and reservations untouched. The authoritative transaction and durable ACK storage are later adapter work.

## Prerequisites and identity

Before editing, Task 4’s validator matched the current tree, specification and scope fingerprints and verified its artifacts. The prerequisite chain verified Tasks 2 and 3. The focused build passed 30 native tests for Standard, Chess960, PGN, archived records and variations. The final impact audit reconstructed the original Task 4 scope from the pre-change path digests and file modes, rechecked all prerequisite artifact hashes and listed the five shared inputs changed by Task 5. All three earlier native/browser parity traces reproduced their recorded hashes. [Initial verification](logs/prerequisite-before.log) · [Final scope audit](logs/prerequisite-after.log) · [Current smoke](logs/prerequisite-smoke.log) · [Prior parity digests](logs/prior-parity-digests.log)

| Identity | SHA-256 |
| --- | --- |
| Task 2 result | `35b9c6888805749bb26dc2f1494af3cbb29c9ac12e508fe20fdddc21d3ac370b` |
| Task 3 result | `8e1dd2240f75d8f42a6c59d6ebb3edbeffdeba5f4604ad53d90f5d29a2ddeb6d` |
| Task 4 result | `6038b5c2714c8b85b7cdfef43841f495e7e5d15fa2c2a4614772a0f50dafc1ab` |
| Specification | `dc81e638a158adcbe3f5b42223bd6306f7b90a347c31c7ff7fea48e02bc0f8a9` |
| Task 5 scope | `4c6cccce0fd695e817c47aaf1ade6615ad0200998fd1766a95299abf978387bc` |
| Task 5 tree | `52f603410af0933de778fe6aefab305395394e799c053dc447c3b376ae748b24` |

The checkout has no Git commit. Scope retains the prerequisite closure, specification, lock and target inputs and all Task 5 source and verification files. The fingerprints use canonical ordered POSIX paths, file modes and content SHA-256. [Machine-readable source identity](result.json)

## Acceptance

| Group | Outcome | Evidence |
| --- | --- | --- |
| 05-A | Pass | All nine realtime presets, custom bounds, trusted monotonic projection, earlier-move versus exact-deadline flag ordering, increment once, draw claims, stale and duplicate requests, and paused local recovery. The 24-hour correspondence deadline uses a distinct trusted server UTC timebase. [Clock and reducer tests](logs/core-policy.log) |
| 05-B | Pass | Fifteen independent golden vectors ran across four ranked formats and both variants for 120 proposals. Tests cover K32/24/16, signed half-away rounding, the 100–4000 clamp, actual delta and complementary scores. A separate 60-digit Decimal implementation matched both deltas in 2,053 additional policy proposals. [Format and golden tests](logs/core-policy.log) · [Independent calculation](logs/reference.log) |
| 05-C | Pass | Ten thousand distinct seeded AI selections placed 9,058 in the inner band and 942 in the outer band. Fixtures checked 100/101/200/201 boundaries, explicit fallback and challenge modes, stable roster ordering, color/rematch and qualified-anchor checks. Human queue fixtures checked 10 and 30 second boundaries, closest and oldest ordering, filters, expired/stale tickets and no pairing when no peer qualifies. [AI selection tests](logs/bot-policy.log) · [Human queue tests](logs/core-policy.log) |
| 05-D | Pass | The strict account DTO has ID, rating, count and revision. One account lock covers all ranked modes. Negative tests cover unqualified anchors, self-match, rolling opponent limits, wrong seat or game, overflows and unofficial or disputed outcomes. Native Rust and Chromium WASM matched their Elo, queue, clock, retry and seeded selection traces. [Admission/property tests](logs/core-policy.log) · [Browser parity](logs/parity.log) |

User-configured casual clocks accept 1 second through 180 minutes with increments from zero through 180 seconds. Ranked realtime admission uses the nine contract presets. Low-level trusted timing inputs still support historical records and overflow fixtures. Exact deadline ties flag before an otherwise legal move or claim. The in-process journal keeps 64 accepted ACKs, returning the original result for an identical retry during that window and a stale-revision response for older exact retries.

AI fallback first tries the other defined band. Practice can then widen to the nearest eligible candidate, with the route visible in the selection. Ranked selection instead offers practice when both bands are empty. The human queue uses the smaller of the two active Elo windows, so wider pairings require both peers’ consent. Qualification inputs in these tests are synthetic policy fixtures.

## Quality gates

All final scoped commands passed with exit code 0. The final gate runs use the source with the Elo policy version stored directly in each reservation. [Command records, durations and artifacts](result.json)

- Working tree, staged and untracked whitespace, workspace and shell formatting, and specification schema, links and graph. [Diff](logs/diff.log) · [Workspace formatting](logs/fmt.log) · [Shell formatting](logs/shell-fmt.log) · [Spec](logs/spec.log)
- Locked all-target workspace check, Clippy with `-D warnings`, workspace tests, locked client WASM check, explicit host and web feature profiles, and WASM Clippy. The pre-existing Cargo manifest warning for the unused `chess-core` dependency in `chess-store` remains. [Workspace check](logs/check.log) · [Clippy](logs/clippy.log) · [Tests](logs/test.log) · [WASM check](logs/wasm-check.log) · [Feature profiles](logs/profiles.log)
- The offline host tests included the existing redb process-kill regression. The native shell lock resolved offline. PostgreSQL integration remains outside the policy slice and was ignored by the profile test. Native packaged SDK and runtime checks remain tracked by Task 29. [Offline host tests](logs/offline-tests.log) · [Shell lock](logs/shell-lock.log) · [Prior branch blockers](../task_1/report.md)
- Isolated Trunk release, real Chromium UI/worker and IndexedDB smoke in three cold/warm pairs, and browser execution of all four policy and prerequisite parity probes. [Release build](logs/trunk.log) · [Browser smoke](logs/browser-regression.log) · [Policy parity](logs/parity.log)

## Baseline and bundle

Native Rust 1.100.1, single pinned logical CPU on the virtualized AMD EPYC 9V45 Cloud host, release thin LTO. Each sample ran 10,000 synthetic AI policy selections with a fresh injected seed per selection. One first run and 30 warm runs were timed separately. [Environment](logs/environment.log) · [Raw samples](logs/timing.log)

In-memory policy selection took 1.306 ms on the first run, with warm p50 of 1.183 ms and p95 of 1.228 ms per 10,000 selections. Each run reproduced 9,058 inner-band and 942 outer-band selections.

| Release WASM | Raw bytes | gzip-9 bytes | Brotli-11 bytes |
| --- | ---: | ---: | ---: |
| UI | 383,229 | 92,320 | 70,430 |
| Worker | 1,801,486 | 184,739 | 103,953 |
| Total | 2,184,715 | 277,059 | 174,383 |

Compared with Task 4, the raw total is unchanged, gzip is 2 bytes smaller and Brotli adds 190 bytes. The 3,222,149-byte development policy probe sits outside the release bundle. [Bundle report and hashes](logs/bundle.log)

## Purity, rights and rollback

Clock, Elo and both match policies are pure Rust. ChaCha8 uses a caller-supplied 256-bit seed for deterministic selection. The locked WASM policy graph adds `rand_chacha 0.3.1` and its existing Rust dependencies without an OS entropy source. Server-issued identity and authentication randomness stay outside the policy. The cached RustSec audit found zero vulnerability advisories and the existing `paste` maintenance warning. Browser smoke and parity used only loopback resources. [Dependency graph](logs/core-graphs.log) · [Rights](logs/dependency-rights.log) · [RustSec](logs/audit.log) · [Purity](logs/purity.log)

Reproduce with the [Task 1 toolchain setup](../../docs/task-1-reproduction.md) and exact commands in [result.json](result.json). Set the applicable isolated Task 5 target directory for each build. Run `python3 scripts/task5-evidence.py validate` from the workspace root to validate the report, source and machine-readable evidence.

To roll back, reverse the five shared-path edits listed in the [scope audit](logs/prerequisite-after.log) and remove Task 5-only modules, tests, tools, evidence and isolated outputs. The original prerequisite artifacts remain in their own directories.
