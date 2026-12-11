{
  "command": "bash -ec 'cargo tree -p chess-core --target x86_64-unknown-linux-gnu --locked -e normal,build; cargo tree -p chess-core --target wasm32-unknown-unknown --locked -e normal,build; cargo metadata --locked --no-deps --format-version 1'",
  "exit_code": 0,
  "duration_ms": 144,
  "environment": "Linux 6.18.64 x86_64 Codex Cloud",
  "status": "pass",
  "evidence_path": "evidence/task_2/logs/wasm-feature-tree.log",
  "reason": ""
}
