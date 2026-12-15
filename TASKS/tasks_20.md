# Task 20/30 — Review, Variation Tree, Library and FSRS Trainer UI
**Canonical specification | Planned — not implemented or verified**

Read [AGENTS.md](../AGENTS.md), [docs.md](../docs.md), [manifest](tasks_manifest.json), this task and prerequisite evidence. Human ratings are independent per §4 pool. Computer play is practice only. Greenfield application; no Apple targets or unauthorized deployment. Scope-specific Core gates mandatory; evaluate Qualified/Optional with tested fallback. Do not reinterpret a contract independently.

## 1. Prerequisites and required context
Dependencies: [4](tasks_4.md), [13](tasks_13.md), [14](tasks_14.md), [15](tasks_15.md), [16](tasks_16.md), [17](tasks_17.md), [18](tasks_18.md), [19](tasks_19.md). Validate actual prerequisite evidence/scope fingerprints per §12.4 and focused smoke before coding; a Planned document is not implementation evidence.

Canonical contracts:
- [01-product.md](../CONTRACTS/01-product.md)
- [02-architecture.md](../CONTRACTS/02-architecture.md)
- [06-review-training.md](../CONTRACTS/06-review-training.md)
- [07-gameplay-ux.md](../CONTRACTS/07-gameplay-ux.md)
- [08-storage.md](../CONTRACTS/08-storage.md)
- [09-universe-study.md](../CONTRACTS/09-universe-study.md)

Structural schemas (Rust semantic validation still mandatory):
- [task-result.v1.schema.json](../SCHEMAS/task-result.v1.schema.json)

## 2. Implementation checklist
- Review actual both-side progress, eval graph/White perspective, mate markers, accuracy coverage, version/budget/confidence, Best/played arrows, optional qualified badges; cancel/resume, error/retry, correct game A/B routing. Never expose current ranked/human active game analysis.
- Branch creation/navigation/edit/annotations, PV ephemeral until save, immutable mainline, SAN/RAV export; library paginated source/time/variant filters, import preview/backup/recovery. Shared board renderer.
- FSRS Due/New/Ahead, accepted equivalent solutions, hint/reveal/attempt, explicit grades/due preview/correction event, transaction commit and restore. No rating effect. Responsive mobile/desktop and actual Playwright workflows.

## 3. Acceptance groups
- **20-A** — Actual correct game/graph/ply/progress/coverage and stale/cancel.
- **20-B** — Variation tree UI roundtrip and original game unchanged.
- **20-C** — Trainer equivalent answers and event/schedule persistence/recovery.
- **20-D** — Library/import/export, accessibility and offline actual E2E.

## 4. Scope and evidence
Deliver only this slice and necessary contract-aligned regression fixes. Run AGENTS section 4 gates and focused tests, record actual commands, exit codes, target and environment; missing runtime is NOT RUN, never pass. Preserve verified prerequisite behavior, no stubs as features. Write `evidence/task_20/report.md` and `result.json` conforming to the task-result schema. Include source identity and scope/spec fingerprints, all four acceptance IDs, capability statuses/reasons, actual outputs/benchmarks, blockers, security/purity/rights implications and rollback. No automatic publication; no unqualified claims. Do not start another task automatically or a dependent task with failed mandatory prerequisite.
