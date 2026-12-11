#!/usr/bin/env bash
set -uo pipefail
py=/home/ubuntu/Projects/chessrust-venv/bin/python
client=(-p chess-core -p chess-bot -p chess-store -p chess-connect -p chess-ui)
dist=target/task11-dist
run=target/task11
mkdir -p "$run/commands"
failed=0
record() {
  local name=$1 code start
  shift
  start=$("$py" -c "import time; print(time.monotonic_ns() // 1_000_000)")
  printf '%q ' "$@" > "$run/commands/$name.cmd"
  "$@" > "$run/$name.log" 2>&1
  code=$?
  printf '%s\n%s\n' "$code" "$(( $("$py" -c "import time; print(time.monotonic_ns() // 1_000_000)") - start ))" > "$run/commands/$name.status"
  printf '%s exit %s\n' "$name" "$code"
  if ((code)); then
    tail -35 "$run/$name.log"
    failed=1
  fi
}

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
  record worker-profile cargo check -p chess-bot --bin compat-worker --target wasm32-unknown-unknown --no-default-features --features web-worker --locked
  record ui-profile cargo check -p chess-ui --bin chess-ui --target wasm32-unknown-unknown --no-default-features --features web --locked
  record postgres bash scripts/task11-gates.sh postgres-local
  record environment bash scripts/task11-gates.sh environment
  record scope-impact bash scripts/task11-gates.sh scope
  ;;
release)
  record trunk trunk build --release --locked --dist "$dist"
  if ((failed)); then exit 1; fi
  mv "$dist/.trunk-lock" "$run/trunk-lock"
  record assets node scripts/task11-assets.mjs
  record artifacts-baseline node scripts/task1-bundles.mjs target/task10-dist
  record artifacts node scripts/task1-bundles.mjs "$dist"
  record metadata cargo metadata --format-version 1 --no-deps --locked
  record graph-ui cargo tree -p chess-ui --target wasm32-unknown-unknown --no-default-features --features web -e features --locked
  record graph-worker cargo tree -p chess-bot --target wasm32-unknown-unknown --no-default-features --features web-worker -e features --locked
  record graph-server cargo tree -p chess-server -e features --locked
  record purity "$py" -B scripts/task1-purity.py --dist "$dist"
  record shell-linux bash scripts/task11-gates.sh shell-local
  ;;
acceptance)
  record roster cargo test --release --locked -p chess-core --lib published_identities -- --nocapture
  record distribution cargo test --release --locked -p chess-bot --lib roster_styles -- --nocapture
  record matches cargo test --release --locked -p chess-bot --test task11_universe -- --nocapture
  record redb cargo test --locked -p chess-store --features native --test task11_profiles
  record browser taskset -c 1 "$py" -u -B scripts/task11-browser.py "$dist"
  record metrics taskset -c 1 "$py" -u -B scripts/task11-browser.py target/task10-dist "$dist"
  record wire-build cargo build --release --locked -p chess-bot --example task10_policy
  record wire-regression "$py" -B scripts/task10-wire.py target/release/examples/task10_policy
  record browser-regression taskset -c 1 "$py" -B scripts/task10-browser.py "$dist" target/release/examples/task10_policy
  ;;
cross)
  for target in x86_64-pc-windows-gnu aarch64-linux-android x86_64-linux-android; do
    record "$target" cargo check -p chess-core -p chess-bot -p chess-store --features chess-store/native --target "$target" --locked
  done
  toolchain="$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64/bin"
  record android-arm64-link env CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$toolchain/aarch64-linux-android24-clang" cargo build --release --locked -p chess-bot --example task10_policy --target aarch64-linux-android
  record android-x86-link env CARGO_TARGET_X86_64_LINUX_ANDROID_LINKER="$toolchain/x86_64-linux-android24-clang" cargo build --release --locked -p chess-bot --example task10_policy --target x86_64-linux-android
  record windows-link env CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc cargo build --release --locked -p chess-bot --example task10_policy --target x86_64-pc-windows-gnu
  ;;
shell)
  record shell-linux bash scripts/task11-gates.sh shell-local
  ;;
shell-local)
  set -e
  isolated="$(mktemp -d "$run/shell.XXXXXX")"
  prior="$isolated/prior-dist"
  [[ ! -e src-tauri/gen && ! -e src-tauri/permissions ]]
  restore() {
    if [[ -d dist ]]; then rm -r dist; fi
    if [[ -d "$prior" ]]; then mv "$prior" dist; fi
    for path in src-tauri/gen src-tauri/permissions; do
      if [[ -e "$path" ]]; then mv "$path" "$isolated/$(basename "$path")"; fi
    done
  }
  if [[ -d dist ]]; then mv dist "$prior"; fi
  trap restore EXIT
  cp -a "$dist" dist
  cargo check --manifest-path src-tauri/Cargo.toml --all-targets --locked
  ;;
postgres-local)
  set -e
  pg="$(pg_config --bindir)"
  temp="$(mktemp -d "$run/postgres.XXXXXX")"
  temp="$(realpath "$temp")"
  stopped() { "$pg/pg_ctl" -D "$temp/data" -m fast stop >/dev/null 2>&1 || true; rm -rf "$temp"; }
  trap stopped EXIT
  "$pg/initdb" -A trust -U postgres -D "$temp/data" --no-sync >/dev/null
  "$pg/pg_ctl" -D "$temp/data" -l "$temp/server.log" -o "-c listen_addresses='' -k $temp" -w start
  encoded="$("$py" -c 'from urllib.parse import quote; import sys; print(quote(sys.argv[1], safe=""))' "$temp")"
  "$pg/psql" -h "$temp" -U postgres --tuples-only -c 'select version()'
  CHESSRUST_TEST_DATABASE_URL="postgres://postgres@localhost/postgres?host=$encoded" \
    cargo test -p chess-server --features postgres-spike --locked --test postgres -- --ignored
  ;;
environment)
  set -e
  uname -srmo
  lscpu | awk '/^Model name:/ || /^CPU\(s\):/'
  rustc --version
  cargo --version
  rustup target list --installed
  trunk --version
  chromium --version
  node --version
  "$py" --version
  "$py" -c 'from importlib.metadata import version; print("Playwright", version("playwright"))'
  ;;
scope)
  set -e
  git status --short --branch
  git diff --stat
  git ls-files --others --exclude-standard -- . ':!evidence'
  git diff --exit-code c918648 -- evidence
  ;;
platforms)
  record wire-styles taskset -c 1 "$py" -B scripts/task11-platform.py wasm target/release/examples/task10_policy "$dist"
  record platform-windows "$py" -B scripts/task11-platform.py wine target/release/examples/task10_policy target/x86_64-pc-windows-gnu/release/examples/task10_policy.exe
  record platform-android "$py" -B scripts/task11-platform.py adb target/release/examples/task10_policy target/x86_64-linux-android/release/examples/task10_policy
  ;;
*) exit 2 ;;
esac
exit "$failed"
