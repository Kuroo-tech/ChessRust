# ChessRust — Canonical specification
**Pure Greenfield · Unified Chess Universe | Canonical baseline | Planned**

The canonical architecture is modular. Read section 1 and 2 first, then only the contracts and schemas listed in the current task manifest. Every section number used by tasks maps to the following file. `AGENTS.md` controls execution, not product semantics. The numbered contracts and schemas are one source of truth; resolve conflicts in the same change. Initialize a clean application workspace; no pre-existing application data required. This is a specification, not a built/deployed app.

| Section | Canonical contract |
|---|---|
| 1 | [01-product.md](CONTRACTS/01-product.md) |
| 2 | [02-architecture.md](CONTRACTS/02-architecture.md) |
| 3 | [03-chess-rules.md](CONTRACTS/03-chess-rules.md) |
| 4 | [04-unified-elo.md](CONTRACTS/04-unified-elo.md) |
| 5 | [05-engine.md](CONTRACTS/05-engine.md) |
| 6 | [06-review-training.md](CONTRACTS/06-review-training.md) |
| 7 | [07-gameplay-ux.md](CONTRACTS/07-gameplay-ux.md) |
| 8 | [08-storage.md](CONTRACTS/08-storage.md) |
| 9 | [09-universe-study.md](CONTRACTS/09-universe-study.md) |
| 10 | [10-online-private.md](CONTRACTS/10-online-private.md) |
| 11 | [11-runtime-distribution.md](CONTRACTS/11-runtime-distribution.md) |
| 12 | [12-quality-release.md](CONTRACTS/12-quality-release.md) |

## 13. Execution
Follow [TASKS/tasks_roadmap.md](TASKS/tasks_roadmap.md) and [TASKS/tasks_manifest.json](TASKS/tasks_manifest.json). 30 tasks, 120 acceptance groups. No automatic public deployment. Independent authoritative human rating pools per §4; offline practice remains usable and never creates another rating. No Apple.


The task manifest is the canonical dependency graph. Task numbers are stable IDs, not a compulsory chronological order. The offline-preview branch (Tasks 1–21, 27, 29) and online branch (22–26) converge in Tasks 28 and 30. A preview is development-only, not a full release. See §12.4 for evidence invalidation and milestone gates. The technical schema/protocol versions remain independent of the project name.

## Incremental distribution

The owner-authorized public testing series starts with v0.0.1. Each qualified implementation package concludes with a new SemVer GitHub release from main under [the quality contract](CONTRACTS/12-quality-release.md#125-incremental-testing-releases). See [testing instructions](docs/testing-release.md). A download does not imply a hosted service. No Apple builds.
