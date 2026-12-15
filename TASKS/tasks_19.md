# Task 19/30 — Bot profiles, recursive history and local personal statistics
**Canonical specification | Planned — not implemented or verified**

Read [AGENTS.md](../AGENTS.md), [docs.md](../docs.md), [manifest](tasks_manifest.json), this task and prerequisite evidence. Human ratings are independent per §4 pool. Computer play is practice only. Greenfield application; no Apple targets or unauthorized deployment. Scope-specific Core gates mandatory; evaluate Qualified/Optional with tested fallback. Do not reinterpret a contract independently.

## 1. Prerequisites and required context
Dependencies: [11](tasks_11.md), [12](tasks_12.md), [15](tasks_15.md), [16](tasks_16.md), [18](tasks_18.md). Validate actual prerequisite evidence/scope fingerprints per §12.4 and focused smoke before coding; a Planned document is not implementation evidence.

Canonical contracts:
- [01-product.md](../CONTRACTS/01-product.md)
- [02-architecture.md](../CONTRACTS/02-architecture.md)
- [04-unified-elo.md](../CONTRACTS/04-unified-elo.md)
- [07-gameplay-ux.md](../CONTRACTS/07-gameplay-ux.md)
- [08-storage.md](../CONTRACTS/08-storage.md)
- [09-universe-study.md](../CONTRACTS/09-universe-study.md)

Structural schemas (Rust semantic validation still mandatory):
- [task-result.v1.schema.json](../SCHEMAS/task-result.v1.schema.json)
- [export-bundle.v1.schema.json](../SCHEMAS/export-bundle.v1.schema.json)

## 2. Implementation checklist
- Profile route stable BotId, avatar/AI label, estimated practice difficulty, actual W/D/L with denominators, favorite/rival/head-to-head, repertoire config vs observed, personal and simulated corpus labels. Per-pool ratings cached read-only, no fabricated league score.
- Both clickable avatars on saved games, legal replay, A→game→B→game→C→Challenge C; stable stack up to 32, page20, LRU100, route generation guard, preserve cursor/branch/filter/scroll/focus, safe missing version and no stale route. Active match quick sheet does not pause clock or run analysis.
- Dashboard actual game counts/variant/time/color/opening/weakness, source filters, no unsupported conclusions, separate stats not rating. Optional tournament later Task 26.

## 3. Acceptance groups
- **19-A** — Actual profile counts and corpus provenance, no fake Elo/history.
- **19-B** — Recursive A/B/C, back/forward/cycle/direct route/reload and preserved cursor.
- **19-C** — Challenge/favorite/rival, active clock and no engine hint.
- **19-D** — Paginated bounded index, offline and mobile/keyboard E2E.

## 4. Scope and evidence
Deliver only this slice and necessary contract-aligned regression fixes. Run AGENTS section 4 gates and focused tests, record actual commands, exit codes, target and environment; missing runtime is NOT RUN, never pass. Preserve verified prerequisite behavior, no stubs as features. Write `evidence/task_19/report.md` and `result.json` conforming to the task-result schema. Include source identity and scope/spec fingerprints, all four acceptance IDs, capability statuses/reasons, actual outputs/benchmarks, blockers, security/purity/rights implications and rollback. No automatic publication; no unqualified claims. Do not start another task automatically or a dependent task with failed mandatory prerequisite.
