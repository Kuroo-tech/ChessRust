# Task 11/30 — Stable Bot Universe identity, avatars and personality
**Canonical specification | Planned — not implemented or verified**

Read [AGENTS.md](../AGENTS.md), [docs.md](../docs.md), [manifest](tasks_manifest.json), this task and prerequisite evidence. Human ratings are independent per §4 pool. Computer play is practice only. Greenfield application; no Apple targets or unauthorized deployment. Scope-specific Core gates mandatory; evaluate Qualified/Optional with tested fallback. Do not reinterpret a contract independently.

## 1. Prerequisites and required context
Dependencies: [3](tasks_3.md), [5](tasks_5.md), [10](tasks_10.md). Validate actual prerequisite evidence/scope fingerprints per §12.4 and focused smoke before coding; a Planned document is not implementation evidence.

Canonical contracts:
- [01-product.md](../CONTRACTS/01-product.md)
- [02-architecture.md](../CONTRACTS/02-architecture.md)
- [04-unified-elo.md](../CONTRACTS/04-unified-elo.md)
- [05-engine.md](../CONTRACTS/05-engine.md)
- [07-gameplay-ux.md](../CONTRACTS/07-gameplay-ux.md)
- [09-universe-study.md](../CONTRACTS/09-universe-study.md)

Structural schemas (Rust semantic validation still mandatory):
- [task-result.v1.schema.json](../SCHEMAS/task-result.v1.schema.json)
- [worker-protocol.v1.schema.json](../SCHEMAS/worker-protocol.v1.schema.json)

## 2. Implementation checklist
- >=24 stable fictional BotIds, unique handles, licensed/original local SVG avatars, six meaningful style families, profile descriptions, variant/time capabilities, anchor status, repertoire labels. Same ID/asset across restart/upgrade, deterministic bounded generated opponent if necessary.
- Style weights normalize, within eligible legal skill envelope; compare measured distribution, no person impersonation or fake online count. Computer catalog is practice only; practice may show difficulty/estimated, one displayed strength number and actual corpus statistics separate.
- Favorites/rivals/head-to-head domain, immutable opponent snapshots with policy/engine/evaluator/anchor versions. Direct challenge vs 90/10, cancel/rematch stable new IDs. Do not fabricate profile history or create endless roster.

## 3. Acceptance groups
- **11-A** — 24+ unique stable identities and six styles, legal local assets/hash.
- **11-B** — 90/10 deterministic policy integration, favorite/challenge/rematch.
- **11-C** — Bounded style and calibration evidence, no unsupported official bot Elo.
- **11-D** — Both variants, profile persistence/privacy and no fake stats.

## 4. Scope and evidence
Deliver only this slice and necessary contract-aligned regression fixes. Run AGENTS section 4 gates and focused tests, record actual commands, exit codes, target and environment; missing runtime is NOT RUN, never pass. Preserve verified prerequisite behavior, no stubs as features. Write `evidence/task_11/report.md` and `result.json` conforming to the task-result schema. Include source identity and scope/spec fingerprints, all four acceptance IDs, capability statuses/reasons, actual outputs/benchmarks, blockers, security/purity/rights implications and rollback. No automatic publication; no unqualified claims. Do not start another task automatically or a dependent task with failed mandatory prerequisite.
