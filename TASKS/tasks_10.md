# Task 10/30 — Bot policy, human-like decisions and common-scale calibration
**Canonical specification | Planned — not implemented or verified**

Read [AGENTS.md](../AGENTS.md), [docs.md](../docs.md), [manifest](tasks_manifest.json), this task and prerequisite evidence. One official ChessRust Elo; no separate pools. Greenfield application; no Apple targets or unauthorized deployment. Scope-specific Core gates mandatory; evaluate Qualified/Optional with tested fallback. Do not reinterpret a contract independently.

## 1. Prerequisites and required context
Dependencies: [5](tasks_5.md), [6](tasks_6.md), [7](tasks_7.md), [8](tasks_8.md), [9](tasks_9.md). Validate actual prerequisite evidence/scope fingerprints per §12.4 and focused smoke before coding; a Planned document is not implementation evidence.

Canonical contracts:
- [01-product.md](../CONTRACTS/01-product.md)
- [02-architecture.md](../CONTRACTS/02-architecture.md)
- [04-unified-elo.md](../CONTRACTS/04-unified-elo.md)
- [05-engine.md](../CONTRACTS/05-engine.md)
- [09-universe-study.md](../CONTRACTS/09-universe-study.md)
- [12-quality-release.md](../CONTRACTS/12-quality-release.md)

Structural schemas (Rust semantic validation still mandatory):
- [task-result.v1.schema.json](../SCHEMAS/task-result.v1.schema.json)
- [worker-protocol.v1.schema.json](../SCHEMAS/worker-protocol.v1.schema.json)

## 2. Implementation checklist
- Implement versioned tier seed table, legal exact candidate softmax/temperature/drop and mate ordering, bounded style/time behavior, draw/resign rules, time scramble under 10s with real deadline; no rubber-banding. One BotDecision contract for local/server. Optional Polyglot <=512 KiB licensed and validated, Standard only, search fallback; Optional Maia-style prior only as legal rerank after qualification.
- Calibrate each variant/time/runtime configuration against reference and paired matches, report confidence and monotonicity; initial anchors on ChessRust common scale and later consented human pilot in Task 24. No ranking with unsupported anchor/config, practice label. Frozen policy for rated start. Fixed display anchor per bot; no synthetic Elo inflation or extra player pool.
- Human-like metrics (CPL, mate errors, opening diversity, time distribution) and reproducible fixtures; choose explicit fallback where evidence insufficient.

## 3. Acceptance groups
- **10-A** — Seeded policy, legal candidates, clocks, resign/draw and no late moves.
- **10-B** — Opening book validation/rights or disabled and search fallback, Chess960 exclusion.
- **10-C** — Measured calibration per configuration or practice-only, confidence, no exact unsupported rating.
- **10-D** — Worker/native server reusable contract and fictional identity/no hidden online calls.

## 4. Scope and evidence
Deliver only this slice and necessary contract-aligned regression fixes. Run AGENTS section 4 gates and focused tests, record actual commands, exit codes, target and environment; missing runtime is NOT RUN, never pass. Preserve verified prerequisite behavior, no stubs as features. Write `evidence/task_10/report.md` and `result.json` conforming to the task-result schema. Include source identity and scope/spec fingerprints, all four acceptance IDs, capability statuses/reasons, actual outputs/benchmarks, blockers, security/purity/rights implications and rollback. No automatic publication; no unqualified claims. Do not start another task automatically or a dependent task with failed mandatory prerequisite.
