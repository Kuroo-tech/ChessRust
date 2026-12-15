# Task 29/30 — Offline native packaging for Windows, Linux and Android
**Canonical specification | Planned — not implemented or verified**

Read [AGENTS.md](../AGENTS.md), [docs.md](../docs.md), [manifest](tasks_manifest.json), this task and prerequisite evidence. Human ratings are independent per §4 pool. Computer play is practice only. Greenfield application; no Apple targets or unauthorized deployment. Scope-specific Core gates mandatory; evaluate Qualified/Optional with tested fallback. Do not reinterpret a contract independently.

## 1. Prerequisites and required context
Dependencies: [1](tasks_1.md), [15](tasks_15.md), [16](tasks_16.md), [17](tasks_17.md), [18](tasks_18.md), [19](tasks_19.md), [20](tasks_20.md), [21](tasks_21.md), [27](tasks_27.md). Validate actual prerequisite evidence/scope fingerprints per §12.4 and focused smoke before coding; a Planned document is not implementation evidence.

Canonical contracts:
- [01-product.md](../CONTRACTS/01-product.md)
- [02-architecture.md](../CONTRACTS/02-architecture.md)
- [07-gameplay-ux.md](../CONTRACTS/07-gameplay-ux.md)
- [08-storage.md](../CONTRACTS/08-storage.md)
- [10-online-private.md](../CONTRACTS/10-online-private.md)
- [11-runtime-distribution.md](../CONTRACTS/11-runtime-distribution.md)
- [12-quality-release.md](../CONTRACTS/12-quality-release.md)

Structural schemas (Rust semantic validation still mandatory):
- [task-result.v1.schema.json](../SCHEMAS/task-result.v1.schema.json)

## 2. Implementation checklist
- Tauri v2 thin wrapper and same Leptos bundle, stable app ID, app-private native redb, scoped typed Rust IPC, platform file picker, safe area/back/rotation, offline cold launch with installed assets; no local HTTP daemon or privileged remote pages. Actual redb durability upgrade/kill/disk-full on targets; no Apple.
- Windows x86_64 installer, Linux x86_64 AppImage, Android arm64 APK and emulator test if useful, ABI/SDK/runtime prerequisites, SHA-256, install/upgrade/uninstall and rollback. Signed release only authorized keys, debug clearly labeled. Native acceleration only qualified same engine.
- Actual OS/VM/device test both variants/input/premove, practice/Review/Train/Study/Library/backup and cross-target portable restore. Verify offline launch after process death and upgrade, restricted IPC and no unapproved egress. Record physical Android thermal/latency evidence; integrated online/correspondence/cross-network target tests are mandatory in Task 28. Build only development packages unless full release gate is met.
- Resolve Task 1 native/Android blockers; run physical Android app-private redb commit/reopen, kill-before/after commit, disk-full/upgrade and lifecycle recovery. A debug package is not a signed release. Run local threat model, strict IPC, dependency/license, parser and no-egress gates before calling an offline preview usable.

## 3. Acceptance groups
- **29-A** — Actual package install/offline/relaunch/upgrade and durable redb for each target.
- **29-B** — Actual cross-platform offline flows, both variants, backup round-trip and no client rating mutation.
- **29-C** — Native IPC/purity/permissions/storage/worker safety, no hidden server.
- **29-D** — Artifact hashes/signing state/ABI/support matrix, physical device metrics or NOT RUN blocker.

## 4. Scope and evidence
Deliver only this slice and necessary contract-aligned regression fixes. Run AGENTS section 4 gates and focused tests, record actual commands, exit codes, target and environment; missing runtime is NOT RUN, never pass. Preserve verified prerequisite behavior, no stubs as features. Write `evidence/task_29/report.md` and `result.json` conforming to the task-result schema. Include source identity and scope/spec fingerprints, all four acceptance IDs, capability statuses/reasons, actual outputs/benchmarks, blockers, security/purity/rights implications and rollback. No automatic publication; no unqualified claims. Do not start another task automatically or a dependent task with failed mandatory prerequisite.
