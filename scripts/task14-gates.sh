#!/usr/bin/env bash
set -uo pipefail
py=/home/ubuntu/Projects/chessrust-venv/bin/python
run=target/task14
dist=target/task14-dist
client=(-p chess-core -p chess-bot -p chess-store -p chess-connect -p chess-ui)
mkdir -p "$run/commands"
failed=0

record() {
    local name=$1 start code end
    shift
    start=$(date +%s%3N)
    printf '%q ' "$@" > "$run/commands/$name.cmd"
    "$@" > "$run/$name.log" 2>&1
    code=$?
    end=$(date +%s%3N)
    printf '%s\n%s\n' "$code" "$((end-start))" > "$run/commands/$name.status"
    printf '%s exit %s\n' "$name" "$code"
    if ((code)); then
        tail -30 "$run/$name.log"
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
        record wasm cargo check "${client[@]}" --target wasm32-unknown-unknown --locked
        record profiles bash scripts/task1-gates.sh
        record worker cargo check -p chess-bot --bin compat-worker --target wasm32-unknown-unknown --no-default-features --features web-worker --locked
        record ui cargo check -p chess-ui --bin chess-ui --target wasm32-unknown-unknown --no-default-features --features web --locked
        record postgres bash scripts/task11-gates.sh postgres-local
        record spec "$py" -B tools/check_spec.py
        record reference env PYTHONPATH="$run/reference" "$py" -B scripts/task14-reference.py
        record preserved git diff --exit-code c22ce9f -- AGENTS.md docs.md CONTRACTS SCHEMAS TASKS "evidence/task_"{1..13}
        ;;
    runtime)
        record focused cargo test --release --locked -p chess-core --test task14_trainer -p chess-bot --test task14_training
        record native-build cargo build --release --locked -p chess-core --example task14_trainer
        record wasm-build cargo build --release --locked -p chess-core --example task14_trainer --target wasm32-unknown-unknown
        if ((failed)); then exit 1; fi
        record bindings wasm-bindgen --target web --out-dir "$run/web" target/wasm32-unknown-unknown/release/examples/task14_trainer.wasm
        record native-trace target/release/examples/task14_trainer
        record native-metrics taskset -c 10 "$py" -B scripts/task14-native-metrics.py target/release/examples/task14_trainer
        record browser taskset -c 10,11 "$py" -u -B scripts/task14-browser.py "$run/web" "$run/native-trace.log"
        ;;
    browser)
        record trunk trunk build --release --locked --dist "$dist"
        if ((failed)); then exit 1; fi
        if [[ -f "$dist/.trunk-lock" ]]; then mv "$dist/.trunk-lock" "$run/trunk-build-lock"; fi
        record preserved-browser "$py" -u -B scripts/task12-browser.py "$dist"
        record preserved-worker "$py" -u -B scripts/task11-browser.py "$dist"
        record purity "$py" -B scripts/task1-purity.py --dist "$dist"
        record dist-before node scripts/task1-bundles.mjs target/task13-dist
        record dist-after node scripts/task1-bundles.mjs "$dist"
        record shell bash scripts/task14-gates.sh shell-local
        ;;
    cross)
        toolchain="${ANDROID_NDK_HOME:?}/toolchains/llvm/prebuilt/linux-x86_64/bin"
        export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$toolchain/aarch64-linux-android24-clang"
        export CARGO_TARGET_X86_64_LINUX_ANDROID_LINKER="$toolchain/x86_64-linux-android24-clang"
        export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc
        for target in x86_64-pc-windows-gnu aarch64-linux-android x86_64-linux-android; do
            record "$target" cargo check -p chess-core -p chess-bot -p chess-store --features chess-store/native --target "$target" --locked
            record "$target-link" cargo test --release -p chess-core --test task14_trainer --target "$target" --no-run --locked --message-format=json
        done
        if ((failed)); then exit 1; fi
        record wine bash scripts/task14-gates.sh platform x86_64-pc-windows-gnu
        record android bash scripts/task14-gates.sh platform x86_64-linux-android
        ;;
    platform)
        set -e
        exe=$(jq -Rr 'fromjson? | select(.target.name == "task14_trainer" and .executable != null).executable' "$run/$2-link.log")
        [[ -f "$exe" ]]
        if [[ "$2" == "x86_64-pc-windows-gnu" ]]; then
            WINEDEBUG=-all wine "$exe" --nocapture
        else
            adb shell getprop ro.build.version.release
            adb shell getprop ro.product.cpu.abi
            remote="/data/local/tmp/chessrust-task14-$$"
            trap 'adb shell rm -f "$remote" >/dev/null' EXIT
            adb push "$exe" "$remote"
            adb shell chmod 700 "$remote"
            adb shell "$remote" --nocapture
        fi
        ;;
    shell-local)
        set -e
        [[ ! -e src-tauri/gen && ! -e src-tauri/permissions ]]
        isolated=$(mktemp -d "$run/shell.XXXXXX")
        restore() {
            if [[ -d dist ]]; then mv dist "$isolated/test-dist"; fi
            if [[ -d "$isolated/prior-dist" ]]; then mv "$isolated/prior-dist" dist; fi
            for path in src-tauri/gen src-tauri/permissions; do
                if [[ -e "$path" ]]; then mv "$path" "$isolated/$(basename "$path")"; fi
            done
        }
        if [[ -d dist ]]; then mv dist "$isolated/prior-dist"; fi
        trap restore EXIT
        cp -a "$dist" dist
        cargo check --manifest-path src-tauri/Cargo.toml --all-targets --locked
        ;;
    prerequisite)
        record task4-native cargo build --release --locked -p chess-bot --example task4_parity
        record task4-wasm cargo build --release --locked -p chess-bot --example task4_parity --target wasm32-unknown-unknown --features web-worker
        if ((failed)); then exit 1; fi
        record task4-bindings wasm-bindgen --target web --out-dir "$run/record-web" target/wasm32-unknown-unknown/release/examples/task4_parity.wasm
        record task4-parity "$py" -B scripts/task4-parity.py target/release/examples/task4_parity "$run/record-web"
        record task4-reference "$py" -B scripts/task4-reference.py target/release/examples/task4_parity
        ;;
    audit)
        record environment bash scripts/task11-gates.sh environment
        record metadata cargo metadata --locked --no-deps --format-version 1
        record graph-ui cargo tree -p chess-ui --target wasm32-unknown-unknown --no-default-features --features web -e features --locked
        record graph-worker cargo tree -p chess-bot --target wasm32-unknown-unknown --no-default-features --features web-worker -e features --locked
        record graph-server cargo tree -p chess-server -e features --locked
        record graph-shell cargo tree --manifest-path src-tauri/Cargo.toml --locked -e features
        record advisory cargo audit --json
        record advisory-shell cargo audit --json --file src-tauri/Cargo.lock
        ;;
    *) exit 2 ;;
esac
exit "$failed"
