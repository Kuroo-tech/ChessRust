# Task 14 evidence

**Status `verified-local`.** Task 15, Durable client repository, IndexedDB, redb and portable backup, is eligible after the evidence and scope checks below.

## Pre-flight and source

Pre-flight began on clean `work` at `c22ce9f`. The audit followed the manifest dependency closure, checked result IDs and acceptance groups, verified the reports, retained artifact hashes and prerequisite result hashes, and reconstructed historical scope and spec fingerprints. Task 13 reproduced its exact pre-edit scope and spec. Task 4's historical scope includes shared source and specs changed in Tasks 5–13. The audit enumerates those paths. The current record smoke and independent PGN/variation and Chromium parity checks revalidated the affected notation and tree behavior. Task 13's Review tests passed before and after the change. Prior evidence is preserved. [Pre-flight audit](logs/pre-audit.log.gz) · [Record smoke](logs/pre-records.log.gz) · [Review smoke](logs/pre-review.log.gz) · [Task 4 runtime parity](logs/task4-parity.log.gz) · [Independent PGN comparison](logs/task4-reference.log.gz)

The Task 14 fingerprint includes the full prerequisite scope closure, current manifest and contracts, locked workspace and shell build inputs, and all new production, test, fixture and gate inputs. Task 14 adds the local trainer domain in `chess-core` and the adapter from immutable Review puzzle sources in `chess-bot`.

| Source identity | Value |
| --- | --- |
| Base commit | `c22ce9fefe96712e68425d02c8aef335a5e342b10e86d3b618ff40c98240c219` |
| Tree SHA-256 | `f9500023b008d224f04a7945a5bd6fd6c543b1fd2e63efc95babd7c553c56653` |
| Patch SHA-256 | `5ea6cb0f2f5f1cd23e80bb4009e2b3e513d4186ef1602bad972f22215fe216b3` |
| Specification SHA-256 | `56e3a8bc27ec2cc99af8b958bed5a87cdff9bb402ce0ef4949abfd0f5a0de9d4` |
| Scope SHA-256 | `fdb39a905879104154ee670218e798a55893b43570f9702327f5223b73dde4c8` |

## Acceptance and gates

| Group | Status | Verification |
| --- | --- | --- |
| 14-A | pass | FSRS-6 reference, parameter identity, rounding and version parity. |
| 14-B | pass | Explicit event and correction replay, time anomalies, import conflicts and UTC order. |
| 14-C | pass | Wrong answers, hints and equivalent moves, reanalysis, duplicate grades and no Elo writer. |
| 14-D | pass | Bounded queues, migration preview and rollback, native/WASM and platform gates. |

The host and feature gates used the locked workspace on Linux. Trunk built the release UI and worker, and preserved browser tests exercised offline history, practice and the existing worker. The Linux shell checked against the produced bundle. Windows GNU linked and ran the domain suite under Wine. Android arm64 linked, and Android x86_64 ran the suite on the Android 15 emulator. Physical ARM64, installed Windows WebView2, PWA installation and package qualification are release scope and were not run here. The existing PostgreSQL transaction regression ran against a disposable local database. Clippy and the source purity check each caught a fixture issue, which was corrected before the final clean runs. [Commands, exact targets, exit codes and artifact hashes](result.json)

## Scheduler, events and queues

ChessRust scheduler version 1 implements FSRS-6 with 21 versioned weights. The SHA-256 parameter identity covers the version, all normalized IEEE-754 weights, desired retention and maximum interval. Default retention is 0.90 and the maximum is 3,650 days. Supported retention is 0.70–0.99 and the configurable interval cap is 1–3,650 days. The reference configuration disables fuzzing and additional learning/relearning steps. FSRS-6 still applies its short-term update for elapsed durations below 86,400 seconds. Intervals round once to whole days, with ties to even, and use exact integer UTC seconds for the due time. The reference tolerance was 1e-9 relative with a 1e-9 absolute floor, with exact due seconds required. All 448 transitions across seven configurations passed, alongside 960 seeded transitions, permutation and correction properties, and byte-identical native and Chromium traces. These are scheduler verification results. Retention on chess puzzles has not been measured. [FSRS-6 equations](https://github.com/open-spaced-repetition/awesome-fsrs/wiki/The-Algorithm) · [Pinned Py-FSRS reference](https://pypi.org/project/fsrs/6.3.0/) · [Vector generation check](logs/reference.log.gz) · [Runtime parity](logs/browser.log.gz)

A solve, wrong move, or hint only changes the current attempt. An explicit grade returns an immutable entry and its rebuilt schedule. Again is the eligible grade after a wrong move or assisted attempt. Unassisted correct moves allow Hard, Good or Easy, with Good suggested. Standard and Chess960 use the verified equivalent solutions for the selected Review source. A retry can solve the same attempt once and cannot spend its grade twice. Reanalysis merges provenance and keeps learning keyed to the existing puzzle identity. Legacy puzzles without history appear as unlearned while old solve counts remain available to the caller.

The caller supplies UTC time and can pass its last trusted observation for rollback. Import preserves original timestamps and clamps future dates for calculation at the injected as-of time. Review order is (timestamp, event ID) within each puzzle. The correction target supplies causality even with an anomalous clock. Duplicate identical entries are idempotent, conflicts reject the proposed merge, and undo appends a correction while keeping the original event. Queue priorities are due, new and opt-in ahead. Due ties sort by puzzle ID, UTC midnight controls daily limits, and page bounds limit the returned queue. Overdue counts remain visible when queues hit a limit. The streak counts consecutive UTC review days. Counts have no effect on access, official Elo or reminders. [Focused and negative tests](logs/focused.log.gz)

Parameter changes are previewed by rebuilding the same log under both identities at one as-of time. Retain the previous parameters so cache rollback is another rebuild. Unknown record and scheduler versions reject before activation. This task provides closed domain DTOs, semantic log validation, and pure entry plus schedule proposals. Task 15 owns the portable backup envelope, approved format migration, and the transaction across the immutable entry, updated cache and expected repository revision. It will persist the attempt data and the trusted clock observation. Task 20 owns the trainer interface, hint presentation, confirmation and reminder UX.

## Runtime and footprint

The release fixture built and validated 5,000 synthetic review entries across 1,000 learned cards in a catalog of 10,000. The due page contained 50 cards and retained a count of 1,000 due. Each timing includes fixture construction, merge validation and the queue calculation. The benchmark used 30 samples after the first run. Linux measurements use one logical CPU and include fresh subprocess startup. Chromium measurements reuse a dedicated worker. RSS and WASM linear memory describe different allocations. [Environment](logs/environment.log.gz) · [Native timings](logs/native-metrics.log.gz) · [Native RSS](logs/native-single.log.gz) · [Chromium timings, parity and coverage](logs/browser.log.gz)

| Runtime | p50 ms | p95 ms | Memory |
| --- | ---: | ---: | --- |
| Linux native | 20.59 | 22.85 | Process RSS in linked log |
| Chromium America/New_York | 36.00 | 37.80 | 6,750,208 bytes linear memory |
| Chromium Pacific/Auckland | 35.90 | 37.50 | 6,750,208 bytes linear memory |

| Production WASM | Task 13 bytes | Task 14 bytes | Delta bytes |
| --- | ---: | ---: | ---: |
| raw | 10,946,792 | 11,044,049 | +97,257 |
| gzip | 1,167,481 | 1,192,958 | +25,477 |
| brotli | 568,354 | 587,115 | +18,761 |

The parity probe and Py-FSRS remain development-only. The release size change is measured against the verified Task 13 bundle. Existing serde_json round-trip parsing keeps floating-point parameter hashes stable after a JSON round trip. [Baseline bundle](logs/dist-before.log.gz) · [Task 14 bundle](logs/dist-after.log.gz)

## Purity, egress, rights and rollback

All scheduler and replay logic runs in Rust. Portable math uses MIT-licensed libm 0.2.16 with architecture-specific features disabled. Existing getrandom 0.2.17 uses OS entropy on native and browser Crypto in the tested WASM path. Py-FSRS 6.3.0 is MIT-licensed and used only for independent test vectors. Task 14 ships no optimizer or model trainer and contains no account, provider, network or rating writer. Both Chromium time-zone contexts reported zero requests during offline trainer execution. The Tauri capability and worker loader audit and target graphs passed, and the RustSec records retain existing advisory notices. [Purity inventory](../../docs/purity-exceptions.md) · [Production audit](logs/purity.log.gz) · [Offline trainer](logs/browser.log.gz) · [Authority diff](logs/no-authority-writer.log.gz) · [Workspace advisory scan](logs/advisory.log.gz) · [Shell advisory scan](logs/advisory-shell.log.gz)

Revert Task 14 and rebuild the locked clients. Preserve puzzle provenance and original logs. For a scheduler configuration rollback, rebuild caches using the previous pinned parameters and the same authoritative review log and as-of timestamp.
