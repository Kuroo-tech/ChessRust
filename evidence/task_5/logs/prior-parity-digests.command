{
  "command": "bash -ec 'for item in \"4 prior-parity\" \"3 chess960-parity\" \"2 standard-parity\"; do read -r task name <<< \"$item\"; diff -u <(rg \"identical\" \"evidence/task_$task/logs/parity.log\") <(rg \"identical\" \"evidence/task_5/logs/$name.log\"); done; rg \"identical\" evidence/task_5/logs/{prior-parity,chess960-parity,standard-parity}.log'",
  "exit_code": 0,
  "duration_ms": 10,
  "environment": "Linux 6.18.64 x86_64 Codex Cloud",
  "status": "pass",
  "evidence_path": "evidence/task_5/logs/prior-parity-digests.log",
  "reason": ""
}
