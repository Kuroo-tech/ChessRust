#!/usr/bin/env bash
set -uo pipefail
run=target/task16
py=/home/ubuntu/Projects/chessrust-venv/bin/python
dist=target/task16-dist
mkdir -p "$run/commands"
failed=0
record() {
    local name=$1 start end code
    shift
    start=$(date +%s%3N)
    printf '%q ' "$@" > "$run/commands/$name.cmd"
    "$@" > "$run/$name.log" 2>&1
    code=$?
    end=$(date +%s%3N)
    printf '%s\n%s\n' "$code" "$((end-start))" > "$run/commands/$name.status"
    printf '%s exit %s\n' "$name" "$code"
    if ((code)); then
        tail -n 28 "$run/$name.log"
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
        record web cargo clippy -p chess-ui --no-default-features --features web --target wasm32-unknown-unknown --locked -- -D warnings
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
            record sizes-before node scripts/task1-bundles.mjs target/task15-dist
            record sizes-after node scripts/task1-bundles.mjs "$dist"
        fi
        ;;
    fixture)
        record fixture-build cargo build -p chess-ui --example task16_transitions --features web --target wasm32-unknown-unknown --release --locked
        if ((failed == 0)); then
            record fixture-bindings wasm-bindgen --target web --out-dir "$run/fixture" target/wasm32-unknown-unknown/release/examples/task16_transitions.wasm
        fi
        ;;
    browser)
        record matrix "$py" -B -u scripts/task16-browser.py "$dist" "$run/fixture" evidence/task_16/screenshots
        record preserved-replay "$py" -B -u scripts/task12-browser.py "$dist"
        record preserved-practice "$py" -B -u scripts/task11-browser.py "$dist"
        ;;
    parity)
        record parity-native cargo build --release --locked -p chess-bot --example task3_parity --example task4_parity
        record parity-wasm cargo build --release --locked -p chess-bot --example task3_parity --example task4_parity --features web-worker --target wasm32-unknown-unknown
        if ((failed == 0)); then
            for number in 3 4; do
                record "task$number-bindings" wasm-bindgen --target web --out-dir "$run/parity-$number"                     "target/wasm32-unknown-unknown/release/examples/task${number}_parity.wasm"
                record "task$number-parity" "$py" -B "scripts/task$number-parity.py"                     "target/release/examples/task${number}_parity" "$run/parity-$number"
            done
        fi
        ;;
    storage)
        record rich cargo run --release -p chess-store --features native --example task15_repository --locked -- "$run/rich.json"
        if ((failed == 0)); then
            record schema-parity "$py" -B scripts/task15-schema-parity.py target/release/examples/task15_repository "$run/rich.json"
        fi
        ;;
    shell)
        record shell-fmt cargo fmt --manifest-path src-tauri/Cargo.toml -- --check
        record shell cargo check --manifest-path src-tauri/Cargo.toml --all-targets --locked
        record shell-graph cargo tree --manifest-path src-tauri/Cargo.toml --locked -e features
        record shell-ipc bash scripts/task15-ipc.sh
        ;;
    *) exit 2 ;;
esac
exit "$failed"
