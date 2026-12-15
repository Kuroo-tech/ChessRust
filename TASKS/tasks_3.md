# Task 03/30 — Chess960 first-class rules, indexed starts and castling
**Canonical specification | Planned — not implemented or verified**

Read [AGENTS.md](../AGENTS.md), [docs.md](../docs.md), [manifest](tasks_manifest.json), this task and prerequisite evidence. Human ratings are independent per §4 pool. Computer play is practice only. Greenfield application; no Apple targets or unauthorized deployment. Scope-specific Core gates mandatory; evaluate Qualified/Optional with tested fallback. Do not reinterpret a contract independently.

## 1. Prerequisites and required context
Dependencies: [2](tasks_2.md). Validate actual prerequisite evidence/scope fingerprints per §12.4 and focused smoke before coding; a Planned document is not implementation evidence.

Canonical contracts:
- [01-product.md](../CONTRACTS/01-product.md)
- [02-architecture.md](../CONTRACTS/02-architecture.md)
- [03-chess-rules.md](../CONTRACTS/03-chess-rules.md)
- [05-engine.md](../CONTRACTS/05-engine.md)
- [07-gameplay-ux.md](../CONTRACTS/07-gameplay-ux.md)
- [12-quality-release.md](../CONTRACTS/12-quality-release.md)

Structural schemas (Rust semantic validation still mandatory):
- [task-result.v1.schema.json](../SCHEMAS/task-result.v1.schema.json)

## 2. Implementation checklist
- Generate all Scharnagl 0..959 arrangements with bijection checks (518 Standard), typed variant/index/start FEN, legal custom FEN only for practice. Canonical typed castle rook origin and king/rook destination; support king-only, rook-only, already-target, crossing and transposition cases without relying on king displacement.
- Explicit Standard UCI and UCI_Chess960 adapters, Shredder-FEN/X-FEN and SAN O-O/O-O-O. No ambiguous conversions, variant/history keys everywhere; legality independently verify sampled positions/perft and special castling fixtures.
- Test random legal games, both colors and all starts, castling rights loss, through-check, EP and underpromotion; variant-specific calibration later but no second rating ledger.

## 3. Acceptance groups
- **03-A** — All 960 unique starts and legal constraints/index roundtrip.
- **03-B** — Castling special cases both colors, rights/check/blocked paths and canonical notation.
- **03-C** — Random/differential perft and replay for variants, strict malformed FEN rejection.
- **03-D** — Variant keys and native/WASM parity; no Standard-only assumptions or cross-pool writes.

## 4. Scope and evidence
Deliver only this slice and necessary contract-aligned regression fixes. Run AGENTS section 4 gates and focused tests, record actual commands, exit codes, target and environment; missing runtime is NOT RUN, never pass. Preserve verified prerequisite behavior, no stubs as features. Write `evidence/task_3/report.md` and `result.json` conforming to the task-result schema. Include source identity and scope/spec fingerprints, all four acceptance IDs, capability statuses/reasons, actual outputs/benchmarks, blockers, security/purity/rights implications and rollback. No automatic publication; no unqualified claims. Do not start another task automatically or a dependent task with failed mandatory prerequisite.
