{
  "command": "taskset -c 0 python3 -c 'import os,resource,subprocess,sys; print(\"CPU affinity\", sorted(os.sched_getaffinity(0)), flush=True); subprocess.run(sys.argv[1:], check=True); print(\"Native child peak RSS KiB\", resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss)' target/task6-release/release/examples/task6_scalar benchmark 30",
  "exit_code": 0,
  "duration_ms": 4066,
  "environment": "Linux 6.18.64 x86_64 Codex Cloud",
  "status": "pass",
  "evidence_path": "evidence/task_6/logs/native-metrics-final.log",
  "reason": ""
}
