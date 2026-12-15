# Implementation roadmap (PT-01 to PT-11)

## Completed scope (rebuild against baseline `54254dc`)

| Slice | Responsibility | Status | Key Code & Evidence |
|---|---|---|---|
| **PT-01** | Research, frontend audit & visual design system | **Completed & Verified** | `assets/opponents.css`, `crates/chess-ui/src/ui.rs`, `docs/product-transformation/design-system.md` |
| **PT-02** | Home, App Shell, responsive navigation & route lifecycle | **Completed & Verified** | `crates/chess-ui/src/router.rs`, `home.rs`, `web.rs` |
| **PT-03** | Dedicated Play landing, Play Computer (24 bots) & Local Two Players | **Completed & Verified** | `crates/chess-ui/src/opponents/{mod.rs,roster.rs}` |
| **PT-04** | Board-first Gameplay workspace, captures, two-column notation, Zen & End-of-game panel | **Completed & Verified** | `crates/chess-ui/src/opponents/game_view.rs`, `board.rs` |
| **PT-05** | Guided Game Review (accuracy, interactive eval graph, key moments, coach card, PV replay, retry) | **Completed & Verified** | `crates/chess-ui/src/local_review.rs`, `study.rs` |
| **PT-06** | Professional Analysis workspace (live eval bar, PV, branching variations, FEN setup, Study link) | **Completed & Verified** | `crates/chess-ui/src/analysis.rs` |
| **PT-06A** | Supporting workspace consistency (`Games`, `Puzzles`, `Learn`, `Profile`, `Settings`) & `legacy_practice` `web_sys` migration | **Completed & Verified** | `library.rs`, `trainer.rs`, `study_workspace.rs`, `explorer.rs`, `personal_stats.rs`, `settings.rs`, `chess-store/src/web.rs` |
| **PT-06B** | Performance recovery (`-46.5%` main task CPU, `-18.1%` retained JS heap vs `54254dc`), 12-viewport + dark/light + EN/VI + 200% zoom + keyboard qualification, WebM recordings | **Completed & Verified** (Windows + Chromium 160 emulation; Linux/Android/physical touch NOT RUN) | `evidence/product-transformation/rebuild/` |

## Remaining roadmap (preserved — NOT started)

These milestones depend on staging/server product integration and remain **explicitly out of scope / not started** in this rebuild:

| Slice | Responsibility | Prerequisite / Blocker |
|---|---|---|
| **PT-07** | Rust connectivity client, login/session lifecycle & synced account UI | Authorized staging server + client auth/token UX |
| **PT-08** | Live human matchmaking queue, friend invitation rooms & online disconnect/reconnect recovery | Two-client server qualification & queue UI (`Play Online` / `Play a Friend` currently disabled) |
| **PT-09** | Verified competitive profiles, pool-separated ELO cards, privacy toggles & opt-in leaderboards | Staging pool traffic & moderation tooling |
| **PT-10** | Expanded tactical puzzle bank, themed lessons & structured learning courses | Authored & licensed puzzle/lesson corpus |
| **PT-11** | Asynchronous Daily Chess lifecycle, push/inbox reminders & multi-day clock/timeout UX | Server Daily scheduler & notification infrastructure |
