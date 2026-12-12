# ChessRust

ChessRust is a local-first chess application with a shared Rust rules engine for Standard and Chess960. Tasks 1–21 cover the offline application. The Windows milestone audit verified the production browser build, native redb storage, and Tauri compilation. Installed offline launch and packaged runtime qualification are scheduled for Tasks 27 and 29. [Offline milestone audit](docs/offline-milestone.md)

## Play and study offline

- Play the local AI or share a board in hotseat mode. Use clocks, board rotation, manual arrows, and eligible premoves. Local games are unrated and require no account.
- Browse fictional bot profiles, follow their simulated game history from one opponent to another, and view statistics from local play.
- Review saved games with the local engine, save and edit variations, and practice with an FSRS trainer that supports grade corrections.
- Create a Study from a saved game, PGN, or custom FEN. Add notes and tags, edit legal branches, and export original and annotated PGN. Opening Explorer counts mainline positions and moves from your library or the verified simulated corpus, with source filters and finished-game denominators.
- Use the Library to import PGN and export or restore a portable local backup. The browser uses IndexedDB, and the native storage adapter uses redb.

World Explorer is disabled because no compatible licensed dataset or qualified opt-in provider is configured. The local Opening Explorer works offline. The shipped engine uses scalar WASM and handcrafted evaluation. NNUE, SIMD and threaded engine profiles, advanced WDL, Great and Brilliant classifications, and Syzygy are unqualified in this milestone. [Evaluation evidence](evidence/task_8/report.md) · [Runtime evidence](evidence/task_9/report.md) · [Review evidence](evidence/task_13/report.md) · [Study evidence](evidence/task_21/report.md)

## Build and test locally

Use the Rust toolchain pinned in [rust-toolchain.toml](rust-toolchain.toml), Trunk 0.22.2, and Git. The browser build uses `wasm32-unknown-unknown`. Python with `jsonschema` and Playwright Chromium is used for development tests. Node.js is used to measure bundle sizes.

```sh
rustup target add wasm32-unknown-unknown
cargo install trunk --locked --version 0.22.2
trunk serve --locked
```

Open the loopback address printed by Trunk. Use `trunk build --release --locked --dist target/offline-dist` for a production build. Run the same locked Rust gates on Windows or Linux.

```sh
git diff --check
cargo fmt --all -- --check
cargo check --workspace --all-targets --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo test -p chess-store --features native --locked
cargo check -p chess-core -p chess-bot -p chess-store -p chess-connect -p chess-ui --target wasm32-unknown-unknown --locked
```

On Windows, the audit uses the Python environment outside the checkout at `C:\Projects\chessrust-venv\Scripts\python.exe`. Run these commands from the repository root.

```powershell
& C:/Projects/chessrust-venv/Scripts/python.exe -B tools/check_spec.py
& C:/Projects/chessrust-venv/Scripts/python.exe -B -u scripts/task21-browser.py target/offline-dist target/offline-study
```

On Linux, use an external environment that has `jsonschema` and Playwright Chromium installed. Point the command at that environment's Python.

```sh
PYTHON=../chessrust-venv/bin/python
"$PYTHON" -B tools/check_spec.py
"$PYTHON" -B -u scripts/task21-browser.py target/offline-dist target/offline-study
```

The audited production build measured **813.3 KiB Brotli** for the UI WASM and **1.05 MiB Brotli** for all WASM files. The Windows Chromium sweep verified keyboard workflows and viewports from 320 to 1440 CSS px, with zero unauthorized network requests. [Audit and bundle details](docs/offline-milestone.md)

## Architecture and next milestones

| Component | Responsibility |
| --- | --- |
| `chess-core` | Shared rules, clocks, game records, notation, variation trees, FSRS, and rating types |
| `chess-bot` | Rust engine, local bot policy, Review, and the compatibility WASM worker |
| `chess-store` | IndexedDB and redb repository, portable backup, and local indexes |
| `chess-ui` | Leptos client with a shared board and local workflows |
| `chess-connect` | Client connectivity boundary, reserved for the online work |
| `chess-server` | Rust server workspace package, ahead of account and service implementation |
| `src-tauri` | Thin native shell with scoped local storage IPC |

Task 22 begins the online milestone with the server, accounts, authentication, and PostgreSQL. Official ranked play, account Elo, and signed correspondence require the later online tasks. Task 27 is independently eligible on the offline branch and addresses PWA installation and update safety. [Task dependency graph](TASKS/tasks_manifest.json)
