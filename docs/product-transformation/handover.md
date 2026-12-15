# Agent handover

## 1. Current checkpoint

- **Branch**: `main` (single-branch workflow enforced throughout; zero auxiliary branches created)
- **Baseline commit**: `54254dc` (`HEAD` prior to rebuild)
- **Completed slices**: **PT-01 through PT-06B**
- **Previous evidence preserved**: `evidence/product-transformation/{before,after,logs,report.md,result.json}` left untouched; rebuild artifacts stored under `evidence/product-transformation/rebuild/`.

## 2. Architecture & changed modules

| Area | Files Modified / Added | Summary of Changes |
|---|---|---|
| Design System & Styles | `assets/opponents.css`, `crates/chess-ui/src/ui.rs` | Complete Dark & Light surface/color/typography tokens, sage/clay palettes, `>= 44px` touch hierarchy, original inline SVG icon set & 24 stylized bot emblems, clock/notation/eval/result primitives |
| Shell, Router & Home | `crates/chess-ui/src/{web.rs,router.rs,home.rs,main.rs}` | Persistent 216px desktop sidebar + mobile top/bottom bar & `popover="auto"` More sheet with Escape focus restore; dedicated Home workspace; `Router::sync` equality guard preventing double remounts |
| Play & Active Gameplay | `crates/chess-ui/src/opponents/{mod,roster,game_view,persistence,session}.rs`, `board.rs` | Separated `Play Computer` (difficulty & style pills, bot details panel, favorites/rivals) and `Local Two Players`; board-first 3-column gameplay with opposed `.player-strip` cards, captures, material diff, two-column `.notation-grid`, Zen toolbar, contextual alerts, polished result panel |
| Guided Game Review & Analysis | `crates/chess-ui/src/{local_review.rs,study.rs,analysis.rs}` | Interactive eval graph, accuracy & distribution summary, Key Moments, plain-language Coach Card, PV playback & `Retry this move`, Study cursor preservation on reload; clean `Analysis` board with vertical eval bar, variation chips & collapsed diagnostics |
| Supporting Workspaces | `library.rs`, `trainer.rs`, `study_workspace.rs`, `explorer.rs`, `personal_stats.rs`, `history.rs`, `settings.rs` | Applied unified `.workspace-page`, segmented controls, card hierarchy, human-readable game labels, and visible World Explorer unavailability notice |
| WASM Budget & IndexedDB Storage | `crates/chess-store/{Cargo.toml,src/*.rs}`, `Cargo.lock`, `crates/chess-core/src/*.rs`, `crates/chess-bot/src/matchmaking.rs`, `docs/purity-exceptions.md` | Replaced `rexie`/`idb` in `legacy_practice()` with direct `web_sys::IdbDatabase` requests; boxed internal storage futures; trimmed `core::slice::sort` & JSON monomorphizations (`chess-ui` `862,291 B` Brotli under `870,400 B` cap) |
| Test Suites & Tooling | `scripts/{product-browser.py,product-perf.py,product-qualify.py,principal-browser.py,game_fixture.py,task9-browser.py,task16-browser.py,task17-browser.py,task18-browser.py,task20-browser.py,task27-browser.py,ux-*.py}` | Updated selectors for rebuilt player-intent routes/drawers while preserving all functional, clock, legality, storage, audio & security checks |

## 3. Obsolete UI retired

- Replaced legacy multi-section single-page document flow (`Opponents` + `Library` + `Analysis` + `Settings` stacked simultaneously).
- Removed raw `<select>` difficulty filter, exposed `Play search`/`Review search`/`AI practice move` labels, exposed `Win(Black)`/`N plies` debug formatting on list rows, and always-open drawing/keyboard boilerplate above primary gameplay controls.

## 4. Remaining defects, blockers & unavailable targets

1. **Online product features (`PT-07..PT-11`) not implemented**: Live auth login/session, online matchmaking queue, friend invite rooms, verified competitive leaderboards, expanded puzzle bank, and Daily chess lifecycle await dedicated slices.
2. **Unavailable platform tests on Windows host**: Native Linux tmpfs `disk_full` check, interactive Linux desktop WebKitGTK, and physical Android / high-DPI touch device testing were **NOT RUN** locally.
3. **Standalone `ux-*.py` scripts**: Helper UX scripts in `scripts/ux-*.py` were inspected in diff; full matrix qualification relies on `principal-browser.py`, `task20-browser.py`, `task21-browser.py`, `milestone-browser.py` (`board`, `arena`), `task27-browser.py` (`installed` + full), `product-browser.py`, `product-perf.py`, and `product-qualify.py`.

## 5. Next eligible slice

**`PT-07` — Rust connectivity client and authentication**, followed by **`PT-08` — Human matchmaking, friend invitations and reconnect**, building against the preserved `chess-server` independent pool authority (`9cb291c`).
