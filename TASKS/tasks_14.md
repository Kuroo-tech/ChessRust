# Task 14/30 — FSRS personal trainer and immutable review events
**Canonical specification | Planned — not implemented or verified**

Read [AGENTS.md](../AGENTS.md), [docs.md](../docs.md), [manifest](tasks_manifest.json), this task and prerequisite evidence. Human ratings are independent per §4 pool. Computer play is practice only. Greenfield application; no Apple targets or unauthorized deployment. Scope-specific Core gates mandatory; evaluate Qualified/Optional with tested fallback. Do not reinterpret a contract independently.

## 1. Prerequisites and required context
Dependencies: [4](tasks_4.md), [13](tasks_13.md). Validate actual prerequisite evidence/scope fingerprints per §12.4 and focused smoke before coding; a Planned document is not implementation evidence.

Canonical contracts:
- [01-product.md](../CONTRACTS/01-product.md)
- [02-architecture.md](../CONTRACTS/02-architecture.md)
- [06-review-training.md](../CONTRACTS/06-review-training.md)
- [08-storage.md](../CONTRACTS/08-storage.md)
- [12-quality-release.md](../CONTRACTS/12-quality-release.md)

Structural schemas (Rust semantic validation still mandatory):
- [task-result.v1.schema.json](../SCHEMAS/task-result.v1.schema.json)

## 2. Implementation checklist
- Use verified Rust FSRS scheduler, versioned parameters/hash, Again/Hard/Good/Easy, due/new/ahead queues and daily limits, explicit grade vs solve distinction. Immutable ReviewEvent and correction event for undo, injected time, deterministic replay and schedule rebuilding across version/parameter changes; no trainer/optimizer shipped.
- Handle clock rollback/time-zone/day boundaries, duplicate attempts/events, wrong answer/hint/equivalent solution, no fabricated past review. Return event+schedule pure; atomic commit in Task 15. Reanalysis merges without deleting learning progress.
- Reference vectors and property tests, import/replay/correction conflict handling, due count/streak not coercive, no mutation to official Elo.

## 3. Acceptance groups
- **14-A** — Reference FSRS vectors and scheduler/version parity.
- **14-B** — Grade/event replay, correction, clock anomaly and deterministic due order.
- **14-C** — Equivalent solution/hint/attempt semantics, no double grade or rating.
- **14-D** — Native/WASM, bounded queues and future migration contract.

## 4. Scope and evidence
Deliver only this slice and necessary contract-aligned regression fixes. Run AGENTS section 4 gates and focused tests, record actual commands, exit codes, target and environment; missing runtime is NOT RUN, never pass. Preserve verified prerequisite behavior, no stubs as features. Write `evidence/task_14/report.md` and `result.json` conforming to the task-result schema. Include source identity and scope/spec fingerprints, all four acceptance IDs, capability statuses/reasons, actual outputs/benchmarks, blockers, security/purity/rights implications and rollback. No automatic publication; no unqualified claims. Do not start another task automatically or a dependent task with failed mandatory prerequisite.
