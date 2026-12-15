# Task 21/30 — Offline Study, Opening Explorer and optional World Explorer
**Canonical specification | Planned — not implemented or verified**

Read [AGENTS.md](../AGENTS.md), [docs.md](../docs.md), [manifest](tasks_manifest.json), this task and prerequisite evidence. Human ratings are independent per §4 pool. Computer play is practice only. Greenfield application; no Apple targets or unauthorized deployment. Scope-specific Core gates mandatory; evaluate Qualified/Optional with tested fallback. Do not reinterpret a contract independently.

## 1. Prerequisites and required context
Dependencies: [4](tasks_4.md), [13](tasks_13.md), [15](tasks_15.md), [16](tasks_16.md), [19](tasks_19.md), [20](tasks_20.md). Validate actual prerequisite evidence/scope fingerprints per §12.4 and focused smoke before coding; a Planned document is not implementation evidence.

Canonical contracts:
- [01-product.md](../CONTRACTS/01-product.md)
- [02-architecture.md](../CONTRACTS/02-architecture.md)
- [07-gameplay-ux.md](../CONTRACTS/07-gameplay-ux.md)
- [08-storage.md](../CONTRACTS/08-storage.md)
- [09-universe-study.md](../CONTRACTS/09-universe-study.md)
- [10-online-private.md](../CONTRACTS/10-online-private.md)
- [11-runtime-distribution.md](../CONTRACTS/11-runtime-distribution.md)

Structural schemas (Rust semantic validation still mandatory):
- [task-result.v1.schema.json](../SCHEMAS/task-result.v1.schema.json)

## 2. Implementation checklist
- Study create/open/rename/tags/notes/custom FEN/PGN, legal variation editing, export original/annotated; reuse renderer/tree. Local opening index per variant/start, transpositions only for stats, unique game-position-move counts and W/D/L/unfinished denominators, source filters; paginated bounded rebuild/cancel/version/cache, no remote requirement.
- Optional isolated public provider adapter: verify actual documented API terms/attribution/CORS/COEP/rate limits; explicit lookup only, 5s timeout, 429 Retry-After/backoff, breaker 3/180s, LRU/TTL/cache bounds §9.4, cancel/stale provenance, read-only PGN explicit import, no rating. No scrape/proxy/fake real profiles, no tracking avatars; disabled with tested empty/cache fallback.
- A/B/C real-profile traversal same route state rules but distinct from local AI identity. Test local index 1000+ fixture, corruption/rebuild and actual browser offline. Third-party service never a Core dependency.

## 3. Acceptance groups
- **21-A** — Study/PGN/tree roundtrip and no mainline/rating mutation.
- **21-B** — Variant-aware local opening index exact counts/filters/bounds/rebuild.
- **21-C** — Optional provider real evidence/terms and error/cache/cancel or disabled fallback.
- **21-D** — Actual offline/accessible UI and no unauthorized network.

## 4. Scope and evidence
Deliver only this slice and necessary contract-aligned regression fixes. Run AGENTS section 4 gates and focused tests, record actual commands, exit codes, target and environment; missing runtime is NOT RUN, never pass. Preserve verified prerequisite behavior, no stubs as features. Write `evidence/task_21/report.md` and `result.json` conforming to the task-result schema. Include source identity and scope/spec fingerprints, all four acceptance IDs, capability statuses/reasons, actual outputs/benchmarks, blockers, security/purity/rights implications and rollback. No automatic publication; no unqualified claims. Do not start another task automatically or a dependent task with failed mandatory prerequisite.
