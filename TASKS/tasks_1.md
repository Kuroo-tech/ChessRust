# Task 01/30 — Greenfield bootstrap, architecture ADR and feasibility
**Canonical specification | Planned — not implemented or verified**

Read [AGENTS.md](../AGENTS.md), [docs.md](../docs.md), [manifest](tasks_manifest.json), this task and prerequisite evidence. Human ratings are independent per §4 pool. Computer play is practice only. Greenfield application; no Apple targets or unauthorized deployment. Scope-specific Core gates mandatory; evaluate Qualified/Optional with tested fallback. Do not reinterpret a contract independently.

## 1. Prerequisites and required context
Dependencies: None — spec-only greenfield is valid. Validate actual prerequisite evidence/scope fingerprints per §12.4 and focused smoke before coding; a Planned document is not implementation evidence.

Canonical contracts:
- [01-product.md](../CONTRACTS/01-product.md)
- [02-architecture.md](../CONTRACTS/02-architecture.md)
- [11-runtime-distribution.md](../CONTRACTS/11-runtime-distribution.md)
- [12-quality-release.md](../CONTRACTS/12-quality-release.md)

Structural schemas (Rust semantic validation still mandatory):
- [task-manifest.schema.json](../SCHEMAS/task-manifest.schema.json)
- [task-result.v1.schema.json](../SCHEMAS/task-result.v1.schema.json)

## 2. Implementation checklist
- Initialize a clean Rust workspace with five client crates plus `chess-server` and a separate thin native shell. Pin toolchain/lockfile; audit licenses, target features and runtime exceptions. No imported application workspace, generated empty module forest or business implementation before its task.
- Spike cozy-chess Standard/Chess960, PGN codec, Leptos CSR/Trunk, independent UI/worker WASM, actual worker handshake and browser IndexedDB write/reload. Native redb temp-file write/commit/reopen plus actual subprocess kill/reopen at transaction boundaries. Measure minimal release UI/worker WASM raw/gzip/Brotli and dependency contribution, initial cold/warm startup and worker handshake on a real browser; reserve budget for later features, no engine benchmark before Task 6. Probe Tauri scoped bridge, Android app-private redb/process death and local Axum health/WSS + PostgreSQL transaction on available authorized environments. Record exact NOT RUN for unavailable SDK/DB/physical device; resolve those branch-specific blockers before Task 22 or 29 qualification, not by inventing compatibility.
- ADRs: canonical move notation and castling, storage by platform, server authority/auth/TLS/database and deployment scope, runtime isolation/bundle budgets, target matrix, privacy/purity/license inventory. Identify reference hardware and explicit unknowns; no search benchmark before Task 6. Run the supplied `python tools/check_spec.py` or equivalent with the recorded dependency version; establish CI commands, schema validation harness, acceptance evidence convention; no public deployment.

## 3. Acceptance groups
- **01-A** — New spec-only workspace, locked dependency graph, no imported implementation or non-Rust domain code, required compile/test gates.
- **01-B** — Actual native/WASM rule and UI/worker spikes; legal Chess960 fixture and notation conventions; license evidence.
- **01-C** — Actual IndexedDB and host redb persistence, commit/reopen and subprocess-kill evidence; scoped server/Android feasibility results or explicit branch blocker with required later gate (no claim of target verification).
- **01-D** — ADR, purity and transport-provider inventory, target-specific features, threat model, initial size/latency baselines, rights and manifest/schema validation.

## 4. Scope and evidence
Deliver only this slice and necessary contract-aligned regression fixes. Run AGENTS section 4 gates and focused tests, record actual commands, exit codes, target and environment; missing runtime is NOT RUN, never pass. Preserve verified prerequisite behavior, no stubs as features. Write `evidence/task_1/report.md` and `result.json` conforming to the task-result schema. Include source identity and scope/spec fingerprints, all four acceptance IDs, capability statuses/reasons, actual outputs/benchmarks, blockers, security/purity/rights implications and rollback. No automatic publication; no unqualified claims. Do not start another task automatically or a dependent task with failed mandatory prerequisite.

## 5. Task 1 stop rule and branch blockers

The mandatory foundation checks are a real host native build, client WASM compile, real browser worker/IndexedDB smoke, host redb durability spike, dependency/feature/license audit, initial measured bundle and manifest validation. Failed or absent foundation evidence blocks Task 1. A missing optional physical device, native package SDK or disposable PostgreSQL server is a recorded **branch-specific qualification blocker**, not evidence that those targets work. Task 22 must resolve server/DB runtime and Task 29 must resolve native/Android qualification; Task 15 still requires actual browser and host redb. A genuinely failing Rust purity or shared domain feasibility check is not deferrable. See §12.4 for exact scope and evidence. Stop after Task 1; do not build future functionality or launch the next task without owner instruction.
