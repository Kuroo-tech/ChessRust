#!/usr/bin/env bash
set -euo pipefail
[[ $# == 1 ]]
# Hash the actual authoring inputs, including working-copy changes, with stable paths.
source_hash=$(rg --files crates/chess-core/src crates/chess-bot/src | LC_ALL=C sort |
    xargs sha256sum |
    cat - <(sha256sum Cargo.toml Cargo.lock rust-toolchain.toml         crates/chess-core/Cargo.toml crates/chess-bot/Cargo.toml         crates/chess-bot/examples/task12_corpus.rs scripts/task12-generate.sh) |
    sha256sum | cut -d ' ' -f 1)
cargo run --release --locked -p chess-bot --example task12_corpus -- "$1" "$source_hash" "$(rustc -vV)"
sha256sum "$1/manifest.json" | cut -d ' ' -f 1 > "$1/manifest.sha256"
