# Task 09/30 — Adaptive runtime, worker protocol, SIMD and threads
**Canonical specification | Planned — not implemented or verified**

Read [AGENTS.md](../AGENTS.md), [docs.md](../docs.md), [manifest](tasks_manifest.json), this task and prerequisite evidence. Human ratings are independent per §4 pool. Computer play is practice only. Greenfield application; no Apple targets or unauthorized deployment. Scope-specific Core gates mandatory; evaluate Qualified/Optional with tested fallback. Do not reinterpret a contract independently.

## 1. Prerequisites and required context
Dependencies: [6](tasks_6.md), [7](tasks_7.md), [8](tasks_8.md). Validate actual prerequisite evidence/scope fingerprints per §12.4 and focused smoke before coding; a Planned document is not implementation evidence.

Canonical contracts:
- [01-product.md](../CONTRACTS/01-product.md)
- [02-architecture.md](../CONTRACTS/02-architecture.md)
- [05-engine.md](../CONTRACTS/05-engine.md)
- [11-runtime-distribution.md](../CONTRACTS/11-runtime-distribution.md)
- [12-quality-release.md](../CONTRACTS/12-quality-release.md)

Structural schemas (Rust semantic validation still mandatory):
- [task-result.v1.schema.json](../SCHEMAS/task-result.v1.schema.json)
- [worker-protocol.v1.schema.json](../SCHEMAS/worker-protocol.v1.schema.json)

## 2. Implementation checklist
- Separate UI WASM and compat engine worker compilation. Worker protocol typed version/request/game/position/generation/budget/result/progress/error/cancel; actual handshake, stale rejection and true cooperative cancellation or terminate/recreate, Play priority over Review.
- Scalar Core; qualify SIMD128 and threads with runtime instantiate/SharedArrayBuffer/isolation, bounded 4 desktop/2 Android, total nodes/time/TT/memory not multiplied. Native execution optional same engine via scoped IPC. No remote worker. Fallback between jobs or cancel/restart with remaining budget, not mid-ranked hidden policy switch.
- Apply §11.3 component and aggregate Brotli gates with utilization, signed headroom and baseline changes, report all actual files/assets, cancel p95 and startup; probe COEP credentialless/require-corp and compatible fallback without unsafe CORS/Origin changes. Account/game requests work under actual isolation or choose compat before match.

## 3. Acceptance groups
- **09-A** — Actual browser worker handshake/cancel/stale/watchdog, typed schema/semantic tests.
- **09-B** — Scalar/SIMD/native parity and threads aggregate limits or qualified disabled.
- **09-C** — Actual size/latency/memory, independent target build graph, compat offline.
- **09-D** — Isolation and fallback matrix, no unauthorized network or duplicate engine.

## 4. Scope and evidence
Deliver only this slice and necessary contract-aligned regression fixes. Run AGENTS section 4 gates and focused tests, record actual commands, exit codes, target and environment; missing runtime is NOT RUN, never pass. Preserve verified prerequisite behavior, no stubs as features. Write `evidence/task_9/report.md` and `result.json` conforming to the task-result schema. Include source identity and scope/spec fingerprints, all four acceptance IDs, capability statuses/reasons, actual outputs/benchmarks, blockers, security/purity/rights implications and rollback. No automatic publication; no unqualified claims. Do not start another task automatically or a dependent task with failed mandatory prerequisite.
