# GitHub Actions CI Root-Cause & Remediation Report

## 1. Executive Summary

Prior to stabilization, **all 42 historical GitHub Actions workflow runs** on `Kuroo-tech/ChessRust` failed during source checkout (latest pre-remediation run: `49089969031`, `Task 1 foundation`, `failure` on `704ba99`).

The root cause was **not** a GitHub platform outage or a malformed workflow payload: this repository uses **SHA-256 Git object format** (`extensions.objectformat=sha256`, 64-character object IDs), whereas the original `.github/workflows/task1.yml` pinned `actions/checkout@v4.2.2`, which initializes repositories as SHA-1 and fails to fetch 64-character SHA-256 commit references (`exit 128: fatal: couldn't find remote ref ...`).

All 5 replacement workflows (`CI`, `Web & PWA`, `Server & PostgreSQL`, `Native CI Checks`, and `Security & Supply Chain`) are now **verified GREEN** on `work` pull request checks at commit `4e08727121950e74cca038aabaabddc3ebd51895541a2a081d43c6552878dac2` (PR `#4`).

---

## 2. Root-Cause Diagnosis & Local Reproduction (`F-01`)

### Observed Failure Mechanism
- Repository metadata and local `.git/config`: `extensions.objectformat = sha256`, 64-character commit hashes (for example `704ba993660c473a13f2635dc62f8157716a1a7f216a167b6dad42853f696b8c`).
- Legacy `.github/workflows/task1.yml` checked out source with `actions/checkout@v4.2.2`, which lacked native SHA-256 `git init --object-format=sha256` support on GitHub-hosted runners.

### Local Reproduction Proof
Tested in disposable temporary directories against the local bundle/repository:
1. Plain SHA-1 `git init` + `git fetch <remote> 704ba993...`: **exit 128** (`fatal: couldn't find remote ref` / object-format mismatch).
2. `git init --object-format=sha256` + `git fetch`: **exit 0** (clean fetch of exact 64-character OID).

---

## 3. Remediation Progression

1. **Commit `0b4842afc5a18026483cd7d318482ba5040ed41909f38c64d2865d48816e8aad` (Minimal CI Restoration)**:
   - Replaced `.github/workflows/task1.yml` with `.github/workflows/ci.yml` pinned to `actions/checkout@d23441a48e516b6c34aea4fa41551a30e30af803` (version 6) and `actions/cache@caa296126883cff596d87d8935842f9db880ef25` (version 5).
   - Added explicit verification that `git rev-parse --show-object-format` equals `sha256` and `git rev-parse HEAD` matches `${{ github.sha }}` on direct push events.
   - First GREEN CI run in repository history: `49095802721` (`success`, 3m10s).
2. **Commit `a61c59f` (Cross-Platform Runner Portability — `F-05`)**:
   - Made `scripts/task22-server.py`, `scripts/task23-server.py`, and `scripts/task27-browser.py` portable across Windows and Linux (`shutil.which("openssl")`, `.exe` and `-k` Unix socket flags gated on `os.name`, flexible `-dist` path resolution).
3. **Commit `a257fda6e675a179cdd253b9edbca2cbd3c94f5274cb0513be583047c58e447e` (Sustainable 5-Workflow Suite)**:
   - Split responsibilities across `ci.yml`, `web.yml`, `server.yml`, `native.yml`, and `security.yml` with least-privilege `permissions: contents: read`, explicit timeouts, branch-scoped concurrency, and isolated Linux `tmpfs` ENOSPC testing in `ci.yml`.
   - Revealed `F-05` Linux Chromium incompatibility in `scripts/task18-browser.py` (system `/usr/bin/chromium` 158 vs Playwright Chromium 160 in `web.yml` runs `49096772115` and `49096833629`).
4. **Commit `60335386b6672101b08fbdec0305e9223f5f6ba084f5b9fd9e5618095673b852` (`F-04` + `F-05`)**:
   - Fixed `scripts/task27-browser.py` `PWA.changeAppUserSettings` (`displayMode: "standalone"`) and updated `scripts/task18-browser.py` to default to Playwright Chromium unless `CHESSRUST_CHROMIUM` is explicitly set.
   - Revealed `F-13` (cached-Trunk `rustup` race) on `windows-latest` (`49098242004`: `lzma data error`) and `ubuntu-24.04` (`49098237462` job `151030171290`: `could not rename 'downloaded' file ... .partial`), plus a transient runner apt outage on `https://packages.microsoft.com/ubuntu/24.04/prod` (`403 Forbidden` during `playwright install --with-deps` on `49098242011`).
5. **Commit `4e08727121950e74cca038aabaabddc3ebd51895541a2a081d43c6552878dac2` (`F-13` Fix)**:
   - Added an explicit serialized `Verify pinned Rust toolchain` (`rustup show`) step immediately after checkout verification in `.github/workflows/native.yml`, `web.yml`, `server.yml`, and `security.yml` (matching `ci.yml`) so `rustup` installs `1.100.1` cleanly before Trunk launches parallel `cargo metadata` invocations.
   - Resolved `F-13` on both `ubuntu-24.04` and `windows-latest` (`49098800137` **success**) and achieved **all 6 PR checks GREEN** on `4e08727`.
6. **Isolated Branch `wip/task-29-native-recovery` (`48f886c4b6465c37f43b9077263c9739113e4254bc2025b2fe4722e9c163aac4`)**:
   - Exercised Task 29 Linux `chess-store` native (`process_kill::killed_before_and_after_commit` 2 passed), Task 29 frontend dist, `src-tauri` clippy & unit tests (`tests::only_bundled_routes` 1 passed), and release `chessrust-native` build (`49098318994`).
   - Uncovered verified Task 29 Linux packaging defect `F-14`: `tauri-bundler` panicked at `linuxdeploy.rs:121:6` (`couldn't find a square icon to use as AppImage icon`) because Task 29 `src-tauri/tauri.conf.json` sets `"targets": ["nsis", "appimage"]` without `"bundle.icon"`. `Xvfb` launch and `Android SDK` probe steps were skipped due to that failure.

---

## 4. Workflow Architecture Summary

| Workflow File | Triggers | Permissions & Concurrency | Verified Scope & Explicit Boundaries |
| --- | --- | --- | --- |
| `.github/workflows/ci.yml` | `push`, `pull_request`, `workflow_dispatch` | `contents: read`; per-ref cancel | SHA-256 checkout check, `rustup show`, `tools/check_spec.py`, `git diff --check`, `cargo fmt` (workspace + `src-tauri`), host `check`/`clippy`/`test --locked`, `chess-store --features native` + `process_kill`, isolated 6 MiB `tmpfs` `ENOSPC` `redb` test (`disk_full_preserves_generation_and_retry`), `wasm32-unknown-unknown` default & feature checks/clippy, `task9_wire` & `task10_policy` wire tests |
| `.github/workflows/web.yml` | `push`, `pull_request`, `workflow_dispatch` | `contents: read`; per-ref cancel | Production `trunk build --release --locked`, bundle Brotli budget audit (`task1-bundles.mjs`), static purity (`task1-purity.py`), offline browser suites (`task21-browser.py`, `milestone-browser.py arena` & `board`), `package-pwa.py`, and `task27-browser.py` + `installed` standalone PWA check |
| `.github/workflows/server.yml` | `push`, `pull_request`, `workflow_dispatch` | `contents: read`; per-ref cancel | Disposable PostgreSQL 16.16 instance (`initdb`, ephemeral port, zero prod credentials), release `chess-server`, full `scripts/task22-server.py` and `scripts/task23-server.py` live WSS/PostgreSQL integration suites |
| `.github/workflows/native.yml` | `push`, `pull_request`, `workflow_dispatch` | `contents: read`; per-ref cancel | `ubuntu-24.04` & `windows-latest` matrix: `trunk build --release --locked`, `src-tauri` `fmt`/`check`/`clippy`/`--lib` unit tests, Windows `chess-store --features native`. Explicitly logs that CI shell compilation/unit checks do **not** qualify interactive desktop or physical device runtime |
| `.github/workflows/security.yml` | `push`, `pull_request`, `workflow_dispatch`, weekly cron (`17 4 * * 1`) | `contents: read`; per-ref cancel | Pinned `cargo-audit 0.23.0` JSON audits on both `Cargo.lock` and `src-tauri/Cargo.lock`, `cargo tree` reachability enforcement ensuring server crates never enter client WASM and inactive advisories stay unreachable, plus secret & `unsafe` / `extern "C"` hygiene checks |

---

## 5. Observed GitHub Actions Run Ledger

| Run ID | Workflow | Branch | Event | Commit | Conclusion | Duration | Notes |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `49089969031` | Task 1 foundation | `work` | `push` | `704ba99` | `failure` | 34s | Last of 42 pre-remediation SHA-1/SHA-256 checkout failures |
| `49095802721` | CI | `work` | `push` | `0b4842a` | `success` | 3m13s | First green CI run (`actions/checkout` version 6 + `ci.yml`) |
| `49096833560` | CI | `work` | `pull_request` | `a257fda` | `success` | 3m14s | Includes Linux `tmpfs` `ENOSPC` `redb` recovery |
| `49096833580` | Server & PostgreSQL | `work` | `pull_request` | `a257fda` | `success` | 3m37s | Task 22 & 23 disposable PostgreSQL 16.16 suites |
| `49096833591` | Native CI Checks | `work` | `pull_request` | `a257fda` | `success` | 14m41s | Linux + Windows `src-tauri` compile & unit tests |
| `49096833533` | Security & Supply Chain | `work` | `pull_request` | `a257fda` | `success` | 2m50s | Both lockfiles + `cargo tree` reachability |
| `49096833629` | Web & PWA | `work` | `pull_request` | `a257fda` | `failure` | 12m08s | Exposed `task18-browser.py` `/usr/bin/chromium` 158 timeout (`F-05`) |
| `49098242004` | Native CI Checks | `work` | `pull_request` | `6033538` | `failure` | 59s | Exposed cached-Trunk `rustup` race on `windows-latest` (`F-13`) |
| `49098242011` | Web & PWA | `work` | `pull_request` | `6033538` | `failure` | 5m54s | Transient runner `apt-get` `403 Forbidden` on `packages.microsoft.com/ubuntu/24.04/prod` |
| `49098318953` | CI | `wip/task-29-native-recovery` | `push` | `48f886c` | `success` | 3m12s | Core/WASM/native storage green on isolated Task 29 recovery branch |
| `49098318908` | Security & Supply Chain | `wip/task-29-native-recovery` | `push` | `48f886c` | `success` | 2m39s | Audited Task 29 dependency graph cleanly |
| `49098318905` | Server & PostgreSQL | `wip/task-29-native-recovery` | `push` | `48f886c` | `success` | 3m48s | Server suite unaffected |
| `49098318915` | Web & PWA | `wip/task-29-native-recovery` | `push` | `48f886c` | `failure` | 5m18s | Same transient `packages.microsoft.com` `403 Forbidden` during Chromium apt deps |
| `49098318994` | Native CI Checks | `wip/task-29-native-recovery` | `push` | `48f886c` | `failure` | 16m07s | Passed `process_kill` (2), `src-tauri` unit test (1), release binary build; exposed AppImage square icon panic (`F-14`) |
| `49098800117` | CI | `work` | `pull_request` | `4e08727` | `success` | 1m50s | `Spec, Rust, Native Storage, WASM & Wire` (job 1m47s) |
| `49098800152` | Web & PWA | `work` | `pull_request` | `4e08727` | `success` | 13m27s | All browser + PWA installed (`standalone=True`) suites green (job 13m25s) |
| `49098800147` | Server & PostgreSQL | `work` | `pull_request` | `4e08727` | `success` | 2m57s | PostgreSQL 16.16 Task 22 & 23 (`132` WSS samples `p50=42.05ms`, `p95=43.20ms`) |
| `49098800137` | Native CI Checks | `work` | `pull_request` | `4e08727` | `success` | 6m04s | Both `ubuntu-24.04` (3m26s) and `windows-latest` (6m01s) passed |
| `49098800146` | Security & Supply Chain | `work` | `pull_request` | `4e08727` | `success` | 29s | Both lockfiles + reachability + hygiene green |

**Operational Note:** Because GitHub-hosted `ubuntu-24.04` runners occasionally experience upstream `403 Forbidden` responses from `packages.microsoft.com/ubuntu/24.04/prod` during `playwright install chromium --with-deps`, `web.yml` can optionally be hardened in a follow-up by caching or isolating the apt refresh, though `49098800152` passed end-to-end cleanly.
