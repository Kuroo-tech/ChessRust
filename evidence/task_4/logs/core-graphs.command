{
  "command": "bash -ec 'cargo tree -p chess-core --target x86_64-unknown-linux-gnu --locked -e normal,build; cargo tree -p chess-core --target wasm32-unknown-unknown --locked -e normal,build; cargo tree -p chess-core --target wasm32-unknown-unknown --locked -e features -i sha2; cargo metadata --locked --no-deps --format-version 1'",
  "exit_code": 0,
  "duration_ms": 227,
  "environment": "Linux 6.18.64 x86_64 Codex Cloud",
  "status": "pass",
  "evidence_path": "evidence/task_4/logs/core-graphs.log",
  "reason": ""
}
