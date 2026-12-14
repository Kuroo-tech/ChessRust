# Reproduce Task 1 from the repository root

Rust toolchain and targets come from `rust-toolchain.toml`. Historical Task 1 used Trunk 0.21.14 and wasm-bindgen 0.2.130 (current `.github/workflows/web.yml` uses Trunk 0.22.2). In the Codex Cloud instance, set up its writable tool cache before running the commands.

```bash
export CARGO_HOME=/workspace/.chessrust-tools/cargo
export RUSTUP_HOME=/workspace/.chessrust-tools/rustup
export PATH="$CARGO_HOME/bin:$PATH"
export XDG_CACHE_HOME=/workspace/.chessrust-tools/cache
unset NO_COLOR
```

Dev tools used here are Python 3.12 with jsonschema 4.26.0, Playwright 1.62.0 and websockets 16.0, Chromium 156, Node 24, OpenSSL for a disposable TLS fixture, Cargo Audit 0.22.1 and Docker for the optional isolated DB probe. Use a local Docker socket or adapt the recorded DB command for an authorized disposable DB.

```bash
python3 tools/check_spec.py
python3 scripts/task1-diff.py
bash scripts/task1-gates.sh
cargo test -p chess-store --features native --locked --test process_kill -- --nocapture
trunk build --release --locked
python3 scripts/task1-browser.py --samples 30
bash scripts/task1-ablation.sh
node scripts/task1-bundles.mjs dist target/task1-ablation
python3 scripts/task1-deps.py
python3 scripts/task1-purity.py
cargo audit --file Cargo.lock --json
cargo audit --file src-tauri/Cargo.lock --json --no-fetch
cargo build --workspace --locked --features chess-core/pgn-spike,chess-store/native,chess-server/postgres-spike
python3 scripts/task1-server.py
bash scripts/task1-postgres.sh
python3 scripts/task1-evidence.py validate
```

The server test creates temporary local TLS material, trusts only that test certificate, checks hostname and deletes the material after use. The database uses a pinned image, a temporary data directory and a random loopback port. Neither requires production credentials.

The evidence tail preserves command outcomes and raw media statistics. Replay the command with the same tool and profile versions when comparing results. Browser cold samples are fresh isolated contexts and warm samples are same-context reloads, each on loopback. Startup is navigation to Leptos mount. Handshake is browser Worker construction to receipt of the successful reply, with an unknown-version rejection also asserted. Neither is PWA time-to-interactive or a product performance claim. Files in `dist/` are generated and ignored by Git.
