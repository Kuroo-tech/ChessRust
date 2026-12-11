#!/usr/bin/env bash
set -uo pipefail
py=/home/ubuntu/Projects/chessrust-venv/bin/python
run=target/task13
dist=target/task13-dist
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
    printf '%s\n%s\n' "$code" "$((end - start))" > "$run/commands/$name.status"
    printf '%s exit %s\n' "$name" "$code"
    if ((code)); then
        tail -30 "$run/$name.log"
        failed=1
    fi
}

case "$1" in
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
        record reference "$py" -B scripts/task13-reference.py
        record scope git diff --exit-code e91deb0 -- AGENTS.md docs.md CONTRACTS SCHEMAS TASKS evidence/task_{1..12}
        ;;
    browser)
        record environment bash scripts/task11-gates.sh environment
        record trunk trunk build --release --locked --dist "$dist"
        if ((failed)); then exit 1; fi
        mv "$dist/.trunk-lock" "$run/trunk-build-lock"
        record preserved-browser "$py" -u -B scripts/task12-browser.py "$dist"
        record preserved-worker "$py" -u -B scripts/task11-browser.py "$dist"
        record purity "$py" -B scripts/task1-purity.py --dist "$dist"
        record dist-before node scripts/task1-bundles.mjs target/task12-dist
        record dist-after node scripts/task1-bundles.mjs "$dist"
        record shell bash scripts/task13-gates.sh shell-local
        record graph-ui cargo tree -p chess-ui --target wasm32-unknown-unknown --no-default-features --features web -e features --locked
        record graph-worker cargo tree -p chess-bot --target wasm32-unknown-unknown --no-default-features --features web-worker -e features --locked
        record graph-server cargo tree -p chess-server -e features --locked
        ;;
    parity)
        record focused cargo test --release --locked -p chess-bot --test task13_review -- --nocapture
        record native-build cargo build --release --locked -p chess-bot --example task13_review
        record wasm-build cargo build --release --locked -p chess-bot --example task13_review --target wasm32-unknown-unknown --features web-worker
        if ((failed)); then exit 1; fi
        record wasm-bindings wasm-bindgen --target web --out-dir "$run/web" target/wasm32-unknown-unknown/release/examples/task13_review.wasm
        record native-parity target/release/examples/task13_review
        record scalar-unchanged bash scripts/task13-gates.sh scalar-compare
        ;;
    metrics)
        record native-metrics taskset -c 10 /usr/bin/time -v target/release/examples/task13_review bench
        record browser-metrics taskset -c 10,11 "$py" -u -B scripts/task13-browser.py "$run/web" "$run/native-parity.log" "$run/wasm-metrics.tsv"
        ;;
    bundle)
        record dist-before node scripts/task1-bundles.mjs target/task12-dist
        record dist-after node scripts/task1-bundles.mjs "$dist"
        ;;
    audit)
        record prerequisite-impact "$py" -B scripts/task13-prerequisite.py
        record focused cargo test --release --locked -p chess-bot --test task13_review -- --nocapture
        ;;
    cross)
        toolchain="$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64/bin"
        export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$toolchain/aarch64-linux-android24-clang"
        export CARGO_TARGET_X86_64_LINUX_ANDROID_LINKER="$toolchain/x86_64-linux-android24-clang"
        export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc
        for target in x86_64-pc-windows-gnu aarch64-linux-android x86_64-linux-android; do
            record "$target" cargo check -p chess-core -p chess-bot -p chess-store --features chess-store/native --target "$target" --locked
            record "$target-link" cargo test --release -p chess-bot --test task13_review --target "$target" --no-run --locked --message-format=json
        done
        if ((failed)); then exit 1; fi
        record wine bash scripts/task13-gates.sh platform x86_64-pc-windows-gnu wine
        record android bash scripts/task13-gates.sh platform x86_64-linux-android adb
        record android-bench-build cargo build --release --locked -p chess-bot --example task13_review --target x86_64-linux-android
        record android-metrics bash scripts/task13-gates.sh android-metrics-local
        ;;
    platform)
        set -e
        exe=$(jq -Rr 'fromjson? | select(.target.name == "task13_review" and .executable != null).executable' "$run/$2-link.log")
        [[ -f "$exe" ]]
        if [[ "$3" == wine ]]; then
            WINEDEBUG=-all wine "$exe" --nocapture
        else
            adb shell getprop ro.build.version.release
            adb shell getprop ro.product.cpu.abi
            remote="/data/local/tmp/chessrust-task13-$$"
            trap 'adb shell rm -f "$remote" >/dev/null' EXIT
            adb push "$exe" "$remote"
            adb shell chmod 700 "$remote"
            adb shell "$remote" --nocapture
        fi
        ;;
    android-metrics-local)
        set -e
        remote="/data/local/tmp/chessrust-task13-bench-$$"
        trap 'adb shell rm -f "$remote" >/dev/null' EXIT
        adb push target/x86_64-linux-android/release/examples/task13_review "$remote"
        adb shell chmod 700 "$remote"
        adb shell "$remote" bench
        ;;
    shell-local)
        set -e
        isolated=$(mktemp -d "$run/shell.XXXXXX")
        [[ ! -e src-tauri/gen && ! -e src-tauri/permissions ]]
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
    scalar-compare)
        set -e
        cargo run --release --locked -p chess-bot --example task6_scalar -- trace > "$run/scalar-after.tsv"
        sed '1,/Running/d' "$run/scalar-before.log" > "$run/scalar-before.tsv"
        diff -u "$run/scalar-before.tsv" "$run/scalar-after.tsv"
        sha256sum "$run/scalar-before.tsv" "$run/scalar-after.tsv"
        ;;
    *) exit 2 ;;
esac
exit "$failed"
