# ChessRust Development Status

Concise status after repository consolidation, branch cleanup, `main`-only workflow setup, codebase/dependency simplification, and full local regression verification on `2026-12-14`.

## 1. Repository State Before & After

| Dimension | Before Consolidation (`2026-12-14`) | After Consolidation & Cleanup |
| --- | --- | --- |
| Local branches | 14 (`main`, `work`, `feature/principal-implementation`, `feature/ux-01-brand`..`feature/ux-10-qualification`, `task/29-native-qualification`) | 1 (`main` only) |
| Active branch & working tree | `feature/principal-implementation` (`9cdfe74`) with unstaged V01–V10 diff + 314 untracked files | `main`, clean working tree |
| Remote branches (`origin`) | `origin/main` (`74f1d9f`), `origin/work` (`74f1d9f`), `origin/feature/ux-10-qualification` (`9cdfe74`), `origin/task/29-native-qualification` (`4155461`) | Same 4 remote branches (`origin/main` push blocked by Ruleset `29410164`; remote secondary branches preserved until `origin/main` syncs and Ruleset `29410165` on `work` is retired) |
| Tags (`archive/*`) | `archive/task-24-local-complete`, `archive/task-29-native-recovery`, `archive/wip-task-19` | Preserved untouched |
| Open GitHub PRs | PR #12 (`feature/ux-10-qualification` -> `work`) | Remains open pending owner merge/closure |

## 2. Merged & Deleted Branches

- **Integrated into `main`**:
  - Fast-forwarded `main` (`74f1d9f`) -> `feature/ux-10-qualification` (`9cdfe74`), bringing in `feature/ux-01-brand` through `feature/ux-10-qualification`.
  - Merged `task/29-native-qualification` (`4155461`) via merge commit `bd16427` (Windows NSIS/WebView2 hardening, `local_repository` / `local_document` origin checks, cross-platform `redb` tests, CI workflows).
  - Integrated V01–V10 principal review working-tree fixes and 308 real untracked files (excluding generated `src-tauri/{gen,permissions}/`) via commit `6505711`.
  - Switched workflow docs, `AGENTS.md`, `CONTRIBUTING.md`, `README.md`, `.github/dependabot.yml`, `.github/PULL_REQUEST_TEMPLATE.md`, and all 6 `.github/workflows/*.yml` files to `main`-only development in commit `0540b07`.
- **Deleted local branches (13)**: `work`, `task/29-native-qualification`, `feature/principal-implementation`, `feature/ux-01-brand`, `feature/ux-02-theme`, `feature/ux-03-shell`, `feature/ux-04-board`, `feature/ux-05-arena`, `feature/ux-06-review`, `feature/ux-07-study`, `feature/ux-08-library`, `feature/ux-09-availability`, `feature/ux-10-qualification`.
- **Preserved remote refs**: `origin/work`, `origin/feature/ux-10-qualification`, `origin/task/29-native-qualification` (left intact on `origin` because `origin/main` could not yet be fast-forwarded past Ruleset `29410164`, and `origin/work` is additionally protected by Ruleset `29410165`), plus all 3 `archive/*` tags.

## 3. Preserved Product Capabilities & Fixes

All canonical rules, product features, security boundaries, and fixes remain intact:

- Standard and Chess960 rules, castling, en passant, promotions, clocks, claims, PGN/FEN, variation trees, FSRS-6 scheduling, unified client/server Elo domain, and 24 deterministic AI opponents.
- Principal implementation V01–V10 (draw claim handling, legacy row isolation, conflict comparison and recovery, temporary game mode, dual-transaction persistence, lease/revision safety, server deadlines, and production dependency graph checks).
- UX-01..UX-10 visual design, dark/light themes, responsive layouts (320px–1440px and 200% zoom), English (`en-US`) and Vietnamese (`vi-VN`), Study, Opening Explorer, Review, Trainer, Library backup/restore, offline PWA install/rollback safety, PG16 authoritative server (`chess-server`), and Tauri v2 Windows shell (`src-tauri`).

## 4. Codebase, Dependency & Hygiene Simplifications

1. **`crates/chess-core` (`be2d935`)**: Consolidated FEN/notation/tree helpers and trimmed redundant conversions and allocations in `adjudication.rs`, `corpus.rs`, `game.rs`, `pgn/`, `position.rs`, `record.rs`, `review_data.rs`, `search_position.rs`, `trainer/`, `tree.rs`, `universe.rs`, and `worker.rs`.
2. **`crates/chess-bot` (`2e941b6`)**: Embedded `review_data::Checkpoint` directly in `review::Checkpoint`, added `into_portable()` and `portable_coverage()` to remove quadratic resume/step clones, and simplified `review/puzzle.rs`, `bin/compat-worker.rs`, `universe.rs`, `matchmaking.rs`, and `policy.rs`.
3. **`crates/chess-store` (`f053fd6`)**: Removed dead `web::probe()`, unified `web.rs` IPC/IndexedDB access under `Transport`, replaced String allocations in `records.rs` with `Cow<'_, str>`, used `SAFE_INTEGER` consistently, reused `record.kind()`/`record.key()`, passed owned `BTreeMap` maps into `activate()`, avoided redundant JSON canonicalization in `backup.rs`, and nested `opening.rs` position maps to drop tuple key clones.
4. **`crates/chess-server` (`f5d8b41`)**: Removed unconstructed wire items (`Suspended`, `State::Suspended`, `State::Reconnecting`, `DeclineReason::Declined`, `DeclineReason::Expired`), dropped unused wire `Deserialize` derives, switched `Fault` strings to `&'static str`, replaced per-connection `Limiter` maps in `protocol.rs` with stack-only `auth::Window`, stacked UUID formatting in `game_id()`, passed `Command` by value to `Active::input()`, switched `lock_accounts()` to typed `sqlx::query_as`, and deduplicated `random`, `new_id`, `new_secret_with_hash`, `Session::account_id`, `ErrorBody`, and `Service::call`.
5. **`crates/chess-ui` (`1de1277`)**: Split monolithic `opponents.rs` (1,876 LOC) into `opponents/{mod,session,persistence,game_view,roster}.rs`, memoized `Frame` (`board.rs` & `opponents/game_view.rs`) and `Material` (`opponents/game_view.rs`), cached `display_language()` (`OnceLock`) and bot avatar SVG data URLs (`thread_local!`), switched `local_review.rs` accuracy display to `portable_coverage()` with explicit bounds validation, removed redundant `Position` cloning in `study.rs`, extracted `ink_label()` (`board.rs`), reused `local_game::game_id()` and `chess_core` `From<Color>`/`From<Side>`, and normalized `#[cfg]` attributes in `main.rs`.
6. **CSS (`assets/opponents.css`, `4de5164`)**: Merged 14 duplicate or overridden selector rules while keeping cascade order, custom properties, branding mask, dark theme, motion rules, and responsive breakpoints unchanged.
7. **Dependencies & Build (`9edddd1`)**: Hoisted shared workspace dependencies (`chess-bot`, `base64`, `ed25519-dalek`, `js-sys`, `serde`, `serde_json`, `sha2`, `time`) to root `Cargo.toml`, removed unused `sha2` from `chess-bot` (only diff in `Cargo.lock`; zero version bumps; zero diff in `src-tauri/Cargo.lock`), removed unused `web-sys` features (`EventTarget` in `chess-store`, `BlobPropertyBag` in `chess-ui`), gated `chess-bot` behind `web` in `chess-ui`, and aligned `src-tauri/Cargo.toml` `[profile.release]` (`lto = "thin"`, `strip = "debuginfo"`).
8. **Hygiene & CI (`89102c8`)**: Deleted unreferenced `src-tauri/icons/icon.png`, updated `CHANGELOG.md`, `README.md`, [purity-exceptions.md](purity-exceptions.md), `docs/task-1-reproduction.md`, and `docs/offline-preview.md`, and wired `scripts/principal-browser.py` into `.github/workflows/web.yml`.

### Architecture Retained Without Unnecessary Rewrite

- 6 workspace crates (`chess-core`, `chess-bot`, `chess-store`, `chess-connect`, `chess-ui`, `chess-server`), thin `src-tauri` v2 shell, [pwa/sw.js](../pwa/sw.js), `rexie` `legacy_practice` IndexedDB migration path, Task 1 probe/feature flags kept for existing CI/scripts (`pgn-spike`, `task1-worker`, `postgres-spike`), and platform targets (Web/PWA, Windows, Linux, Android; no Apple support).

## 5. Before vs. After Measurements

Baseline measured on `0540b07` (`main`-only baseline before code simplification); final measured on `89102c8`.

| Metric | Baseline (`0540b07`) | Final (`89102c8`) | Delta |
| --- | ---: | ---: | ---: |
| Warm `cargo test --workspace --locked` | `9.38 s` | `8.70 s` | `-0.68 s` |
| Incremental `trunk build --release` | `1.83 s` | `1.41 s` | `-0.42 s` |
| `chess-bot` WASM `cargo tree` (`normal,build`) | `49` | `48` | `-1` |
| `chess-ui` WASM (raw / gzip / brotli B) | `3,823,203` / `1,104,278` / `802,063` | `3,814,821` / `1,098,115` / `797,284` | `-8,382` / `-6,163` / `-4,779` B |
| `compat-worker` WASM (raw / gzip / brotli B) | `6,475,013` / `625,332` / `270,705` | `6,468,327` / `622,799` / `268,551` | `-6,686` / `-2,533` / `-2,154` B |
| Total WASM (raw / gzip / brotli B) | `10,298,216` / `1,729,610` / `1,072,768` | `10,283,148` / `1,720,914` / `1,065,835` | `-15,068` / `-8,696` / `-6,933` B |
| `assets/opponents.css` raw bytes | `28,217` | `27,511` | `-706` B |
| Dist install total (raw / brotli B) | `10,413,107` / `1,093,033` | `10,397,330` / `1,086,022` | `-15,777` / `-7,011` B |
| PWA site install total (raw / brotli B) | `10,441,800` / `1,114,451` | `10,426,023` / `1,107,422` | `-15,777` / `-7,029` B |
| `chess-server.exe` release binary | `11,902,976` B | `11,900,928` B | `-2,048` B |
| `chessrust-native.exe` release binary | `27,157,504` B | `27,105,792` B | `-51,712` B |
| PG16 132 WSS cmd-to-ACK p50 / p95 / p99 | `2.68` / `3.11` / `3.82 ms` | `2.56` / `3.03` / `3.53 ms` | `-0.12` / `-0.08` / `-0.29 ms` |
| PWA cold offline restart (`task27-browser.py`) | `211.89 ms` | `210.67 ms` | `-1.22 ms` |
| CDP DOM nodes / JS heap (`task27-browser.py`) | `1,895` / `3,593,472` B | `1,895` / `3,608,608` B | `0` / `+15,136` B |

## 6. Final Regression Verification (`89102c8`)

| Check | Outcome | Notes |
| --- | --- | --- |
| `tools/check_spec.py` | PASS | 7 schemas, 30 tasks, 120 acceptance IDs, 1634 Markdown links, 189 fixtures |
| `git diff --check`, `cargo fmt --check` (root + `src-tauri`) | PASS | Exit 0 |
| `cargo check --workspace --all-targets --locked` | PASS | Exit 0 |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | PASS | Exit 0 |
| `cargo test --workspace --locked` | PASS | 0 failures (`8.70 s` warm); `chess-server::match_service::deadlines::simultaneous_deadlines` ignored by default (requires PG16 harness) |
| `cargo test -p chess-store --features native --locked` | PASS | 12 passed, 0 failed; `disk_full_preserves_generation_and_retry` ignored on Windows (requires Linux `tmpfs` mount) |
| `wasm32` check & clippy (`core`, `bot --features web-worker,pgn-spike`, `store --features web`, `connect`, `ui --features web`) | PASS | Exit 0, zero warnings |
| `scripts/task9-wire.py` & `scripts/task10-wire.py` | PASS | 39 pos / 81 neg / 17 native search fixtures (`task9`), 47 pos / 28 neg / 4 semantic neg (`task10`) |
| `scripts/task1-purity.py --dist target/final-dist` | PASS | 127 owned Rust probes verified; zero unauthorized scripts or network calls |
| `scripts/task27-browser.py` (`target/final/site` & `installed`) | PASS | Isolation, offline restart, Review resume, standalone `installed=True` |
| `scripts/principal-browser.py` (`V01`–`V10`) | PASS | All 20 browser assertions passed |
| `scripts/milestone-browser.py` (`arena`, `board`) & `scripts/task21-browser.py` | PASS | Zero unauthorized network requests |
| `scripts/ux-review.py`, `ux-preferences.py`, `ux-motion.py`, `ux-layout.py` | PASS | 0 frame intervals > 25 ms (`ux-motion.py`), light/dark contrast & 320–1440px + 200% zoom (`ux-layout.py`) |
| PG16 `scripts/task22-server.py` & `scripts/task23-server.py` | PASS | PostgreSQL 16.16 auth, persistence/backup/rollback, Chess960/Standard Elo, WSS deadlines |
| `src-tauri` check, clippy `-D warnings`, unit test, release build | PASS | `tests::only_bundled_routes` passed; `chessrust-native.exe` built |
| `scripts/test_production_graph.py` & `scripts/production_graph.py` | PASS | 3/3 unit tests; union 484 packages |
| Offline `cargo-audit` (`Cargo.lock`, `src-tauri/Cargo.lock`) | Existing upstream findings only (exit 1) | Root: `RUSTSEC-2026-0620` (`curve25519-dalek` 4.1.3), `RUSTSEC-2026-0459` (`libsqlite3-sys` 0.30.1, inactive feature), `RUSTSEC-2023-0071` (`rsa` 0.9.10, inactive feature), unmaintained `paste`; Tauri: `RUSTSEC-2026-0620`, unmaintained `chrono`; zero new advisories |
| `scripts/brand.py --check` / `scripts/ux-icons.py` | Skipped locally | Optional `resvg_py` and `Pillow` packages are absent from the local Python venv |

## 7. Remaining Blockers & Deferred Items

1. **GitHub Rulesets (`29410164`, `29410165`)**:
   - Ruleset `29410164` ("Protect main") blocks direct pushes (`GH013: Changes must be made through a pull request` with 6 required checks, `current_user_can_bypass: "never"`).
   - Ruleset `29410165` ("Protect work") prevents deleting `origin/work`.
   - Owner action needed: temporarily allow direct push (or accept a fast-forward/consolidation PR) for `main`, push/sync `origin/main`, retire `origin/work`, `origin/feature/ux-10-qualification`, `origin/task/29-native-qualification`, close PR #12, and keep `main` as the single branch.
2. **Non-Windows Runtime Qualification**: Linux desktop interactive WebKitGTK/AppImage runtime (`disk_full_preserves_generation_and_retry` `tmpfs` ENOSPC) and physical Android `aarch64` APK/hardware runtime cannot be executed from a Windows host and remain deferred to CI / physical device qualification.
3. **Unstarted / Blocked Online Tasks (24, 25, 26, 28, 30)**: Staging deployment, consented human calibration pilot (0 observations), correspondence/online UI, full release qualification, and upstream dependency upgrades (`curve25519-dalek`, SQLx/Tauri downstream graph) remain in the next phase.

## 8. External Recovery Snapshot & Restore Procedure

- **Location**: `C:\Projects\chessrust-recovery-2026-12-14\` (verified in an isolated temporary clone before any modification)
- **Checksums (`SHA256SUMS.txt`)**:
  - `chessrust-all-refs.bundle` (`36,144,969` B): `9b5aaba115c740f2fd52428cf7ce7801cb4f7609a1bb7f1473d75900db17d7a7`
  - `working-tree-unstaged.patch` (`66,244` B): `a5800d80f09822419f9891df0a3f67662127a05f4cdbfb2a734d709bd6f4e152`
  - `working-tree-staged.patch` (`0` B): `e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855`
  - `untracked-files.zip` (`5,272,539` B, 314 files): `36e5414011c535aad6d5a76125ddc22553b65811bbd8339c8833fa8b0b67fd31`
- **Restore**:

```powershell
git clone C:\Projects\chessrust-recovery-2026-12-14\chessrust-all-refs.bundle C:\Projects\ChessRust-restored
cd C:\Projects\ChessRust-restored
git switch -c feature/principal-implementation origin/feature/principal-implementation
git apply C:\Projects\chessrust-recovery-2026-12-14\working-tree-unstaged.patch
C:\Projects\chessrust-venv\Scripts\python.exe -c "import zipfile; zipfile.ZipFile(r'C:\Projects\chessrust-recovery-2026-12-14\untracked-files.zip').extractall('.')"
```

## 9. Handoff for Next Phase

The workspace is consolidated on local `main`, simplified across all six workspace crates, CSS, manifests, and CI workflows, and regression-tested across Rust host, `wasm32`, headless Chromium/PWA, PostgreSQL 16, and Windows Tauri targets. The next phase should:

1. Sync `origin/main` with local `main` and remove the three legacy remote secondary branches under owner authorization.
2. Complete V01–V10 follow-ups, staging calibration/Task 24, Linux/Android runtime qualification, upstream `curve25519-dalek` / dependency remediation, and Task 30 release qualification.
