#!/usr/bin/env bash
set -euo pipefail
py=/home/ubuntu/Projects/chessrust-venv/bin/python
record() { "$py" -B scripts/task10-record.py "$@"; }
client=(-p chess-core -p chess-bot -p chess-store -p chess-connect -p chess-ui)
dist=target/task10-dist
case "$1" in
  core)
    record diff git diff --check
    record fmt cargo fmt --all -- --check
    record check cargo check --workspace --all-targets --locked
    record clippy cargo clippy --workspace --all-targets --locked -- -D warnings
    record workspace-test cargo test --workspace --locked
    record wasm-client cargo check "${client[@]}" --target wasm32-unknown-unknown --locked
    record spec "$py" -B tools/check_spec.py
    record profiles bash scripts/task1-gates.sh
    record compat-feature cargo check -p chess-bot --bin compat-worker --target wasm32-unknown-unknown --no-default-features --features web-worker --locked
    record ui-feature cargo check -p chess-ui --bin chess-ui --target wasm32-unknown-unknown --no-default-features --features web --locked
    for target in x86_64-pc-windows-gnu aarch64-linux-android x86_64-linux-android; do
      record "$target" cargo check -p chess-core -p chess-bot --target "$target" --locked
    done
    ;;
  web)
    record trunk trunk build --release --locked --dist "$dist"
    mv "$dist"/.trunk-lock target/task10/trunk-lock
    record artifacts-baseline node scripts/task1-bundles.mjs target/task9-dist
    record artifacts node scripts/task1-bundles.mjs "$dist"
    record metadata cargo metadata --format-version 1 --no-deps --locked
    record graph-ui cargo tree -p chess-ui --target wasm32-unknown-unknown --no-default-features --features web -e normal --locked
    record graph-worker cargo tree -p chess-bot --target wasm32-unknown-unknown --no-default-features --features web-worker -e normal --locked
    record graph-server cargo tree -p chess-server --locked -e normal
    record purity "$py" -B scripts/task1-purity.py --dist "$dist"
    record tools-build cargo build --release --locked -p chess-bot --example task9_wire --example task10_policy
    record wire "$py" -B scripts/task10-wire.py target/release/examples/task10_policy
    record wire-regression "$py" -B scripts/task9-wire.py target/release/examples/task9_wire
    ;;
  browser)
    record browser taskset -c 1 "$py" -B scripts/task10-browser.py "$dist" target/release/examples/task10_policy
    record browser-regression taskset -c 1 "$py" -B scripts/task9-browser.py --dist "$dist" --samples 30
    ;;
  calibrate)
    for runtime in native compat; do
      input=target/release/examples/task10_policy
      if [[ "$runtime" == compat ]]; then input="$dist"; fi
      record "calibration-$runtime" taskset -c 3 "$py" -B scripts/task10-calibrate.py "$runtime" target/task8-data/stockfish/usr/games/stockfish "$input"
    done
    ;;
  scalar-regression)
    record scalar-native cargo build --release --locked -p chess-bot --example task6_scalar
    record scalar-wasm cargo build --release --locked -p chess-bot --example task6_scalar --target wasm32-unknown-unknown --features web-worker
    record scalar-bindings wasm-bindgen --target web --out-dir target/task10/scalar-worker target/wasm32-unknown-unknown/release/examples/task6_scalar.wasm
    record scalar-regression taskset -c 1 "$py" -B scripts/task6-browser.py target/release/examples/task6_scalar target/task10/scalar-worker --samples 0
    ;;
  android)
    toolchain="$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64/bin"
    record android-arm64-link env CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$toolchain/aarch64-linux-android24-clang" cargo build --release --locked -p chess-bot --example task10_policy --target aarch64-linux-android
    record android-link env CARGO_TARGET_X86_64_LINUX_ANDROID_LINKER="$toolchain/x86_64-linux-android24-clang" cargo build --release --locked -p chess-bot --example task10_policy --target x86_64-linux-android
    record android-engine "$py" -B scripts/task10-platform.py adb target/release/examples/task10_policy target/x86_64-linux-android/release/examples/task10_policy
    ;;
  windows)
    record windows-link env CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc cargo build --release --locked -p chess-bot --example task10_policy --target x86_64-pc-windows-gnu
    record windows-engine "$py" -B scripts/task10-platform.py wine target/release/examples/task10_policy target/x86_64-pc-windows-gnu/release/examples/task10_policy.exe
    ;;
  shell)
    record shell-linux bash scripts/task10-gates.sh shell-linux
    ;;
  shell-linux)
    prior=target/task10/prior-dist
    [[ ! -e "$prior" && ! -e target/task10/verified-dist && ! -e src-tauri/gen && ! -e src-tauri/permissions ]]
    restore() {
      if [[ -d dist ]]; then mv dist target/task10/verified-dist; fi
      if [[ -d "$prior" ]]; then mv "$prior" dist; fi
      for path in src-tauri/gen src-tauri/permissions; do
        if [[ -e "$path" ]]; then mv "$path" "target/task10/$(basename "$path")"; fi
      done
    }
    if [[ -d dist ]]; then mv dist "$prior"; fi
    trap restore EXIT
    cp -a "$dist" dist
    cargo check --manifest-path src-tauri/Cargo.toml --all-targets --locked
    ;;
  *) exit 2 ;;
esac
