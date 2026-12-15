# Task 02/30 — Canonical board, Standard rules and state machine
**Canonical specification | Planned — not implemented or verified**

Read [AGENTS.md](../AGENTS.md), [docs.md](../docs.md), [manifest](tasks_manifest.json), this task and prerequisite evidence. Human ratings are independent per §4 pool. Computer play is practice only. Greenfield application; no Apple targets or unauthorized deployment. Scope-specific Core gates mandatory; evaluate Qualified/Optional with tested fallback. Do not reinterpret a contract independently.

## 1. Prerequisites and required context
Dependencies: [1](tasks_1.md). Validate actual prerequisite evidence/scope fingerprints per §12.4 and focused smoke before coding; a Planned document is not implementation evidence.

Canonical contracts:
- [01-product.md](../CONTRACTS/01-product.md)
- [02-architecture.md](../CONTRACTS/02-architecture.md)
- [03-chess-rules.md](../CONTRACTS/03-chess-rules.md)
- [12-quality-release.md](../CONTRACTS/12-quality-release.md)

Structural schemas (Rust semantic validation still mandatory):
- [task-result.v1.schema.json](../SCHEMAS/task-result.v1.schema.json)

## 2. Implementation checklist
- Build one typed canonical board and legal move reducer, FEN, SAN/UCI boundary, validated promotion/castling/EP, check/mate/stalemate, counters/history and immutable terminal state. Use injected clocks/RNG; no UI or IO in core.
- Distinguish threefold/50-move claims from automatic fivefold/75-move; proposed-move claims, checkmate precedence, repetition with legal EP/castling rights. Dead-position and timeout-with-no-possible-mate fixtures in both colors; unknown rare adjudication produces explicit unresolved result, not guessed win/draw or score.
- Golden Perft (published independently verified fixtures), property legal moves, failed commands no mutation, hash/history parity, negative FEN/parser cases; record baseline and environment. Keep Standard rules reusable for Chess960.

## 3. Acceptance groups
- **02-A** — Standard legality, perft and special move golden fixtures.
- **02-B** — Terminal/draw/claim/timeout uncertainty, mate priority, no invalid state mutation.
- **02-C** — Property legal replay/hash/counters, malformed and oversize input, stale revision.
- **02-D** — Native/WASM parity and test-only independent reference, no UI/IO dependencies.

## 4. Scope and evidence
Deliver only this slice and necessary contract-aligned regression fixes. Run AGENTS section 4 gates and focused tests, record actual commands, exit codes, target and environment; missing runtime is NOT RUN, never pass. Preserve verified prerequisite behavior, no stubs as features. Write `evidence/task_2/report.md` and `result.json` conforming to the task-result schema. Include source identity and scope/spec fingerprints, all four acceptance IDs, capability statuses/reasons, actual outputs/benchmarks, blockers, security/purity/rights implications and rollback. No automatic publication; no unqualified claims. Do not start another task automatically or a dependent task with failed mandatory prerequisite.
