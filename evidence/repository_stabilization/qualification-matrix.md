# Qualification Coverage Matrix

> **Interpretation Rule:** Compile checks and headless/CI harness passes do **not** constitute interactive desktop or physical mobile qualification. Unavailable hardware/SDK checks are recorded explicitly as `BLOCKED` or `NOT RUN`. Apple platforms are permanently out of scope.

---

## 1. Platform & Runtime Qualification Matrix

| Target / Subsystem | Scope Covered & Verified Evidence | Runtime Qualification Status | Explicit Remaining Gaps / Blockers |
| --- | --- | --- | --- |
| **Web / PWA (Windows Desktop)** | Trunk `--release --locked` (`target/stabilization-dist`); `package-pwa.py`; `task1-purity.py`; `task21-browser.py`; `milestone-browser.py arena` & `board`; `task27-browser.py` across `credentialless`, `require-corp`, `compat`, corrupt WASM digest rejection, two-tab deferred activation, rollback; `task27-browser.py ... installed` verified **`standalone=True, browser=False`** + offline cold reopen across **Chromium `160.0.8195.19`**, **Edge `159.0.4402.55`**, and **Chrome `159.0.8154.59`** (`F-04`) | **ACCEPTED (`accept-with-disabled-capabilities`)** for offline preview (Task 27 baseline preserved); `accelerated-workers` (SIMD/threads/NNUE) explicitly disabled pending dedicated qualification | `UpdateReadiness.online_match` stays `false` in [update.rs](../../crates/chess-ui/src/update.rs) until Task 26/28 live online integration (`F-10`) |
| **Web / PWA (Linux Ubuntu 24.04 CI)** | GitHub Actions `Web & PWA` run `49098800152` (`4e08727`) on Ubuntu 24.04 Playwright Chromium `160.0.8195.19`: passed `task1-purity.py`, `task21-browser.py`, `milestone-browser.py arena` & `board`, `task27-browser.py`, and `task27-browser.py ... installed` (`403.17 ms` cold launch without listener, `standalone media query True`) | **VERIFIED IN CI** (offline PWA + standalone browser harness on Linux runner) | Does not replace physical Android Chrome / WebView verification (see Android below) |
| **Windows Native (Tauri 2)** | `work` CI `49098800137`: `src-tauri` `fmt`/`check`/`clippy`/`tests::only_bundled_routes` + `chess-store --features native` on `windows-latest` & local Win11 (`task11_profiles`, `task17_study`, `task18_gameplay`, `task21_opening`, `task21_study`). Preserved Task 29 dev NSIS installers (`target/recovery/stabilization-2026-12-13/original-task29-blocked.zip`) and `wip/task-29-native-recovery` patch | **BLOCKED** (Task 29 unmerged on `wip/task-29-native-recovery`) | Requires elevated Windows host for disposable 8 MiB VHDX `ENOSPC` test (`B-03`), physically disconnected cold-boot / install / upgrade / uninstall test (`B-04`), and authorized Windows code signing for public release |
| **Linux Native (Tauri 2)** | `work` CI `49098800117` (`CI`): `chess-store` `process_kill::killed_before_and_after_commit` (SIGKILL `signal 9`, 2 passed) + **isolated 6 MiB `tmpfs` `ENOSPC` recovery** (`disk_full_preserves_generation_and_retry` passed). `work` CI `49098800137`: `src-tauri` Linux compile + `only_bundled_routes`. On `wip/task-29-native-recovery` (`48f886c`, run `49098318994`): compiled release `chessrust-native` after passing `process_kill` (2) and `src-tauri` unit check (1), then panicked in `tauri-bundler` AppImage (`linuxdeploy.rs:121:6` missing square icon, `F-14`) | **BLOCKED** (Task 29 Linux AppImage packaging defect `F-14`; headless CI != desktop) | Fix `bundle.icon` + square PNG icon on `wip/task-29-native-recovery` (`F-14`), produce x86_64 `.AppImage` + SHA-256, and run interactive Wayland/X11 WebKitGTK desktop verification including install, upgrade, file picker, offline cold boot, and browser backup round-trip (`B-02`) |
| **Android (arm64 + Tauri 2)** | Checked local Windows host and Task 29 recovery archive (`B-01`). CI `49098318994` Android SDK probe step was skipped when AppImage bundling aborted earlier in the job | **BLOCKED / NOT RUN** | Zero Android SDK/NDK/JDK/Gradle/ADB, no `src-tauri/gen/android` project, no arm64 APK, and **no physical Android 10+ arm64 device** (`B-01`). Emulator cannot replace physical device runtime/thermal/lifecycle qualification |
| **Server & Authoritative PostgreSQL (Tasks 22–23)** | Re-verified locally on Windows PostgreSQL 16.16 (`task22-server.py` + `task23-server.py`, 132 loopback WSS command-to-ACK `p50=3.03 ms`, `p95=3.94 ms`, `p99=6.37 ms`) and in GitHub Actions `Server & PostgreSQL` (`49098800147` on Ubuntu 24.04 PostgreSQL 16.16, 132 WSS samples `p50=42.05 ms`, `p95=43.20 ms`, `p99=50.76 ms`) including `pg_dump`/`pg_restore`, rollback, global active-match lock, Chess960 + Standard unified Elo ledger, disconnect flagging, and DB-loss retry idempotency | **VERIFIED** (Task 22 & Task 23 accepted baseline on `work`) | Authorized public/staging deployment & credentials remain owner-gated and out of scope until staging qualification |
| **Ranked AI & Matchmaking (Task 24)** | Audited `wip/task-24-local-complete` (`6a76a4b`): `24-A`, `24-B`, `24-D` local checks + 30-min soak preserved unmerged; verified compile/runtime SQL guard isolates `fixture-anchors` to loopback `task24_writer` and default server stays in `practice_only` | **BLOCKED (`24-C` NOT RUN)** | Zero qualified bot anchors and zero consented human calibration pilot observations (`B-05`); requires staging deployment + owner-approved human pilot ([next-actions.md](next-actions.md)) |

---

## 2. Measured Budgets & Benchmark Verification (Phase K)

### Production Web/PWA Bundle Sizes

| Artifact | Task 27 Baseline (Brotli) | Stabilization Windows `site` (Brotli) | Ubuntu 24.04 CI `49098800152` (Brotli) | Budget |
| --- | ---: | ---: | ---: | --- |
| UI WASM (`chess-ui_*_bg.wasm`) | 835,702 B | 835,702 B | — (combined reported) | Core UI |
| Compat Worker WASM (`compat-worker*.wasm`) | 270,804 B | 270,804 B | 270,595 B | Compat worker |
| Combined WASM Total | 1,106,506 B | **1,106,506 B** | **1,106,741 B** | **<= 2,097,152 B (2 MiB)** — **PASS** |
| Entire Static PWA Site | 1,126,725 B | **1,126,725 B** | **1,126,965 B** | Bounded release static asset set — **PASS** |

### Worker Cancellation Latency Investigation (`F-11`)

Investigated the previously observed cancellation `ack` p95 difference between Task 27 (`66.52 ms`) and the dirty Task 29 run (`87.34 ms`) by running 3 idle 30-sample `task27-browser.py` benchmarks (`n = 90` total observations, logs retained locally in `target/stabilization/bench_run_1..3.log`):

| Series (`n = 30` each, Win11 Chromium `160.0.8195.19`) | Ack p50 (ms) | Ack p95 (ms) | Termination p95 (ms) | Frame Intervals > 25 ms |
| --- | ---: | ---: | ---: | --- |
| Task 27 Accepted Reference | 19.59 | 66.52 | 0.14 | 0 / 60 |
| Stabilization Idle Run 1 (`bench_run_1.log`) | 19.55 | 26.63 | 0.13 | 4 / 60 |
| Stabilization Idle Run 2 (`bench_run_2.log`) | 20.50 | 25.85 | 0.14 | 15 / 60 |
| Stabilization Idle Run 3 (`bench_run_3.log`) | 36.33 | 70.48 | 0.11 | 0 / 60 |
| **Pooled Windows Idle (`n = 90`)** | **21.01** | **55.34** (`ceil(0.95*90)-1`; max `107.01`) | `<= 0.14` | Budget `<= 150 ms` — **PASS** |
| Ubuntu 24.04 CI (`49098800152`, `n = 30`) | **16.52** | **20.68** | **0.07** | Budget `<= 150 ms` — **PASS** |

**Conclusion:** No cancellation regression exists. The `87.34 ms` Task 29 figure reflected concurrent host compilation/test contention rather than a code change; idle pooled p95 is `55.34 ms` on Windows and `20.68 ms` on Linux CI, well inside the `150 ms` worker cancellation SLA.

---

## 3. Feature Capability Matrix (Frozen Spec Fidelity)

| Capability | Spec Tier | Current Status | Notes |
| --- | --- | --- | --- |
| Standard & Chess960 legal engine, clocks, PGN/FEN, Explorer, Library, Review, FSRS-6 Trainer, Study | Core | **VERIFIED** | Scalar/HCE verified everywhere; offline-capable without account |
| Official Unified Server Elo (Standard + Chess960, atomic PostgreSQL ledger, signed receipts) | Core (Online) | **VERIFIED (Human infrastructure Tasks 22–23)** | Task 24 ranked AI **BLOCKED / `practice_only`** pending `24-C` |
| PWA Installable Offline Shell, SW Cache Isolation, Generation Update & Rollback | Core (Web) | **VERIFIED (`standalone=True`)** | Windows Chromium/Edge/Chrome + Linux CI verified |
| Native Desktop / Android Distribution (Task 29) | Core (Native targets) | **BLOCKED (`wip/task-29-native-recovery`)** | Requires Windows elevated VHDX, Linux AppImage icon fix + desktop, Android SDK + physical device |
| Accelerated Workers (SIMD / Threads / NNUE / Brilliant / Optional Books) | Qualified / Optional | **DISABLED WITH REASON** | Preserved disabled per Task 9/10/12 qualification; no unvalidated promotion |
