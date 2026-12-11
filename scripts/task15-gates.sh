#!/usr/bin/env bash
set -uo pipefail
run=target/task15
py=/home/ubuntu/Projects/chessrust-venv/bin/python
mkdir -p "$run/commands"
failed=0
record() {
    local name=$1 start end code
    shift
    rm -f "$run/commands/$name.status"
    start=$(date +%s%3N)
    printf '%q ' "$@" > "$run/commands/$name.cmd"
    "$@" > "$run/$name.log" 2>&1
    code=$?
    end=$(date +%s%3N)
    printf '%s\n%s\n' "$code" "$((end-start))" > "$run/commands/$name.status"
    printf '%s exit %s\n' "$name" "$code"
    if ((code)); then
        tail -n 20 "$run/$name.log"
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
        record web cargo check -p chess-ui --no-default-features --features web --target wasm32-unknown-unknown --locked
        record worker cargo check -p chess-bot --bin compat-worker --no-default-features --features web-worker --target wasm32-unknown-unknown --locked
        record native cargo test -p chess-store --features native --locked -- --nocapture
        record native-clippy cargo clippy -p chess-store --features native --all-targets --locked -- -D warnings
        record spec "$py" -B tools/check_spec.py
        ;;
    browser)
        record trunk trunk build --release --locked --dist target/task15-dist
        if ((failed == 0)); then
            rm -f target/task15-dist/.trunk-lock
            record preserved-browser "$py" -u -B scripts/task12-browser.py target/task15-dist
            record preserved-worker "$py" -u -B scripts/task11-browser.py target/task15-dist
            record purity "$py" -B scripts/task1-purity.py --dist target/task15-dist
            record sizes-before node scripts/task1-bundles.mjs target/task14-dist
            record sizes-after node scripts/task1-bundles.mjs target/task15-dist
        fi
        ;;
    runtime)
        record native-suite cargo run --release -p chess-store --example task15_repository --features native --locked
        record rich cargo run --release -p chess-store --features native --example task15_repository --locked -- "$run/rich.json"
        if ((failed == 0)); then
            record schema-parity "$py" -B scripts/task15-schema-parity.py target/release/examples/task15_repository "$run/rich.json"
        fi
        record wasm-build cargo build --release -p chess-store --example task15_repository --features web --target wasm32-unknown-unknown --locked
        if ((failed == 0)); then
            record bindings wasm-bindgen --target web --out-dir "$run/web" target/wasm32-unknown-unknown/release/examples/task15_repository.wasm
            record browser "$py" -u -B scripts/task15-browser.py "$run/web"
        fi
        ;;
    browser-runtime)
        record browser "$py" -u -B scripts/task15-browser.py "$run/web"
        ;;
    cross)
        toolchain="${ANDROID_NDK_HOME:?}/toolchains/llvm/prebuilt/linux-x86_64/bin"
        export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$toolchain/aarch64-linux-android24-clang"
        export CARGO_TARGET_X86_64_LINUX_ANDROID_LINKER="$toolchain/x86_64-linux-android24-clang"
        export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc
        for target in x86_64-pc-windows-gnu aarch64-linux-android x86_64-linux-android; do
            record "$target" cargo build --release -p chess-store --example task15_repository --features native --target "$target" --locked
        done
        if ((failed == 0)); then
            record wine env WINEDEBUG=-all wine target/x86_64-pc-windows-gnu/release/examples/task15_repository.exe
            record android bash scripts/task15-gates.sh android-local
        fi
        ;;
    android-local)
        set -e
        remote="/data/local/tmp/chessrust-task15-$$"
        adb shell getprop ro.build.version.release
        adb shell getprop ro.product.cpu.abi
        trap 'adb shell rm -f "$remote" >/dev/null' EXIT
        adb push target/x86_64-linux-android/release/examples/task15_repository "$remote"
        adb shell chmod 700 "$remote"
        adb shell env TMPDIR=/data/local/tmp "$remote"
        ;;
    shell)
        record shell-fmt cargo fmt --manifest-path src-tauri/Cargo.toml -- --check
        record shell cargo check --manifest-path src-tauri/Cargo.toml --all-targets --locked
        record graph-shell cargo tree --manifest-path src-tauri/Cargo.toml --locked -e features
        record graph-web cargo tree -p chess-ui --target wasm32-unknown-unknown --features web --locked -e features
        record ipc bash scripts/task15-ipc.sh
        ;;
    recovery)
        record tests-build cargo test -p chess-store --features native --lib --no-run --message-format=json --locked
        if ((failed == 0)); then
            binary=$(jq -Rr 'fromjson? | select(.target.name == "chess_store" and .executable != null).executable' "$run/tests-build.log")
            record disk-full bash scripts/task15-disk-full.sh "$binary"
        fi
        ;;
    *) exit 2 ;;
esac
exit "$failed"
