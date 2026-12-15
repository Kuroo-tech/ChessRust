# Task 18/30 — Immersive offline gameplay, clock, audio and recovery
**Canonical specification | Planned — not implemented or verified**

Read [AGENTS.md](../AGENTS.md), [docs.md](../docs.md), [manifest](tasks_manifest.json), this task and prerequisite evidence. Human ratings are independent per §4 pool. Computer play is practice only. Greenfield application; no Apple targets or unauthorized deployment. Scope-specific Core gates mandatory; evaluate Qualified/Optional with tested fallback. Do not reinterpret a contract independently.

## 1. Prerequisites and required context
Dependencies: [5](tasks_5.md), [9](tasks_9.md), [10](tasks_10.md), [11](tasks_11.md), [15](tasks_15.md), [16](tasks_16.md), [17](tasks_17.md). Validate actual prerequisite evidence/scope fingerprints per §12.4 and focused smoke before coding; a Planned document is not implementation evidence.

Canonical contracts:
- [01-product.md](../CONTRACTS/01-product.md)
- [02-architecture.md](../CONTRACTS/02-architecture.md)
- [04-unified-elo.md](../CONTRACTS/04-unified-elo.md)
- [05-engine.md](../CONTRACTS/05-engine.md)
- [07-gameplay-ux.md](../CONTRACTS/07-gameplay-ux.md)
- [08-storage.md](../CONTRACTS/08-storage.md)
- [09-universe-study.md](../CONTRACTS/09-universe-study.md)

Structural schemas (Rust semantic validation still mandatory):
- [task-result.v1.schema.json](../SCHEMAS/task-result.v1.schema.json)

## 2. Implementation checklist
- Full offline AI Practice and local two-player, 90/10 match introduction/cancel, stable bots, both avatars/clock/captures, timed presets/variant/color, legal start/finish/draw/abort/resign, rematch new ID, history/return live. Practice uses last confirmed Elo read-only or target 1200; no fake local Elo or ranked result before online integration.
- Actual engine worker, clock reducer and real delay, premove, stale rejection, profile overlay clock continues, no help during active human game, casual-only undo; paused recovery when process continuity lost. Autosave commit/retry and correct game Review route.
- Sound after gesture, volume/mute/haptics, cleanup and Zen clocks visible. Browser E2E full games both variants/colors and actual timeout, reload/worker failure/missing asset/route and multi-tab.

## 3. Acceptance groups
- **18-A** — Actual full offline games, legal results and no official rating mutations.
- **18-B** — Clock/flag/background/recovery/unsaved and exactly-once local finalization.
- **18-C** — Profile/history/cancel/rematch/stale worker, correct Review ID.
- **18-D** — Audio/haptic/Zen responsive and actual offline browser, optional fallback.

## 4. Scope and evidence
Deliver only this slice and necessary contract-aligned regression fixes. Run AGENTS section 4 gates and focused tests, record actual commands, exit codes, target and environment; missing runtime is NOT RUN, never pass. Preserve verified prerequisite behavior, no stubs as features. Write `evidence/task_18/report.md` and `result.json` conforming to the task-result schema. Include source identity and scope/spec fingerprints, all four acceptance IDs, capability statuses/reasons, actual outputs/benchmarks, blockers, security/purity/rights implications and rollback. No automatic publication; no unqualified claims. Do not start another task automatically or a dependent task with failed mandatory prerequisite.
