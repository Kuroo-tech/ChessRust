# Task 30/30 — Comprehensive qualification and full online release candidate
**Canonical specification | Planned — not implemented or verified**

Read [AGENTS.md](../AGENTS.md), [docs.md](../docs.md), [manifest](tasks_manifest.json), this task and prerequisite evidence. Human ratings are independent per §4 pool. Computer play is practice only. Greenfield application; no Apple targets or unauthorized deployment. Scope-specific Core gates mandatory; evaluate Qualified/Optional with tested fallback. Do not reinterpret a contract independently.

## 1. Prerequisites and required context
Dependencies: [1](tasks_1.md), [2](tasks_2.md), [3](tasks_3.md), [4](tasks_4.md), [5](tasks_5.md), [6](tasks_6.md), [7](tasks_7.md), [8](tasks_8.md), [9](tasks_9.md), [10](tasks_10.md), [11](tasks_11.md), [12](tasks_12.md), [13](tasks_13.md), [14](tasks_14.md), [15](tasks_15.md), [16](tasks_16.md), [17](tasks_17.md), [18](tasks_18.md), [19](tasks_19.md), [20](tasks_20.md), [21](tasks_21.md), [22](tasks_22.md), [23](tasks_23.md), [24](tasks_24.md), [25](tasks_25.md), [26](tasks_26.md), [27](tasks_27.md), [28](tasks_28.md), [29](tasks_29.md). Validate actual prerequisite evidence/scope fingerprints per §12.4 and focused smoke before coding; a Planned document is not implementation evidence.

Canonical contracts:
- [01-product.md](../CONTRACTS/01-product.md)
- [02-architecture.md](../CONTRACTS/02-architecture.md)
- [03-chess-rules.md](../CONTRACTS/03-chess-rules.md)
- [04-unified-elo.md](../CONTRACTS/04-unified-elo.md)
- [05-engine.md](../CONTRACTS/05-engine.md)
- [06-review-training.md](../CONTRACTS/06-review-training.md)
- [07-gameplay-ux.md](../CONTRACTS/07-gameplay-ux.md)
- [08-storage.md](../CONTRACTS/08-storage.md)
- [09-universe-study.md](../CONTRACTS/09-universe-study.md)
- [10-online-private.md](../CONTRACTS/10-online-private.md)
- [11-runtime-distribution.md](../CONTRACTS/11-runtime-distribution.md)
- [12-quality-release.md](../CONTRACTS/12-quality-release.md)

Structural schemas (Rust semantic validation still mandatory):
- [task-result.v1.schema.json](../SCHEMAS/task-result.v1.schema.json)

## 2. Implementation checklist
- Validate 30 evidence reports and schema/manifest/DAG, all 120 acceptance groups with pass/fail/not-run and capability tier; reproduce full locked build/test/lint/perft/fuzz/native-WASM/browser/package and actual server+DB integration. No claim implemented from Planned docs.
- Full flows Standard/Chess960 all starts/castles, engine search/HCE/qualified eval, Bot Universe real corpus/history, annotation/premove, gameplay/Review/FSRS/Study, redb/IndexedDB/backup, offline launch, real human queue and private rooms/async, unrated computer and independent human pools, concurrent two-account atomic ledger, receipt replay and abuse controls. Offline practice and signed fallback no score; direct RTC optional qualification.
- Actual staging infrastructure TLS/auth/DB restore/load/soak/reconnect/clock/failure/operations/privacy/incident/rollback runbook, distinct networks and targets, benchmark raw p50/p95/CI and sizes including server compute/hosting estimate, no fake strength or security. Purity audit all tracked code and shipped artifacts, SBOM/rights/secrets/signatures. Missing Core or approved hosting/security/real runtime = release-blocked, honest offline preview if appropriate. No auto publish/deploy or spend.

## 3. Acceptance groups
- **30-A** — All evidence schema/120 groups and actual full correctness/runtime/purity gates.
- **30-B** — Official online mode matrix, pool isolation, concurrency/abuse/receipt/auth/DB restore and cross-network tests.
- **30-C** — Measured engine/UI/bundle/server resources including §11.3 offline and connected reports, calibration/CI, Qualified/Optional fallback.
- **30-D** — Release artifacts/checksums/security/rights/ops/rollback and explicit owner approval; blockers honest.

## 4. Scope and evidence
Deliver only this slice and necessary contract-aligned regression fixes. Run AGENTS section 4 gates and focused tests, record actual commands, exit codes, target and environment; missing runtime is NOT RUN, never pass. Preserve verified prerequisite behavior, no stubs as features. Write `evidence/task_30/report.md` and `result.json` conforming to the task-result schema. Include source identity and scope/spec fingerprints, all four acceptance IDs, capability statuses/reasons, actual outputs/benchmarks, blockers, security/purity/rights implications and rollback. No automatic publication; no unqualified claims. Do not start another task automatically or a dependent task with failed mandatory prerequisite.
