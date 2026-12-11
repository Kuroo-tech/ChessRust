#!/usr/bin/env bash
set -euo pipefail
py=/home/ubuntu/Projects/chessrust-venv/bin/python
record() { "$py" -B scripts/task8-evidence.py record "$@"; }
client=(-p chess-core -p chess-bot -p chess-store -p chess-connect -p chess-ui)
wasm_features=chess-ui/web,chess-bot/web-worker,chess-bot/pgn-spike
data=target/task8-data
probe=target/release/examples/task6_scalar

case "$1" in
  core)
    record diff git diff --check
    record fmt cargo fmt --all -- --check
    record check cargo check --workspace --all-targets --locked
    record clippy cargo clippy --workspace --all-targets --locked -- -D warnings
    record workspace-test cargo test --workspace --locked
    record wasm-check cargo check "${client[@]}" --target wasm32-unknown-unknown --locked
    record spec-final "$py" -B tools/check_spec.py
    record profiles bash scripts/task1-gates.sh
    record shell-linux cargo check --manifest-path src-tauri/Cargo.toml --all-targets --locked
    for target in x86_64-pc-windows-gnu aarch64-linux-android x86_64-linux-android; do
      record "$target" cargo check -p chess-core -p chess-bot --target "$target" --locked
    done
    ;;
  build)
    record trunk trunk build --release --locked --dist target/task8-dist
    if [[ -f target/task8-dist/.trunk-lock ]]; then
      mv target/task8-dist/.trunk-lock "$data/trunk-build.lock"
    fi
    record native-build cargo build --release --locked -p chess-bot --example task6_scalar --example task8_eval
    record wasm-build cargo build --release --locked -p chess-bot --example task6_scalar --target wasm32-unknown-unknown --features web-worker
    record bindings wasm-bindgen --target web --out-dir "$data/worker" target/wasm32-unknown-unknown/release/examples/task6_scalar.wasm
    record android-build-final env CARGO_TARGET_X86_64_LINUX_ANDROID_LINKER="$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64/bin/x86_64-linux-android24-clang" cargo build --release --locked -p chess-bot --example task6_scalar --target x86_64-linux-android
    record metadata cargo metadata --format-version 1 --no-deps --locked
    record graphs bash scripts/task8-gates.sh graphs
    ;;
  graphs)
    cargo tree --locked -p chess-bot -e normal --target x86_64-unknown-linux-gnu
    cargo tree --locked -p chess-ui -p chess-bot -e normal --target wasm32-unknown-unknown --features "$wasm_features" > "$data/wasm-tree.log"
    test -s "$data/wasm-tree.log"
    if rg 'chess-server|sqlx|redb|tauri' "$data/wasm-tree.log"; then exit 1; fi
    cat "$data/wasm-tree.log"
    git diff --exit-code fad6c6c -- Cargo.toml Cargo.lock ':(glob)**/Cargo.toml' src-tauri index.html Trunk.toml docs/purity-exceptions.md
    find target/task8-dist -type f -printf '%P\n' | sort
    ! rg -l 'task8_eval|task8-reference|nnue-unavailable' target/task8-dist -g '*.html' -g '*.js'
    ;;
  benchmark)
    record bundle-before node scripts/task1-bundles.mjs target/task8-before
    record bundle node scripts/task1-bundles.mjs target/task8-dist
    record probe-sizes node scripts/task6-size.mjs "$data/scalar-before" "$probe" "$data"/worker{,-before}/task6_scalar_bg.wasm
    record native-before taskset -c 0 /usr/bin/time -v "$data/scalar-before" benchmark 30
    record native taskset -c 0 /usr/bin/time -v "$probe" benchmark 30
    record browser-before taskset -c 0 "$py" -B scripts/task6-browser.py "$data/scalar-before" "$data/worker-before"
    record browser taskset -c 0 "$py" -B scripts/task6-browser.py "$probe" "$data/worker"
    record production-browser-before taskset -c 0 "$py" -B scripts/task1-browser.py --dist target/task8-before --samples 30
    record production-browser taskset -c 0 "$py" -B scripts/task1-browser.py --dist target/task8-dist --samples 30
    record android-runtime bash scripts/task8-gates.sh android
    ;;
  android)
    : "${TASK8_ANDROID_SERIAL:=emulator-5554}"
    device=(adb -s "$TASK8_ANDROID_SERIAL")
    remote=/data/local/tmp/chessrust-task8-scalar
    trap '"${device[@]}" shell rm -f "$remote"' EXIT
    "${device[@]}" shell getprop ro.product.model
    "${device[@]}" shell getprop ro.build.version.sdk
    "${device[@]}" shell getprop ro.product.cpu.abi
    "${device[@]}" push target/x86_64-linux-android/release/examples/task6_scalar "$remote"
    "${device[@]}" shell chmod 700 "$remote"
    "${device[@]}" shell "$remote" > "$data/android-trace.log"
    "$probe" > "$data/host-trace.log"
    cmp "$data/android-trace.log" "$data/host-trace.log"
    sha256sum "$data/android-trace.log" target/x86_64-linux-android/release/examples/task6_scalar
    "${device[@]}" shell dumpsys thermalservice | sed -n '1,14p'
    echo 'Process launch and zero-node probe, 30 samples'
    fen='rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1'
    "${device[@]}" shell "for sample in \$(seq 30); do toybox time -p $remote probe standard '$fen' 0 0 >/dev/null || exit 1; done"
    "${device[@]}" shell toybox time -v "$remote" benchmark 30
    ;;
  *) exit 2 ;;
esac
