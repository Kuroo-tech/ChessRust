{
  "command": "bash -ec 'rg -n \"^license\" \"$CARGO_HOME\"/registry/src/*/{cozy-chess-0.3.4,serde-1.0.230,serde_json-1.0.157,sha2-0.10.9}/Cargo.toml; rg -n \"^(Name|Version|License):\" /workspace/.chessrust-tools/task2-reference/chess-1.11.2.dist-info/METADATA'",
  "exit_code": 0,
  "duration_ms": 32,
  "environment": "Linux 6.18.64 x86_64 Codex Cloud",
  "status": "pass",
  "evidence_path": "evidence/task_4/logs/dependency-rights.log",
  "reason": ""
}
