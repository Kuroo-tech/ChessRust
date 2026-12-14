# Changelog

All notable milestone and stabilization work in ChessRust is documented below.

## Unreleased — Main-Only Consolidation & Simplification (2026-12-14)

- **Main-Only Repository Consolidation**:
  - Consolidated `main`, UX polish (`UX-01`..`UX-10`), Task 29 native hardening (`local_repository` / `local_document` origin checks and cross-platform `redb` tests), and principal review implementations `V01`–`V10` onto `main`; deleted all 13 secondary local branches and updated repository governance, CI triggers, `AGENTS.md`, `CONTRIBUTING.md`, `docs/workflow.md`, and `README.md` for `main`-only development.
  - Wired `scripts/principal-browser.py` (`V01`–`V10` real Chromium suites) into `.github/workflows/web.yml`.
- **Codebase & Dependency Simplification**:
  - `chess-core`: Shared internal FEN/notation/tree helpers and reduced intermediate clones without changing canonical rules or DTO wire formats.
  - `chess-bot`: Embedded `review_data::Checkpoint` directly in `review::Checkpoint` and added `portable_coverage` to eliminate repeated step/UI cloning; simplified worker and matchmaking helpers; removed unused `sha2` dependency.
  - `chess-store`: Removed dead `web::probe`, unified `web.rs` IPC/IndexedDB access behind `Transport`, eliminated redundant JSON canonicalizations in `backup.rs` and `Cow`/index overhead in `records.rs`/`opening.rs`, and passed owned `BTreeMap` state directly to `activate`.
  - `chess-server`: Removed dead wire variants (`State::Suspended`/`Reconnecting`, `DeclineReason::Declined`/`Expired`, `Payload::Suspended`), replaced per-connection rate `HashMap` with zero-alloc `auth::Window`, used stack UUID formatting, and deduplicated `random`/`new_id`/`Session::account_id`/`Service::call`.
  - `chess-ui` & CSS: Split `opponents.rs` into `opponents/{mod,session,persistence,game_view,roster}.rs`, memoized `Frame` and `Material`, cached `display_language()` and bot avatar data URLs, switched review accuracy to `portable_coverage`, consolidated duplicate CSS rules in `assets/opponents.css`, hoisted shared dependencies into root `Cargo.toml`, removed unused `web-sys` features, removed unused `src-tauri/icons/icon.png`, and added `[profile.release]` (`lto = "thin"`, `strip = "debuginfo"`) to `src-tauri/Cargo.toml`.

## Unreleased — Repository Stabilization (2026-12-13)

- **CI Repair & Sustainable Workflows**:
  - Diagnosed and fixed the 42-run GitHub Actions checkout failure caused by `actions/checkout@v4.2.2` initializing SHA-1 repositories against ChessRust's SHA-256 Git object format (`extensions.objectformat=sha256`).
  - Upgraded and pinned `actions/checkout` (version 6) and `actions/cache` (version 5) by full commit SHA with explicit SHA-256 revision verification and least-privilege `contents: read` permissions.
  - Established 5 workflows: `ci.yml` (spec, fmt, workspace, native `redb` + Linux `tmpfs` ENOSPC disk-full test, WASM, wire protocol), `web.yml` (Trunk release, bundle budgets, Playwright offline/PWA suites), `server.yml` (disposable PostgreSQL 16 + Task 22/23 suites), `native.yml` (Linux & Windows `src-tauri` CI compilation/unit checks), and `security.yml` (`cargo-audit` reachability & secret/unsafe hygiene).
- **Portability & Recovery**:
  - Preserved all repository refs, Task 24 local work (`wip/task-24-local-complete`), `wip/task-19` history, and Task 29 native implementation (`target/recovery/stabilization-2026-12-13/`).
  - Made `scripts/task22-server.py`, `scripts/task23-server.py`, and `scripts/task27-browser.py` portable across Windows and Linux CI runners.
  - Resolved the Windows headed PWA standalone failure as a missing CDP `PWA.changeAppUserSettings` (`displayMode: "standalone"`) call in the test harness (`standalone=True` verified across Chromium, Edge, and Chrome).
  - Verified cancellation p95 latency across 3×30 idle runs (`p50=21.01 ms`, `p95=54.63 ms` pooled, max `107.01 ms` vs 150 ms budget), confirming Task 29's `87.34 ms` sample was host-contention variance rather than a code regression.
- **Governance**:
  - Updated `README.md` to reflect actual accepted/blocked status and portable instructions; added `SECURITY.md`, `CONTRIBUTING.md`, `CODE_OF_CONDUCT.md`, `THIRD_PARTY_NOTICES.md`, `CHANGELOG.md`, and issue/PR templates.

## Accepted Milestones (on `main`)

- **Tasks 1–21**: Offline greenfield workspace, Standard & Chess960 canonical rules, PGN/FEN & variation tree, unified Elo domain & clocks, scalar HCE engine & search, adaptive WASM compat worker, deterministic bot policy & 24-bot universe, AI-vs-AI corpus, Review & FSRS trainer, IndexedDB/`redb` repository & portable backup, accessible responsive UI, arrows/premove, offline arena, bot profiles/personal stats, Study & Opening Explorer.
- **Task 22**: Rust authoritative server foundation (`chess-server`), Argon2id auth, `__Host-` cookies + CSRF, PostgreSQL 16 migrations & least-privilege grants, WebSocket upgrade bounds.
- **Task 23**: Authoritative match actor, server monotonic clocks, idempotent commands, atomic two-player rating transactions, and Ed25519 signed receipts.
- **Task 27**: Offline PWA installability, SHA-256 SubtleCrypto Service Worker cache, generation-based update deferral, and rollback safety (scalar compat worker; SIMD/threads disabled).

## Blocked / Pending Tasks

- **Task 24 (`archive/task-24-local-complete`)**: Local matchmaking, friend rooms, bounded native bot pool, and 30-minute soak passed locally with `fixture-anchors`; **blocked** pending authorized staging and consented human calibration pilot (0 observations).
- **Task 29 (merged into `main`)**: Windows NSIS offline shell and Linux CI checks integrated on `main`; **blocked** pending physical Android hardware qualification, Android arm64 APK, and interactive Linux desktop qualification.
- **Tasks 25, 26, 28, 30**: Blocked by upstream prerequisites (24 / 29).
