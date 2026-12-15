# Task 28/30 — Integrated client/server security, fair play, recovery and target qualification
**Canonical specification | Planned — not implemented or verified**

Read [AGENTS.md](../AGENTS.md), [docs.md](../docs.md), [manifest](tasks_manifest.json), this task and prerequisite evidence. Human ratings are independent per §4 pool. Computer play is practice only. Greenfield application; no Apple targets or unauthorized deployment. Scope-specific Core gates mandatory; evaluate Qualified/Optional with tested fallback. Do not reinterpret a contract independently.

## 1. Prerequisites and required context
Dependencies: [15](tasks_15.md), [22](tasks_22.md), [23](tasks_23.md), [24](tasks_24.md), [25](tasks_25.md), [26](tasks_26.md), [27](tasks_27.md), [29](tasks_29.md). Validate actual prerequisite evidence/scope fingerprints per §12.4 and focused smoke before coding; a Planned document is not implementation evidence.

Canonical contracts:
- [01-product.md](../CONTRACTS/01-product.md)
- [02-architecture.md](../CONTRACTS/02-architecture.md)
- [04-unified-elo.md](../CONTRACTS/04-unified-elo.md)
- [08-storage.md](../CONTRACTS/08-storage.md)
- [10-online-private.md](../CONTRACTS/10-online-private.md)
- [11-runtime-distribution.md](../CONTRACTS/11-runtime-distribution.md)
- [12-quality-release.md](../CONTRACTS/12-quality-release.md)

Structural schemas (Rust semantic validation still mandatory):
- [export-bundle.v1.schema.json](../SCHEMAS/export-bundle.v1.schema.json)
- [match-receipt.v1.schema.json](../SCHEMAS/match-receipt.v1.schema.json)
- [online-protocol.v1.schema.json](../SCHEMAS/online-protocol.v1.schema.json)
- [signed-envelope.v1.schema.json](../SCHEMAS/signed-envelope.v1.schema.json)
- [task-result.v1.schema.json](../SCHEMAS/task-result.v1.schema.json)

## 2. Implementation checklist
- Threat model and audit source/FFI/target artifact, exact allowlist, CSP/XSS/URL/IPC/input limits, auth/CSRF/Origin/session/replay/IDOR, signed receipts and keys, rate limit/flood/duplicate queue/actor, no hidden egress. Real server authority/collusion and bot farming controls, report/moderation evidence/appeal/correction; no invasive scanning or overclaim.
- Client backup restore across fresh origins/redb, multipart staging/hash/limits/quota/conflict, FSRS/tree/raw PGN preserved, verified receipt history only, official server rating refetch, offline local recovery. Server DB backup/restore, migration/failover restart, auth/session key rotation, restore active locks and immutable ledger consistency; rollback drill and operational runbook.
- Fault injection during moves/finalization/FSRS/import/update, duplicate command/receipt and DB outage, process death, network switch/latency/loss, server CPU cap; long session >=100 game finalizations, >=20 Review and FSRS cycles, >=10 restore failures and server load/soak. Actual network class traces, never log secrets or unrelated private data. Rebuild the Task 27 PWA and Task 29 native packages with online integration; verify actual account auth, public human/friend/async, signed file fallback, reconnect, clocks, receipt and independent pools across Web/Windows/Linux/Android on distinct networks. Exercise active online game update deferral and same-origin auth/COOP/COEP/provider CORS; repeat offline cold launch and backup after integration. No preview qualifies online by inheritance.
- Repeat §10.5 saturated human/bot/DB load and fairness test on integrated target service; audit ordered ingress deadlines and deterministic idempotency, no client time or duplicate scoring.

## 3. Acceptance groups
- **28-A** — Purity/security/auth/egress and server/client abuse negatives.
- **28-B** — Portable restore and server DB restore/rollback, official Elo not imported or doubled.
- **28-C** — Long-session/failure injection, actual integrated target/online matrix, cross-network recovery, PWA update/auth isolation.
- **28-D** — Fair-play/operational privacy, documented limitations and no unauthorized infrastructure.

## 4. Scope and evidence
Deliver only this slice and necessary contract-aligned regression fixes. Run AGENTS section 4 gates and focused tests, record actual commands, exit codes, target and environment; missing runtime is NOT RUN, never pass. Preserve verified prerequisite behavior, no stubs as features. Write `evidence/task_28/report.md` and `result.json` conforming to the task-result schema. Include source identity and scope/spec fingerprints, all four acceptance IDs, capability statuses/reasons, actual outputs/benchmarks, blockers, security/purity/rights implications and rollback. No automatic publication; no unqualified claims. Do not start another task automatically or a dependent task with failed mandatory prerequisite.
