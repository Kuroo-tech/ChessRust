# Task 08/30 — Evaluation qualification: tuned HCE and compact NNUE
**Canonical specification | Planned — not implemented or verified**

Read [AGENTS.md](../AGENTS.md), [docs.md](../docs.md), [manifest](tasks_manifest.json), this task and prerequisite evidence. Human ratings are independent per §4 pool. Computer play is practice only. Greenfield application; no Apple targets or unauthorized deployment. Scope-specific Core gates mandatory; evaluate Qualified/Optional with tested fallback. Do not reinterpret a contract independently.

## 1. Prerequisites and required context
Dependencies: [6](tasks_6.md), [7](tasks_7.md). Validate actual prerequisite evidence/scope fingerprints per §12.4 and focused smoke before coding; a Planned document is not implementation evidence.

Canonical contracts:
- [01-product.md](../CONTRACTS/01-product.md)
- [02-architecture.md](../CONTRACTS/02-architecture.md)
- [05-engine.md](../CONTRACTS/05-engine.md)
- [12-quality-release.md](../CONTRACTS/12-quality-release.md)

Structural schemas (Rust semantic validation still mandatory):
- [task-result.v1.schema.json](../SCHEMAS/task-result.v1.schema.json)

## 2. Implementation checklist
- HCE baseline remains complete; tune with licensed grouped train/validation/test dataset, documented score scale/objective, no leaked fixtures. Evaluate independently.
- NNUE candidate only with compatible licensed weights, version/hash/header/dimension/quantization bounds, incremental accumulator from PositionDelta, full refresh for king bucket, scalar/SIMD parity and special moves both variants. No external ML runtime/trainer/second engine. One evaluator per job and rated match; corrupt/absent model selects HCE before start; invalidate TT/Review cache and requalify anchors when evaluator changes.
- Fixed-node/fixed-time matches, tactical accuracy, mobile memory/thermal/startup/bundle; default NNUE only with measured gain. Otherwise disabled with HCE fallback. No manufactured model or Elo.

## 3. Acceptance groups
- **08-A** — HCE tuned or honest baseline with independent evidence.
- **08-B** — Licensed NNUE asset validation/full-incremental parity if candidate; disabled if absent.
- **08-C** — Strength, size and actual runtime measurements for selected configuration.
- **08-D** — Evaluator version and fallback/cache invalidation, both variants and no non-Rust logic.

## 4. Scope and evidence
Deliver only this slice and necessary contract-aligned regression fixes. Run AGENTS section 4 gates and focused tests, record actual commands, exit codes, target and environment; missing runtime is NOT RUN, never pass. Preserve verified prerequisite behavior, no stubs as features. Write `evidence/task_8/report.md` and `result.json` conforming to the task-result schema. Include source identity and scope/spec fingerprints, all four acceptance IDs, capability statuses/reasons, actual outputs/benchmarks, blockers, security/purity/rights implications and rollback. No automatic publication; no unqualified claims. Do not start another task automatically or a dependent task with failed mandatory prerequisite.
