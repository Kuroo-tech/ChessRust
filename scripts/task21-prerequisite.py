"""Verify the Task 21 prerequisite closure from a clean Windows checkout."""
import runpy
import subprocess
from pathlib import Path
from stat import S_IMODE
from types import SimpleNamespace

audit = runpy.run_path("scripts/task13-prerequisite.py")
values = audit["audit"].__globals__
source = Path("scripts/task13-prerequisite.py").read_text(encoding="utf-8")
source = source.replace('set(manifest[13]["dependencies"]) | {12}', 'set(manifest[21]["dependencies"])')
source = source.replace("str(path).startswith", "path.as_posix().startswith")
exec(compile(source, "scripts/task13-prerequisite.py", "exec"), values)
values["snapshots"].update({
    13: "c22ce9f", 14: "d5ee658", 15: "7ab380b", 16: "4253f43",
    17: "479e733", 18: "1c08223", 19: "b7e377e", 20: "31717b3",
})
original_mode = values["historical_mode"]
current = values["prior"]["shared"]["identity"]()
saved = values["read"]("evidence/task_20/result.json")["source_identity"]
for key in ("tree_sha256", "scope_paths", "scope_sha256", "spec_sha256"):
    assert current[key] == saved[key], key
assert values["git"]("config", "--get", "core.autocrlf").stdout.strip() == b"false"
print("Task 20 clean baseline scope membership and fingerprints match.")


def historical_mode(task, path):
    if task >= 19:
        return f"{S_IMODE(Path(path).stat().st_mode):04o}"
    return original_mode(task, path)


values["historical_mode"] = historical_mode
original_git = values["git"]
batch = subprocess.Popen(["git", "cat-file", "--batch"], stdin=subprocess.PIPE, stdout=subprocess.PIPE)


def batch_git(*args, **kwargs):
    if len(args) != 2 or args[0] != "show":
        return original_git(*args, **kwargs)
    batch.stdin.write(args[1].encode() + b"\n")
    batch.stdin.flush()
    header = batch.stdout.readline().split()
    assert len(header) == 3 and header[1] == b"blob", (args, header)
    data = batch.stdout.read(int(header[2]))
    assert batch.stdout.read(1) == b"\n"
    return SimpleNamespace(stdout=data)


values["git"] = batch_git
try:
    values["audit"](True)
finally:
    batch.stdin.close()
    batch.wait()
