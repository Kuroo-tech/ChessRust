# Task 12/30 — Legal AI-vs-AI history corpus and provenance
**Canonical specification | Planned — not implemented or verified**

Read [AGENTS.md](../AGENTS.md), [docs.md](../docs.md), [manifest](tasks_manifest.json), this task and prerequisite evidence. Human ratings are independent per §4 pool. Computer play is practice only. Greenfield application; no Apple targets or unauthorized deployment. Scope-specific Core gates mandatory; evaluate Qualified/Optional with tested fallback. Do not reinterpret a contract independently.

## 1. Prerequisites and required context
Dependencies: [4](tasks_4.md), [6](tasks_6.md), [10](tasks_10.md), [11](tasks_11.md). Validate actual prerequisite evidence/scope fingerprints per §12.4 and focused smoke before coding; a Planned document is not implementation evidence.

Canonical contracts:
- [01-product.md](../CONTRACTS/01-product.md)
- [02-architecture.md](../CONTRACTS/02-architecture.md)
- [04-unified-elo.md](../CONTRACTS/04-unified-elo.md)
- [08-storage.md](../CONTRACTS/08-storage.md)
- [09-universe-study.md](../CONTRACTS/09-universe-study.md)
- [12-quality-release.md](../CONTRACTS/12-quality-release.md)

Structural schemas (Rust semantic validation still mandatory):
- [task-result.v1.schema.json](../SCHEMAS/task-result.v1.schema.json)

## 2. Implementation checklist
- Actual engine self-play dev harness, fixed seeds/policies, >=24 distinct completed games, each bot >=2 appearances, connected graph, both variants. Legal terminal or explicit legitimate draw; unfinished not fabricated. Bounded nodes/ply/time, reproducibility and no hidden background generation.
- Store canonical PGN, start/variant, legal transcript/result/termination, source/hash/version, anchor snapshot and simulated time only if defined. Derive W/D/L from real generated games, no simulated official Elo ledger or fake dates. Preserve study references when corpus changes.
- Initial compressed roster+avatars+corpus target <=1 MiB, report actual, lazy index/page20. Optional explicit generate-more <=4 games/run with cancel/thermal cap, not active rated; no external engine shipped.

## 3. Acceptance groups
- **12-A** — Coverage/connected graph and legal complete corpus, both variants.
- **12-B** — Reproducible manifest/replay, no user Elo or fake stats.
- **12-C** — Asset/license/bytes, corrupt fallback and retained user study refs.
- **12-D** — Dev-only generation and optional bounded extra corpus or disabled.

## 4. Scope and evidence
Deliver only this slice and necessary contract-aligned regression fixes. Run AGENTS section 4 gates and focused tests, record actual commands, exit codes, target and environment; missing runtime is NOT RUN, never pass. Preserve verified prerequisite behavior, no stubs as features. Write `evidence/task_12/report.md` and `result.json` conforming to the task-result schema. Include source identity and scope/spec fingerprints, all four acceptance IDs, capability statuses/reasons, actual outputs/benchmarks, blockers, security/purity/rights implications and rollback. No automatic publication; no unqualified claims. Do not start another task automatically or a dependent task with failed mandatory prerequisite.
