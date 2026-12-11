{
  "command": "bash -ec 'set -o pipefail; cargo metadata --manifest-path src-tauri/Cargo.toml --locked --offline --format-version 1 | jq \"{workspace: .workspace_members, package_count: (.packages|length)}\"'",
  "exit_code": 0,
  "duration_ms": 838,
  "environment": "Linux 6.18.64 x86_64 Codex Cloud",
  "status": "pass",
  "evidence_path": "evidence/task_5/logs/shell-lock.log",
  "reason": ""
}
