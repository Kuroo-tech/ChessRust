{
  "command": "bash -ec 'cargo tree -p chess-core -p chess-bot --target x86_64-unknown-linux-gnu --locked -e normal,build; cargo tree -p chess-core -p chess-bot --target wasm32-unknown-unknown --locked -e normal,build; cargo tree -p chess-bot --target wasm32-unknown-unknown --locked -e features -i rand_chacha@0.3.1; cargo metadata --locked --no-deps --format-version 1'",
  "exit_code": 0,
  "duration_ms": 199,
  "environment": "Linux 6.18.64 x86_64 Codex Cloud",
  "status": "pass",
  "evidence_path": "evidence/task_5/logs/core-graphs.log",
  "reason": ""
}
