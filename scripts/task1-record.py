"""Record one Task 1 command, preserving its exit status and raw combined output."""
import argparse
import json
import os
import platform
import shlex
import subprocess
import sys
import tempfile
import time
from pathlib import Path


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("name")
    parser.add_argument("command", nargs=argparse.REMAINDER)
    args = parser.parse_args()
    if not args.name.replace("-", "").isalnum() or not args.command:
        parser.error("supply a simple evidence name and a command")
    command = args.command[1:] if args.command[0] == "--" else args.command
    if not command:
        parser.error("supply a command")

    root = Path("evidence/task_1")
    log = root / "logs" / f"{args.name}.log"
    log.parent.mkdir(parents=True, exist_ok=True)
    start = time.monotonic()
    with tempfile.NamedTemporaryFile(dir=log.parent, suffix=".pending", delete=False) as output:
        pending = Path(output.name)
        try:
            code = subprocess.run(command, stdout=output, stderr=subprocess.STDOUT).returncode
            output.flush()
            pending.replace(log)
        finally:
            pending.unlink(missing_ok=True)
    result = {
        "command": shlex.join(command),
        "exit_code": code,
        "duration_ms": round((time.monotonic() - start) * 1000),
        "environment": f"{platform.system()} {platform.release()} {platform.machine()} Codex Cloud",
        "status": "pass" if code == 0 else "fail",
        "evidence_path": log.as_posix(),
        "reason": "",
    }
    # Store one file per run so independent gates can record concurrently.
    target = root / "logs" / f"{args.name}.command"
    target.write_text(json.dumps(result, ensure_ascii=False, indent=2) + "\n")
    os.chmod(target, 0o644)
    sys.stdout.buffer.write(log.read_bytes())
    raise SystemExit(code if code >= 0 else 128 - code)


if __name__ == "__main__":
    main()
