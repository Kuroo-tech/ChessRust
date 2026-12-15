# Task 13/30 — Review intelligence, WDL, classification and puzzles
**Canonical specification | Planned — not implemented or verified**

Read [AGENTS.md](../AGENTS.md), [docs.md](../docs.md), [manifest](tasks_manifest.json), this task and prerequisite evidence. Human ratings are independent per §4 pool. Computer play is practice only. Greenfield application; no Apple targets or unauthorized deployment. Scope-specific Core gates mandatory; evaluate Qualified/Optional with tested fallback. Do not reinterpret a contract independently.

## 1. Prerequisites and required context
Dependencies: [3](tasks_3.md), [4](tasks_4.md), [6](tasks_6.md), [7](tasks_7.md), [8](tasks_8.md), [9](tasks_9.md), [10](tasks_10.md). Validate actual prerequisite evidence/scope fingerprints per §12.4 and focused smoke before coding; a Planned document is not implementation evidence.

Canonical contracts:
- [01-product.md](../CONTRACTS/01-product.md)
- [02-architecture.md](../CONTRACTS/02-architecture.md)
- [03-chess-rules.md](../CONTRACTS/03-chess-rules.md)
- [05-engine.md](../CONTRACTS/05-engine.md)
- [06-review-training.md](../CONTRACTS/06-review-training.md)
- [12-quality-release.md](../CONTRACTS/12-quality-release.md)

Structural schemas (Rust semantic validation still mandatory):
- [task-result.v1.schema.json](../SCHEMAS/task-result.v1.schema.json)

## 2. Implementation checklist
- Both sides per ply from canonical record/tree path, best vs played same perspective/budget including forced played search outside MultiPV; exact bounds and mate evidence, partial/confidence visible, cancel/resume checkpoint by content/config/engine/evaluator/model.
- Quick/Standard/Deep budgets and v1 expected-score proxy, accuracy/version and coverage, Great/Brilliant independently qualified with material sacrifice, independent re-search and positives/negatives, no hardcode. Material-aware v2 WDL optional-qualified: grouped train/held-out outcome data, normalized symmetric monotonic probabilities, Brier/log-loss/reliability and label regression; v1 fallback, preserve historical reports.
- Puzzle from confident mistakes/blunders, legal equivalent solutions, goal/context/policy dedup, provenance, no rating mutation; optional local Syzygy WDL/DTZ rights/50-move semantics, no unsupported variant/castling probes. Test missed mate/uncertainty/quiet/tactics and checkpoints.

## 3. Acceptance groups
- **13-A** — Perspective/mate/bounds/coverage classification and no fake certainty.
- **13-B** — Great/Brilliant and v2 WDL qualification or disabled, immutable versioned reports.
- **13-C** — Puzzle accepted equivalents, dedup/provenance and no score; Syzygy fallback.
- **13-D** — Both variants, cancel/resume and real budget/quality evidence.

## 4. Scope and evidence
Deliver only this slice and necessary contract-aligned regression fixes. Run AGENTS section 4 gates and focused tests, record actual commands, exit codes, target and environment; missing runtime is NOT RUN, never pass. Preserve verified prerequisite behavior, no stubs as features. Write `evidence/task_13/report.md` and `result.json` conforming to the task-result schema. Include source identity and scope/spec fingerprints, all four acceptance IDs, capability statuses/reasons, actual outputs/benchmarks, blockers, security/purity/rights implications and rollback. No automatic publication; no unqualified claims. Do not start another task automatically or a dependent task with failed mandatory prerequisite.
