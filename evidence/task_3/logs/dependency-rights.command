{
  "command": "bash -ec 'rg -n \"^license\" \"$CARGO_HOME\"/registry/src/*/{cozy-chess-0.3.4,cozy-chess-types-0.2.2}/Cargo.toml; rg -n \"^(Name|Version|License):\" /workspace/.chessrust-tools/task2-reference/chess-1.11.2.dist-info/METADATA'",
  "exit_code": 0,
  "duration_ms": 50,
  "environment": "Linux 6.18.64 x86_64 Codex Cloud",
  "status": "pass",
  "evidence_path": "evidence/task_3/logs/dependency-rights.log",
  "reason": ""
}
