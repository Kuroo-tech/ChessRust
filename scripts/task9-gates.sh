#!/usr/bin/env bash
set -euo pipefail
py=/home/ubuntu/Projects/chessrust-venv/bin/python
record() { "$py" -B scripts/task9-evidence.py record "$@"; }
client=(-p chess-core -p chess-bot -p chess-store -p chess-connect -p chess-ui)
dist=target/task9-dist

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
    if [[ -f "$dist"/.trunk-lock ]]; then
      mv "$dist"/.trunk-lock target/task9/trunk-lock
    fi
    record metadata cargo metadata --format-version 1 --no-deps --locked
    record graph-ui cargo tree -p chess-ui --target wasm32-unknown-unknown --no-default-features --features web -e normal --locked
    record graph-worker cargo tree -p chess-bot --target wasm32-unknown-unknown --no-default-features --features web-worker -e normal --locked
    record purity "$py" -B scripts/task1-purity.py --dist "$dist"
    record artifacts node scripts/task1-bundles.mjs "$dist"
    record wire-build cargo build --release --locked -p chess-bot --example task9_wire
    record wire "$py" -B scripts/task9-wire.py target/release/examples/task9_wire
    ;;
  native)
    # Tauri build.rs uses its ordinary dist path. Copy the measured staging
    # bundle there while retaining the previous ignored artifact separately.
    record shell-linux bash scripts/task9-gates.sh shell-linux
    ;;
  shell-linux)
    local_dist=target/task9/dist-prior
    [[ ! -e "$local_dist" ]]
    restore() {
      if [[ -d dist ]]; then mv dist target/task9/dist-shell-verified; fi
      if [[ -d "$local_dist" ]]; then mv "$local_dist" dist; fi
      for path in src-tauri/gen src-tauri/permissions; do
        if [[ -e "$path" && ! -e "target/task9/$(basename "$path")" ]]; then
          mv "$path" "target/task9/$(basename "$path")"
        fi
      done
    }
    [[ ! -e src-tauri/gen && ! -e src-tauri/permissions && ! -e target/task9/dist-shell-verified ]]
    if [[ -d dist ]]; then mv dist "$local_dist"; fi
    trap restore EXIT
    cp -a "$dist" dist
    cargo check --manifest-path src-tauri/Cargo.toml --all-targets --locked
    ;;
  legacy)
    record legacy-ui-browser taskset -c 0 "$py" -B scripts/task1-browser.py --dist target/task8-before --samples 30
    record scalar-native-build cargo build -p chess-bot --release --locked --example task6_scalar
    record scalar-wasm-build cargo build -p chess-bot --release --locked --example task6_scalar --target wasm32-unknown-unknown --features web-worker
    record scalar-bindings wasm-bindgen --target web --out-dir target/task9/scalar-worker target/wasm32-unknown-unknown/release/examples/task6_scalar.wasm
    record scalar-regression taskset -c 0 "$py" -B scripts/task6-browser.py target/release/examples/task6_scalar target/task9/scalar-worker --samples 0
    ;;
  android)
    record android-link env CARGO_TARGET_X86_64_LINUX_ANDROID_LINKER="$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64/bin/x86_64-linux-android24-clang" cargo build -p chess-bot --release --locked --example task9_wire --target x86_64-linux-android
    record android-engine "$py" -B scripts/task9-wire.py target/release/examples/task9_wire --android-binary target/x86_64-linux-android/release/examples/task9_wire
    ;;
  browser)
    record chromium taskset -c 0 "$py" -B scripts/task9-browser.py --dist "$dist" --samples 30
    ;;
  *) exit 2 ;;
esac
