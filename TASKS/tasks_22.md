# Task 22/30 — Rust server foundation, accounts, auth and database
**Canonical specification | Planned — not implemented or verified**

Read [AGENTS.md](../AGENTS.md), [docs.md](../docs.md), [manifest](tasks_manifest.json), this task and prerequisite evidence. Human ratings are independent per §4 pool. Computer play is practice only. Greenfield application; no Apple targets or unauthorized deployment. Scope-specific Core gates mandatory; evaluate Qualified/Optional with tested fallback. Do not reinterpret a contract independently.

## 1. Prerequisites and required context
Dependencies: [1](tasks_1.md), [5](tasks_5.md), [15](tasks_15.md). Validate actual prerequisite evidence/scope fingerprints per §12.4 and focused smoke before coding; a Planned document is not implementation evidence.

Canonical contracts:
- [01-product.md](../CONTRACTS/01-product.md)
- [02-architecture.md](../CONTRACTS/02-architecture.md)
- [04-unified-elo.md](../CONTRACTS/04-unified-elo.md)
- [08-storage.md](../CONTRACTS/08-storage.md)
- [10-online-private.md](../CONTRACTS/10-online-private.md)
- [11-runtime-distribution.md](../CONTRACTS/11-runtime-distribution.md)
- [12-quality-release.md](../CONTRACTS/12-quality-release.md)

Structural schemas (Rust semantic validation still mandatory):
- [match-receipt.v1.schema.json](../SCHEMAS/match-receipt.v1.schema.json)
- [online-protocol.v1.schema.json](../SCHEMAS/online-protocol.v1.schema.json)
- [task-result.v1.schema.json](../SCHEMAS/task-result.v1.schema.json)

## 2. Implementation checklist
- Implement `chess-server` Axum/Tokio and PostgreSQL migrations, least privilege, local/disposable test environment, health/readiness, TLS deployment configuration only. SQLx Rust driver; independent rating/count/revision per pool, sessions, account identity, normalized handles, minimal profile, active lock and authoritative event tables. No server in WASM graph.
- Secure signup/login/logout/revoke/recovery with Argon2id/CSPRNG, hashed single-use recovery codes, rate limit, exact Origin/CSRF/HttpOnly cookie or approved native auth; no plaintext secrets, anonymous offline and short-lived casual guest; authorize every account/game resource. Account deletion/privacy and retention policy.
- Core DTO validation, wire protocol/version/limits, WSS authenticated handshake/heartbeat/backpressure, REST snapshot/receipt endpoints interfaces (not fake implemented game). Transaction/unique constraints and server restart/backup/migration smoke; no public deployment or paid infra.
- Resolve Task 1 server-specific feasibility blockers before acceptance: actual disposable PostgreSQL transaction, TLS provider/terminator inventory, local authenticated HTTPS/WSS runtime (or documented local loopback development mode plus actual authorized TLS qualification before release). No mock DB or dependency-name-only purity claim.

## 3. Acceptance groups
- **22-A** — Local actual server+DB migration/health and independent pool rows and legacy preservation.
- **22-B** — Auth/signup/recovery/revocation/rate limit/CSRF/Origin/ACL negatives.
- **22-C** — Web/native session strategy, WSS actual handshake, protocol bounds and no secret leak.
- **22-D** — DB restore/migration/rollback, purity/target graph and no mandatory offline login.

## 4. Scope and evidence
Deliver only this slice and necessary contract-aligned regression fixes. Run AGENTS section 4 gates and focused tests, record actual commands, exit codes, target and environment; missing runtime is NOT RUN, never pass. Preserve verified prerequisite behavior, no stubs as features. Write `evidence/task_22/report.md` and `result.json` conforming to the task-result schema. Include source identity and scope/spec fingerprints, all four acceptance IDs, capability statuses/reasons, actual outputs/benchmarks, blockers, security/purity/rights implications and rollback. No automatic publication; no unqualified claims. Do not start another task automatically or a dependent task with failed mandatory prerequisite.
