# Task 24/30 — Public matchmaking, friend rooms and server-rated AI
**Canonical specification | Planned — not implemented or verified**

Read [AGENTS.md](../AGENTS.md), [docs.md](../docs.md), [manifest](tasks_manifest.json), this task and prerequisite evidence. One official ChessRust Elo; no separate pools. Greenfield application; no Apple targets or unauthorized deployment. Scope-specific Core gates mandatory; evaluate Qualified/Optional with tested fallback. Do not reinterpret a contract independently.

## 1. Prerequisites and required context
Dependencies: [10](tasks_10.md), [11](tasks_11.md), [18](tasks_18.md), [22](tasks_22.md), [23](tasks_23.md). Validate actual prerequisite evidence/scope fingerprints per §12.4 and focused smoke before coding; a Planned document is not implementation evidence.

Canonical contracts:
- [01-product.md](../CONTRACTS/01-product.md)
- [02-architecture.md](../CONTRACTS/02-architecture.md)
- [04-unified-elo.md](../CONTRACTS/04-unified-elo.md)
- [05-engine.md](../CONTRACTS/05-engine.md)
- [07-gameplay-ux.md](../CONTRACTS/07-gameplay-ux.md)
- [10-online-private.md](../CONTRACTS/10-online-private.md)
- [12-quality-release.md](../CONTRACTS/12-quality-release.md)

Structural schemas (Rust semantic validation still mandatory):
- [online-protocol.v1.schema.json](../SCHEMAS/online-protocol.v1.schema.json)
- [task-result.v1.schema.json](../SCHEMAS/task-result.v1.schema.json)

## 2. Implementation checklist
- Real authenticated public human queue by same variant/preset/rated status and unified Elo, oldest/closest policy and wait band expansion §4.2, atomic cancel/match reserve, ready/expiry/requeue, no fake users, no bot substitution. Guest casual. Private non-enumerable expiring/revocable invite rooms use same authority and rating. One queue/active lock globally.
- Server native same-engine AI Ranked bounded CPU pool and capacity admission, select qualified fixed bot anchors via 90/10 or challenge, pin policy before start, bot move+delay included in authoritative clock; resource/worker failure graceful abort, practice fallback. Actual calibration human pilot consent and privacy, sample size/CI, expected-vs-observed score and drift by format/opponent/variant, no extra rating; practice-only if anchor/config not qualified. No server remote Review.
- Eligibility checks shared repeat pair/anchor limits, self-match/duplicate sessions, obvious farming/pattern flags, fairness not perfect; no hidden K modifiers. Local load/soak, queue cancel/reconnect races, actual bot execution and CPU limits, test fairness caps and unavailable case. No external service load tests.
- Exercise §10.5: compare idle vs saturated bot pool with human match traffic, ingress/actor/commit/ACK p50/p95/p99, deadline overshoot and event-loop lag. Enforce admission, CPU headroom and cancellation; isolate worker only if measured contention warrants it.

## 3. Acceptance groups
- **24-A** — Real two-account queue, matching/cancel/expiry race, no fake or forced bot.
- **24-B** — Friend invite auth/expiry/revoke and same ranked rating path.
- **24-C** — Actual rated bot move generation/policy/calibration and bounded CPU/failure; no client control.
- **24-D** — Pair/anchor limits, no self-match, all modes one lock, load and fairness evidence.

## 4. Scope and evidence
Deliver only this slice and necessary contract-aligned regression fixes. Run AGENTS section 4 gates and focused tests, record actual commands, exit codes, target and environment; missing runtime is NOT RUN, never pass. Preserve verified prerequisite behavior, no stubs as features. Write `evidence/task_24/report.md` and `result.json` conforming to the task-result schema. Include source identity and scope/spec fingerprints, all four acceptance IDs, capability statuses/reasons, actual outputs/benchmarks, blockers, security/purity/rights implications and rollback. No automatic publication; no unqualified claims. Do not start another task automatically or a dependent task with failed mandatory prerequisite.
