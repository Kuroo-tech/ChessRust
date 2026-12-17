# Agent handover

## v0.0.2 · Native testing · 17 December 2026

Resume on main from [actual releases](https://github.com/Kuroo-tech/ChessRust/releases) and the exact tag workflow. The previous public checkpoint was fe93a13. Read the [visual audit](../../evidence/product-transformation/ui-hardening/report.md), [Task 29 supplement](../../evidence/task_29/native-v002/report.md), [testing guide](../testing-release.md) and [qualification procedure](../native-qualification.md). The public manifest determines which candidates shipped. A draft, successful build or Xvfb smoke does not qualify a device.

Keep the Windows user's approved testing signer private and unchanged. Match signed APK hash and certificate before device tests. Complete physical ARM64 lifecycle and interactive WebKitGTK testing, including offline isolation and restore. Preserve existing test profiles and the narrow native IPC. Keep multiplayer Warning visible, investigate contention and rerun reachability when compiler features change. Do not start PT-09 without owner authorization, current dependency evidence, staging and privacy review.

## Historical checkpoint · PT-08 on 17 December 2026

Start with the [local qualification](../../evidence/product-transformation/pt08/report.md), [Task 24](../../evidence/task_24/report.md), [testing guide](../testing-release.md) and [release notes](../release-v0.0.1.md). The owner accepted PT-07 and authorized human multiplayer and the v0.0.1 testing series. The reference on main was 0043176. Preserve the established design, independent account and multiplayer modules, offline isolation and Rust authority. Multiplayer reached Warning locally. Keep investigating saturated ACK tails and deadline bursts without changing budgets.

Only local HTTPS/WSS with disposable PostgreSQL and independent Chromium profiles was qualified for connected use. No public service, native online capability, external network, interactive Linux desktop or physical Android qualification. Preserve Windows lifecycle, storage failure, picker and disconnected boot blockers. Retain advisory reviews and refresh the affected §12.4 closure before dependent work.

Follow [§12.5](../../CONTRACTS/12-quality-release.md) for each authorized package. Check the actual [GitHub releases](https://github.com/Kuroo-tech/ChessRust/releases), remote tags and five mandatory runs on the clean main SHA before selecting the next unused SemVer. The tag pipeline rebuilds and stages candidates. Require verified artifacts, bilingual notes, manifest and public download checks before closing the release. All 0.x releases are Pre-releases. Never replace a tag or infer publication from these notes. No PT-09 without separate owner authorization and applicable prerequisite evidence.

## WASM policy revision on 16 December 2026

The owner authorized the [§11.3 budget revision](../../CONTRACTS/11-runtime-distribution.md) after PT-07. Use the [machine-readable limits](../../CONTRACTS/wasm-budgets.json) and [qualification report](../../evidence/product-transformation/wasm-budget/report.md). The reference is 7e98c8f. All current modules and both totals are Healthy. The UI has 444,146 bytes of Brotli headroom with unchanged production artifacts. The previously reported 3,826-byte margin used the former policy.

Run the [bundle checks](performance.md) on the actual release outputs and investigate utilization and latency changes independently. Retain measured initialization, security, offline and runtime requirements. Any new limit increase requires explicit owner authorization. The conditional multiplayer ceiling does not authorize PT-08, a new binary or a deployment. Native Linux desktop and physical Android tests remain outstanding.

## PT-07 checkpoint on 16 December 2026

The product owner accepted 88d4501 as the design baseline within its verified platforms. The [prerequisite checkpoint](../../evidence/product-transformation/pt07/prerequisites/report.md) at edac668 verifies the local dependency closure for Tasks 22 and 23. All 25 historical records differ in scope and remain intact. See the [tested delta](../../evidence/product-transformation/pt07/scope.json) for the subsequent changes.

[29d8bcf](https://github.com/Kuroo-tech/ChessRust/commit/29d8bcf4ca3cf2d696c76886e67612c481e2fbaf78494c4d54af56c0c49d5cbd) implements the [local browser account client](pt07.md). Use the opt-in loopback HTTPS package and a disposable PostgreSQL cluster. The ordinary build stays offline. Profile and Settings open the pinned account page in a separate tab. Check registration, recovery, guest expiry, revocation and offline logout failure with disposable credentials. A session does not transfer local games, ratings or trainer data.

The [PT-07 evidence](../../evidence/product-transformation/pt07/report.md) includes bundle hashes, isolated and simultaneous startup traces, server authority retests and [implementation CI](../../evidence/product-transformation/pt07/actions.json). All five implementation workflows passed, including the real PostgreSQL, TLS and WSS browser journey in Web & PWA. Main UI headroom is 3,826 bytes Brotli. All connected WASM totals 1,213,253 bytes Brotli. Concurrent warm reload p95 reached 845.97 ms and individual loads exceeded one second. Preserve the original 1,046.3 ms failure. The rsa advisory remains open and inactive in the tested graphs.

**Stop before PT-08.** New owner authorization and a fresh check of the applicable canonical prerequisites are required. Full Task 24, external staging and cross-network qualification remain open. The Windows browser test does not qualify native account UI, Linux desktop or Android hardware. No public deployment, signing or release. Keep the offline path, gameplay geometry, review, analysis and existing native ACL intact.

## Historical design refinement checkpoint on 16 December 2026

The starting checkout and remote were clean at `0b44d2f` after the PT-01 through PT-06B rebuild. [9c5db7a](https://github.com/Kuroo-tech/ChessRust/commit/9c5db7a8ac590b254e6ffb9da34d16ac88369e68390bbcbf45eb5634b3636380) implements the refinement and its regression checks. The documentation commit `81b9cd1` introduced this handover, the [reference comparison and feature inventory](experience.md) and the [local qualification record](../../evidence/product-transformation/refinement/report.md). The first [Web run](https://github.com/Kuroo-tech/ChessRust/actions/runs/49719689992) exposed a delayed disclosure event. [ca612d8](https://github.com/Kuroo-tech/ChessRust/commit/ca612d8c31293aa0246b8ff262089cccf862583d531ab3b5cdc50f74c2e185fe) makes the keyboard selector persist synchronously, exercises immediate selection before the queued event and retains the original delayed-transaction assertions. Use the [latest runs](https://github.com/Kuroo-tech/ChessRust/actions) for final CI status. The previous checkpoint below is historical.

The game now reserves space for both players and clocks, keeps the position steady on capture and restores keyboard controls across plies. Check the critical clock and short landscape captures, a saved game through guided review, retry, analysis branches and a flipped replay through a player profile. Both desktop and phone recordings use the local product. The measured UI has 5,412 bytes left in its Brotli budget. Recheck this margin and offline startup after any UI or toolchain change.

Continue only with the next owner-authorized package. PT-07 was neither present nor started. Review the affected evidence before relying on any earlier task result. Windows WebView2 passed the scoped journey, while Linux packaging, Android devices and native release qualification remain outstanding. Preserve the offline path, original artwork, engine limits and human rating boundaries. No server rollout or release was authorized.

## Historical rebuild checkpoint and commit inventory

- **Branch**: `main` (single-branch workflow enforced throughout; zero auxiliary branches created)
- **Baseline commit**: `54254dc` (`HEAD` prior to rebuild)
- **Implementation commit**: [`70f6bd1`](https://github.com/Kuroo-tech/ChessRust/commit/70f6bd13bec7c0e873ae6e7e61f44e3f3da8f5c470660e9a743d481adb39d2d9) (`Rebuild ChessRust product experience (PT-01 to PT-06B)`)
- **Completed slices**: **PT-01 through PT-06B** (plus subsequent documentation sync commit on `main`)
- **Evidence**: Prior baseline preserved intact under `evidence/product-transformation/{before,after,logs,report.md,result.json}`; rebuild artifacts live under [evidence/product-transformation/rebuild](../../evidence/product-transformation/rebuild/report.md) (`result.json`, `screenshots/`, `recordings/`, `logs/`).

## 2. UI/UX improvements & changed modules

| Area | Files Modified / Added | Summary of Changes |
|---|---|---|
| Design System & Styles | `assets/opponents.css`, `crates/chess-ui/src/ui.rs` | Complete Dark & Light surface/color/typography tokens, sage/clay palettes, `>= 44px` touch hierarchy, compact landscape `@media (max-height: 480px)` layout, original inline SVG icon set & 24 stylized bot emblems, clock/notation/eval/result primitives |
| Shell, Router & Home | `crates/chess-ui/src/{web.rs,router.rs,home.rs,main.rs}` | Persistent 216px desktop sidebar + mobile top/bottom bar & `popover="auto"` More sheet with Escape focus restore; dedicated Home workspace; `Router::sync` equality guard & scroll-to-top focus handoff |
| Play & Active Gameplay | `crates/chess-ui/src/opponents/{mod,roster,game_view,persistence,session}.rs`, `board.rs` | Separated `Play Computer` (difficulty & style pills, bot details panel, favorites/rivals) and `Local Two Players`; board-first 3-column gameplay with opposed `.player-strip` cards, captures, material diff, two-column `.notation-grid`, Zen toolbar, contextual alerts, polished result panel |
| Guided Game Review & Analysis | `crates/chess-ui/src/{local_review.rs,study.rs,analysis.rs}` | Interactive eval graph, accuracy & distribution summary, visible `#review-coverage`, Key Moments, plain-language Coach Card, PV playback & `Retry this move`, Study cursor preservation on reload; clean `Analysis` board with vertical eval bar, variation chips & collapsed diagnostics |
| Supporting Workspaces | `library.rs`, `trainer.rs`, `study_workspace.rs`, `explorer.rs`, `personal_stats.rs`, `history.rs`, `settings.rs` | Applied unified `.workspace-page`, segmented controls, card hierarchy, human-readable game labels, and visible World Explorer unavailability notice |
| WASM Budget & IndexedDB Storage | `crates/chess-store/{Cargo.toml,src/*.rs}`, `Cargo.lock`, `crates/chess-core/src/*.rs`, `crates/chess-bot/src/matchmaking.rs`, `docs/purity-exceptions.md` | Replaced `rexie`/`idb` in `legacy_practice()` with direct `web_sys::IdbDatabase` requests (`PendingRequest`); boxed internal storage futures; trimmed `core::slice::sort` & JSON monomorphizations (`chess-ui` `862,291 B` Brotli under `870,400 B` cap) |
| Test Suites & Tooling | `scripts/{product-browser.py,product-perf.py,product-qualify.py,principal-browser.py,game_fixture.py,task9-browser.py,task16-browser.py,task17-browser.py,task18-browser.py,task20-browser.py,task27-browser.py,ux-*.py}` | Updated selectors for rebuilt player-intent routes/drawers while preserving all functional, clock, legality, storage, audio & security checks |

## 3. Before-and-after screenshots & interaction recordings

- **Before baselines**: `evidence/product-transformation/before/{play-1440,game-1440,result-1440,review-1440,analysis-1440,archive-1440,settings-1440,play-390,game-390,...}.png` and `journey-1440.webm` / `journey-390.webm`.
- **After rebuild screenshots**: `evidence/product-transformation/rebuild/screenshots/` (`home-1440.png`, `home-light-1440.png`, `home-vi-1440.png`, `home-390.png`, `play-computer-1440.png`, `play-computer-390.png`, `play-local-1440.png`, `game-1440.png`, `game-390.png`, `midgame-1440.png`, `midgame-390.png`, `result-1440.png`, `result-390.png`, `review-1440.png`, `review-guided-1440.png`, `review-guided-390.png`, `review-summary-1440.png`, `analysis-1440.png`, `analysis-branched-1440.png`, `games-1440.png`, `games-390.png`, `puzzles-1440.png`, `puzzles-390.png`, `profile-1440.png`, `settings-1440.png`, `settings-390.png`, `navigation-390.png`).
- **Desktop & mobile recordings**: [journey-1440.webm](../../evidence/product-transformation/rebuild/recordings/journey-1440.webm) (`1,283,880 B`) and [journey-390.webm](../../evidence/product-transformation/rebuild/recordings/journey-390.webm) (`627,481 B`).

## 4. Preserved capabilities & storage integrity (`rexie` -> `web_sys`)

- Preserved canonical `chess-core` rules (Standard + Chess960 castling, en passant, promotions, typed draw claims, FEN/PGN, Variation Tree), `chess_ui::interaction::BoardInteraction`, FSRS-6 scheduling, 24 deterministic AI personalities, unrated practice separation, offline PWA isolation/rollback safety, Rust purity (`task1-purity.py`: 131 probes), and server PostgreSQL pool-separated Elo authority (`9cb291c`).
- Verified `chess-store` IndexedDB integrity after removing `rexie` (`0.6.2`) / `idb` (`0.6.5`): `verify_legacy_idb.py` seeded legacy `"chessrust-task1"` (`opponent-profiles-v1`), confirmed clean migration into `"chess_rust_db"`, deletion of `"chessrust-task1"`, and persistence across offline reload; `chess-store --features native` tests passed on Windows and Linux (`redb` `disk_full` on CI).

## 5. Paired performance & canonical qualification

- **Paired Chromium 160 (`scripts/product-perf.py`, 10 alternating runs `54254dc` -> rebuild)**: Main-thread task CPU `80.37 ms` -> `43.01 ms` (`-46.5%`); retained JS heap `2,553,112 B` -> `2,090,008 B` (`-18.1%`); peak JS heap `6,490,770 B` -> `4,536,752 B` (`-30.1%`); cold startup `188.00 ms` -> `172.00 ms` (`-8.5%`); warm reload `109.00 ms` -> `78.00 ms` (`-28.4%`); `chess-ui` WASM Brotli `862,291 B` (`<= 870,400 B`), `compat-worker` `263,821 B`, combined `1,126,112 B`.
- **Canonical 30-task mapping & CI (`70f6bd1`)**: Covers UI/client slices mapped across Tasks **1–21, 27, 29** (with server **22–23** preserved intact) and leaves Tasks **24, 25, 26, 28, 30** open; see [qualification.md](qualification.md) for the task-by-task table. All 5 GitHub Actions workflows passed on `70f6bd1`: `CI` (`49611231799`), `Web & PWA` (`49611231727`), `Server & PostgreSQL` (`49611231877`), `Native CI Checks` (`49611231740`), `Security & Supply Chain` (`49611231666`). Plus verified on `70f6bd1` Windows host: `tools/check_spec.py` (1731 links, 189 fixtures), `brand.py --check` (`34 files verified`), `ux-icons.py target/web-ci/site`, and `verify_legacy_idb.py`.

## 6. External recovery snapshot & SHA-256 checksums

- **Location**: `C:\Projects\chessrust-recovery-2026-12-16\` (verified via isolated `git bundle verify`, clone, patch apply, and zip extraction matching all 38 pre-commit files byte-for-byte).
- **`SHA256SUMS.txt`**:
  - `chessrust-all-refs.bundle` (`41,175,543 B`): `333f273a393c3d2e8e6b19ec6b3052094e09b339963ed11eb9be2e9cc7d4e604`
  - `working-tree-unstaged.patch` (`511,778 B`): `455eb8d157de5b7dcc14aeecaa15fae6a2e6f5187503386c13f157c8cbd72b59`
  - `working-tree-staged.patch` (`0 B`): `e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855`
  - `working-tree-files.zip` (`212,753 B`): `c8c3f2b1a232f196be36103103f07089b83faaaa2add0e5e3dfc9309f958e430`
  - `file-inventory.txt` (`1,868 B`): `4f66b16841373bf2ce6bfdab8a91abefc408d6c54e90f7a8a7353f372a5ec993`
  - `RECOVERY.md` (`1,071 B`): `de1b9cf4047cc13b8509496bbb33559aa84086cf9e06d4e4bb26ce271eb03848`

## 7. Historical rebuild blockers & unavailable targets

1. **Online product features (`PT-07..PT-11`, canonical Tasks 24–26, 28, 30) not implemented**: Live auth login/session UI, online matchmaking queue, friend invite rooms, verified competitive leaderboards, expanded puzzle bank, Daily chess lifecycle, and staging cross-network release qualification await dedicated slices.
2. **Unavailable platform tests on Windows host**: Native Linux tmpfs `disk_full` test (`#[ignore]` on Windows, executed in Ubuntu CI), interactive Linux desktop WebKitGTK, and physical Android / high-DPI touch device testing remain **NOT RUN** interactively on hardware.
3. **Helper script & upstream advisory notes**: `scripts/ux-screens.py` expects `"ChessRust"` accessible name on `<h1>` while Chromium computes `"Chess Rust"` across `<h1>"Chess"<span>"Rust"</span></h1>`; existing upstream lockfile advisories (`RUSTSEC-2026-0620`, `RUSTSEC-2026-0459`, `RUSTSEC-2023-0071`) remain tracked via `.github/workflows/security.yml`.

## 8. Historical plan before PT-07

**`PT-07` — Rust connectivity client and authentication** (canonical **Task 24** preparation / client auth wiring), followed by **`PT-08` — Human matchmaking, friend invitations and reconnect**, building against the preserved `chess-server` independent pool authority (`9cb291c`).
