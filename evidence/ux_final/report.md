# ChessRust Post-UX Independent Audit, Stabilization & Qualification (`UX-FINAL`)

**Target Branch:** `feature/ux-10-qualification` (audited from `98d0d9a` over protected `main`/`work` baseline `74f1d9f`)
**Scope:** Independent repository integrity verification, visual/usability audit & fixes, brand asset qualification, bundle/latency regression attribution, Task 22/23 stability root-cause remediation, EN/VI localization & accessibility audit, and protected-branch PR preparation.
**Qualification Boundary:** Offline Web/PWA and disposable local PostgreSQL 16.16 runtime verified; formal public trademark clearance, third-party WCAG certification, live online infrastructure (`24-C` / `25` / `26`), and genuine Windows/Linux/Android native runtime qualification (**Task 29**) remain **explicitly incomplete / blocking**.

---

## 1. Repository & Canonical Integrity (Phase A)

- Verified SHA-256 Git object format, fetched `origin`, confirmed `main == work == origin/main == origin/work` (`74f1d9f`), `task/29-native-qualification == origin/task/29-native-qualification` (`4155461`), and zero diffs across `AGENTS.md`, `docs.md`, `CONTRACTS/`, `SCHEMAS/`, `TASKS/`, `evidence/task_*`, `evidence/milestone_*`, `evidence/repository_stabilization`, `Cargo.toml`, `Cargo.lock`, and `src-tauri/` between `74f1d9f` and `98d0d9a`.
- Verified all 24 historical canonical task receipts (`task_1`..`task_23`, `task_27`) against `704ba99` using `evidence/ux_01/history.py.txt` (exit 0; note `scripts/milestone-audit.py` exits 1 only due to the pre-UX retirement of `.github/workflows/task1.yml`).
- Created verified pre-integration recovery checkpoint at `target/recovery/ux-audit-2026-12-14/` containing `chessrust-ux-all-refs.bundle` (`git bundle verify` pass) and exact backups of untracked `src-tauri/gen/` and `src-tauri/permissions/`, restored bit-for-bit after Windows Tauri compile/unit checks.

## 2. Independent Visual & Usability Audit and Fixes (Phase B)

Audited the production Trunk + PWA build across light (`sage`) and dark (`clay`) themes, widths `320 / 360 / 390 / 768 / 1024 / 1440` CSS px, `844x390` landscape, `1280x600` short desktop, and `200%` tab zoom (`640px`):

| Defect Found on `98d0d9a` | Root Cause | Corrective Change | Visual Verification |
|---|---|---|---|
| **Zen mode board overflowed viewport (`~1130x1130px` on 1440x900)**, pushing ranks 1–4 and bottom player clock off-screen | `#practice-game.zen .workspace` switched to `display: flex`, dropping grid column constraint, and `--board-max` was re-overridden inside `.workspace` | Constrained `#practice-game.zen .workspace` to `display: grid; grid-template-columns: minmax(0, var(--board-max)); justify-content: center; --board-max: min(41rem, max(16rem, calc(100svh - 20rem)));` in [assets/opponents.css](../../assets/opponents.css) | [Before Zen Dark 1440](screenshots/desktop/before-zen-dark-1440.png) → [After Zen Dark 1440](screenshots/desktop/zen-dark-1440.png) |
| **Normal Play workspace (`1440x900`) cramped bottom clock** | `--board-max: calc(100svh - 12rem)` left insufficient room for header + two player strips | Refined `.workspace --board-max` to `min(41rem, max(16rem, calc(100svh - 15.5rem)))` | [Game Light 1440](screenshots/desktop/game-light-1440.png) · [Game Dark 1440](screenshots/desktop/game-dark-1440.png) |
| **Sub-44px interactive links (`23px`) across Review/Analysis/Study** | Inline `main a` anchors lacked `min-block-size: var(--touch)` and Study/Review links lacked `.actions` separation (`"Study this gameReturn to Play"`) | Added `min-block-size: var(--touch)` (`44px`) & inline-flex gap on `main a`; wrapped Review bottom links (`local_review.rs`) and Study action buttons (`study.rs`) in `<div class="actions">` | [Before Review](screenshots/desktop/before-review-light-1440.png) → [After Review](screenshots/desktop/review-light-1440.png); [Before Study](screenshots/desktop/before-study-light-1440.png) → [After Study](screenshots/desktop/study-light-1440.png) |
| **Quick profile sheet misalignment & stray capture indent** | `.local-quick-sheet` lacked vertical grid spacing / avatar rounding; empty `.captures` added an 8px gap before `+0`; `.settings > details` lacked vertical margin | Styled `.local-quick-sheet`, rounded avatar `50%`, hid `.captures:empty`, and spaced `.settings > details` | [Before Profile Sheet 390](screenshots/mobile/before-game-profile-dark-390.png) → [After Profile Sheet 390](screenshots/mobile/game-profile-dark-390.png) |

Post-fix automated Chromium audit (`ux_visual_audit.py`) across all checked routes, widths, and themes: `Overflows: 0`, `Clipped: 0`, `SmallTargetsRoutes: 0`, `LowContrastRoutes: 0`, `Errors: 0`.

## 3. Brand Asset Qualification (Phase C)

See [brand-assets-report.md](brand-assets-report.md):
- Verified `scripts/brand.py --check` (`34` files, all SHA-256 hashes valid) and `scripts/ux-icons.py` (`exit 0`), pure vector SVG masters, `16px`/`32px` favicon clarity, light/dark/monochrome variants, Android adaptive XMLs, and exact square RGBA PNG packaging exports (`app-128/256/512.png`) satisfying the `linuxdeploy.rs` square-icon precondition (`F-14`).
- Actual interactive Linux AppImage / Windows NSIS / Android packaging remains deferred to Task 29 (`bundle.active: false` on this branch).
- **Public trademark & brand-name clearance for ChessRust remains explicitly outstanding.**

## 4. Performance Regression Investigation (Phase D)

See [performance-comparison.json](performance-comparison.json):

| Metric | Historical Task 27 (`evidence/task_27`) | Same-Host Baseline `74f1d9f` | UX-10 `98d0d9a` | Post-Audit `HEAD` | Gate Limit |
|---|---:|---:|---:|---:|---:|
| **UI WASM Brotli** | `816.1 KiB` (`835,686 B`) | `815.99 KiB` (`835,569 B`) | `831.78 KiB` (`851,739 B`) | **`842.85 KiB` (`863,078 B`)** | `<= 850 KiB` (`870,400 B`) |
| **Combined WASM Brotli** | `1.055 MiB` (`1,106,506 B`) | `1.055 MiB` (`1,106,373 B`) | `1.071 MiB` (`1,122,543 B`) | **`1.081 MiB` (`1,133,882 B`)** | `<= 2 MiB` (`2,097,152 B`) |
| **Offline startup p95 (30 samples)** | `399.00 ms` | `187.90 ms` | `211.01 ms` | **`181.17 ms`** | `<= 1000 ms` |
| **Input-to-paint p95 (30 samples)** | `41.25 ms` | `34.83 ms` | `34.12 ms` | **`34.78 ms`** | `<= 100 ms` |
| **Cancel ack p95 (30 samples `t27`)** | `66.52 ms` | `92.38 ms` | `91.61 ms` | **`87.57 ms`** | `<= 150 ms` |
| **Idle cancel ack p50 / p95 (90 samples `ux-cancel`)** | — | `31.70 / 102.50 ms` | — | **`27.80 / 105.60 ms`** | `<= 150 ms` |
| **Mixed-workload cancel ack p95 (50% CPU load)** | — | — | — | **`156.20 ms`** (30 samples) | Diagnostic |

- **Bundle Growth Attribution**: `+27,509 B` Brotli (`+97,789 B` raw: `+80,545 B` code, `+15,840 B` data) from `74f1d9f` to `HEAD` is driven by embedded vector SVG brand marks/lockups, responsive layout/settings/study/review controls (`+16,170 B` Brotli in `74f1d9f..98d0d9a`), and complete English/Vietnamese UI + ARIA translation (`+11,339 B` Brotli). Retains `7,322 B` Brotli headroom under `850 KiB` without cutting any Core features.
- **Cancellation Latency Verdict**: Not an application regression. On identical hardware and Chromium `160.0.8195.19` at idle, baseline `74f1d9f` already measures `92.38 ms` (30 samples) / `102.50 ms` (90 samples) vs post-audit `87.57 ms` / `105.60 ms` (`p50` improved `31.70 ms → 27.80 ms`). Mixed CPU workload drives `p95` to `156.20 ms` under 50% core load, confirming host CPU scheduling sensitivity explains the prior `66.5 ms → 91.6 ms` gap against historical Task 27.

## 5. Test Stability, Localization & Accessibility (Phases E & F)

- **Task 22 WS Timeout Root Cause & Fix ([test-stability-report.md](test-stability-report.md))**: Unmodified `scripts/task22-server.py` (`websockets.sync.client` 16.0) failed **4 / 5 times even at idle** on Windows due to unsynchronized concurrent `SSLSocket.recv()` and `sendall()` racing with TLS 1.3 post-handshake `NewSessionTicket` packets, whereas `websockets.asyncio.client` (TLS 1.3) and TLS 1.2 `sync` both passed **5 / 5**. Replacing the test client transport in `scripts/task22-server.py` with `_AsyncWsAdapter` (full TLS 1.3, exact `open_timeout=6`, zero relaxed assertions) achieved **5 / 5 isolated passes** + **3 / 3 concurrent passes** under parallel `task27-browser.py` load + **Task 23 pass (`71.35 s`)**.
- **Accessibility & EN/VI Localization ([accessibility-report.md](accessibility-report.md))**: Localized all user-facing labels, `<option>` display strings, error/status messages, and ARIA labels across 14 `crates/chess-ui/src/*.rs` files, added dynamic `<html lang="en|vi">` sync via `sync_html_lang()`, and updated Vietnamese assertions in `scripts/ux-preferences.py` and `scripts/ux-review.py`. Preserved canonical `scripts/task16-browser.py` and `scripts/task27-browser.py` untouched (noting OS locale `vi-VN` requires `en-US` on `launch_persistent_context`, matching Ubuntu CI).

## 6. Owner Visual Acceptance Media (Phase H)

- **Real Recordings** (`Chromium`, interactive end-to-end Play → Resign → Review → Analysis → Study → Library/Puzzle → Trainer grade → Opponent profile → Settings Light/Dark):
  - Desktop (`1440x900`): [desktop-workflow.webm](recordings/desktop-workflow.webm) (`3,644,899 B`, verified EBML/WebM)
  - Mobile (`390x844`, touch): [mobile-workflow.webm](recordings/mobile-workflow.webm) (`2,092,528 B`, verified EBML/WebM)
- **Screenshots (`52` verified PNGs across `desktop/`, `tablet/`, `mobile/`)**:
  - Desktop (`1440px`, `200% zoom`, `vi-VN`, Before/After): [Home Light](screenshots/desktop/home-light-1440.png) · [Home Dark](screenshots/desktop/home-dark-1440.png) · [Explorer](screenshots/desktop/explorer-1440.png) · [Library](screenshots/desktop/library-light-1440.png) · [Trainer](screenshots/desktop/trainer-1440.png) · [Analysis](screenshots/desktop/analysis-dark-1440.png) · [Vietnamese](screenshots/desktop/vi-home-1440.png) · [200% Zoom](screenshots/desktop/zoom-200-controls.png)
  - Tablet (`768px` & `1024px`): [768 Light](screenshots/tablet/board-light-768.png) · [768 Dark](screenshots/tablet/board-dark-768.png) · [1024 Light](screenshots/tablet/board-light-1024.png) · [1024 Dark](screenshots/tablet/board-dark-1024.png)
  - Mobile (`320px`, `360px`, `390px`, `844x390` landscape): [Home 320 Dark](screenshots/mobile/home-dark-320.png) · [Board 360 Light](screenshots/mobile/board-light-360.png) · [Landscape 844x390](screenshots/mobile/home-dark-landscape-844x390.png) · [Game 390](screenshots/mobile/game-dark-390.png) · [Review 320](screenshots/mobile/review-dark-320.png) · [Library 320](screenshots/mobile/library-light-320.png)

## 7. Unresolved Issues Inventory

| ID | Severity | Description | Owning Scope |
|---|---|---|---|
| **U-01** | Release Blocker | Genuine native Windows, Linux (AppImage interactive `F-14` packaging + runtime), and Android hardware runtime qualification not executed (`bundle.active: false` on this branch) | Task 29 (`task/29-native-qualification`) |
| **U-02** | Release Blocker | Live authoritative server deployment, TLS/staging qualification, and operational recovery drill not run | Task 28 |
| **U-03** | Release Blocker | Live online bot calibration, matchmaking queue, and live rated client flow remain stubbed/offline (`UX-09` live deferred) | Tasks `24-C` → `25` → `26` |
| **U-04** | Release Blocker | Public trademark / brand-name clearance for ChessRust and formal third-party WCAG 2.2 AA accessibility certification not performed | Owner legal / external audit |
| **U-05** | Test Hygiene Note | Canonical `scripts/task16-browser.py` (`zoom`) and `scripts/task27-browser.py` (`installed_app`) launch full Chromium without overriding host OS locale, so they require an `en-US` OS/context locale when UI localization matches a non-English host (`vi-VN`) | Preserved unmodified; verified under `en-US` locally & Ubuntu CI |
| **U-06** | Legacy Audit Note | `scripts/milestone-audit.py` asserts historical presence of retired `.github/workflows/task1.yml` (removed in `33fb49a`/`704ba99`) | Verified equivalent history via `evidence/ux_01/history.py.txt` |

## 8. Canonical Continuation Plan & DAG Reconciliation (Phase I)

Per [AGENTS.md](../../AGENTS.md) and [CONTRACTS/12-quality-release.md](../../CONTRACTS/12-quality-release.md) (no Apple platform support, no fabricated evidence):

1. **Protected Integration (`feature/ux-10-qualification` → `work` → owner merge to `main`)**: [PR #12](https://github.com/Kuroo-tech/ChessRust/pull/12) (`feature/ux-10-qualification` → `work`) passed all 6 required GitHub Actions checks on verified evidence commit `d12d730`; awaiting final CI confirmation on the metadata update commit, owner review, and protected merge ([integration-readiness.md](integration-readiness.md)).
2. **Next Eligible Canonical Tasks**:
   - **Offline/Native Path:** **Task 29** (genuine Windows MSI/NSIS, Linux AppImage/DEB verification for `F-14`, and physical/emulator Android APK/AAB runtime qualification on `task/29-native-qualification`), which also unblocks **UX-10 full native matrix**.
   - **Online Authority Path:** **Task 24 (`24-C` live calibration)** → **Task 25** → **Task 26**, unblocking **UX-09 live integration**, followed by **Task 28** (staging service ops & DR).
3. **Task 30 (Final Release Qualification):** Remains **strictly blocked** until all 29 canonical prerequisite tasks pass and owner clears public trademark/rights & release authorization.
