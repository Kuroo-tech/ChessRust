# Task 05/30 — Clock domain, pool Elo, AI matchmaking policy
**Canonical specification | Planned — not implemented or verified**

Read [AGENTS.md](../AGENTS.md), [docs.md](../docs.md), [manifest](tasks_manifest.json), this task and prerequisite evidence. Human ratings are independent per §4 pool. Computer play is practice only. Greenfield application; no Apple targets or unauthorized deployment. Scope-specific Core gates mandatory; evaluate Qualified/Optional with tested fallback. Do not reinterpret a contract independently.

## 1. Prerequisites and required context
Dependencies: [2](tasks_2.md), [3](tasks_3.md), [4](tasks_4.md). Validate actual prerequisite evidence/scope fingerprints per §12.4 and focused smoke before coding; a Planned document is not implementation evidence.

Canonical contracts:
- [01-product.md](../CONTRACTS/01-product.md)
- [02-architecture.md](../CONTRACTS/02-architecture.md)
- [03-chess-rules.md](../CONTRACTS/03-chess-rules.md)
- [04-unified-elo.md](../CONTRACTS/04-unified-elo.md)
- [07-gameplay-ux.md](../CONTRACTS/07-gameplay-ux.md)
- [08-storage.md](../CONTRACTS/08-storage.md)
- [10-online-private.md](../CONTRACTS/10-online-private.md)

Structural schemas (Rust semantic validation still mandatory):
- [task-result.v1.schema.json](../SCHEMAS/task-result.v1.schema.json)

## 2. Implementation checklist
- Pure clock/transition commands with injected monotonic elapsed, presets/custom bounds, exact flag-before-move, increment once, revision/idempotency and local recovery paused. Server clock uses the same domain and later authoritative adapter; never trust client time.
- Implement one `Rating` model, independent count and revision per pool, §4 formula and K, classification boundaries and Chess960 precedence. Compute only proposed pure rating transitions here; Task 23 owns official transaction. Immutable match snapshots, one active ranked account lock contract, import/casual no delta.
- Seeded 90/10 disjoint AI selection with bounded fallback, stable color/rematch and anchor validation; human queue policy pure fixtures with deterministic wait expansion, no fake human. Explicit practice vs ranked policy, only humans rate; no premature server code.

## 3. Acceptance groups
- **05-A** — Clock races/increment/timeout/draw and stale/duplicate commands.
- **05-B** — Elo golden vectors all formats, same input same delta, pool isolation, clamp and both K values.
- **05-C** — 10k seeded AI selections and band boundaries/empty fallback; human queue policy no fake pairing.
- **05-D** — Model/serialization/property tests, offline/import/unqualified/disputed cannot propose official rating.

## 4. Scope and evidence
Deliver only this slice and necessary contract-aligned regression fixes. Run AGENTS section 4 gates and focused tests, record actual commands, exit codes, target and environment; missing runtime is NOT RUN, never pass. Preserve verified prerequisite behavior, no stubs as features. Write `evidence/task_5/report.md` and `result.json` conforming to the task-result schema. Include source identity and scope/spec fingerprints, all four acceptance IDs, capability statuses/reasons, actual outputs/benchmarks, blockers, security/purity/rights implications and rollback. No automatic publication; no unqualified claims. Do not start another task automatically or a dependent task with failed mandatory prerequisite.
