# Changelog

All notable milestone and stabilization work in ChessRust is documented below.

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

## Accepted Milestones (on `work`)

- **Tasks 1–21**: Offline greenfield workspace, Standard & Chess960 canonical rules, PGN/FEN & variation tree, unified Elo domain & clocks, scalar HCE engine & search, adaptive WASM compat worker, deterministic bot policy & 24-bot universe, AI-vs-AI corpus, Review & FSRS trainer, IndexedDB/`redb` repository & portable backup, accessible responsive UI, arrows/premove, offline arena, bot profiles/personal stats, Study & Opening Explorer.
- **Task 22**: Rust authoritative server foundation (`chess-server`), Argon2id auth, `__Host-` cookies + CSRF, PostgreSQL 16 migrations & least-privilege grants, WebSocket upgrade bounds.
- **Task 23**: Authoritative match actor, server monotonic clocks, idempotent commands, atomic two-player rating transactions, and Ed25519 signed receipts.
- **Task 27**: Offline PWA installability, SHA-256 SubtleCrypto Service Worker cache, generation-based update deferral, and rollback safety (scalar compat worker; SIMD/threads disabled).

## Blocked / Pending Tasks (Separate Branches / Unstarted)

- **Task 24 (`wip/task-24-local-complete`)**: Local matchmaking, friend rooms, bounded native bot pool, and 30-minute soak passed locally with `fixture-anchors`; **blocked** pending authorized staging and consented human calibration pilot (0 observations).
- **Task 29 (detached worktree / `wip/task-29-native-recovery`)**: Windows NSIS offline shell and Linux CI checks progressed; **blocked** pending physical Android hardware qualification, Android arm64 APK, interactive Linux desktop qualification, and Windows disk-full/cold-offline checks.
- **Tasks 25, 26, 28, 30**: Blocked by upstream prerequisites (24 / 29).
