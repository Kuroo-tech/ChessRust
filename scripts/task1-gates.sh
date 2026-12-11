#!/usr/bin/env bash
set -euo pipefail
host_features=chess-core/pgn-spike,chess-store/native,chess-server/postgres-spike
wasm_features=chess-ui/web,chess-bot/web-worker,chess-bot/pgn-spike
client=( -p chess-core -p chess-bot -p chess-store -p chess-connect -p chess-ui )

git diff --check
git diff --cached --check
cargo fmt --all -- --check
cargo fmt --manifest-path src-tauri/Cargo.toml -- --check
cargo check --workspace --all-targets --locked --features "$host_features"
cargo clippy --workspace --all-targets --locked --features "$host_features" -- -D warnings
cargo test --workspace --locked --features "$host_features"
cargo check "${client[@]}" --target wasm32-unknown-unknown --all-targets --locked --features "$wasm_features"
cargo clippy "${client[@]}" --target wasm32-unknown-unknown --locked --features "$wasm_features" -- -D warnings
