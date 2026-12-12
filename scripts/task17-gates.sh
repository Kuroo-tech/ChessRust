#!/usr/bin/env bash
set -uo pipefail
py=/home/ubuntu/Projects/chessrust-venv/bin/python
run=target/task17
dist=target/task17-dist
mkdir -p "$run/commands"
failed=0
record() {
    local name=$1 start end code
    shift
    start=$("$py" -c 'import time; print(time.monotonic_ns() // 1_000_000)')
    printf '%q ' "$@" > "$run/commands/$name.cmd"
    "$@" > "$run/$name.log" 2>&1
    code=$?
    end=$("$py" -c 'import time; print(time.monotonic_ns() // 1_000_000)')
    printf '%s\n%s\n' "$code" "$((end-start))" > "$run/commands/$name.status"
    printf '%s exit %s\n' "$name" "$code"
    if ((code)); then
        tail -n 35 "$run/$name.log"
        failed=1
    fi
}

case "${1:-}" in
    core)
        record diff git diff --check
        record fmt cargo fmt --all -- --check
        record check cargo check --workspace --all-targets --locked
        record clippy cargo clippy --workspace --all-targets --locked -- -D warnings
        record test cargo test --workspace --locked
        record wasm cargo check -p chess-core -p chess-bot -p chess-store -p chess-connect -p chess-ui --target wasm32-unknown-unknown --locked
        record web cargo clippy -p chess-ui --all-targets --no-default-features --features web --target wasm32-unknown-unknown --locked -- -D warnings
        record worker cargo check -p chess-bot --bin compat-worker --no-default-features --features web-worker --target wasm32-unknown-unknown --locked
        record native cargo test -p chess-store --features native --locked
        record spec "$py" -B tools/check_spec.py
        ;;
    build)
        record trunk trunk build --release --locked --dist "$dist"
        if ((failed == 0)); then
            rm -f "$dist/.trunk-lock"
            record purity "$py" -B scripts/task1-purity.py --dist "$dist"
            record graph-web cargo tree -p chess-ui --target wasm32-unknown-unknown --features web --locked -e features
            record graph-worker cargo tree -p chess-bot --target wasm32-unknown-unknown --features web-worker --locked -e features
            record metadata cargo metadata --locked --format-version 1 --no-deps
            record sizes-before node scripts/task1-bundles.mjs target/task16-dist
            record sizes-after node scripts/task1-bundles.mjs "$dist"
        fi
        ;;
    fixtures)
        record trace-native cargo build -p chess-ui --example task17_trace --release --locked
        record trace-wasm cargo build -p chess-ui --example task17_trace --features web --target wasm32-unknown-unknown --release --locked
        record trace-bindings wasm-bindgen --target web --out-dir "$run/trace" target/wasm32-unknown-unknown/release/examples/task17_trace.wasm
        record fixture-build cargo build -p chess-ui --example task16_transitions --features web --target wasm32-unknown-unknown --release --locked
        record fixture-bindings wasm-bindgen --target web --out-dir "$run/fixture" target/wasm32-unknown-unknown/release/examples/task16_transitions.wasm
        ;;
    browser)
        mkdir -p "$run/screenshots"
        record e2e "$py" -B -u scripts/task17-browser.py "$dist" target/task16-dist "$run/trace" target/release/examples/task17_trace
        record layout "$py" -B -u scripts/task16-browser.py "$dist" "$run/fixture" "$run/screenshots" --interactive-input
        record preserved-replay "$py" -B -u scripts/task12-browser.py "$dist"
        record preserved-practice "$py" -B -u scripts/task11-browser.py "$dist"
        ;;
    shell)
        record shell-fmt cargo fmt --manifest-path src-tauri/Cargo.toml -- --check
        record shell env TAURI_CONFIG="{\"build\":{\"frontendDist\":\"$PWD/$dist\"}}" cargo check --manifest-path src-tauri/Cargo.toml --all-targets --locked
        record shell-graph cargo tree --manifest-path src-tauri/Cargo.toml --locked -e features
        record shell-ipc bash scripts/task15-ipc.sh
        ;;
    platform)
        for target in x86_64-pc-windows-gnu aarch64-linux-android x86_64-linux-android; do
            record "$target" cargo check -p chess-ui -p chess-store --features chess-store/native --target "$target" --locked
        done
        record postgres bash scripts/task11-gates.sh postgres-local
        record environment bash scripts/task11-gates.sh environment
        ;;
    *) exit 2 ;;
esac
exit "$failed"
