# Task 23/30 — Authoritative match actor, clocks and pool Elo transaction
**Canonical specification | Planned — not implemented or verified**

Read [AGENTS.md](../AGENTS.md), [docs.md](../docs.md), [manifest](tasks_manifest.json), this task and prerequisite evidence. Human ratings are independent per §4 pool. Computer play is practice only. Greenfield application; no Apple targets or unauthorized deployment. Scope-specific Core gates mandatory; evaluate Qualified/Optional with tested fallback. Do not reinterpret a contract independently.

## 1. Prerequisites and required context
Dependencies: [3](tasks_3.md), [4](tasks_4.md), [5](tasks_5.md), [6](tasks_6.md), [15](tasks_15.md), [22](tasks_22.md). Validate actual prerequisite evidence/scope fingerprints per §12.4 and focused smoke before coding; a Planned document is not implementation evidence.

Canonical contracts:
- [01-product.md](../CONTRACTS/01-product.md)
- [02-architecture.md](../CONTRACTS/02-architecture.md)
- [03-chess-rules.md](../CONTRACTS/03-chess-rules.md)
- [04-unified-elo.md](../CONTRACTS/04-unified-elo.md)
- [05-engine.md](../CONTRACTS/05-engine.md)
- [08-storage.md](../CONTRACTS/08-storage.md)
- [10-online-private.md](../CONTRACTS/10-online-private.md)
- [12-quality-release.md](../CONTRACTS/12-quality-release.md)

Structural schemas (Rust semantic validation still mandatory):
- [match-receipt.v1.schema.json](../SCHEMAS/match-receipt.v1.schema.json)
- [online-protocol.v1.schema.json](../SCHEMAS/online-protocol.v1.schema.json)
- [task-result.v1.schema.json](../SCHEMAS/task-result.v1.schema.json)

## 2. Implementation checklist
- Server creates authenticated eligible match, pins start/variant/preset/pool and participant snapshots, locks one active ranked per account across every mode/device. One actor per game, canonical commands, expected revision/idempotency key, ordered committed events and ACK after DB commit; replay/snapshot and stale/resync/authorization. No client result, clock or rating accepted.
- Server monotonic live deadline, ready/start, flag-before-move/increment once, legal claims/resign/draw/abort, disconnect continues clocks, restart trusted checkpoint or suspend/abort unrated if uncertain. Atomic finalization locks accounts deterministic order, same pure formula/K/clamp, both human rating events and profiles together, unique game/account, durable receipt data and signed server receipt. Retries/reconnect fetch same receipt. Explicit correction/audit, no silent overwrite.
- Actual PostgreSQL integration race tests, concurrent requests across modes/variants/devices, two-human rollback midway, duplicate/missing ACK, forged receipts/client time, server crash/restart/outage and snapshot replay. Server result remains independent of local save failure.
- Implement exact discriminated command/event schema §10.6 and DTO parity. Verify snapshot pagination, ACK idempotency, malformed/unknown payload rejection, receipt fetch and no bare-event Elo. Local registry only; validate bytes/field bounds and semantic replay.

## 3. Acceptance groups
- **23-A** — Both variants authoritative legal game, clock/flag/revision and no forged move/result.
- **23-B** — Atomic pool isolation across public/friend/variants/time, rejected AI and preserved legacy history; both-human rollback, one active lock.
- **23-C** — Signed receipt/idempotency/reconnect/restart, malformed or imported records cannot score.
- **23-D** — Actual DB/actor fault injection and audit/correction; offline core unaffected.

## 4. Scope and evidence
Deliver only this slice and necessary contract-aligned regression fixes. Run AGENTS section 4 gates and focused tests, record actual commands, exit codes, target and environment; missing runtime is NOT RUN, never pass. Preserve verified prerequisite behavior, no stubs as features. Write `evidence/task_23/report.md` and `result.json` conforming to the task-result schema. Include source identity and scope/spec fingerprints, all four acceptance IDs, capability statuses/reasons, actual outputs/benchmarks, blockers, security/purity/rights implications and rollback. No automatic publication; no unqualified claims. Do not start another task automatically or a dependent task with failed mandatory prerequisite.
