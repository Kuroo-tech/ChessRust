# ChessRust Development Status

For current installation scope see the [v0.0.2 testing guide](testing-release.md) and [published downloads](https://github.com/Kuroo-tech/ChessRust/releases). PT-07 and PT-08 passed local browser qualification. Interactive Linux and physical Android remain open.

## Historical record

**Offline preview · 2026-12-14.** See [current verification and owner testing](#9-current-verification-and-owner-testing). Sections 1–8 retain the earlier consolidation record through `9ae234e`.

## 1. Repository State Before & After

| Dimension | Before Consolidation (`2026-12-14`) | After Consolidation & Cleanup |
| --- | --- | --- |
| Local branches | 14 (`main`, `work`, `feature/principal-implementation`, `feature/ux-01-brand`..`feature/ux-10-qualification`, `task/29-native-qualification`) | 1 (`main` only) |
| Active branch & working tree | `feature/principal-implementation` (`9cdfe74`) with unstaged V01–V10 diff + 314 untracked files | `main`, clean working tree |
| Remote branches (`origin`) | `origin/main` (`74f1d9f`), `origin/work` (`74f1d9f`), `origin/feature/ux-10-qualification` (`9cdfe74`), `origin/task/29-native-qualification` (`4155461`) | `origin/main` only (`origin/main == local main`; Ruleset `29410164` retains `deletion` + `non_fast_forward` only) |
| Tags (`archive/*`) | `archive/task-24-local-complete`, `archive/task-29-native-recovery`, `archive/wip-task-19` | Preserved untouched (Ruleset `29410167` active) |
| Open GitHub PRs | PR #12 (`feature/ux-10-qualification` -> `work`) | Closed (`#12` state: `CLOSED`; all commits integrated onto `main`) |

## 2. Merged & Deleted Branches

- **Integrated into `main`**:
  - Fast-forwarded `main` (`74f1d9f`) -> `feature/ux-10-qualification` (`9cdfe74`), bringing in `feature/ux-01-brand` through `feature/ux-10-qualification`.
  - Merged `task/29-native-qualification` (`4155461`) via merge commit `bd16427` (Windows NSIS/WebView2 hardening, `local_repository` / `local_document` origin checks, cross-platform `redb` tests, CI workflows).
  - Integrated V01–V10 principal review working-tree fixes and 308 real untracked files (excluding the 6 auto-generated `src-tauri/{gen,permissions}/` files, still preserved in the recovery zip) via commit `6505711`.
  - Switched workflow docs, `AGENTS.md`, `CONTRIBUTING.md`, `docs/workflow.md`, `README.md`, `.github/dependabot.yml`, `.github/PULL_REQUEST_TEMPLATE.md`, and all 6 `.github/workflows/*.yml` files to permanent `main`-only personal open-source workflow (`0540b07`, `5fbc1d3`).
- **Deleted local branches (13)**: `work`, `task/29-native-qualification`, `feature/principal-implementation`, `feature/ux-01-brand`, `feature/ux-02-theme`, `feature/ux-03-shell`, `feature/ux-04-board`, `feature/ux-05-arena`, `feature/ux-06-review`, `feature/ux-07-study`, `feature/ux-08-library`, `feature/ux-09-availability`, `feature/ux-10-qualification`.
- **Deleted remote secondary branches (3)**: Removed `work`, `feature/ux-10-qualification`, and `task/29-native-qualification` on `origin` after verifying every tip was an ancestor of `main` and deleting obsolete Ruleset `29410165`. Only `origin/main` (`main` default branch) and the 3 `archive/*` tags remain.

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

- 6 workspace crates (`chess-core`, `chess-bot`, `chess-store`, `chess-connect`, `chess-ui`, `chess-server`), thin `src-tauri` v2 shell, [pwa/sw.js](../pwa/sw.js), `legacy_practice` IndexedDB migration path (originally `rexie` at `89102c8`, later migrated to direct `web_sys::IdbDatabase` in `70f6bd1`), Task 1 probe/feature flags kept for existing CI/scripts (`pgn-spike`, `task1-worker`, `postgres-spike`), and platform targets (Web/PWA, Windows, Linux, Android; no Apple support).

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
| GitHub Actions CI (`5fbc1d3`) | PASS (all 5 workflows) | `CI` (`49222803985`, incl. Linux `tmpfs` ENOSPC `redb` test), `Web & PWA` (`49222804116`), `Server & PostgreSQL` (`49222804019`), `Native CI Checks` (`49222804059`, Windows & Ubuntu), `Security & Supply Chain` (`49222804070`) |

## 7. Remaining Blockers & Deferred Items

1. **Non-Windows Runtime Qualification**: Interactive Linux desktop WebKitGTK/AppImage UI qualification and physical Android `aarch64` APK/device runtime qualification cannot run on a Windows host (Linux `tmpfs` `redb` and Linux/Windows `src-tauri` CI compilation checks passed in GitHub Actions).
2. **Unstarted / Blocked Online Tasks (24, 25, 26, 28, 30)**: Staging deployment, consented human calibration pilot (0 observations), correspondence/online UI, upstream dependency upgrades (`curve25519-dalek` / SQLx / Tauri downstream graph), and full Task 30 release qualification remain in the next phase.

## 8. External Recovery Snapshot & Restore Procedure

- **Location**: `C:\Projects\chessrust-recovery-2026-12-14\` (verified in an isolated temporary clone before any modification; includes `github-rulesets-backup-2026-12-14.json` SHA-256 `bcf1b72a58fa2b2a84c673459c5e756c5125fd6f2b7a40e9343952b3168af232`)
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

## 9. Current verification and owner testing

**Source** [`70f6bd1`](https://github.com/Kuroo-tech/ChessRust/commit/70f6bd13bec7c0e873ae6e7e61f44e3f3da8f5c470660e9a743d481adb39d2d9) pushed to `origin/main` completes the offline **Product Experience Rebuild (`PT-01`–`PT-06B`)**, replacing the earlier preview baseline (`54254dc`). Prior sections 1–8 preserve the `2026-12-14` repository consolidation record, and `evidence/product-transformation/{before,after,...}` retains earlier transformation artifacts while rebuild evidence lives under [evidence/product-transformation/rebuild](../evidence/product-transformation/rebuild/report.md) (index at [docs/product-transformation](product-transformation/README.md)). Only `main` exists on local and `origin`. New commits carry owner-authorized DCO sign-offs; no release tags, signing keys, or public deployments were created.

All five push workflows passed on `70f6bd1`: [CI](https://github.com/Kuroo-tech/ChessRust/actions/runs/49611231799) (`success`), [Web & PWA](https://github.com/Kuroo-tech/ChessRust/actions/runs/49611231727) (`success`), [Server & PostgreSQL](https://github.com/Kuroo-tech/ChessRust/actions/runs/49611231877) (`success`), [Native CI Checks](https://github.com/Kuroo-tech/ChessRust/actions/runs/49611231740) (`success`, Windows & Ubuntu `src-tauri` + Windows `chess-store`), and [Security & Supply Chain](https://github.com/Kuroo-tech/ChessRust/actions/runs/49611231666) (`success`). Pre-commit recovery snapshot is verified at `C:\Projects\chessrust-recovery-2026-12-16\` (exact SHA-256 inventory and open online tasks **24, 25, 26, 28, 30** / `PT-07`–`PT-11` recorded in [handover.md](product-transformation/handover.md)). Note: earlier local-machine preview notes from `4512292` follow below for historical context.

### Try the preview

Local files are under `target/finish/` on the Windows build machine and are excluded from Git. Open **ChessRust.exe** directly or install **preview-setup.exe** with WebView2 present. Both use a separate preview profile. For Web, run `python -m http.server 4173 --bind 127.0.0.1 --directory target/finish/preview` from the repository, then open [the local preview](http://127.0.0.1:4173/). Set the browser's preferred language to English or Vietnamese and reload.

Play Standard, Chess960 and a bot game. Check the save message and reopen offline. In Library open a finished game, review classifications, analyze a position, branch in Study and try Trainer. Repeat at phone width and with the keyboard. Online play and official Elo are unavailable in this preview.

### Dependency decisions

The four version PRs were closed and their branches removed. Cargo and Actions version limits are zero. GitHub's automated security fixes were already off. Dependabot alerts were disabled at discovery and were enabled. The dependency graph returned 613 SBOM packages. Check alerts on each maintenance pass.

| PR | Kept | Reason across shared Rust targets |
| --- | --- | --- |
| #13 | base64 0.22.1 | 0.23.1 changes error data and enables unsafe SIMD by default on supported x64/ARM CPUs. No demonstrated benefit for these payloads or WASM. |
| #14 | sha2 0.10.9 | 0.11.3 changes digest APIs. Big-endian ARM and RV32 fixes do not target the supported builds. |
| #15 | ed25519-dalek 2.1.1 | 2.2.0 still uses curve25519-dalek 4.x. It does not resolve the AVX-512 advisory. |
| #16 | rand_chacha 0.3.1 | 0.9 changes rand_core compatibility. Requalify deterministic bot fixtures before migration. |

Both refreshed Cargo audits exited 1. RustSec database `9af89d8`, 484 production/build packages across Windows, Linux, Android, WASM and server. Graph, source, license metadata, icon and IPC checks passed. No new exceptions.

- [0620](https://rustsec.org/advisories/RUSTSEC-2026-0620.html) affects reachable curve25519-dalek 4.1.3 via Ed25519. Its affected x86-64 AVX-512 backend requires nightly. CI now requires re-review on any affected version change. Recheck when compatible bindings support 5.1+.
- [0459](https://rustsec.org/advisories/RUSTSEC-2026-0459.html) concerns crafted SQLite/WAL files with bundled libsqlite3-sys 0.30.1. [0071](https://rustsec.org/advisories/RUSTSEC-2023-0071.html) concerns RSA private-key timing in rsa 0.9.10, also GitHub alert #1. SQLx SQLite and MySQL paths are absent from production. Recheck on driver changes or compatible upgrades to 0.39+ and 0.10+ respectively. Unmaintained paste 1.0.15 and chrono 0.4.46 remain under upstream review.

### Focused regression results

Windows x64, Rust 1.100.1, PostgreSQL 16.16, Chromium 160. Local command logs under `target/finish/` include `done`, `stage`, `fresh`, `native`, `restore`, `load` and `evidence.log`. Host fmt, check, Clippy, 91 workspace tests, 12 native store tests, WASM checks including web features, wire suites, production Trunk, purity, spec and UX budgets passed. Ubuntu CI ran the ignored tmpfs ENOSPC test. No historical task was promoted.

| Scope | Verified | Still open |
| --- | --- | --- |
| V01, V04 | Both variants at 7/8/16 plies, intended claim and flag boundary, 50/75 rules, mate precedence, all Chess960 starts, perft, FEN/PGN and impossible claim isolation with original backup | Rare terminal UI states and exhaustive linked legacy records |
| V02, V03, V10 | Held ACK with queued writes, late ACK after competing resume without Web Locks, stale finalization, conflict export/import, abort, quota, permission, newer schema, temporary AI/hotseat. Concurrent redb open refused before and after commit, process killed and correct revision reopened | Arbitrary duplicate callbacks within a replaced UI session, physical power loss, native permission matrix and oversize export |
| V05, V08, V09 | EN/VI standalone offline restart, cache digest failure and rollback, empty Trainer to Library, repeated grades and corrections, 20 Review interruptions, keyboard focus, touch, motion, contrast, 320–1440 px and 200% zoom | Physical screen reader, all localized bound/mate combinations and device ergonomics |
| V06 | Production graphs, branding and icon checks with isolated Pillow and resvg_py, package hashes and local IPC rejection | Final signed distribution and complete rights qualification |
| V07 | Real rollback and lock contention, pool saturation and recovery, server restart, WSS idempotency, signed two-account Elo and pg_dump/restore | External networks and production latency |

**V07 reproduction.** The old watcher failed to reach game 33 within 10 seconds behind 32 persistent receipt rollbacks. A fixed cutoff and ordered deadline/ID cursor now advance past failed pages and skip locked match rows. The actor still validates time and commits before broadcast. The regression also holds a row lock, checks no leaked rating events and observes all 34 completions after recovery. A separate run exhausted the pool for 350 ms. No schema migration is needed. Reverting the watcher restores the starvation risk.

Seed 23, two Tokio workers, optimized chess-core in test profile, 30 bursts per row. All 5,820 receipts matched the terminal projections, including unresolved outcomes. Values are cumulative milliseconds from due, p50/p95/p99. Publication and commit percentiles coincided at millisecond resolution. The 10-second observation window is a test bound.

| Plies / queue | Admission | Adjudication | Commit / publish |
| --- | --- | --- | --- |
| 8 / 1 | 80/92/103 | 115/127/130 | 134/147/150 |
| 8 / 32 | 825/1634/2072 | 851/1665/2115 | 871/1686/2150 |
| 8 / 64 | 1374/2555/2957 | 1399/2579/2984 | 1413/2596/3002 |
| 132 / 1 | 93/103/104 | 106/125/131 | 127/151/152 |
| 132 / 32 | 584/1032/1118 | 598/1046/1142 | 618/1065/1166 |
| 132 / 64 | 1052/1927/2025 | 1064/1938/2037 | 1082/1956/2056 |

Separately, a disconnected bullet result was visible via loopback snapshot 94–109 ms after deadline including polling uncertainty. WSS command-to-ACK over 132 moves measured 4.82/6.52/7.06 ms.

**Web.** The experimental s build failed the 870,400-byte UI cap at 874,925 Brotli bytes. Retained z at 797,284, worker 268,551 and full PWA 1,107,422. Four ABBA runs, 120 moves per profile, measured change-to-Saved median/p95 of 6.55/10 ms for s and 7.05/13.8 ms for z. PWA p95 cached offline startup 180.2 ms, input to paint 34.2 ms, cancel ACK 133.2 ms and worker recreation 160.9 ms. One search took 9 ms for 4,000 nodes, insufficient for a throughput trend. CDP sampled 3,610,016 JS heap bytes. The corrected PWA run used matching Trunk inputs and a separate transition fixture.

**Windows.** Unsigned NSIS release install, WebView2 158, offline bot and Chess960, board/premove, termination and restart, native ↔ browser backup, Review, Study, grading and uninstall passed. Uninstall preserved the synthetic database hash. The English harness now pins its locale. SHA-256 for the executable is `5acca57f001022f38a113b14380333ecb75897b83f932db3bfd8477971b2e2b0`, installer `7357edc51574e39744259a9f409b91d0b6511717d00ebb8b73cec4f801951fc0`.

The standalone executable reached the board in 1,156 ms including the test harness. One working-set sample was 47,992 KiB for the host process alone, excluding WebView2 children.

**Linux and Android.** The first packaging run failed because the CLI looked for `dist` while Trunk wrote elsewhere. The [corrected run](https://github.com/Kuroo-tech/ChessRust/actions/runs/49227546132) built both packages and retained them for seven days. Local copies in `target/finish/` match CI SHA-256.

- `ChessRust-x86_64.AppImage` · `70d81ff47ed2ebee3556772b47789100b59d20e356955a8fedf3d88c645a7515`. On x86-64 Linux allow execution, then open it. Ubuntu Xvfb cold launch and reopen found the WebKitGTK window and redb file in a mode-0700 directory. Interactive Wayland/X11 play and restart with saved moves remain untested.
- `ChessRust-arm64-unsigned.apk` · `724cb42961e5c69bbc33b127f611063e291c76056c866616f4268817fad314e6`. ZIP integrity and arm64-v8a library checked, min SDK 24, target 37. Requires authorized signing before installation. On a device, verify touch, background/foreground, rotation, offline restart and saved moves. No device run or signing was performed.

**Release remains blocked.** 25 retained results validated against schema, 100 IDs and prerequisite hashes. All historical scope fingerprints differ. Results 24–26, 28 and 30 are absent on main. Task 24 queue, rooms and saturated bot work remain in the blocked archive. No qualified human anchor pilot exists. No staging service, consented sample, cross-network qualification or release approval was available. Task 30 A–D remain incomplete.
