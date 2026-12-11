"""Record exit status and output for a Task 10 evidence command."""
import hashlib
import json
import platform
from pathlib import Path
import shlex
import subprocess
import sys
from time import monotonic


def main():
    name, *command = sys.argv[1:]
    assert name.replace("-", "").replace("_", "").isalnum() and command
    receipts = Path("target/task10/commands")
    receipts.mkdir(parents=True, exist_ok=True)
    path = receipts.parent / f"{name}.log"
    start = monotonic()
    with path.open("wb") as output:
        code = subprocess.run(command, stdout=output, stderr=subprocess.STDOUT).returncode
    data = path.read_bytes()
    record = {
        "command": shlex.join(command),
        "exit_code": code,
        "duration_ms": round((monotonic() - start) * 1000),
        "environment": f"{platform.system()} {platform.release()} {platform.machine()}",
        "status": "pass" if code == 0 else "fail",
        "evidence_path": f"evidence/task_10/logs/{name}.log",
        "reason": "",
    }
    path.with_suffix(".sha256").write_text(hashlib.sha256(data).hexdigest() + "\n")
    (receipts / f"{name}.json").write_text(json.dumps(record) + "\n")
    print(f"{name}: exit {code}")
    if code:
        sys.stderr.buffer.write(data[-4096:])
    raise SystemExit(code if code >= 0 else 128 - code)


if __name__ == "__main__":
    main()
