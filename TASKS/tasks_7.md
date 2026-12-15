# Task 07/30 — Benchmark-gated modern search
**Canonical specification | Planned — not implemented or verified**

Read [AGENTS.md](../AGENTS.md), [docs.md](../docs.md), [manifest](tasks_manifest.json), this task and prerequisite evidence. Human ratings are independent per §4 pool. Computer play is practice only. Greenfield application; no Apple targets or unauthorized deployment. Scope-specific Core gates mandatory; evaluate Qualified/Optional with tested fallback. Do not reinterpret a contract independently.

## 1. Prerequisites and required context
Dependencies: [6](tasks_6.md). Validate actual prerequisite evidence/scope fingerprints per §12.4 and focused smoke before coding; a Planned document is not implementation evidence.

Canonical contracts:
- [01-product.md](../CONTRACTS/01-product.md)
- [02-architecture.md](../CONTRACTS/02-architecture.md)
- [05-engine.md](../CONTRACTS/05-engine.md)
- [12-quality-release.md](../CONTRACTS/12-quality-release.md)

Structural schemas (Rust semantic validation still mandatory):
- [task-result.v1.schema.json](../SCHEMAS/task-result.v1.schema.json)

## 2. Implementation checklist
- Independently evaluate PVS, aspiration windows, move ordering/SEE/history/killer, LMR and NMP; guards for check, PV, tactical captures, zugzwang, null-history and re-search/bounds. Preserve complete scalar fallback; no fake full-width proof.
- Each patch isolated with ablation, correctness suite, fixed-node and fixed-time paired games, predeclared SPRT or sample/CI, latency/memory measurements. Reject or disable insufficient/regressive techniques; no fixture tuning, no NPS-only strength claim.
- Keep one search contract and version; record knobs and rollback, run both variants and partial/bounded search cases. Deep/Brilliant verification may reduce pruning with measured cost.

## 3. Acceptance groups
- **07-A** — Correctness with mate, zugzwang, check evasion, TT and re-search negatives.
- **07-B** — Paired A/B evidence per technique or inconclusive/disabled rationale.
- **07-C** — Fixed-time/node, memory and tactical strength no regression or honest fallback.
- **07-D** — Stable versioned search contract and native/WASM parity.

## 4. Scope and evidence
Deliver only this slice and necessary contract-aligned regression fixes. Run AGENTS section 4 gates and focused tests, record actual commands, exit codes, target and environment; missing runtime is NOT RUN, never pass. Preserve verified prerequisite behavior, no stubs as features. Write `evidence/task_7/report.md` and `result.json` conforming to the task-result schema. Include source identity and scope/spec fingerprints, all four acceptance IDs, capability statuses/reasons, actual outputs/benchmarks, blockers, security/purity/rights implications and rollback. No automatic publication; no unqualified claims. Do not start another task automatically or a dependent task with failed mandatory prerequisite.
