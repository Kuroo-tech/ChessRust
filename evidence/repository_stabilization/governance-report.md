# GitHub Consolidation, Branch Cleanup & Permanent Repository Governance Report

- **Repository:** `Kuroo-tech/ChessRust` (Git object format `sha256`, `default_branch: main`)
- **Governance Date:** `2026-12-13`
- **Canonical Spec SHA-256 (`tools/check_spec.py`):** `4bc504a4639d0a391940bd240197727458434c6a3ee7e9a179d63f981c17c9cf` (unchanged)

---

## 1. Initial vs Consolidated Branch, Tag & Worktree Inventory

### Initial State (Phase A Discovery)

| Ref / Worktree | Initial SHA | Role / Status at Start |
| --- | --- | --- |
| `main` / `origin/main` | `f02d2897614da7ae7c5bdddcde8ff459ec298d993606b2455abf1d2a1baa72dd` | Tasks 1–21 baseline (lagged behind `work` by Tasks 22, 23, 27 + stabilization) |
| `work` / `origin/work` | `5ec939a7eadce9052a07a6840502b6e89f85c1aaaf5976641bb4d04cd80013d3` | Tasks 1–23, 27 + stabilization commits; PR `#4` open into `main` |
| `origin/wip/task-19` | `db51d8019b613704951482f802694db1d68946a3c07b561371f09f5dada1428c` | Superseded mid-Task-19 checkpoint; stale conflicting PR `#2` open |
| `wip/task-24-local-complete` | `6a76a4b718577a55f661d4eae46e031bdc36205e331366a70930788f9f0de080` | Blocked Task 24 local implementation (`24-C` human pilot not run) |
| `wip/task-29-native-recovery` | `48f886c4b6465c37f43b9077263c9739113e4254bc2025b2fe4722e9c163aac4` | Isolated Task 29 native recovery branch |
| Detached Task 29 worktree (`C:/Users/doann/.codex/worktrees/task29/ChessRust`) | `704ba993` + 19 tracked edits + `evidence/task_29/` | Dirty detached worktree for blocked Task 29 |

### Consolidated Repository State (`origin` Verified via `git ls-remote` & `git worktree list`)

- **Permanent Branches (2 only on `origin` and locally):**
  - `main` / `origin/main`: synchronized with `work` (consolidated via history-preserving PR `#4` merge commit `2f6c6a384b3d64d373789adb21438e69feaff2f4abf50a6fe3c4f47b50a7c34c`, plus governance evidence PR).
  - `work` / `origin/work`: fast-forwarded cleanly to match `main`.
- **Immutable Archival Tags (`archive/*`, 3 annotated tags, exempt from CI triggers):**
  - `archive/wip-task-19` (`b8146c7a8fe3e45aa82cb133de3da963b770917c3d08925da828509e48eeaf72`, parent `db51d80...`)
  - `archive/task-24-local-complete` (`fa7a8ce9356d4bb5bde527c95f563dbab584426c8d9ac7238ec8c4d122ef2e20`, parent `6a76a4b...`)
  - `archive/task-29-native-recovery` (`9478bff7f1dbe8b397a61fe136cfce46fdfbcb2dae99c5b04d9b2a934f7878f8`, parent `48f886c...`, includes untracked `evidence/task_29/`)
- **Worktrees (1 only):** `C:/Projects/ChessRust` on `work`.
- **Deleted Obsolete Branches & Closed PRs:**
  - Deleted remotely (`git push origin --delete`): `wip/task-19`, `wip/task-24-local-complete`, `wip/task-29-native-recovery`.
  - Deleted locally (`git branch -D`): `wip/task-24-local-complete`, `wip/task-29-native-recovery`.
  - Removed detached worktree: `C:/Users/doann/.codex/worktrees/task29/ChessRust`.
  - Closed PR `#2` (`wip/task-19` -> `main`, conflicting & superseded).
  - Initial Dependabot PRs `#5`, `#6`, `#7`, `#8`, `#9` (spawned automatically when `.github/dependabot.yml` landed on `main`) were closed with `--delete-branch` and deferred to the Monday Dependabot schedule so `origin` strictly retains only `main` and `work`.

---

## 2. Recovery Snapshot & Verification Results (`target/recovery/consolidation-2026-12-13/`)

| Artifact | Bytes | SHA-256 | Restoration & Integrity Verification |
| --- | ---: | --- | --- |
| `chessrust-all-refs-2026-12-13.bundle` | 4,626,105 | `073044361550fa9e2bc3003517c957e14bc5c4885b71c762097c4d7160adb755` | `git bundle verify` exit `0` (19 SHA-256 refs); disposable clone confirmed reachability of `f02d289`, `1c49f6c`, `db51d80`, `6a76a4b`, `48f886c`, and all `archive/*` tags |
| `task19-db51d80.patch` | 143,202 | `791698c671cf1d2eb8baae9b86dfa62a7388797c1df982164d0e7cc172af3263` | `git apply --check` passed on `1c08223` |
| `task24-6a76a4b.patch` | 415,808 | `2f3e0f3ca000e7b871b58230bb4c5aa9344f057c60cb89667f71e5bed8401675` | `git apply --check` passed on `85dcb44` |
| `task29-worktree-tracked.patch` | 37,252 | `1ad5e6967a7d7884ebd633f89396536dea40ee19fb340a9506f7d61f42367b9a` | `git apply --check` passed on `704ba99` |
| `task29-recovery-branch-48f886c.patch` | 45,273 | `af02dca3bdf2745845bce0582e26ce9a88128a8438a678f43c594b1146c4eea2` | `git apply --check` passed on `6033538` |
| `task29-worktree-full.zip` | 220,715 | `9384b8cf5f05c0eed7acfcf134fd08c20213dc1276d3c2b16e26a33193e8079c` | 90 files (tracked edits + `evidence/task_29/`); `zipfile.testzip() is None`; zero secrets/targets |
| `original-task29-blocked.zip` | 16,519,043 | `1f5d70017bd334b6f381c886f5d7342abfb2ec7f9732f914c0788d6962a66d39` | 88 entries; `zipfile.testzip() is None` |

Pushing `archive/wip-task-19`, `archive/task-24-local-complete`, and `archive/task-29-native-recovery` to `origin` triggered **zero** GitHub Actions workflow runs (`[skip ci]` wrapper commits without `.github/workflows/`, while each `tag^` preserves the exact original implementation commit verbatim).

---

## 3. CI Failure Diagnoses, Remediation & Green Verification Runs

### C.1 Cross-Tab Recovery (`49100228672` on `5ec939a`)
- **Diagnosis:** In `crates/chess-ui/src/opponents.rs`, `ev::pagehide` checkpointed state without dropping `arena.lease` on genuine unload, leaving Web Lock release dependent on renderer teardown/GC timing; `scripts/task18-browser.py:403` then clicked `[data-recover-id]` immediately after `first.close()`, losing the race against Chromium's async LockManager cleanup.
- **Fix (`33fb49a`):** Released `arena.lease.set_value(None)` inside `ev::pagehide` when `!persisted` (`js_sys::Reflect::get(event.as_ref(), &"persisted".into())`), and added a deterministic `navigator.locks.query()` wait after `first.close()` in `scripts/task18-browser.py` (while keeping lines 399–401 verifying active exclusion `"This game is open in another window"` while `first` is open).
- **Verification:** Passed **3/3 consecutive** local `scripts/milestone-browser.py arena` runs and Ubuntu CI (`49102591069`, `49102596338`, `49103236919`).

### C.2 Worker Recreation Performance (`49100232209` on `5ec939a`)
- **Diagnosis:** Controlled local A/B runs (`task-628` vs `task-640`) proved `pwa/sw.js` ran `verified(response, file)` (`response.clone().arrayBuffer()` + SubtleCrypto `SHA-256` over the 6.47 MB `compat-worker.wasm` plus JS/UI blobs) on **every** cache fetch rather than once per SW instance after install-time verification. Across 30 consecutive worker recreations in `task27-browser.py metrics()`, that caused ~194 MB of redundant hashing and ~388 MB heap churn (`recreate p95 = 506.17 ms` vs `500 ms` budget on 2-vCPU CI).
- **Fix (`33fb49a`):** Preserved full SHA-256 verification during `stage()` install AND added per-SW-instance verified cache lookup (`const checked = new Set(); let opened;`) so each cached path is SHA-256 verified at least once on cold worker startup without network fallback and fails closed (`Response.error()`) if missing. Kept every performance budget (`paint <= 100 ms`, `ack <= 150 ms`, `recreate <= 500 ms`) unchanged.
- **Verification:**
  - Local repeated runs (`target/consolidation/pwa_run_1.log`, `pwa_run_2.log`): Run 1 `recreate p50 = 67.55 ms, p95 = 130.07 ms`; Run 2 `recreate p50 = 65.95 ms, p95 = 131.31 ms`; `installed`: `347.10 ms, standalone=True`; combined WASM `1,106,373 B` Brotli (`<= 2 MiB`).
  - Ubuntu CI (`1c49f6c`): push `49102591069` `recreate p50 = 145.04 ms, p95 = 206.05 ms`; PR `49102596338` `recreate p50 = 144.41 ms, p95 = 230.12 ms`.
  - Main post-merge CI (`2f6c6a3`, `49103236919`): `recreate p50 = 144.79 ms, p95 = 211.11 ms`, `standalone media query True` (`313.31 ms`).

### Additional Observed Push Event Flake (`49102590903` on `1c49f6c`)
- **Diagnosis:** Push-event `Server & PostgreSQL` run `49102590903` timed out (`TimeoutError: timed out while waiting for handshake response`) at `scripts/task23-server.py:249` (`open_timeout=6` on 2-vCPU runner), while identical commit PR run `49102596294` passed (`3m06s`), local Windows PostgreSQL 16.16 passed, and post-merge `main` run `49103236893` passed (`132` WSS samples `p50=3.32 ms, p95=43.17 ms, p99=43.20 ms`).

### PR `#4` (`1c49f6c` -> `main` Merge `2f6c6a3`) Verified Green Run IDs

| Workflow | Job / Context | Candidate PR `#4` (`1c49f6c`) | Post-Merge `main` (`2f6c6a3`) |
| --- | --- | --- | --- |
| `CI` | `Spec, Rust, Native Storage, WASM & Wire` | `49102596283` (`pass`, 2m17s) | `49103236897` (`pass`, 208s) |
| `Web & PWA` | `Production Trunk, Bundles, Browser & PWA` | `49102596338` (`pass`, 5m09s) | `49103236919` (`pass`, 747s) |
| `Server & PostgreSQL` | `Disposable PostgreSQL 16 & Authoritative Server` | `49102596294` (`pass`, 3m06s) | `49103236893` (`pass`, 210s) |
| `Native CI Checks` | `Tauri Shell Compile & Unit Checks (ubuntu-24.04) — CI Only` | `49102596295` (`pass`, 3m09s) | `49103236907` (`pass`) |
| `Native CI Checks` | `Tauri Shell Compile & Unit Checks (windows-latest) — CI Only` | `49102596295` (`pass`, 5m43s) | `49103236907` (`pass`) |
| `Security & Supply Chain` | `RustSec Audit, Reachability, Licenses & Hygiene` | `49102596297` (`pass`, 22s) | `49103236922` (`pass`, 164s) |

*Note on `scripts/milestone-audit.py` vs `git diff` spec checks:* Verbatim canonical specification (`git diff --exit-code f8ebf58 -- AGENTS.md docs.md CONTRACTS SCHEMAS TASKS`) and historical evidence (`git diff --exit-code 704ba99 -- evidence/task_*`) exited `0`. Legacy `scripts/milestone-audit.py` exits non-zero only at line 93 because Task 1's `scope_paths` references `.github/workflows/task1.yml`, intentionally replaced by `.github/workflows/ci.yml` to fix SHA-256 checkout.

---

## 4. Verified GitHub Repository Settings & Active Rulesets

- **Repository Settings (`GET repos/Kuroo-tech/ChessRust`):** `default_branch: "main"`, `allow_merge_commit: true`, `allow_squash_merge: false`, `allow_rebase_merge: false`, `delete_branch_on_merge: false`, `allow_update_branch: true`, `allow_auto_merge: false`, `actions default_workflow_permissions: "read"`, `sha_pinning_required: false`.
- **Ruleset `Protect main` (ID `29410164`, target `branch`, `enforcement: active`):**
  - Target: `refs/heads/main`, `bypass_actors: []`.
  - Rules: `deletion`, `non_fast_forward`, `pull_request` (`required_approving_review_count: 0`, `required_review_thread_resolution: true`), `required_status_checks` (`strict_required_status_checks_policy: true`, all 6 verified contexts above).
- **Ruleset `Protect work` (ID `29410165`, target `branch`, `enforcement: active`):**
  - Target: `refs/heads/work`; rules: `deletion`, `non_fast_forward`.
- **Ruleset `Protect archive tags` (ID `29410167`, target `tag`, `enforcement: active`):**
  - Target: `refs/tags/archive/*`; rules: `deletion`, `non_fast_forward`, `update`.

---

## 5. Remaining Blockers & Continuation Plan (Tasks 24, 25, 26, 28, 29, 30)

All blocked tasks retain `blocked` status and remain excluded from `main`/`work`. See [blockers.md](blockers.md), [next-actions.md](next-actions.md), and [docs/workflow.md](../../docs/workflow.md) for full runbooks.

1. **Task 24 (Ranked AI & Matchmaking — Blocked on `24-C` Staging/Human Pilot):**
   - Restore cleanly: `git fetch origin --tags && git switch -c task/24-calibration-pilot archive/task-24-local-complete^ && git merge main` (or `git apply target/recovery/consolidation-2026-12-13/task24-6a76a4b.patch` onto `85dcb44`).
   - Resolve blocker `B-05`: Deploy authorized isolated staging with privacy/consent/retention controls, execute owner-approved calibration pilot, qualify initial anchors, and keep uncalibrated configurations in `practice_only`.
2. **Task 29 (Native Windows, Linux, Android — Blocked on `29-A..D` Target Verification):**
   - Restore cleanly: `git fetch origin --tags && git switch -c task/29-native-qualification archive/task-29-native-recovery^ && git checkout archive/task-29-native-recovery -- evidence/task_29` (plus `task29-worktree-tracked.patch` / `task29-worktree-full.zip` if starting from `704ba99`).
   - Resolve defects/blockers: fix `F-14` (`bundle.icon` + square icon >= `128x128` for Linux AppImage), run elevated Windows VHDX `ENOSPC` + disconnected cold boot (`B-03`, `B-04`), interactive Linux WebKitGTK AppImage desktop matrix (`B-02`), and Android SDK/NDK arm64 APK + physical Android 10+ device qualification (`B-01`).
3. **Tasks 25, 26, 28, 30 (Blocked on Upstream Dependencies):**
   - Execute **Task 25** (correspondence & signed exchange) and **Task 26** (integrated online UI + `UpdateReadiness.online_match` wiring in `crates/chess-ui/src/update.rs`) only after Task 24 passes.
   - Execute **Task 28** (integrated security, fair-play, `Redb` `spawn_blocking` hardening, online-match PWA deferral, and 60-minute mobile/desktop soak) only after Tasks 1–27 and 29 pass.
   - ChessRust has adopted [GPL-3.0-or-later](../../LICENSE) and the [DCO 1.1 sign-off policy](../../CONTRIBUTING.md). Execute **Task 30** (final release matrix) only after Tasks 1–29 pass and the owner confirms credentials and authorizes deployment (`B-06`).
