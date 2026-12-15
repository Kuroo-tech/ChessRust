# Task 15/30 — Durable client repository: IndexedDB, redb and portable backup
**Canonical specification | Planned — not implemented or verified**

Read [AGENTS.md](../AGENTS.md), [docs.md](../docs.md), [manifest](tasks_manifest.json), this task and prerequisite evidence. Human ratings are independent per §4 pool. Computer play is practice only. Greenfield application; no Apple targets or unauthorized deployment. Scope-specific Core gates mandatory; evaluate Qualified/Optional with tested fallback. Do not reinterpret a contract independently.

## 1. Prerequisites and required context
Dependencies: [4](tasks_4.md), [5](tasks_5.md), [11](tasks_11.md), [12](tasks_12.md), [13](tasks_13.md), [14](tasks_14.md). Validate actual prerequisite evidence/scope fingerprints per §12.4 and focused smoke before coding; a Planned document is not implementation evidence.

Canonical contracts:
- [01-product.md](../CONTRACTS/01-product.md)
- [02-architecture.md](../CONTRACTS/02-architecture.md)
- [08-storage.md](../CONTRACTS/08-storage.md)
- [09-universe-study.md](../CONTRACTS/09-universe-study.md)
- [10-online-private.md](../CONTRACTS/10-online-private.md)
- [12-quality-release.md](../CONTRACTS/12-quality-release.md)

Structural schemas (Rust semantic validation still mandatory):
- [export-bundle.v1.schema.json](../SCHEMAS/export-bundle.v1.schema.json)
- [match-receipt.v1.schema.json](../SCHEMAS/match-receipt.v1.schema.json)
- [task-result.v1.schema.json](../SCHEMAS/task-result.v1.schema.json)
- [signed-envelope.v1.schema.json](../SCHEMAS/signed-envelope.v1.schema.json)

## 2. Implementation checklist
- One Repository API and contract suite, Web IndexedDB actual browser, native redb app-private file, Rust transaction/IPC, no parallel authoritative WebView storage. CAS revision, atomic local game finalization, FSRS grade+schedule, tree/study/checkpoint/index, no history cap, pagination and 1000+ fixture.
- Web `transaction.complete`, strict durability hint, no unrelated await inside IDB transaction; native commit/reopen/kill/disk-full and actual permission tests, no false Saved. Cache only evictable derived assets, persist best effort, RAM-only/data-at-risk UI, paused recovery and same operation retry. Server receipt storage read-only verification contract, reject unsigned/forged imports, no local rating write or merged rating chain.
- Versioned backup manifest/parts <=64 MiB/100k records, hashes, consistent snapshot, preview/conflict explicit, staged validation and atomic activation/rollback, raw PGN/tree/FSRS/history preserved. No key/session secret. Server official history refreshed via auth only. Optional OPFS only for derived assets; future schema synthetic migration and quota/partial/tamper tests.
- Implement §8.4 and SCHEMAS/README: typed per-kind backup DTOs with `record_version`, close the structural minima for every implemented type (including nested fields), deterministic schema generation or parity fixtures, reject duplicate/unknown fields and typed invalid data. Resolve schema refs locally. Later peer types remain rejected/quarantined until Task 25; never accept arbitrary objects.

- Verify the portable signed receipt and committed transcript together under §8.5. Restore the complete Review checkpoint, including interrupted work and puzzle provenance. Explicit conflict copies remap the incoming local game graph and FSRS identities. Multipart readers admit the manifest against available staging before reading parts, and exports publish a manifest only after a consistent streamed snapshot.

## 3. Acceptance groups
- **15-A** — Same contract suite actual IndexedDB and redb, transaction/CAS/duplicate/kill.
- **15-B** — Single/multipart portable restore, valid server receipts history-only, conflicts/invalid schema no mutation.
- **15-C** — Quota/disk-full/eviction/recovery visible, 1000+ records preserved.
- **15-D** — Migration rollback, optional OPFS fallback, native IPC limits; Android physical gate later.

## 4. Scope and evidence
Deliver only this slice and necessary contract-aligned regression fixes. Run AGENTS section 4 gates and focused tests, record actual commands, exit codes, target and environment; missing runtime is NOT RUN, never pass. Preserve verified prerequisite behavior, no stubs as features. Write `evidence/task_15/report.md` and `result.json` conforming to the task-result schema. Include source identity and scope/spec fingerprints, all four acceptance IDs, capability statuses/reasons, actual outputs/benchmarks, blockers, security/purity/rights implications and rollback. No automatic publication; no unqualified claims. Do not start another task automatically or a dependent task with failed mandatory prerequisite.
