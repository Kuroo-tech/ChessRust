# Task 17 evidence

**Status `verified-local`.** All scoped Core gates passed. Task 18 is next on the board branch.

## Preflight and source

The checkout began clean on `work` at `4253f43ede06fe2eb00a25d80a9b69882320129f`. The audit checked the result schemas, report and retained artifact hashes, acceptance IDs and prerequisite links for Tasks 3, 5 and 16 and their dependency closure. It reconstructed historical path membership and scope and specification fingerprints. Task 16 scope membership and both fingerprints matched the checkout exactly. Historical generated outputs superseded since the older tasks are identified in the audit. Focused Chess960, Standard, clock and Elo policy tests and timed Chromium practice passed before editing. The first specification check treated the kernel version in the Task 16 report as obsolete branding. The checker now distinguishes a numeric patch release from the standalone project label. The preserved report and evidence retain their original hashes and identities.

| Source field | SHA-256 |
| --- | --- |
| Specification | `8c33e21805ca304bf203f8ba0e1a754f215a78c29898021c05b9a804a30ac5a7` |
| Scope | `5f56a8417413c854e7f765b6900a4bb8d7361a19b943975b4f8ad095b137e808` |
| Source tree | `96dfdfc382949ca22f33e19613abf37886ca5021e7ea3dd06039df041e7183ef` |
| Source diff from clean base | `32bcef53da4332aeec8a32eefd10c1a8c71756acaaa0a3a2740a4f1b1a4fa546` |

Scope includes the prerequisite closure, all canonical specification inputs, both locked workspaces and target configuration, Rust and CSS, and the browser, native IPC and reducer verification sources. Generated outputs and evidence are excluded from the source fingerprint. The rules, clock, Elo, engine, worker and wire sources are outside the changed paths. The current layout runner preserves the Task 16 pen assertion for the historical build and checks the new direct pen commit with an explicit flag. The UI, local repository, IPC dispatch and checker are covered by the workspace, production browser, cross-target client and native gates below. [Exact commands, paths and hashes](result.json)

## Acceptance

| Group | Status | Verification |
| --- | --- | --- |
| 17-A | pass | Real Chromium mouse, touch, pen and keyboard input, threshold, capture, cancelled gestures, outside drop and promotion focus. Click and drag use one move path. |
| 17-B | pass | Right marks, Draw tool, Alt and colors, keyboard and touch alternatives, flip and zoom, bounded overlays and explicit node saves in IndexedDB and redb. |
| 17-C | pass | Timed AI practice and native/WASM fixtures cover acknowledgement, elapsed time, increment, flag, legality, en passant, Chess960 castling, chosen promotion and cancellation. |
| 17-D | pass | Identical native and Chromium WASM trace, normal authority intent only, correspondence premove blocked, production replay, explicit study persistence, and zero offline egress in the tested flow. |

The board captures the active pointer and maps each event through the current board rectangle and facing. Mouse and touch thresholds are 4 and 8 CSS pixels. Move mode uses the same revision-bound request for click, drag, keyboard and the existing practice selector. Cancelled and out-of-board releases discard the preview. Pointer-generated clicks cannot submit a second move. Promotion asks for a piece and restores board focus. Chess960 uses the rights-bearing rook square as the castle target.

The four mark colors, canonical endpoints and 64-mark cap apply across facing and zoom. Practice and analysis marks are drafts and clear after accepted moves unless retention is selected. The replay save action writes a revision-checked variation node and its immutable local source together in the Repository. IndexedDB and native redb reopen the saved state. The native test rejects a mismatched tree and a stale second writer without partial writes. Marks use bounded node comments and can travel with an explicit local backup. No remote upload or engine suggestions are tied to drawing.

The opt-in queue holds one expected piece, game, variant and revision and stores a chosen promotion. It is revalidated after an accepted opponent transition and again at dispatch. The timed adapter samples the monotonic clock and waits for an observed millisecond if the opponent's commit and the premove have the same clock sample. The normal domain move charges elapsed time and adds one increment. In the trace, a 1,000 ms clock with a 200 ms increment ended at 1,181 ms after 19 ms of actual fixture elapsed time. An expired or superseded request never plays locally. A realtime authority adapter receives a normal validated move intent without client clock, result or rating fields. Actual matchmaking and transport qualification belong to the online branch.

## Runtime and bundle

The paired Chromium run used the retained Task 16 and new production Trunk builds. Each build received 30 keyboard selection samples at 1440 × 900 in separate Chromium contexts on the same host. Double animation-frame timing is a paint opportunity proxy. CDP CPU measures renderer task time, and heap measures JavaScript heap. The raw log retains both configurations and the matching native/WASM trace hash.

| Metric | Task 16 p50 / p95 | Task 17 p50 / p95 |
| --- | ---: | ---: |
| keyboard double raf ms | 25.6 / 27.1 | 25.4 / 27.8 |
| keyboard renderer cpu ms | 2.46 / 3.54 | 2.43 / 4.05 |
| js heap bytes | 3,865,458.0 / 4,206,252 | 4,020,578.0 / 4,368,300 |

| Encoding | Task 16 installed bytes | Task 17 installed bytes | Task 17 WASM bytes |
| --- | ---: | ---: | ---: |
| Raw | 15,070,805 | 16,354,295 | 16,266,312 |
| gzip | 1,805,793 | 1,946,722 | 1,929,139 |
| Brotli | 922,593 | 990,222 | 975,148 |

The release bundle retains the existing generated bindings, CSS and WASM boundaries. Added application and persistence logic runs in Rust. The locked profiles add browser API features and use existing storage dependencies and privileges. The browser test observed only loopback-origin startup resources and zero network requests during offline replay edits. Generated test fixtures stay outside the release bundle. This task adds no third-party assets or licensing obligations. Physical Android and Windows WebView package verification remain with Task 29.

## Commands

| Gate | Status | Exit | Evidence |
| --- | --- | ---: | --- |
| aarch64-linux-android | pass | 0 | [Output](logs/aarch64-linux-android.log.gz) |
| check | pass | 0 | [Output](logs/check.log.gz) |
| clippy | pass | 0 | [Output](logs/clippy.log.gz) |
| diff | pass | 0 | [Output](logs/diff.log.gz) |
| e2e | pass | 0 | [Output](logs/e2e.log.gz) |
| environment | pass | 0 | [Output](logs/environment.log.gz) |
| fixture-bindings | pass | 0 | [Output](logs/fixture-bindings.log.gz) |
| fixture-build | pass | 0 | [Output](logs/fixture-build.log.gz) |
| fmt | pass | 0 | [Output](logs/fmt.log.gz) |
| graph-web | pass | 0 | [Output](logs/graph-web.log.gz) |
| graph-worker | pass | 0 | [Output](logs/graph-worker.log.gz) |
| layout | pass | 0 | [Output](logs/layout.log.gz) |
| metadata | pass | 0 | [Output](logs/metadata.log.gz) |
| native | pass | 0 | [Output](logs/native.log.gz) |
| postgres | pass | 0 | [Output](logs/postgres.log.gz) |
| preserved-practice | pass | 0 | [Output](logs/preserved-practice.log.gz) |
| preserved-replay | pass | 0 | [Output](logs/preserved-replay.log.gz) |
| purity | pass | 0 | [Output](logs/purity.log.gz) |
| shell-fmt | pass | 0 | [Output](logs/shell-fmt.log.gz) |
| shell-graph | pass | 0 | [Output](logs/shell-graph.log.gz) |
| shell-ipc | pass | 0 | [Output](logs/shell-ipc.log.gz) |
| shell | pass | 0 | [Output](logs/shell.log.gz) |
| sizes-after | pass | 0 | [Output](logs/sizes-after.log.gz) |
| sizes-before | pass | 0 | [Output](logs/sizes-before.log.gz) |
| spec | pass | 0 | [Output](logs/spec.log.gz) |
| test | pass | 0 | [Output](logs/test.log.gz) |
| trace-bindings | pass | 0 | [Output](logs/trace-bindings.log.gz) |
| trace-native | pass | 0 | [Output](logs/trace-native.log.gz) |
| trace-wasm | pass | 0 | [Output](logs/trace-wasm.log.gz) |
| trunk | pass | 0 | [Output](logs/trunk.log.gz) |
| wasm | pass | 0 | [Output](logs/wasm.log.gz) |
| web | pass | 0 | [Output](logs/web.log.gz) |
| worker | pass | 0 | [Output](logs/worker.log.gz) |
| x86_64-linux-android | pass | 0 | [Output](logs/x86_64-linux-android.log.gz) |
| x86_64-pc-windows-gnu | pass | 0 | [Output](logs/x86_64-pc-windows-gnu.log.gz) |
| preflight | pass | 0 | [Output](logs/preflight.log.gz) |
| smoke-core | pass | 0 | [Output](logs/smoke-core.log.gz) |
| smoke-browser | pass | 0 | [Output](logs/smoke-browser.log.gz) |
| spec-before | fail | 1 | [Output](logs/spec-before.log.gz) |
| package-qualification | not-run | — | [Output](report.md) |

## Rollback

Revert the Task 17 commit to restore the earlier board component. The study notes are existing analysis-tree comments in Repository records and remain readable and exportable after rollback.
