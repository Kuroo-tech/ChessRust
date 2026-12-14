# Security Policy

## Scope and Authority Model

ChessRust is a local-first chess application with an authoritative Rust server (`chess-server`) and thin native shell (`src-tauri`):

- **Offline client & PWA (`chess-ui`, `chess-bot`, `chess-store`, `pwa/sw.js`)**:
  - Runs local Standard and Chess960 gameplay, Review, FSRS Trainer, Study, Opening Explorer, and Library backup/import with zero network egress required.
  - Service Worker (`pwa/sw.js`) verifies SHA-256 digests via SubtleCrypto, enforces exact static manifest caching, and rejects private/API paths (`/api/*`, queries, Authorization/Range headers).
  - Portable exports (`ExportBundle` v1) never contain private keys, session tokens, or recovery secrets. Imported games and verified server receipts are read-only history and never mutate official Elo.
- **Native shell (`src-tauri`)**:
  - Exposes a single bounded IPC command (`local_repository`) restricted to the `main` local window with `local_document` origin checks, `on_navigation` allowlisting, and `on_new_window` denial.
  - Opens `redb` only inside the app-private data directory; no shell plugin, updater, remote capability, or arbitrary filesystem IPC is enabled.
- **Authoritative server (`chess-server`)**:
  - Enforces Argon2id password hashing, `__Host-` Secure/HttpOnly/SameSite=Strict cookies with SHA-256 hashed CSRF tokens (or native Bearer tokens), exact `Origin` checks, per-IP/per-handle/per-account rate limits, bounded WebSocket frame/concurrency limits (64 KiB), and PostgreSQL least-privilege role separation (`runtime` vs `writer` vs migration `owner`).
  - Online official rating (`chess.rating_events`) and signed receipts (`Ed25519`) are strictly server-authoritative.

## Reporting a Vulnerability

Please **do not** open public GitHub issues for suspected security vulnerabilities, authentication bypasses, rating/receipt integrity bugs, or native IPC/WebView escapes.

Report vulnerabilities privately to the repository maintainer (`Kuroo-tech`) via GitHub Private Vulnerability Reporting (if enabled on the repository) or direct maintainer contact, including:

1. Affected crate, endpoint, platform, or workflow.
2. Exact commit SHA and reproduction steps (or minimal proof of concept).
3. Impact assessment (data integrity, authentication, rating authority, or egress boundary).

## Known Limitations & Non-Claims

- **Online deployment**: `chess-server` is currently qualified only against loopback HTTPS/WSS and disposable PostgreSQL 16; production hosting, TLS termination, monitoring, and abuse response remain pre-deployment tasks.
- **Native & mobile qualification**: Windows, Linux desktop, and physical Android hardware qualification remain incomplete (Task 29 is **blocked**); no prebuilt release binaries or signed installers are distributed yet.
- **RustSec advisories**: CI (`security.yml`) runs `cargo-audit` against both `Cargo.lock` and `src-tauri/Cargo.lock` and verifies reachability without hiding advisories. See [docs/purity-exceptions.md](docs/purity-exceptions.md) for current lockfile notes (`curve25519-dalek` nightly-only AVX-512 advisory, inactive `libsqlite3-sys`/`rsa` entries, and unmaintained `paste`/`chrono` warnings).
