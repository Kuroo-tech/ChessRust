# Test Stability & Regression Qualification Report (`UX-FINAL`)

## 1. Investigation of Reported Task 22 Concurrent WebSocket Timeouts

During UX-10 integration (`evidence/ux_10/pg22check.log` line 297 and `pg22again.log` line 310), `scripts/task22-server.py` raised `TimeoutError: timed out while waiting for handshake response` inside `websockets/sync/client.py:95` (`open_timeout=6`) while Playwright suites ran in parallel, and passed on a subsequent single attempt (`pg22idle.log`), leading the prior report to hypothesize browser concurrency contention.

### Root Cause Established via Controlled Experiments (Not Environmental Contention Alone)

Running the **unmodified** `scripts/task22-server.py` against `target/release/chess-server.exe` **5 consecutive times strictly at idle** reproduced the failure **4 out of 5 times**:

| Run (Unmodified `task22-server.py` at Idle) | Outcome | Failing Line / Function | Elapsed (s) |
|---|---|---|---|
| `iso_run=1` | PASS | — | 31.90 |
| `iso_run=2` | FAIL (`TimeoutError`) | Line 297 (`socket_closed`) | 30.95 |
| `iso_run=3` | FAIL (`TimeoutError`) | Line 296 (`socket_closed`) | 30.93 |
| `iso_run=4` | FAIL (`TimeoutError`) | Line 295 (`socket_closed`) | 30.63 |
| `iso_run=5` | FAIL (`TimeoutError`) | Line 286 (`socket_rejected`, `protocol="unsupported"`) | 15.82 |

Three controlled diagnostics pinpointed the exact mechanism:
1. **Wire trace (`probe_t22_ring.log` & `probe_ws_cause.py`)**: TCP connect and TLS handshake succeeded in `<20 ms`, and `SSLSocket.sendall()` returned in `0.000 s` sending `GET /v1/ws...`, yet `websockets.sync.client`'s background reader thread received no HTTP response for `6.000 s` until `open_timeout=6` fired — even on synchronous 400 rejection endpoints that do zero database work.
2. **Server verification via `websockets.asyncio.client` (TLS 1.3 enabled)**: Running the exact same rapid WebSocket rejection/close/command sequences using single-threaded `websockets.asyncio.client.connect` against unmodified `chess-server.exe` across **5 fresh PostgreSQL 16.16 clusters** passed **5 / 5** in `0.015 s – 0.032 s` per 11-connection batch (zero stalls). Real Chromium `WebSocket` connections in `browser()` likewise passed consistently over TLS 1.3.
3. **TLS 1.3 post-handshake mechanism (`client.tls.maximum_version = ssl.TLSVersion.TLSv1_2`)**: Suppressing TLS 1.3 (which emits post-handshake `NewSessionTicket` records immediately after handshake completion) on the unmodified `websockets.sync.client` test client passed **5 / 5** (`25.34 s – 25.98 s`, zero stalls).

**Confirmed Root Cause:** Python `websockets 16.0` (`websockets/sync/connection.py:138`) starts a daemon `recv_events_thread` calling `SSLSocket.recv()` *before* the calling thread calls `SSLSocket.sendall()` in `handshake()`. On Windows CPython 3.12 + OpenSSL 3 against `rustls` TLS 1.3 post-handshake session tickets, unsynchronized concurrent `recv()` + `sendall()` on the same `ssl.SSLSocket` (not thread-safe in CPython `ssl`) stalls the client read/write pipeline ~80% of the time even at idle. Thus `evidence/ux_10`'s single idle pass (`pg22idle.log`) was probabilistic luck rather than immunity from the defect. Server concurrency architecture (`tokio::task::spawn_blocking` for Argon2id behind `Semaphore(4)`, `Semaphore(100)` for WS upgrades, `PgPool` bounds) showed no defect.

### Corrective Fix & Controlled Verification

Replaced `websockets.sync.client.connect` in [scripts/task22-server.py](../../scripts/task22-server.py) with `_AsyncWsAdapter` over `websockets.asyncio.client.connect` on a dedicated daemon `asyncio` event loop thread — keeping **full TLS 1.3**, **exact `open_timeout=6` and `close_timeout=2`**, and **all server/client assertions 100% unchanged** (also protecting `scripts/task23-server.py`, which imports `Client.ws` from `task22-server.py`):

- **Fixed Task 22 Isolated (5 / 5 PASS)**: `30.62 s`, `31.32 s`, `30.83 s`, `31.03 s`, `30.66 s` (`exit=0`).
- **Fixed Task 22 Concurrent with Chromium `task27-browser.py` (3 / 3 PASS)**: `29.51 s`, `33.75 s`, `31.40 s` (`exit=0`).
- **Fixed Task 23 (`task23-server.py` on PG 16.16) (1 / 1 PASS)**: `71.35 s` (`exit=0`, `132` WSS command-to-ACK samples `p50=2.52 ms`, `p95=4.62 ms`, `p99=12.22 ms`).

## 2. Host OS Locale Finding (`vi-VN` vs `en-US`)

During Batch 2 on this Windows 11 workstation (whose OS UI language is `vi-VN`):
- Running `scripts/task27-browser.py target/ux-audit/site installed` (`channel="chromium"`) and `scripts/ux-layout.py` (`--load-extension` in `zoom()`) bare launched full Chrome/Chromium, which inherits Windows OS locale `vi-VN` (unlike `chrome-headless-shell` / `new_context()`, which default to `en-US`).
- Because Phase F completed Vietnamese translation of `#install-status` (`"Đã cài bản ngoại tuyến"`) and `#practice-game` `"Lật bàn cờ"`, the application accurately adapted to `vi-VN`, failing the hardcoded English selectors (`"Offline copy installed"`, `"Flip board"`) in those two canonical test scripts.
- Keeping canonical `scripts/task16-browser.py` and `scripts/task27-browser.py` unmodified and running both suites with `locale="en-US"` on `launch_persistent_context` (matching Ubuntu `en-US` CI in `.github/workflows/web.yml`) passed cleanly: `task27_installed_enus=0`, `ux_layout_enus=0`.

## 3. Complete Local Quality Gate Matrix

| Gate | Command | Exit | Duration (s) | Notes |
|---|---|---:|---:|---|
| Spec & Links | `python -B tools/check_spec.py` | 0 | 1.74 | 7 schemas, 30 tasks, 120 IDs, all Markdown links |
| Diff Hygiene | `git diff --check` | 0 | 0.06 | Zero whitespace defects |
| Workspace Format | `cargo fmt --all -- --check` | 0 | 0.66 | Clean |
| Tauri Format | `cargo fmt --manifest-path src-tauri/Cargo.toml -- --check` | 0 | 0.13 | Clean |
| Workspace Check | `cargo check --workspace --all-targets --locked` | 0 | 0.61 | Clean |
| Workspace Clippy | `cargo clippy --workspace --all-targets --locked -- -D warnings` | 0 | 0.56 | Zero warnings |
| Workspace Tests | `cargo test --workspace --locked` | 0 | 9.59 | Standard + Chess960 + UI + bot + core tests |
| Native Store Tests | `cargo test -p chess-store --features native --locked` | 0 | 1.07 | `redb` atomic storage & rollback |
| WASM Client Check | `cargo check -p chess-core -p chess-bot -p chess-store -p chess-connect -p chess-ui --target wasm32-unknown-unknown --locked` | 0 | 0.31 | Clean |
| WASM UI Clippy | `cargo clippy -p chess-ui --features web --all-targets --target wasm32-unknown-unknown --locked -- -D warnings` | 0 | 0.49 | Zero warnings |
| WASM Worker Clippy | `cargo clippy -p chess-bot --bin compat-worker --no-default-features --features web-worker --target wasm32-unknown-unknown --locked -- -D warnings` | 0 | 0.22 | Zero warnings |
| Worker Wire Parity | `cargo build --locked -p chess-bot --example task9_wire --example task10_policy` + `task9-wire.py` + `task10-wire.py` | 0 | 2.20 | Wire schemas & parity verified |
| Purity Audit | `python -B scripts/task1-purity.py --dist target/ux-audit-dist` | 0 | 0.11 | Zero non-Rust UI logic or unauthorized JS |
| Crate Graph Audit | `python -B scripts/task22-graph.py` | 0 | 1.32 | Clean DAG boundaries, no server in WASM |
| Dependency Reachability | `cargo tree` (`chess-server`, `chess-ui`, `chess-bot` worker) | 0 | 0.60 | Zero boundary leakage |
| Secret & Unsafe Hygiene | `git grep` secret patterns & `unsafe` / `extern "C"` | 0 | 0.05 | Zero matches in `crates/` & `src-tauri/src/` |
| Brand Asset Manifest | `python -B scripts/brand.py --check` | 0 | 0.12 | All 34 SHA-256 digests match |
| Packaged PWA Icons | `python -B scripts/ux-icons.py target/ux-audit/site` | 0 | 0.30 | Manifest, icons, SW cache valid |
| Tauri Compile/Lint/Test | `cargo check/clippy/test --manifest-path src-tauri/Cargo.toml --target x86_64-pc-windows-msvc --locked` | 0 | 17.61 | Pre-audit `gen/`/`permissions/` snapshot restored cleanly afterward |
| Task 21 Study Browser | `python -B -u scripts/task21-browser.py target/ux-audit-dist <out>` | 0 | 5.55 | Offline Study & Explorer |
| Milestone Arena | `python -B -u scripts/milestone-browser.py arena target/ux-audit-dist <out>` | 0 | 93.84 | Standard & Chess960 timed AI + hotseat |
| Milestone Board | `python -B -u scripts/milestone-browser.py board target/ux-audit-dist <out>` | 0 | 10.29 | Shared board invariant matrix |
| Task 19 Browser | `python -B -u scripts/task19-browser.py target/ux-audit-dist <out>` | 0 | 25.85 | Universe profiles & recursive navigation |
| Task 20 Browser | `python -B -u scripts/task20-browser.py target/ux-audit-dist <out>` | 0 | 7.76 | Offline Review, Study, Trainer, backup |
| Task 27 PWA (`standard`) | `python -B -u scripts/task27-browser.py target/ux-audit/site` | 0 | 63.00 | COOP/COEP, offline restart, perf budgets |
| Task 27 PWA (`installed`) | `scripts/task27-browser.py target/ux-audit/site installed` (`en-US`) | 0 | ~15.0 | Cold launch without HTTPS listener (`vi-VN` host note above) |
| UX Layout & 200% Zoom | `scripts/ux-layout.py target/ux-audit-dist <out>` (`en-US`) | 0 | ~14.0 | All widths + 200% zoom (`vi-VN` host note above) |
| UX Preferences (EN/VI) | `python -B -u scripts/ux-preferences.py target/ux-audit-dist <out>` | 0 | 5.54 | Themes, palettes, languages, reduced motion |
| UX Navigation | `python -B -u scripts/ux-navigation.py target/ux-audit-dist <out>` | 0 | 12.54 | Hash routing, focus restoration, mobile drawer |
| UX Board & Promotion | `python -B -u scripts/ux-board.py target/ux-audit-dist <out>` | 0 | 3.22 | Promotion modal & keyboard cancel |
| UX Motion & Castling | `python -B -u scripts/ux-motion.py target/ux-audit-dist target/ux/f4b <out>` | 0 | 5.97 | Special move & frame-budget check |
| UX Review (EN/VI) | `python -B -u scripts/ux-review.py target/ux-audit-dist <out>` | 0 | 9.38 | Cancellation, resume, filtering, Vietnamese |
| UX Study | `python -B -u scripts/ux-study.py target/ux-audit-dist <out>` | 0 | 2.25 | Keyboard variation tree & PGN roundtrip |
| UX Recovery | `python -B -u scripts/ux-recovery.py target/ux-audit-dist <out> <backup>` | 0 | 9.90 | IndexedDB transaction abort & FSRS recovery |
| UX Availability | `python -B -u scripts/ux-availability.py target/ux-audit-dist <out>` | 0 | 3.19 | Preview availability notice & disabled states |
| UX Qualify Summary | `python -B scripts/ux-qualify.py target/ux-audit/site <t27_utf8> <bundles>` | 0 | ~0.2 | UI Brotli `863,078 B` <= `870,400 B` |
| Task 22 PG 16 (5x Iso + 3x Conc) | `scripts/task22-server.py` (fixed) + `PG 16.16` | 0 | ~31/run | 8 / 8 consecutive passes |
| Task 23 PG 16 Authoritative | `scripts/task23-server.py` + `PG 16.16` | 0 | 71.35 | 132 WSS ops `p95=4.62 ms`, Elo ledger, failover |
| `cargo-audit` / `cargo-deny` | Not installed locally | — | — | Verified in GitHub Actions `security.yml` |
