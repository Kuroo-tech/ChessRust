# ChessRust — 30-task dependency roadmap
**Canonical specification | Pure Greenfield | Unified Chess Universe | Planned**

Read [docs.md](../docs.md), [AGENTS.md](../AGENTS.md) and [tasks_manifest.json](tasks_manifest.json). Follow prerequisites, not numeric order alone. Task evidence is progress; Planned text is not implementation. Full release requires all Core, actual qualification and owner approval.

| Task | Objective | Dependencies | Acceptance |
|---:|---|---|---|
| [01](tasks_1.md) | Greenfield bootstrap, architecture ADR and feasibility | none | 01-A..D |
| [02](tasks_2.md) | Canonical board, Standard rules and state machine | 1 | 02-A..D |
| [03](tasks_3.md) | Chess960 first-class rules, indexed starts and castling | 2 | 03-A..D |
| [04](tasks_4.md) | GameRecord, PGN/FEN and immutable Variation Tree | 2, 3 | 04-A..D |
| [05](tasks_5.md) | Clock domain, unified Elo, AI matchmaking policy | 2, 3, 4 | 05-A..D |
| [06](tasks_6.md) | Scalar bitboard engine and PositionDelta baseline | 2, 3, 4, 5 | 06-A..D |
| [07](tasks_7.md) | Benchmark-gated modern search | 6 | 07-A..D |
| [08](tasks_8.md) | Evaluation qualification: tuned HCE and compact NNUE | 6, 7 | 08-A..D |
| [09](tasks_9.md) | Adaptive runtime, worker protocol, SIMD and threads | 6, 7, 8 | 09-A..D |
| [10](tasks_10.md) | Bot policy, human-like decisions and common-scale calibration | 5, 6, 7, 8, 9 | 10-A..D |
| [11](tasks_11.md) | Stable Bot Universe identity, avatars and personality | 3, 5, 10 | 11-A..D |
| [12](tasks_12.md) | Legal AI-vs-AI history corpus and provenance | 4, 6, 10, 11 | 12-A..D |
| [13](tasks_13.md) | Review intelligence, WDL, classification and puzzles | 3, 4, 6, 7, 8, 9, 10 | 13-A..D |
| [14](tasks_14.md) | FSRS personal trainer and immutable review events | 4, 13 | 14-A..D |
| [15](tasks_15.md) | Durable client repository: IndexedDB, redb and portable backup | 4, 5, 11, 12, 13, 14 | 15-A..D |
| [16](tasks_16.md) | Design system, responsive board and accessibility | 1, 3, 4, 15 | 16-A..D |
| [17](tasks_17.md) | Board interaction, configurable arrows and premove | 3, 5, 16 | 17-A..D |
| [18](tasks_18.md) | Immersive offline gameplay, clock, audio and recovery | 5, 9, 10, 11, 15, 16, 17 | 18-A..D |
| [19](tasks_19.md) | Bot profiles, recursive history and local personal statistics | 11, 12, 15, 16, 18 | 19-A..D |
| [20](tasks_20.md) | Review, Variation Tree, Library and FSRS Trainer UI | 4, 13, 14, 15, 16, 17, 18, 19 | 20-A..D |
| [21](tasks_21.md) | Offline Study, Opening Explorer and optional World Explorer | 4, 13, 15, 16, 19, 20 | 21-A..D |
| [22](tasks_22.md) | Rust server foundation, accounts, auth and database | 1, 5, 15 | 22-A..D |
| [23](tasks_23.md) | Authoritative match actor, clocks and single Elo transaction | 3, 4, 5, 6, 15, 22 | 23-A..D |
| [24](tasks_24.md) | Public matchmaking, friend rooms and server-rated AI | 10, 11, 18, 22, 23 | 24-A..D |
| [25](tasks_25.md) | Friend correspondence, signed fallback and qualified direct P2P | 3, 4, 5, 15, 22, 23, 24 | 25-A..D |
| [26](tasks_26.md) | Unified online UX, profiles, standings and local competition | 17, 18, 19, 20, 21, 22, 23, 24, 25 | 26-A..D |
| [27](tasks_27.md) | Offline PWA install, update safety and runtime isolation | 9, 15, 16, 18, 19, 20, 21 | 27-A..D |
| [28](tasks_28.md) | Integrated client/server security, fair play, recovery and target qualification | 15, 22, 23, 24, 25, 26, 27, 29 | 28-A..D |
| [29](tasks_29.md) | Offline native packaging for Windows, Linux and Android | 1, 15, 16, 17, 18, 19, 20, 21, 27 | 29-A..D |
| [30](tasks_30.md) | Comprehensive qualification and full online release candidate | 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29 | 30-A..D |

## Milestones

- Foundation: 1–5, canonical rules/notation/clock and one Elo domain.
- Engine and learning: 6–15, measured search, bot policy/corpus, Review, FSRS and storage.
- Offline development preview: 16–21 then 27 and 29, actual offline PWA and native packages. Tasks 22–26 are not prerequisites for this milestone. Preview excludes unimplemented online and signed correspondence features, is not a full release, and requires offline security/purity/egress and target tests for any package claimed usable.
- Online: 22–26 when their own prerequisites are accepted; can proceed independently of preview packaging. Server qualification and human calibration are required, not simulated.
- Integrated qualification: 28 after both branches; rebuild packages and rerun online/offline/security/recovery/target integration. Task 30 verifies all 29 prerequisites, release evidence and authorization.

Suggested execution for a solo developer: 1–21 → 27 → 29 → 22–26 → 28 → 30. Run one eligible task per session; never skip a failed Core prerequisite. If one branch is blocked, work on eligible tasks in the other branch only with owner direction.
