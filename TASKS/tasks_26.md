# Task 26/30 — Unified online UX, profiles, standings and local competition
**Canonical specification | Planned — not implemented or verified**

Read [AGENTS.md](../AGENTS.md), [docs.md](../docs.md), [manifest](tasks_manifest.json), this task and prerequisite evidence. Human ratings are independent per §4 pool. Computer play is practice only. Greenfield application; no Apple targets or unauthorized deployment. Scope-specific Core gates mandatory; evaluate Qualified/Optional with tested fallback. Do not reinterpret a contract independently.

## 1. Prerequisites and required context
Dependencies: [17](tasks_17.md), [18](tasks_18.md), [19](tasks_19.md), [20](tasks_20.md), [21](tasks_21.md), [22](tasks_22.md), [23](tasks_23.md), [24](tasks_24.md), [25](tasks_25.md). Validate actual prerequisite evidence/scope fingerprints per §12.4 and focused smoke before coding; a Planned document is not implementation evidence.

Canonical contracts:
- [01-product.md](../CONTRACTS/01-product.md)
- [02-architecture.md](../CONTRACTS/02-architecture.md)
- [04-unified-elo.md](../CONTRACTS/04-unified-elo.md)
- [07-gameplay-ux.md](../CONTRACTS/07-gameplay-ux.md)
- [08-storage.md](../CONTRACTS/08-storage.md)
- [09-universe-study.md](../CONTRACTS/09-universe-study.md)
- [10-online-private.md](../CONTRACTS/10-online-private.md)
- [12-quality-release.md](../CONTRACTS/12-quality-release.md)

Structural schemas (Rust semantic validation still mandatory):
- [task-result.v1.schema.json](../SCHEMAS/task-result.v1.schema.json)

## 2. Implementation checklist
- Four play modes and pool-specific profile ratings: AI Practice, Play Online, Friend room/async, local hotseat. Account login optional offline; real queue status, cancel/ready, invitation accept, same board/avatars/opposed clocks, authoritative event/revision, premove only validated normal command. Reconnect disables input/clears queue, stale clock indicator, resync; no forced downgrade. End-game actual signed delta or pending, re-fetch same receipt, correct Review route; never optimistic Elo. Local backup doesn't restore official points.
- Real human profile/history privacy, independent eligible pool leaderboards, bot profile/linked corpus clearly AI, personal trend single ledger and stats by mode/variant/time. Block/report, basic moderation review/appeal and explicit correction, no chat/engine suggestions during active ranked/human match, no claims cheat-proof. Account deletion/recovery UX.
- Qualified local round-robin (user+3 bots), legal standings/cancel/incomplete, no official points. Actual E2E multiple accounts/AI/friend/correspondence/fallback, low bandwidth and mobile layout; no new engine or board. Offline continues when service unavailable.

## 3. Acceptance groups
- **26-A** — Real public and friend ranked browser flows, correct pool only, unrated computer play.
- **26-B** — Reconnect/clock/premove/result receipt/Review, pending and offline fallback honest.
- **26-C** — Profile/privacy/leaderboard/report/block/appeal, no fake players or engine aid.
- **26-D** — Single trend/stat filters, local competition qualified or disabled, actual responsive E2E.

## 4. Scope and evidence
Deliver only this slice and necessary contract-aligned regression fixes. Run AGENTS section 4 gates and focused tests, record actual commands, exit codes, target and environment; missing runtime is NOT RUN, never pass. Preserve verified prerequisite behavior, no stubs as features. Write `evidence/task_26/report.md` and `result.json` conforming to the task-result schema. Include source identity and scope/spec fingerprints, all four acceptance IDs, capability statuses/reasons, actual outputs/benchmarks, blockers, security/purity/rights implications and rollback. No automatic publication; no unqualified claims. Do not start another task automatically or a dependent task with failed mandatory prerequisite.
