# ChessRust — Repository Stabilization, Engineering Hardening & Qualification Recovery Report

- **Stabilization Date:** `2026-12-13`
- **Stabilized Branch:** `work` (`4e08727121950e74cca038aabaabddc3ebd51895541a2a081d43c6552878dac2` + this stabilization evidence commit)
- **Production Integration Baseline (`main`):** `f02d2897614da7ae7c5bdddcde8ff459ec298d993606b2455abf1d2a1baa72dd` (left untouched pending owner merge authorization)
- **Canonical Spec SHA-256 (`tools/check_spec.py`):** `4bc504a4639d0a391940bd240197727458434c6a3ee7e9a179d63f981c17c9cf` (unchanged)

---

## 1. Executive Summary

This stabilization session audited the `Kuroo-tech/ChessRust` repository across Phases A–L, preserved all accepted and unaccepted in-flight engineering work, repaired the broken GitHub Actions pipeline, established a 5-workflow continuous integration architecture, resolved cross-platform browser/PWA and server script defects, and documented exact, verified qualification status without relaxing frozen requirements or falsifying missing hardware/pilot evidence.

**Key Verified Outcomes:**
1. **Complete Recovery Snapshot (`target/recovery/stabilization-2026-12-13/`)**: Verified SHA-256 Git bundle (`chessrust-all-refs.bundle`), Task 29 tracked patch (`task29-worktree-tracked.patch`), full 90-file Task 29 worktree ZIP (`task29-worktree-full.zip`), and copies of `original-task29.patch` / `original-task29-blocked.zip` verified by `git bundle verify`, disposable SHA-256 clone, `git apply --check`, and `zipfile.testzip()`.
2. **Independent CI Restored (`0b4842a` -> `4e08727`)**: Diagnosed all 42 historical CI failures (`actions/checkout@v4.2.2` running SHA-1 `git init` against this repository's SHA-256 object format), repaired checkout using SHA-pinned `actions/checkout` version 6, fixed a subsequent cached-Trunk parallel `rustup` race (`4e08727`), and verified **all 6 checks GREEN** on PR `#4` (`CI`, `Web & PWA`, `Server & PostgreSQL`, `Native CI Checks` on `ubuntu-24.04` and `windows-latest`, and `Security & Supply Chain`).
3. **PWA Standalone Behavior & Benchmark Investigation (`6033538`)**: Fixed CDP `PWA.changeAppUserSettings` (`displayMode: "standalone"`) in `scripts/task27-browser.py`, verifying `standalone=True, browser=False` offline cold reopen across Chromium `160.0.8195.19`, Edge `159.0.4402.55`, and Chrome `159.0.8154.59`, plus Ubuntu 24.04 CI. Proved the Task 29 cancellation `p95` bump (`87.34 ms` vs `66.52 ms`) was transient contention: idle `3x30` pooled `p95 = 55.34 ms` (`max = 107.01 ms <= 150 ms`).
4. **Isolated Task 29 Linux Probe & Genuine Defect Discovery (`wip/task-29-native-recovery` at `48f886c`)**: Kept Task 29 isolated from `work`/`main`. Linux CI passed `chess-store` native (`process_kill` SIGKILL 2 passed), Task 29 frontend dist, `src-tauri` checks/tests, and compiled `chessrust-native`, then uncovered a verified Task 29 Linux packaging defect (`F-14`: `tauri-bundler` `linuxdeploy.rs:121:6` missing square icon panic).
5. **Task 24 & Branch Governance Preserved Honestly**: Confirmed `wip/task-24-local-complete` (`6a76a4b`) remains safely isolated with loopback-only fixture guards and zero human pilot observations; verified `origin/wip/task-19` (`db51d80`) is 100% superseded; added governance/security/notices/contributing documentation without fabricating a `LICENSE` file.

---

## 2. Phase A & B: Baseline Inventory & Recovery Snapshot Verification

Full initial inventory is recorded in [repository-baseline.json](repository-baseline.json). Host environment during local stabilization: Windows 11 x86_64 (non-admin), `rustc 1.100.1`, `cargo 1.100.1`, `trunk 0.22.2`, PostgreSQL `16.16`, Python `3.12.10` (`jsonschema 4.26.0`, `playwright`, `websockets`); zero local WSL2, Docker, Android SDK/NDK/JDK/Gradle/ADB, or physical Android devices.

| Recovery Artifact (`target/recovery/stabilization-2026-12-13/`) | Bytes | SHA-256 | Independent Verification |
| --- | ---: | --- | --- |
| `chessrust-all-refs.bundle` | 4,380,804 | `f9a72ee11061e263dff39a75cef07a1e782ea81770d21b7e7adf4fe73de6c23e` | `git bundle verify` exit `0` (14 refs, SHA-256); disposable clone confirmed reachability of `f02d289`, `704ba99`, `db51d80`, `6a76a4b` |
| `task29-worktree-tracked.patch` | 37,252 | `1ad5e6967a7d7884ebd633f89396536dea40ee19fb340a9506f7d61f42367b9a` | Byte-identical to `target/task29/task29.patch`; `git apply --check` passed on `704ba99` |
| `task29-worktree-full.zip` | 220,970 | `02e710d0a3cfc6f42af8a11b5c20eb19ca01ccef68800a79a44b0f9b117c2033` | 90 files (tracked edits + untracked `evidence/task_29/`); `zipfile.testzip() == None`; zero secrets/build caches |
| `original-task29.patch` | 37,252 | `1ad5e6967a7d7884ebd633f89396536dea40ee19fb340a9506f7d61f42367b9a` | Exact preserved copy of `target/task29/task29.patch` |
| `original-task29-blocked.zip` | 16,519,043 | `1f5d70017bd334b6f381c886f5d7342abfb2ec7f9732f914c0788d6962a66d39` | Exact preserved copy of `target/task29/task29-blocked.zip` (88 entries, `testzip() == None`) |

Original worktree `C:/Users/doann/.codex/worktrees/task29/ChessRust` and all historical `evidence/task_1`..`task_23` & `task_27` remain untouched.

---

## 3. Phase C & D: CI Repair & Long-Term Git Governance

See [ci-report.md](ci-report.md) for full run IDs and [branch-audit.md](branch-audit.md) for branch diffs and the solo-maintainer GitHub ruleset JSON.

- **Commit Hygiene on `work` (cleanly separated from blocked work):**
  - `0b4842a`: SHA-256 checkout fix & initial `ci.yml` (`F-01`, `49095802721` green).
  - `a61c59f`: Cross-platform runner fixes for `task22-server.py`, `task23-server.py`, and `task27-browser.py` (`F-05`).
  - `a257fda`: 5 least-privilege workflows (`ci.yml`, `web.yml`, `server.yml`, `native.yml`, `security.yml`).
  - `e67b67e`: Honest `README.md` + open-source governance (`SECURITY.md`, `CONTRIBUTING.md`, `CODE_OF_CONDUCT.md`, `THIRD_PARTY_NOTICES.md`, `CHANGELOG.md`, templates).
  - `6033538`: CDP `PWA.changeAppUserSettings` standalone fix (`F-04`) + Playwright Chromium default in `task18-browser.py` (`F-05`).
  - `4e08727`: Explicit serialized `Verify pinned Rust toolchain` (`rustup show`) fix for cached-Trunk parallel `cargo metadata` race (`F-13`).
- **`main` Status**: Remains at `f02d289` (Tasks 1–21) with zero force-pushes or deleted remote branches. Ready for owner review of PR `#4` (`work -> main`) and ruleset activation.

---

## 4. Phase E & I: Codebase Engineering, Architecture & Security Audit

Audited all large modules (`crates/chess-ui/src/opponents.rs`, `crates/chess-ui/src/board.rs`, `crates/chess-bot/src/search/mod.rs`, `crates/chess-bot/src/policy.rs`, `crates/chess-store/src/repository.rs`, `crates/chess-core/src/game.rs`, `crates/chess-server/src/match_service.rs`) plus `auth.rs`, `db.rs`, `main.rs`, `protocol.rs`, `match_rating.rs`, `match_game.rs`, `backup.rs`, `records.rs`, `native.rs`, `web.rs`, `ipc.rs`, `pwa/sw.js`, `update.rs`, `src-tauri/src/lib.rs`, SQL migrations/grants, and Task 24's `admission.rs`, `bot_pool.rs`, and `0003_match_admission.up.sql`.

### Summary of Security, Authority & Robustness Findings ([findings.json](findings.json))
- **Rust Purity & `unsafe` Hygiene**: Zero `unsafe` blocks or `extern "C"` in `crates/` or `src-tauri/src/`. `cargo tree` enforces that server crates (`sqlx`, `argon2`, `chess-server`) and native `redb`/`tauri` stay absent from client WASM UI/worker profiles (`security.yml`).
- **Panic Audit**: Zero production `.unwrap()`/`panic!()` outside tests except one documented browser callback invariant `expect` inside `Promise::new` in `crates/chess-store/src/web.rs:545`.
- **Auth, Protocol & Database Authority**: Argon2id password hashing, `HttpOnly` secure session cookies, CSRF/Origin validation, bounded WebSocket frames/rate limits, server-authoritative match actor/clocks, single atomic PostgreSQL Elo transaction with idempotency keys and Ed25519 signed receipts, strict SQL role separation (`migrations/runtime-grants.psql`, `match-grants.psql`).
- **Task 24 Fixture Isolation (`wip/task-24-local-complete`)**: Verified compile-time `--features fixture-anchors` gating PLUS runtime SQL guard (`current_user='task24_writer' AND current_database()='task22' AND inet_server_addr()=inet '127.0.0.1'`) so fixture anchors cannot run on production databases; default server enforces `practice_only`.
- **RustSec Advisories (`F-08`)**: `cargo-audit 0.23.0` on `Cargo.lock` and `src-tauri/Cargo.lock` reports `RUSTSEC-2026-0620` (`curve25519-dalek 4.1.3`, nightly-only AVX-512 backend — inactive on pinned `1.100.1`), `RUSTSEC-2026-0459` (`libsqlite3-sys 0.30.1`), and `RUSTSEC-2023-0071` (`rsa 0.9.10`) — both SQLite/MySQL sqlx drivers confirmed unreachable via `cargo tree` — plus unmaintained warnings (`paste 1.0.15`, `chrono 0.4.46` in `src-tauri`). No vulnerabilities are hidden or ignored; `security.yml` fails on any newly introduced or newly reachable advisory.
- **PWA Update & Service Worker Isolation (`F-10`)**: `pwa/sw.js` caches only the exact release manifest assets verified by SHA-256 digest and skips private/API routes. `UpdateReadiness.online_match` in `crates/chess-ui/src/update.rs:63` is hardcoded `false` in the offline preview baseline and explicitly logged for Task 26/28 live online-match integration.
- **Native Storage Async Context (`F-09`)**: `src-tauri/src/lib.rs` `local_repository` invokes `chess_store::ipc::execute` over blocking `redb::Database` transactions directly inside an `async fn` command. Left unchanged during stabilization to preserve Task 27/29 parity; scheduled for `tokio::task::spawn_blocking` hardening in Task 28/29.

---

## 5. Phase F: Evidence & Testing Infrastructure Sustainability

Historical task scripts (`scripts/task1-*` through `scripts/task27-*`) are referenced verbatim by SHA-256 and `scope_paths` in accepted `evidence/task_*/result.json` manifests and MUST remain untouched to preserve historical scope integrity (`F-12`). For Tasks 24–30 and ongoing maintenance, testing is structured into seven non-overlapping tiers:

1. **Specification & Structural Checks** (`tools/check_spec.py`, `git diff --check`): Executed in `ci.yml` on every commit.
2. **Fast Rust Unit & Property Tests** (`cargo test --workspace --locked`, WASM `check`/`clippy`): Pure Rust domain logic (`chess-core`, `chess-bot`, `chess-ui` model/update, wire tests).
3. **Deterministic Failure-Injection & Durability Tests** (`chess-store --features native` `process_kill` SIGKILL + `tmpfs` `ENOSPC`, `task22-server.py`/`task23-server.py` `pg_dump`/`pg_restore` and connection loss): Executed in `ci.yml` and `server.yml`.
4. **Production Browser & PWA Runtime Verification** (`trunk build --release --locked`, `task1-purity.py`, `task21-browser.py`, `milestone-browser.py`, `task27-browser.py` + `installed`): Executed in `web.yml`.
5. **Security & Supply-Chain Audits** (`cargo-audit`, `cargo tree` reachability, grep hygiene): Executed in `security.yml`.
6. **Expensive Calibration & Soak Qualification** (Task 10 fixed-node/SPRT engine runs, Task 24 staging + consented human pilot, Task 28 60-minute physical device soak): Kept deliberately **out** of fast PR CI.
7. **Immutable Historical Evidence** (`evidence/task_1/`..`task_23/`, `task_27/`) vs **Non-Canonical Maintenance Reports** (`evidence/repository_stabilization/`).

---

## 6. Phase G, H, J, K & L: Recovery Status, Governance & Benchmarks

- **Task 29 Status (BLOCKED — Preserved on `wip/task-29-native-recovery` `48f886c`)**: Do not merge to `work`/`main`. Requires fixing `F-14` (AppImage square icon in `src-tauri/tauri.conf.json`), elevated Windows VHDX `ENOSPC` (`B-03`), disconnected cold boot & release signing (`B-04`), interactive Linux desktop WebKitGTK verification (`B-02`), and full physical ARM64 Android SDK + device matrix (`B-01`). See [blockers.md](blockers.md).
- **Task 24 Status (BLOCKED — Preserved on `wip/task-24-local-complete` `6a76a4b`)**: `24-A`/`24-B`/`24-D` local implementation preserved intact (`fixture-anchors` isolated). Requires owner approval for staging deployment, privacy/consent controls, and calibrated initial pilot (`N = 180` independent paired participants per initial spanning cell evaluated as a defensible alternative to the non-contractual 400 draft estimate in [next-actions.md](next-actions.md), awaiting explicit owner sign-off).
- **Governance & Licensing (`F-06`)**: Added `README.md` updates, `SECURITY.md`, `CONTRIBUTING.md`, `CODE_OF_CONDUCT.md`, `THIRD_PARTY_NOTICES.md` (526 external crates inventoried; 5 `MPL-2.0` packages flagged), `CHANGELOG.md`, and GitHub templates. GitHub `licenseInfo` remains `null` and no `LICENSE` file or `Cargo.toml` license field was fabricated without owner legal confirmation.
- **Qualification & Benchmarks**: See [qualification-matrix.md](qualification-matrix.md) for full bundle, latency, and target breakdown.

---

## 7. Local & CI Verification Executed on `4e08727`

| Check / Command | Environment | Exit Code | Key Observed Result |
| --- | --- | ---: | --- |
| `C:\Projects\chessrust-venv\Scripts\python.exe -B tools/check_spec.py` | Win11 | `0` | 7 Draft 2020-12 schemas; 30 tasks; 120 acceptance IDs; 1123 Markdown links; 189 fixtures; `spec_sha256` unchanged |
| `git diff --check` | Win11 | `0` | Clean (no CRLF/whitespace issues) |
| `cargo fmt --all -- --check` & `src-tauri` `cargo fmt -- --check` | Win11 | `0` | Formatted cleanly |
| `cargo check --workspace --all-targets --locked` | Win11 | `0` | Clean workspace check |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | Win11 | `0` | Zero warnings |
| `cargo test --workspace --locked` | Win11 | `0` | All unit & integration tests passed |
| `cargo test -p chess-store --features native --locked` | Win11 | `0` | Native `redb` profile/study/gameplay/opening tests passed (`process_kill` is `cfg(unix)`, executed in Ubuntu CI) |
| `cargo check` & `cargo clippy` (`chess-core`, `chess-bot`, `chess-store`, `chess-connect`, `chess-ui`) for `wasm32-unknown-unknown --locked` (default + `--features chess-ui/web,chess-bot/web-worker,chess-bot/pgn-spike -- -D warnings`) | Win11 | `0` | Clean WASM checks and zero warnings |
| `C:\Projects\chessrust-venv\Scripts\python.exe -B scripts/task1-purity.py --dist target/stabilization-dist` | Win11 | `0` | 120 owned Rust probes reviewed; zero forbidden web APIs/URLs |
| `node scripts/task1-bundles.mjs target/stabilization/site` | Win11 | `0` | Combined WASM `1,106,506 B` Brotli (`<= 2 MiB`); full PWA site `1,126,725 B` Brotli |
| GitHub Actions PR `#4` (`4e08727`: `49098800117`, `49098800152`, `49098800147`, `49098800137`, `49098800146`) | Ubuntu 24.04 & Windows Server CI | `0` | All 6 PR jobs **pass** (including Linux `tmpfs` `ENOSPC`, PostgreSQL 16.16 live WSS, and Playwright PWA `standalone=True`) |

---

## 8. Honest Final Disposition

- **Accepted Baseline (`work`)**: Tasks **1–23** and **27** remain valid, verified offline-first/authoritative-server baselines, now backed by green independent multi-workflow CI and portable test runners.
- **Blocked Canonical Work (Strictly Isolated)**: Tasks **24** (`wip/task-24-local-complete`) and **29** (`wip/task-29-native-recovery`) remain **BLOCKED** and unmerged; dependent Tasks **25**, **26**, **28**, and **30** MUST NOT start until their prerequisites pass.
- **Owner Actions Required**: Detailed in [blockers.md](blockers.md), [next-actions.md](next-actions.md), and [branch-audit.md](branch-audit.md).
