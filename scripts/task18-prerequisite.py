"""Check prerequisite receipts and baseline scope before editing Task 18."""
from pathlib import Path

scope = {}
source = Path("scripts/task13-prerequisite.py").read_text().replace(
    'set(manifest[13]["dependencies"]) | {12}', 'set(manifest[18]["dependencies"])'
)
exec(compile(source, "scripts/task13-prerequisite.py", "exec"), scope)
scope["snapshots"].update({13: "c22ce9f", 14: "d5ee658", 15: "7ab380b", 16: "4253f43", 17: "479e733"})
scope["git"]("merge-base", "--is-ancestor", "479e733", "HEAD")
scope["audit"](True)
source = scope["prior"]["shared"]["identity"]()
prior = scope["read"]("evidence/task_17/result.json")["source_identity"]
for key in ("spec_sha256", "scope_sha256", "scope_paths"):
    assert source[key] == prior[key], key
print("Task 17 scope membership and both fingerprints match exactly")
