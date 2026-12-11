{
  "command": "bash -ec 'diff -u <(rg \"identical lines\" evidence/task_3/logs/parity.log) <(rg \"identical lines\" evidence/task_4/logs/prior-parity.log); diff -u <(rg \"identical trace\" evidence/task_2/logs/parity.log) <(rg \"identical trace\" evidence/task_4/logs/standard-parity.log); rg \"identical\" evidence/task_4/logs/{prior-parity,standard-parity}.log'",
  "exit_code": 0,
  "duration_ms": 48,
  "environment": "Linux 6.18.64 x86_64 Codex Cloud",
  "status": "pass",
  "evidence_path": "evidence/task_4/logs/prior-parity-digests.log",
  "reason": ""
}
