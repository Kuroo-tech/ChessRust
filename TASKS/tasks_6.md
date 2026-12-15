# Task 06/30 — Scalar bitboard engine and PositionDelta baseline
**Canonical specification | Planned — not implemented or verified**

Read [AGENTS.md](../AGENTS.md), [docs.md](../docs.md), [manifest](tasks_manifest.json), this task and prerequisite evidence. Human ratings are independent per §4 pool. Computer play is practice only. Greenfield application; no Apple targets or unauthorized deployment. Scope-specific Core gates mandatory; evaluate Qualified/Optional with tested fallback. Do not reinterpret a contract independently.

## 1. Prerequisites and required context
Dependencies: [2](tasks_2.md), [3](tasks_3.md), [4](tasks_4.md), [5](tasks_5.md). Validate actual prerequisite evidence/scope fingerprints per §12.4 and focused smoke before coding; a Planned document is not implementation evidence.

Canonical contracts:
- [01-product.md](../CONTRACTS/01-product.md)
- [02-architecture.md](../CONTRACTS/02-architecture.md)
- [03-chess-rules.md](../CONTRACTS/03-chess-rules.md)
- [05-engine.md](../CONTRACTS/05-engine.md)
- [12-quality-release.md](../CONTRACTS/12-quality-release.md)

Structural schemas (Rust semantic validation still mandatory):
- [task-result.v1.schema.json](../SCHEMAS/task-result.v1.schema.json)

## 2. Implementation checklist
- One Rust search engine for local AI, Review and authoritative server bot: iterative deepening, negamax alpha-beta, quiescence with legal evasions, typed cp/mate, terminal/repetition before eval, bounded TT and exact/lower/upper scores, legal unique MultiPV. Node/depth/time/memory caps, stable legal partial fallback and cancellation.
- Implement scalar HCE baseline and compact move/hash/history without hot-loop FEN parsing; PositionDelta boundary from before/after bitboards, only materialize when needed; full/incremental and rollback parity with special Chess960/EP/promotion/king context. Document node accounting, mate distance, TT history-dependent keys and aggregate budgets.
- Independent tactic/terminal/legality fixtures, fixed seed and reference opponent. Record true NPS, depth/nodes/time/memory and baseline size on named hardware. No modern pruning or NNUE default yet.

## 3. Acceptance groups
- **06-A** — Mate/tactics/terminal/legality and MultiPV with bounds/cancel.
- **06-B** — TT key, repetition, exact budget, special-move delta/full recomputation parity.
- **06-C** — Native/WASM scalar regression and differential fixtures; real baseline raw metrics.
- **06-D** — No runtime second engine/IO, reusable same source for server and Review.

## 4. Scope and evidence
Deliver only this slice and necessary contract-aligned regression fixes. Run AGENTS section 4 gates and focused tests, record actual commands, exit codes, target and environment; missing runtime is NOT RUN, never pass. Preserve verified prerequisite behavior, no stubs as features. Write `evidence/task_6/report.md` and `result.json` conforming to the task-result schema. Include source identity and scope/spec fingerprints, all four acceptance IDs, capability statuses/reasons, actual outputs/benchmarks, blockers, security/purity/rights implications and rollback. No automatic publication; no unqualified claims. Do not start another task automatically or a dependent task with failed mandatory prerequisite.
