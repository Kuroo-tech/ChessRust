# Task 04/30 — GameRecord, PGN/FEN and immutable Variation Tree
**Canonical specification | Planned — not implemented or verified**

Read [AGENTS.md](../AGENTS.md), [docs.md](../docs.md), [manifest](tasks_manifest.json), this task and prerequisite evidence. Human ratings are independent per §4 pool. Computer play is practice only. Greenfield application; no Apple targets or unauthorized deployment. Scope-specific Core gates mandatory; evaluate Qualified/Optional with tested fallback. Do not reinterpret a contract independently.

## 1. Prerequisites and required context
Dependencies: [2](tasks_2.md), [3](tasks_3.md). Validate actual prerequisite evidence/scope fingerprints per §12.4 and focused smoke before coding; a Planned document is not implementation evidence.

Canonical contracts:
- [01-product.md](../CONTRACTS/01-product.md)
- [02-architecture.md](../CONTRACTS/02-architecture.md)
- [03-chess-rules.md](../CONTRACTS/03-chess-rules.md)
- [08-storage.md](../CONTRACTS/08-storage.md)
- [09-universe-study.md](../CONTRACTS/09-universe-study.md)

Structural schemas (Rust semantic validation still mandatory):
- [task-result.v1.schema.json](../SCHEMAS/task-result.v1.schema.json)

## 2. Implementation checklist
- Canonical initial state+legal move log, typed result and source, stable IDs, immutable finalized mainline, exact raw PGN retained. PGN parser supports UTF-8/tags/SAN/NAG/comments/RAV and multigame files, variant/index/SetUp/FEN, errors per game/ply; bounded parse with no script/HTML/remote link processing.
- AnalysisTree stable root/node/parent/path/ordered children, legal branch create/select/delete, promotion only analysis copy, dedup same parent+move but never merge different history paths. Validate cycles/orphans/duplicates/nesting/node bounds; separate original and annotated export.
- Persisted DTOs in core, include official match provenance and optional signed receipt reference; imports never score. Add special moves and nested tree fixtures; same FEN with different history remains distinct.

## 3. Acceptance groups
- **04-A** — Raw bytes, legal replay, PGN/FEN/RAV roundtrip both variants.
- **04-B** — Invalid SAN/FEN/children/cycles/oversize rejected before mutation.
- **04-C** — Create/promote branch without changing mainline/hash/official rating.
- **04-D** — Native/WASM parity and parser fuzz/limits.

## 4. Scope and evidence
Deliver only this slice and necessary contract-aligned regression fixes. Run AGENTS section 4 gates and focused tests, record actual commands, exit codes, target and environment; missing runtime is NOT RUN, never pass. Preserve verified prerequisite behavior, no stubs as features. Write `evidence/task_4/report.md` and `result.json` conforming to the task-result schema. Include source identity and scope/spec fingerprints, all four acceptance IDs, capability statuses/reasons, actual outputs/benchmarks, blockers, security/purity/rights implications and rollback. No automatic publication; no unqualified claims. Do not start another task automatically or a dependent task with failed mandatory prerequisite.
