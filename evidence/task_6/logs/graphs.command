{
  "command": "bash -c 'set -e; cargo tree --locked -p chess-bot -e features; cargo tree --locked -p chess-bot --target wasm32-unknown-unknown --features web-worker -e features; cargo tree --locked -p chess-server --features postgres-spike -e features; cargo metadata --locked --format-version 1 --no-deps'",
  "exit_code": 0,
  "duration_ms": 1032,
  "environment": "Linux 6.18.64 x86_64 Codex Cloud",
  "status": "pass",
  "evidence_path": "evidence/task_6/logs/graphs.log",
  "reason": ""
}
