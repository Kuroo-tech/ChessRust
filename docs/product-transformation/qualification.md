# Qualification and test matrix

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
| **Staging Server / PostgreSQL 17 Online** | **NOT RUN (Rebuild Scope)** | `chess-server` & independent Elo pools preserved intact and unit-tested; server code not altered in rebuild | Live multi-client matchmaking, friend invites, Daily scheduler & staging DB ops (`PT-07..PT-11`) **NOT RUN** |

## 2. Offline-only & honest scope notice

All product previews validated in Chromium `160` represent an **offline-first local chess product** (`Offline Play`, `Local Two Players`, `Guided Game Review`, `Analysis`, `Puzzles`, `Studies`, `Games Archive`, `Profile`, `Settings`). `Play Online` and `Play a Friend` buttons remain visibly disabled (`Offline build`), official ratings are never altered by local or AI play, and unsupported classifications (`Brilliant`, `Great Move`, `Miss`, `WDL`, `MultiPV`, `NNUE`) remain disabled.
