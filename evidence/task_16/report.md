# Task 16 evidence

**Status `verified-local`.** All mandatory Task 16 gates passed. Task 17 is the next eligible task on the board branch.

## Pre-flight verification

The checkout began clean on `work` at `7ab380b0a4c8d8e7af33fcd8bb18ce4e1cf0cc62a09731bd5f465b0deb4228b5`. The audit verified direct prerequisite results and reports for Tasks 1, 3, 4 and 15, prerequisite chain hashes, retained artifacts, acceptance IDs and historical fingerprints. Task 1 uses its retained Task 2 normalization audit. Task 15's source scope and specification matched the clean checkout exactly. The audit lists historical input changes and identifies superseded generated builds. Focused Chess960, record, storage and Chromium replay smoke passed on the pre-edit checkout.

Task 16 changes the web UI, visual assets, shared preference DTO and native IPC response decoding. The added setting variant extends the backup schema. Current native/WASM Chess960 and record trace parity, native repository tests, redb IPC execution, full Rust/schema parity including preference negative cases, and browser practice/replay repeated the affected gates. Prior evidence retains its original source identity.

| Source field | SHA-256 |
| --- | --- |
| Spec | `8c33e21805ca304bf203f8ba0e1a754f215a78c29898021c05b9a804a30ac5a7` |
| Scope | `98f72a2407e4e84ee5d2f5ad599d7bb2a391f56016af3f1b55af3dfcfb13a52b` |
| Source tree | `240e8a3f7e5b2495fa1b85697092dd4c4db259300b2bd6d57e789d74ed2f79cf` |
| Source diff against clean base | `87b447ed5d10c4e098da587b8df78bc465d62a88da54229b41d780f5d81e42ad` |

The scope includes the required prerequisite closure, current manifest and canonical specifications, the locked workspaces and target inputs, source and CSS, the development browser/transition fixtures, and the evidence generator. Evidence and generated build artifacts are excluded from the source fingerprint.

## Acceptance groups

| Group | Status | Verification |
| --- | --- | --- |
| 16-A | pass | Square dimensions, orientation, labels and legal transition rendering, including stationary and swapped Chess960 pieces. |
| 16-B | pass | Twelve theme/width combinations, short landscape, actual 200% Chromium zoom, keyboard and AX tree, focus, touch and pen. |
| 16-C | pass | Local vector themes, contrast and non-color cues, opposed avatars/clocks, capture/material, persistent preferences and offline practice. |
| 16-D | pass | Production Chromium screenshots, castling and special move fixtures, observed startup and input baselines, production asset sizes, and replay and native IPC regression checks. |

## Visual and interaction baseline

Portrait widths 320, 360, 390, 768, 1024 and 1440 CSS px were checked in both theme/palette combinations. The production board ranged from 300 to 688 CSS px. Chromium also ran at 667 × 375 CSS px, with both clocks in view, and at actual 200% tab zoom, with a 640 CSS px effective width. The layout had zero horizontal page overflow. The visual review checked the clock and name wrapping, controls, keyboard focus, selection cues, piece silhouettes and board prominence before acceptance. It prompted a tighter landscape clock strip and a larger board at tablet widths. [Contact sheet](visual-matrix.jpg) · [Screenshots](screenshots/) · [Design tokens](../../docs/task-16-design.md)

Measured minimum text/non-text contrast ratios were 5.29/3.29 for light Sage and 5.36/3.62 for dark Clay. The interaction matrix checked system theme, persisted preferences, live focus, independent legal markers, check status, mouse, simulated touch, pen, and reduced motion. Physical Android rotation and system back are **NOT RUN** and remain part of Task 29.

## UI runtime and assets

Linux 7.0.0-48 x86_64, Intel Core i5-12450H, Rust 1.100.1, Trunk 0.22.2, Chromium 160.0.8195.19, Python 3.14.4. Startup measures first complete position to the second animation-frame callback after DOM insertion across 30 same-origin navigations. Input measures keydown to the second animation-frame callback, a paint opportunity proxy, over 30 local key presses. CDP TaskDuration covers renderer thread CPU between samples on the same document, and heap figures are JavaScript heap rather than full process memory. The input window had 0 of 59 frame intervals above 25 ms and 0 long tasks. Frame intervals describe this Chromium host. These are host development baselines.

| Metric | Samples | p50 | p95 |
| --- | --- | --- | --- |
| board ready double raf ms | 30 | 77.4 | 93.5 |
| keyboard renderer task cpu ms | 30 | 2.76 | 4.87 |
| js heap bytes | 30 | 11,925,148.0 | 20,417,664 |
| keyboard to double raf ms | 30 | 29.6 | 30.6 |
| frame interval ms | 59 | 16.7 | 16.8 |

| Encoding | Task 15 install bytes | Task 16 install bytes | Task 16 WASM bytes |
| --- | ---: | ---: | ---: |
| Raw | 12,727,378 | 15,070,805 | 14,989,028 |
| gzip | 1,536,028 | 1,805,793 | 1,789,025 |
| Brotli | 796,157 | 922,593 | 908,232 |

Brotli WASM was 737,210 bytes for UI and 171,022 bytes for the compat worker, within the individual 850/750 KiB allocations and 2 MiB total. Hashes and per-file sizes are recorded in the bundle output. Interface data and vectors render locally. Chromium observed same-origin requests only during startup and zero request attempts during the tested offline interaction and history flows. The shipment uses generated WASM bindings, local CSS and SVG, plus the existing local browser or Tauri APIs. Display preferences contain enumerated visual options only. The design document records CC0 piece and avatar provenance.

## Command results

| Gate | Status | Exit | Output |
| --- | --- | ---: | --- |
| check | pass | 0 | [check.log.gz](logs/check.log.gz) |
| clippy | pass | 0 | [clippy.log.gz](logs/clippy.log.gz) |
| diff | pass | 0 | [diff.log.gz](logs/diff.log.gz) |
| fixture-bindings | pass | 0 | [fixture-bindings.log.gz](logs/fixture-bindings.log.gz) |
| fixture-build | pass | 0 | [fixture-build.log.gz](logs/fixture-build.log.gz) |
| fmt | pass | 0 | [fmt.log.gz](logs/fmt.log.gz) |
| graph-web | pass | 0 | [graph-web.log.gz](logs/graph-web.log.gz) |
| graph-worker | pass | 0 | [graph-worker.log.gz](logs/graph-worker.log.gz) |
| matrix | pass | 0 | [matrix.log.gz](logs/matrix.log.gz) |
| native | pass | 0 | [native.log.gz](logs/native.log.gz) |
| parity-native | pass | 0 | [parity-native.log.gz](logs/parity-native.log.gz) |
| parity-wasm | pass | 0 | [parity-wasm.log.gz](logs/parity-wasm.log.gz) |
| preserved-practice | pass | 0 | [preserved-practice.log.gz](logs/preserved-practice.log.gz) |
| preserved-replay | pass | 0 | [preserved-replay.log.gz](logs/preserved-replay.log.gz) |
| purity | pass | 0 | [purity.log.gz](logs/purity.log.gz) |
| rich | pass | 0 | [rich.log.gz](logs/rich.log.gz) |
| schema-parity | pass | 0 | [schema-parity.log.gz](logs/schema-parity.log.gz) |
| shell-fmt | pass | 0 | [shell-fmt.log.gz](logs/shell-fmt.log.gz) |
| shell-graph | pass | 0 | [shell-graph.log.gz](logs/shell-graph.log.gz) |
| shell-ipc | pass | 0 | [shell-ipc.log.gz](logs/shell-ipc.log.gz) |
| shell | pass | 0 | [shell.log.gz](logs/shell.log.gz) |
| sizes-after | pass | 0 | [sizes-after.log.gz](logs/sizes-after.log.gz) |
| sizes-before | pass | 0 | [sizes-before.log.gz](logs/sizes-before.log.gz) |
| spec | pass | 0 | [spec.log.gz](logs/spec.log.gz) |
| task3-bindings | pass | 0 | [task3-bindings.log.gz](logs/task3-bindings.log.gz) |
| task3-parity | pass | 0 | [task3-parity.log.gz](logs/task3-parity.log.gz) |
| task4-bindings | pass | 0 | [task4-bindings.log.gz](logs/task4-bindings.log.gz) |
| task4-parity | pass | 0 | [task4-parity.log.gz](logs/task4-parity.log.gz) |
| test | pass | 0 | [test.log.gz](logs/test.log.gz) |
| trunk | pass | 0 | [trunk.log.gz](logs/trunk.log.gz) |
| wasm | pass | 0 | [wasm.log.gz](logs/wasm.log.gz) |
| web | pass | 0 | [web.log.gz](logs/web.log.gz) |
| worker | pass | 0 | [worker.log.gz](logs/worker.log.gz) |
| preflight | pass | 0 | [preflight.log.gz](logs/preflight.log.gz) |
| smoke-core | pass | 0 | [smoke-core.log.gz](logs/smoke-core.log.gz) |
| smoke-browser | pass | 0 | [smoke-browser.log.gz](logs/smoke-browser.log.gz) |
| smoke-store | pass | 0 | [smoke-store.log.gz](logs/smoke-store.log.gz) |
| android-physical | not-run | — | [report.md](report.md) |

## Rollback

Revert the Task 16 source and asset changes. Keep the existing IndexedDB or redb repository and export local data with a build that understands display_preferences before switching to an older backup importer. The additional display record does not require a database migration.
