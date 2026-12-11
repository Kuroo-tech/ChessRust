#!/usr/bin/env bash
# Run from the root of a disposable checkout at 34fc7e0 with the Task 7 evidence available.
set -euo pipefail
python_path="${CHESSRUST_BENCH_PYTHON:-/home/ubuntu/Projects/chessrust-venv/bin/python}"
cpu="${CHESSRUST_BENCH_CPU:-0}"
stage="${1:-}"
out="${CHESSRUST_BENCH_DIR:-target/task7-local}"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/target/task7-release}"
mkdir -p "$out"

build() {
    local example="$1" bindings="$2"
    cargo build --release --locked -p chess-bot --example "$example"
    cargo build --release --locked -p chess-bot --example "$example" --features web-worker --target wasm32-unknown-unknown
    wasm-bindgen --target web --out-dir "$bindings" "$CARGO_TARGET_DIR/wasm32-unknown-unknown/release/examples/$example.wasm"
}

case "$stage" in
    scalar)
        build task6_scalar "$out/worker"
        /usr/bin/time -v taskset -c "$cpu" "$CARGO_TARGET_DIR/release/examples/task6_scalar" benchmark 30 > "$out/scalar-native.csv" 2> "$out/scalar-native-rss.log"
        taskset -c "$cpu" "$python_path" -B scripts/task6-browser.py "$CARGO_TARGET_DIR/release/examples/task6_scalar" "$out/worker" --samples 30 > "$out/scalar-browser.log" 2>&1
        ;;
    ablation)
        gzip -dc evidence/task_7/search-ablation.patch.gz | git apply --check
        gzip -dc evidence/task_7/search-ablation.patch.gz | git apply
        trap 'gzip -dc evidence/task_7/search-ablation.patch.gz | git apply --reverse' EXIT
        cargo test -p chess-bot --locked > "$out/candidate-tests.log" 2>&1
        build task7_search "$out/candidate-worker"
        sed -e 's/task6_scalar/task7_search/g' -e 's/1 + 6 \* (args.samples + 1)/1 + 36 * (args.samples + 1)/' scripts/task6-browser.py > "$out/browser.py"
        taskset -c "$cpu" "$CARGO_TARGET_DIR/release/examples/task7_search" > "$out/candidate-parity.log"
        /usr/bin/time -v taskset -c "$cpu" "$CARGO_TARGET_DIR/release/examples/task7_search" benchmark 30 > "$out/candidate-native.csv" 2> "$out/candidate-native-rss.log"
        taskset -c "$cpu" "$python_path" -B "$out/browser.py" "$CARGO_TARGET_DIR/release/examples/task7_search" "$out/candidate-worker" --samples 30 > "$out/candidate-browser.log" 2>&1
        taskset -c "$cpu" "$CARGO_TARGET_DIR/release/examples/task7_search" games > "$out/matches.csv"
        ;;
    selective)
        gzip -dc evidence/task_7/selective-parity.patch.gz | git apply --check
        gzip -dc evidence/task_7/selective-parity.patch.gz | git apply
        trap 'gzip -dc evidence/task_7/selective-parity.patch.gz | git apply --reverse' EXIT
        build task7_search "$out/selective-worker"
        sed 's/task6_scalar/task7_search/g' scripts/task6-browser.py > "$out/browser-selective.py"
        taskset -c "$cpu" "$python_path" -B "$out/browser-selective.py" "$CARGO_TARGET_DIR/release/examples/task7_search" "$out/selective-worker" --samples 0 > "$out/selective-browser.log" 2>&1
        ;;
    *) printf 'Usage: %s scalar|ablation|selective\n' "$0" >&2; exit 2 ;;
esac
