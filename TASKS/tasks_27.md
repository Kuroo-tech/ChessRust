# Task 27/30 — Offline PWA install, update safety and runtime isolation
**Canonical specification | Planned — not implemented or verified**

Read [AGENTS.md](../AGENTS.md), [docs.md](../docs.md), [manifest](tasks_manifest.json), this task and prerequisite evidence. Human ratings are independent per §4 pool. Computer play is practice only. Greenfield application; no Apple targets or unauthorized deployment. Scope-specific Core gates mandatory; evaluate Qualified/Optional with tested fallback. Do not reinterpret a contract independently.

## 1. Prerequisites and required context
Dependencies: [9](tasks_9.md), [15](tasks_15.md), [16](tasks_16.md), [18](tasks_18.md), [19](tasks_19.md), [20](tasks_20.md), [21](tasks_21.md). Validate actual prerequisite evidence/scope fingerprints per §12.4 and focused smoke before coding; a Planned document is not implementation evidence.

Canonical contracts:
- [01-product.md](../CONTRACTS/01-product.md)
- [02-architecture.md](../CONTRACTS/02-architecture.md)
- [05-engine.md](../CONTRACTS/05-engine.md)
- [07-gameplay-ux.md](../CONTRACTS/07-gameplay-ux.md)
- [08-storage.md](../CONTRACTS/08-storage.md)
- [10-online-private.md](../CONTRACTS/10-online-private.md)
- [11-runtime-distribution.md](../CONTRACTS/11-runtime-distribution.md)
- [12-quality-release.md](../CONTRACTS/12-quality-release.md)

Structural schemas (Rust semantic validation still mandatory):
- [task-result.v1.schema.json](../SCHEMAS/task-result.v1.schema.json)

## 2. Implementation checklist
- Production Trunk hashed UI/compat worker + licensed bundled assets/corpus routes, static HTTPS origin, correct WASM MIME, precache complete offline preview scope. SW lifecycle/cache routing only; Rust update readiness, stage/verify/atomic activation, defer while active local match/backup/import/other tab; expose Rust readiness port for later online integration; preserve previous generation for rollback. No auth/session/game/provider response in service worker cache.
- Real browser first install, close/relaunch offline, multi-tab failed update, populated DB recovery and storage risk; no private API response caching even when online code is absent; test with local controlled fixtures. Actual online login/queue/reconnect and active-match update deferral are integrated in Task 28. Optional variants/assets local lazy by capability. Credentialless/require-corp/compat matrix actual same-origin isolation and safe CORS behavior using controlled fixtures; actual auth/provider qualification remains Task 28, no midgame origin reload.
- Enforce §11.3 offline limits and report component utilization, deltas, aggregate and actual install size, startup/input/cancellation, PWA cold offline and connected startup (no online feature claim); no remote dependence for practice/Review/Train/Study/Library/backup. Preview does not expose unimplemented online controls as working features. If online service is unavailable, local flows remain usable.

## 3. Acceptance groups
- **27-A** — Actual install/cold offline relaunch all local routes, zero unapproved egress.
- **27-B** — Atomic update/failure/rollback/multi-tab and active local game/import/backup deferral; typed readiness port.
- **27-C** — Actual COOP/COEP/cache isolation and fallback; no private API caching; online auth integration deferred to Task 28.
- **27-D** — Bundle/startup/runtime evidence and accountless offline behavior.

## 4. Scope and evidence
Deliver only this slice and necessary contract-aligned regression fixes. Run AGENTS section 4 gates and focused tests, record actual commands, exit codes, target and environment; missing runtime is NOT RUN, never pass. Preserve verified prerequisite behavior, no stubs as features. Write `evidence/task_27/report.md` and `result.json` conforming to the task-result schema. Include source identity and scope/spec fingerprints, all four acceptance IDs, capability statuses/reasons, actual outputs/benchmarks, blockers, security/purity/rights implications and rollback. No automatic publication; no unqualified claims. Do not start another task automatically or a dependent task with failed mandatory prerequisite.
