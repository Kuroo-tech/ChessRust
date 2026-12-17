# <picture><source media="(prefers-color-scheme: dark)" srcset="assets/branding/lockup-dark.svg"><img alt="ChessRust" width="248" src="assets/branding/lockup-light.svg"></picture>

See the [ChessRust design guide](docs/design/README.md) for the visual specification and supplementary UX tasks.

ChessRust is a local-first chess application written in Rust (native and WebAssembly) with a single canonical rules engine for Standard and Chess960, local client storage (`IndexedDB` on Web, `redb` on native), and an authoritative Rust game/rating server (`chess-server`).

## Download / Tải xuống

[GitHub testing releases](https://github.com/Kuroo-tech/ChessRust/releases) · [Installation and backup / Cài đặt và sao lưu](docs/testing-release.md)

The public testing series began with v0.0.1. For v0.0.2, use only the packages listed in its published manifest. Native builds play offline. Account and multiplayer require the separate local HTTPS lab. There is no hosted service.

Chỉ tải các gói có trong bản kê của từng phiên bản. Ứng dụng gốc chơi ngoại tuyến. Tài khoản và ghép cặp chỉ hoạt động trong môi trường HTTPS thử nghiệm nội bộ.

## Implementation & Qualification Status

| Milestone / Scope | Branch / Location | Status | Notes |
| --- | --- | --- | --- |
| Offline App & PWA (Tasks 1–21, 27, UX-01..UX-10, V01–V10) | `main` | **Accepted (Disabled Capabilities)** | Local play, Review, FSRS Trainer, Study, Opening Explorer, Library backup/restore, brand/UX polish, V01–V10 correctness/recovery fixes, and PWA offline update safety verified locally. |
| Authoritative Server & Match Actor (Tasks 22–23) | `main` | **Accepted (Loopback Qualified)** | Argon2id auth, `__Host-` cookies + CSRF, PostgreSQL 16 migrations/grants, WSS match actor, atomic two-player Elo, and Ed25519 receipts verified on disposable PostgreSQL 16. |
| Offline Native Shell & Hardening (Task 29) | `main` | **Partially Verified (Blocked on Full Device Matrix)** | Single `local_repository` IPC, `local_document` origin/navigation hardening, cross-platform `redb` tests, and Windows NSIS/WebView2 CI checks integrated on `main`; interactive Linux desktop and physical Android device runtime qualification remain pending. |
| Human matchmaking and friend rooms (Task 24) | `main` | **Verified locally** | PT-07 and PT-08 cover two browser sessions over loopback TLS with PostgreSQL. Public staging remains unavailable. |
| Correspondence / Online UX / Security / Release (Tasks 25, 26, 28, 30) | — | **Not Started** | Separate authorization and applicable prerequisites required. |

### Disabled & Unqualified Capabilities

- **World Explorer**: Disabled (no licensed dataset or opt-in provider configured; local Opening Explorer works offline).
- **Engine Acceleration & Advanced Review**: Shipped client uses scalar WASM and handcrafted evaluation (`scalar-search-1`, `scalar-hce-1`). NNUE, SIMD, multi-threaded WASM workers, advanced WDL, Great/Brilliant classifications, and Syzygy tablebases remain disabled/unqualified.
- Computer games are always practice. See [the transformation report](docs/product-transformation/README.md) for current scope.

## Architecture

| Component | Responsibility |
| --- | --- |
| `crates/chess-core` | Canonical Standard & Chess960 rules, clocks, PGN/FEN, variation trees, FSRS equations, and pool Elo domain |
| `crates/chess-bot` | Scalar engine, deterministic bot policy, Review analyzer, and WASM `compat-worker` |
| `crates/chess-store` | `IndexedDB` and `redb` persistence, portable `ExportBundle` v1, Study/Opening indexes, and scoped native IPC |
| `crates/chess-ui` | Leptos CSR interface with shared board reducer, local workflows, and PWA update readiness |
| `crates/chess-connect` | Client connectivity crate boundary |
| `crates/chess-server` | Authoritative Axum/Rustls HTTPS/WSS server, Argon2id accounts, PostgreSQL 16 transactions, match actor, and Ed25519 receipts |
| `src-tauri` | Thin Tauri v2 native shell exposing scoped `local_repository` IPC over app-private `redb` |
| `pwa/sw.js` | SubtleCrypto SHA-256 verified Service Worker with all-clients-closed generation barrier |

## Build & Verify Locally

### Prerequisites

- Git with SHA-256 object format support (`git --version`)
- Rust toolchain pinned in [rust-toolchain.toml](rust-toolchain.toml) (`1.100.1`, `clippy`, `rustfmt`, `wasm32-unknown-unknown`)
- [Trunk](https://trunkrs.dev/) `0.22.2` (`cargo install trunk --locked --version 0.22.2`)
- Node.js (for `scripts/task1-bundles.mjs` Brotli/gzip measurements)
- Python 3.12+ virtual environment with `jsonschema==4.26.0`, `playwright` + Chromium, and `websockets` (for browser and server tests)
- PostgreSQL 16 and OpenSSL (for `chess-server` integration tests)
- Linux Tauri builds also require WebKitGTK/GTK system dev packages (see `.github/workflows/native.yml`)

### Host, Native Storage & WASM Gates (Windows / Linux)

```sh
python tools/check_spec.py
git diff --check
cargo fmt --all -- --check
cargo fmt --manifest-path src-tauri/Cargo.toml -- --check
cargo check --workspace --all-targets --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo test -p chess-store --features native --locked
cargo check -p chess-core -p chess-bot -p chess-store -p chess-connect -p chess-ui --target wasm32-unknown-unknown --locked
```

### Production Web & PWA Verification

```sh
trunk build --release --locked --dist target/offline-dist
python -B scripts/package-pwa.py target/offline-dist target/offline/site
node scripts/task1-bundles.mjs target/offline/site
python -B -u scripts/task27-browser.py target/offline/site
```

Set `PYTHON` to your virtual environment's Python executable (for example `.venv/bin/python` on Linux or `.venv\Scripts\python.exe` on Windows). For interactive local preview only:

```sh
trunk serve --locked
```

### Authoritative Server Integration (Disposable Local PostgreSQL 16)

```sh
cargo build --release --locked -p chess-server
python -B -u scripts/task22-server.py target/release/chess-server /path/to/postgres16/bin /path/to/openssl
python -B -u scripts/task23-server.py target/release/chess-server /path/to/postgres16/bin /path/to/openssl
```

## Continuous Integration

Because this repository uses Git's `sha256` object format, workflows require `actions/checkout` version 6 or newer. Five automatic workflows run on `main` pushes and pull requests using `ubuntu-24.04` (and `windows-latest` for `src-tauri` CI checks):

- `.github/workflows/ci.yml`: Spec validation, formatting, workspace checks/clippy/tests, native `redb` + Linux `tmpfs` ENOSPC disk-full test, WASM checks, and worker wire protocol tests.
- `.github/workflows/web.yml`: Production Trunk builds, [offline and connected WASM budgets](CONTRACTS/11-runtime-distribution.md), static purity, offline browser suites, PWA updates and loopback browser authentication.
- `.github/workflows/server.yml`: Disposable PostgreSQL 16 + Task 22 & Task 23 HTTPS/WSS integration suites.
- `.github/workflows/native.yml`: Windows and Linux `src-tauri` CI compilation and unit checks (explicitly CI-only; not physical-device or desktop runtime qualification).
- `.github/workflows/task29.yml`: Manual AppImage and Android development packaging with the same offline WASM check.
- `.github/workflows/security.yml`: `cargo-audit` lockfile scan with explicit reachability assertions, unsafe/secret hygiene.

## Governance & Documentation

- [TASKS/tasks_roadmap.md](TASKS/tasks_roadmap.md) & [TASKS/tasks_manifest.json](TASKS/tasks_manifest.json) — Canonical 30-task DAG
- [docs/purity-exceptions.md](docs/purity-exceptions.md) — Rust purity inventory and external boundaries
- [SECURITY.md](SECURITY.md) — Threat boundaries and vulnerability reporting
- [LICENSE](LICENSE) — GNU General Public License version 3 or later (`GPL-3.0-or-later`)
- [CONTRIBUTING.md](CONTRIBUTING.md) — DCO 1.1 sign-off requirements, contribution rules, and branch model
- [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) — Locked Cargo dependency license inventory
- [CHANGELOG.md](CHANGELOG.md) — Milestone and stabilization history
