# Qualification and test matrix

For current installation scope see the [v0.0.2 testing guide](../testing-release.md) and [published downloads](https://github.com/Kuroo-tech/ChessRust/releases). PT-07 and PT-08 passed local browser qualification. Interactive Linux and physical Android remain open.

## Historical record

Baseline commit: `54254dc` (building on server `9cb291c` and prior pass `accd0a7`). Rebuild qualification evidence is recorded in [evidence/product-transformation/rebuild/report.md](../../evidence/product-transformation/rebuild/report.md) and [result.json](../../evidence/product-transformation/rebuild/result.json). Historical evidence in `evidence/product-transformation/` and `evidence/task_*/` remains untouched.

## 1. Platform qualification matrix

| Environment / Target | Status | What Was Executed & Observed | Remaining Limits / NOT RUN |
|---|---|---|---|
| **Windows host (Rust workspace)** | **PASS** | `tools/check_spec.py` (7 schemas, 30 tasks, 120 IDs, 189 fixtures), `git diff --check`, `cargo fmt --check`, `cargo check --workspace --all-targets --locked`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo test --workspace --locked`, `cargo test -p chess-store --features native --locked`, WASM `check` & `clippy -D warnings`, `task9-wire.py`, `task10-wire.py` | 1 annotated native `disk_full` test ignored on Windows (`#[ignore]`, Linux tmpfs harness) |
| **Tauri v2 Native Shell (Windows)** | **PASS (Build & Unit)** | `cargo fmt`, `cargo check --locked`, `cargo clippy --locked -- -D warnings`, `cargo test --lib --locked` (`only_bundled_routes`) with `frontendDist` pointed at production `target/web-ci-dist` | Interactive native installer packaging & GUI click-through **NOT RUN** |
| **Web / Chromium 160 (Windows)** | **PASS** | `trunk build --release --locked`, `task1-bundles.mjs`, `task1-purity.py` (131 probes), `principal-browser.py`, `task21-browser.py`, `milestone-browser.py board` (`task17`), `milestone-browser.py arena` (`task18`), `task20-browser.py`, `verify_legacy_idb.py`, `product-perf.py` (10 pairs), `product-browser.py` (`1440` + `390` WebM journeys), `product-qualify.py` (12 viewports x 10 routes, Dark & Light, EN & VI, 200% zoom, reduced motion, keyboard & Escape focus, 8-ply captures, 36-ply Review, branched Analysis) | Physical high-DPI multi-monitor & real pointer pen hardware **NOT RUN** |
| **PWA (Service Worker & Installed App)** | **PASS** | `package-pwa.py`, `task27-browser.py installed` (`en-US` & `vi-VN` cold offline standalone launch), `task27-browser.py` (COOP/COEP `credentialless`/`require-corp`/compat, lost-module fail-closed, update deferral/activation/rollback, Offline Study/Explorer/Review/Trainer, 0/60 frame drops) | Real browser UI install prompt on physical mobile OS **NOT RUN** |
| **Linux Desktop / GTK / WebKitGTK** | **NOT RUN** | Not executed on Windows host (relying on portable Rust checks + CI runner) | Local interactive Linux & ENOSPC tmpfs test **NOT RUN** on this host |
| **Android (Physical / Emulator)** | **NOT RUN** | Android SDK/emulator not exercised locally; responsive touch emulated at 320–430px in Chromium | Physical touch, haptics hardware, Android WebView & safe-area cutouts **NOT RUN** |
| **Staging Server / PostgreSQL 17 Online** | **NOT RUN (Rebuild Scope)** | `chess-server` & independent Elo pools preserved intact and unit-tested (`Server & PostgreSQL` CI pass on `70f6bd1`) | Live multi-client matchmaking, friend invites, Daily scheduler & staging DB ops (`PT-07..PT-11`) **NOT RUN** |

## 2. GitHub Actions CI & host additions (`70f6bd1`)

All five GitHub Actions push workflows passed on [`70f6bd1`](https://github.com/Kuroo-tech/ChessRust/commit/70f6bd13bec7c0e873ae6e7e61f44e3f3da8f5c470660e9a743d481adb39d2d9):

- **CI** (`49611231799`): `success` — specification QA, fmt, clippy (`-D warnings`), workspace unit/integration tests, WASM checks, wire compatibility, Linux `tmpfs` `redb` `disk_full` test.
- **Web & PWA** (`49611231727`): `success` — Trunk release build, bundle budgets, `task1-purity.py`, `principal-browser.py`, `task21-browser.py`, `milestone-browser.py` (`arena`, `board`), `package-pwa.py`, `task27-browser.py` (`site` & `installed`).
- **Server & PostgreSQL** (`49611231877`): `success` — PostgreSQL server integration & Elo/receipt regressions.
- **Native CI Checks** (`49611231740`): `success` — `src-tauri` fmt, check, clippy `-D warnings`, and unit checks on `ubuntu-24.04` and `windows-latest`, plus Windows `chess-store` native tests.
- **Security & Supply Chain** (`49611231666`): `success` — lockfile/dependency audits (with existing upstream allowlisted advisories `RUSTSEC-2026-0620`, `RUSTSEC-2026-0459`, `RUSTSEC-2023-0071`).

Verified on `70f6bd1` Windows host additionally:
- `scripts/brand.py --check`: `34 files verified`.
- `scripts/ux-icons.py target/web-ci/site`: passed PNG, SVG allowlist, mask, and ICO directory checks.
- Legacy `chessrust-task1` -> `chess_rust_db` direct `web_sys` IndexedDB migration test (`verify_legacy_idb.py`): passed offline reload persistence with `chessrust-task1` deleted.
- Pre-commit local verification of identical working tree before `70f6bd1`: `ux-layout.py` (14 viewports, Sage/Light & Clay/Dark contrast, 200% zoom EN/VI), `ux-navigation.py`, `ux-preferences.py`, `ux-availability.py`, `ux-review.py`, `task20-browser.py`, and PG16 `task22-server.py` / `task23-server.py` passed.
- Known non-gating helper script quirk: `scripts/ux-screens.py` expects `"ChessRust"` accessible name on `<h1>`, whereas `<h1>"Chess"<span>"Rust"</span></h1>` (`crates/chess-ui/src/web.rs`) computes `"Chess Rust"` in Chromium 160 accessibility tree.

## 3. Canonical 30-task DAG mapping (`TASKS/tasks_manifest.json`)

| Product Slice | Mapped Canonical Tasks | Qualification Status |
|---|---|---|
| **PT-01** Design system & visual tokens | Tasks 1, 16 | Preserved core & updated tokens/icons (`task1-purity.py`, `brand.py`, `ux-icons.py`, `ux-layout.py`, `product-qualify.py`) |
| **PT-02** App shell, Home & routing | Tasks 16, 18, 19, 27 | `Router` lifecycle, `Home`, PWA isolation/offline launch (`task27-browser.py`, `principal-browser.py`, `product-qualify.py`) |
| **PT-03** Dedicated Play & 24 AI bots | Tasks 5, 10, 11, 12, 18, 19 | Deterministic personalities, Standard & Chess960, local two-player (`milestone-browser.py arena`, `product-qualify.py`) |
| **PT-04** Board-first gameplay & result | Tasks 2, 3, 4, 17, 18 | Legality, premove, captures/material, notation, Zen, clock/resign/draw (`milestone-browser.py board`, `product-browser.py`) |
| **PT-05** Guided Game Review | Tasks 4, 13, 14, 20 | 36-ply eval graph, accuracy, key moments, coach card, PV & retry (`task20-browser.py`, `ux-review.py`, `product-qualify.py`) |
| **PT-06** Analysis board | Tasks 4, 6, 9, 21 | Live scalar/HCE eval bar, PV, branching variations, FEN, Study handoff (`task9-wire.py`, `task21-browser.py`, `product-qualify.py`) |
| **PT-06A** Supporting workspaces & IDB | Tasks 14, 15, 19, 20, 21 | Unified Games/Puzzles/Learn/Profile/Settings + `web_sys` `legacy_practice` (`verify_legacy_idb.py`, `task21-browser.py`, `chess-store --features native`) |
| **PT-06B** Performance & responsive a11y | Tasks 1, 16, 27, 29 | Paired Chromium 160 benchmarks (`product-perf.py`), WASM budgets (`task1-bundles.mjs`), `src-tauri` builds (`49611231740`) |
| **PT-07..PT-09** Auth, queue, friends, standings | Tasks 22, 23 (server), **24, 26** (client/online) | `chess-server` core preserved (`49611231877`); live queue, friend rooms & verified standings UI remain **unstarted / open** |
| **PT-10..PT-11** Expanded puzzles & Daily chess | Tasks 14, **25, 28, 30** | Offline starter mates + FSRS preserved; expanded corpus, correspondence/Daily, staging security & full Task 30 release remain **open** |

## 4. Offline-only & honest scope notice

All product previews validated in Chromium `160` represent an **offline-first local chess product** (`Offline Play`, `Local Two Players`, `Guided Game Review`, `Analysis`, `Puzzles`, `Studies`, `Games Archive`, `Profile`, `Settings`). `Play Online` and `Play a Friend` buttons remain visibly disabled (`Offline build`), official ratings are never altered by local or AI play, and unsupported classifications (`Brilliant`, `Great Move`, `Miss`, `WDL`, `MultiPV`, `NNUE`) remain disabled.
