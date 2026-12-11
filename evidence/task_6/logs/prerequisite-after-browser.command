{
  "command": "bash -c 'set -e; cargo build --release --locked -p chess-bot --example task2_parity --example task3_parity --example task4_parity --example task5_parity; cargo build --release --locked -p chess-bot --example task2_parity --example task3_parity --example task4_parity --example task5_parity --features web-worker --target wasm32-unknown-unknown; for n in 2 3 4 5; do /workspace/.chessrust-tools/cache/trunk/wasm-bindgen-0.2.130/wasm-bindgen --target web --out-dir \"target/task6-regression-$n\" \"$CARGO_TARGET_DIR/wasm32-unknown-unknown/release/examples/task${n}_parity.wasm\"; python3 \"scripts/task$n-parity.py\" \"$CARGO_TARGET_DIR/release/examples/task${n}_parity\" \"target/task6-regression-$n\"; done'",
  "exit_code": 0,
  "duration_ms": 87248,
  "environment": "Linux 6.18.64 x86_64 Codex Cloud",
  "status": "pass",
  "evidence_path": "evidence/task_6/logs/prerequisite-after-browser.log",
  "reason": ""
}
