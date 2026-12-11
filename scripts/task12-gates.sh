#!/usr/bin/env bash
set -uo pipefail
py=/home/ubuntu/Projects/chessrust-venv/bin/python
client=(-p chess-core -p chess-bot -p chess-store -p chess-connect -p chess-ui)
run=target/task12
dist=target/task12-dist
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
        record tests cargo test --workspace --locked
        record wasm cargo check "${client[@]}" --target wasm32-unknown-unknown --locked
        record profiles bash scripts/task1-gates.sh
        record worker cargo check -p chess-bot --bin compat-worker --target wasm32-unknown-unknown --no-default-features --features web-worker --locked
        record ui cargo check -p chess-ui --bin chess-ui --target wasm32-unknown-unknown --no-default-features --features web --locked
        record postgres bash scripts/task11-gates.sh postgres-local
        record spec "$py" -B tools/check_spec.py
        ;;
    prerequisite-reports)
        record prerequisite-reports "$py" -B scripts/task12-prerequisite.py --reports-only
        ;;
    author)
        record author bash scripts/task12-generate.sh "$run/authored"
        ;;
    dev)
        record corpus cargo test --release --locked -p chess-core --test task12_corpus -- --nocapture
        record regenerate bash scripts/task12-generate.sh "$run/reproduced"
        record repeat diff -r assets/bot-corpus/v1 "$run/reproduced"
        record sizes node scripts/task12-assets.mjs
        record avatar-licenses node scripts/task11-assets.mjs
        ;;
    release)
        record trunk trunk build --release --locked --dist "$dist"
        if ((failed)); then exit 1; fi
        mv "$dist/.trunk-lock" "$run/trunk-lock"
        record browser "$py" -u -B scripts/task12-browser.py "$dist"
        record browser-regression "$py" -u -B scripts/task11-browser.py "$dist"
        record baseline node scripts/task1-bundles.mjs target/task11-dist
        record distribution node scripts/task1-bundles.mjs "$dist"
        record purity "$py" -B scripts/task1-purity.py --dist "$dist"
        record shell bash scripts/task12-gates.sh shell-local
        ;;
    assets)
        record sizes node scripts/task12-assets.mjs
        ;;
    browser)
        record browser "$py" -u -B scripts/task12-browser.py "$dist"
        ;;
    metrics)
        record metrics taskset -c 1 "$py" -u -B scripts/task11-browser.py target/task11-dist "$dist"
        ;;
    graph)
        record environment bash scripts/task11-gates.sh environment
        record metadata cargo metadata --format-version 1 --no-deps --locked
        record graph-ui cargo tree -p chess-ui --target wasm32-unknown-unknown --no-default-features --features web -e features --locked
        record graph-worker cargo tree -p chess-bot --target wasm32-unknown-unknown --no-default-features --features web-worker -e features --locked
        record graph-server cargo tree -p chess-server -e features --locked
        ;;
    cross)
        toolchain="$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64/bin"
        export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$toolchain/aarch64-linux-android24-clang"
        export CARGO_TARGET_X86_64_LINUX_ANDROID_LINKER="$toolchain/x86_64-linux-android24-clang"
        export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc
        for target in x86_64-pc-windows-gnu aarch64-linux-android x86_64-linux-android; do
            record "$target" cargo check -p chess-core -p chess-bot -p chess-store --features chess-store/native --target "$target" --locked
            record "$target-link" cargo test --release -p chess-core --test task12_corpus --target "$target" --no-run --locked --message-format=json
        done
        if ((failed)); then exit 1; fi
        record wine bash scripts/task12-gates.sh platform x86_64-pc-windows-gnu wine
        record android bash scripts/task12-gates.sh platform x86_64-linux-android adb
        ;;
    platform)
        set -e
        exe=$(jq -Rr 'fromjson? | select(.target.name == "task12_corpus" and .executable != null).executable' "$run/$2-link.log")
        [[ -f "$exe" ]]
        if [[ "$3" == wine ]]; then
            WINEDEBUG=-all wine "$exe" --nocapture
        else
            adb shell getprop ro.build.version.release
            adb shell getprop ro.product.cpu.abi
            remote="/data/local/tmp/chessrust-task12-$$"
            trap 'adb shell rm -f "$remote" >/dev/null' EXIT
            adb push "$exe" "$remote"
            adb shell chmod 700 "$remote"
            adb shell "$remote" --nocapture
        fi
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
    *) exit 2 ;;
esac
exit "$failed"
