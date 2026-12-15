# Task 25/30 — Friend correspondence, signed fallback and qualified direct P2P
**Canonical specification | Planned — not implemented or verified**

Read [AGENTS.md](../AGENTS.md), [docs.md](../docs.md), [manifest](tasks_manifest.json), this task and prerequisite evidence. Human ratings are independent per §4 pool. Computer play is practice only. Greenfield application; no Apple targets or unauthorized deployment. Scope-specific Core gates mandatory; evaluate Qualified/Optional with tested fallback. Do not reinterpret a contract independently.

## 1. Prerequisites and required context
Dependencies: [3](tasks_3.md), [4](tasks_4.md), [5](tasks_5.md), [15](tasks_15.md), [22](tasks_22.md), [23](tasks_23.md), [24](tasks_24.md). Validate actual prerequisite evidence/scope fingerprints per §12.4 and focused smoke before coding; a Planned document is not implementation evidence.

Canonical contracts:
- [01-product.md](../CONTRACTS/01-product.md)
- [02-architecture.md](../CONTRACTS/02-architecture.md)
- [04-unified-elo.md](../CONTRACTS/04-unified-elo.md)
- [07-gameplay-ux.md](../CONTRACTS/07-gameplay-ux.md)
- [08-storage.md](../CONTRACTS/08-storage.md)
- [10-online-private.md](../CONTRACTS/10-online-private.md)
- [11-runtime-distribution.md](../CONTRACTS/11-runtime-distribution.md)

Structural schemas (Rust semantic validation still mandatory):
- [match-receipt.v1.schema.json](../SCHEMAS/match-receipt.v1.schema.json)
- [online-protocol.v1.schema.json](../SCHEMAS/online-protocol.v1.schema.json)
- [signed-envelope.v1.schema.json](../SCHEMAS/signed-envelope.v1.schema.json)
- [task-result.v1.schema.json](../SCHEMAS/task-result.v1.schema.json)
- [export-bundle.v1.schema.json](../SCHEMAS/export-bundle.v1.schema.json)

## 2. Implementation checklist
- Server-ranked async Friend Correspondence: same match actor/official Elo, 24h authoritative per-turn deadline, active ranked lock, authenticated submission/resume on multiple devices, consent and due/expiry display, no untrusted client clock. No silent conversion of live match. Casual server async optional same workflow.
- Offline signed correspondence Core: local Ed25519 identity, fingerprint, nonce/version/expiry, JCS domain-separated payload and strict canonical bytes, seq/previous hash/legal transcript, signed final agreement and pending/conflict, no official Elo. Explicit import preview, <=8KiB link or <=1MiB file, large PGN+metadata read-only fallback, no secret in export; actual roundtrip both variants without server.
- Qualified direct casual WebRTC automatic signaling or manual SDP copy/paste/file/QR, gather ICE, explicit fingerprint, STUN/TURN approved only, actual LAN/distinct networks, setup timeout/backoff/reconnect, bounded data channels and no rating. Disable with tested server friend + offline signed fallback when no infrastructure. No deployment or hidden peer request.
- Finalize closed peer-session/peer-envelope backup DTO schema and typed parity tests, including local schema registry, signature/identity/chunk bounds and unknown-field rejection. No peer identity private key in ordinary backup.

## 3. Acceptance groups
- **25-A** — Actual server correspondence deadlines/resume and Daily or Chess960 rating, concurrency/forged time negative.
- **25-B** — Signed offline link/file JCS/signature/sequence/legal replay, tamper/replay/fork rejected, zero rating.
- **25-C** — Qualified direct RTC/manual SDP actual network evidence or disabled with fallback.
- **25-D** — Key/identity backup, network consent/teardown, offline/friend UX contract and no forged points.

## 4. Scope and evidence
Deliver only this slice and necessary contract-aligned regression fixes. Run AGENTS section 4 gates and focused tests, record actual commands, exit codes, target and environment; missing runtime is NOT RUN, never pass. Preserve verified prerequisite behavior, no stubs as features. Write `evidence/task_25/report.md` and `result.json` conforming to the task-result schema. Include source identity and scope/spec fingerprints, all four acceptance IDs, capability statuses/reasons, actual outputs/benchmarks, blockers, security/purity/rights implications and rollback. No automatic publication; no unqualified claims. Do not start another task automatically or a dependent task with failed mandatory prerequisite.
