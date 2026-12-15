# Product Experience Rebuild Evidence (`PT-01` – `PT-06B`)

- **Baseline commit**: `54254dc`
- **Target branch**: `main` (single-branch workflow)
- **Host & toolchain**: Windows, Rust `cargo`/`clippy`/`fmt`, Trunk `0.22.2`, Node `v26.15.0`, Chromium `160.0.8195.19`
- **Prior evidence**: Preserved unmodified under `evidence/product-transformation/{before,after,logs,report.md,result.json}`

## 1. Performance & Bundle Comparison (`54254dc` vs Rebuild)

Ten alternating paired Chromium `160.0.8195.19` contexts (`scripts/product-perf.py`, explicit GC before retained heap capture) plus `scripts/task1-bundles.mjs` excluding `.trunk-lock`:

| Metric | `54254dc` Median (p95) | Rebuild Median (p95) | Change |
|---|---:|---:|---:|
| Main-thread task CPU | 80.37 ms (90.98 ms) | **43.01 ms** (55.99 ms) | **-46.5%** |
| Retained JS heap | 2,553,112 B (2,555,424 B) | **2,090,008 B** (2,092,632 B) | **-18.1%** |
| Peak JS heap | 6,490,770 B (7,949,580 B) | **4,536,752 B** (4,592,692 B) | **-30.1%** |
| Cold startup (`#worker` ready) | 188.00 ms (250.00 ms) | **172.00 ms** (235.00 ms) | **-8.5%** |
| Warm reload (`#worker` ready) | 109.00 ms (125.00 ms) | **78.00 ms** (94.00 ms) | **-28.4%** |
| Board input to two frames | 27.05 ms (28.00 ms) | **27.15 ms** (31.40 ms) | ~2 frames preserved |
| `chess-ui` WASM Brotli | 806,209 B | **862,291 B** | Under `870,400 B` cap (`+8,109 B` headroom) |
| `compat-worker` WASM Brotli | 268,524 B | **263,821 B** | `-4,703 B` saved |
| UI JS glue raw | 72,637 B | **67,273 B** | `-5,364 B` saved |

## 2. Responsive, Accessibility & Interactive Qualification

Executed via `scripts/product-qualify.py` (`PQ_EXIT:0`) and `scripts/product-browser.py` (`PB_EXIT:0`):

- **Viewport Matrix**: 120 checks (`12` viewports `320x640` through `2560x1440` plus `640x320` and `844x390` landscape across `10` routes) — **0 horizontal overflows**, **0 `pageerror`s**.
- **Themes, Locales & Zoom**: Verified Dark + Light themes, English (`en-US`) + Vietnamese (`vi-VN`), `reduced_motion="reduce"`, and 200% zoom (`720x450` at `2x` DPR) — **0 overflows**, **0 errors**.
- **Keyboard & Dialog Focus**: Verified mobile `#more-tools` popover opens via `Enter`, closes via `Escape`, and restores focus to `#tools-toggle`; verified keyboard `e2`->`e4` move submission and `#resign-practice` confirmation `"Keep playing"` dismissal.
- **Realistic 36-Ply Review & Midgame**: Imported original 36-ply (18-move) tactical PGN (`1. e4 e5 ... 18. Qxe6 Rf8`), ran full Review (`36/36`), verified accuracy cards, clickable evaluation graph, 3 detected Key Moments, guided Coach Card, PV playback, and interactive `Retry this move`. Captured 8-ply capture midgame (`midgame-1440.png`, `midgame-390.png`) and branched Analysis search (`analysis-branched-1440.png`).

## 3. Journey Recordings & Visual Inventory

| Artifact | Purpose | Path |
|---|---|---|
| Desktop Journey Recording (`1440x900`) | Home -> Play Computer -> Game -> Resign -> Review -> Games -> Analysis -> Puzzles -> Settings -> Profile | [journey-1440.webm](recordings/journey-1440.webm) |
| Mobile Journey Recording (`390x844`) | Mobile bottom bar, sheet nav, touch gameplay, result, review, games, analysis, puzzles, settings | [journey-390.webm](recordings/journey-390.webm) |
| Home (Dark / Light / VI / Mobile) | Accountless first launch & locale/theme parity | [home-1440.png](screenshots/home-1440.png), [home-light-1440.png](screenshots/home-light-1440.png), [home-vi-1440.png](screenshots/home-vi-1440.png), [home-390.png](screenshots/home-390.png) |
| Play Computer & Local Two Players | 24-bot personality filter, bot details panel & local setup | [play-computer-1440.png](screenshots/play-computer-1440.png), [play-computer-390.png](screenshots/play-computer-390.png), [play-local-1440.png](screenshots/play-local-1440.png) |
| Active Play, 8-ply Midgame & Result | Board-first layout, captures, clocks, two-column notation, result CTA | [game-1440.png](screenshots/game-1440.png), [midgame-1440.png](screenshots/midgame-1440.png), [midgame-390.png](screenshots/midgame-390.png), [result-1440.png](screenshots/result-1440.png), [result-390.png](screenshots/result-390.png) |
| 36-Ply Review & Branched Analysis | Evaluation graph, accuracy, key moments, coach card, retry, variation chips | [review-summary-1440.png](screenshots/review-summary-1440.png), [review-guided-1440.png](screenshots/review-guided-1440.png), [review-guided-390.png](screenshots/review-guided-390.png), [analysis-branched-1440.png](screenshots/analysis-branched-1440.png) |
| Navigation & Supporting Views | Mobile More popover, Games Archive, Puzzles, Profile, Settings | [navigation-390.png](screenshots/navigation-390.png), [games-1440.png](screenshots/games-1440.png), [puzzles-1440.png](screenshots/puzzles-1440.png), [profile-1440.png](screenshots/profile-1440.png), [settings-1440.png](screenshots/settings-1440.png) |

## 4. Purity, Privacy, Rights & Unavailable Scope

- **Rust purity & egress**: Verified via `scripts/task1-purity.py` (131 probes), zero outbound browser requests in offline suites, `rexie`/`idb` removed cleanly via direct `web_sys::IdbDatabase` migration helpers tested on both empty and `"chessrust-task1"` legacy DB fixtures.
- **Asset & GPL-3.0-or-later rights**: All icons, bot avatars, piece sets, CSS tokens, and game/puzzle fixtures are original author works inside this repository (`GPL-3.0-or-later`).
- **Explicitly NOT RUN on Windows host**: Native Linux tmpfs `disk_full` test (`#[ignore]` on Windows), interactive Linux GTK/WebKitGTK desktop GUI, physical Android/touch/high-DPI devices, and live staging PostgreSQL/matchmaking (`PT-07`–`PT-11` remain unstarted).
- **Rollback**: Single clean commits on `main` can be reverted with `git revert <commit>` without affecting immutable local IndexedDB game records or signed PostgreSQL schemas.
