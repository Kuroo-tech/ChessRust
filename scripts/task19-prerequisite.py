"""Check prerequisite receipts and baseline scope before editing Task 19."""
from pathlib import Path

scope = {}
source = Path("scripts/task13-prerequisite.py").read_text().replace(
    'set(manifest[13]["dependencies"]) | {12}', 'set(manifest[19]["dependencies"])'
)
exec(compile(source, "scripts/task13-prerequisite.py", "exec"), scope)
scope["snapshots"].update({13: "c22ce9f", 14: "d5ee658", 15: "7ab380b", 16: "4253f43", 17: "479e733", 18: "1c08223"})
scope["git"]("merge-base", "--is-ancestor", "1c08223", "HEAD")
scope["audit"](True)
source = scope["prior"]["shared"]["identity"]()
prior = scope["read"]("evidence/task_18/result.json")["source_identity"]
for key in ("spec_sha256", "scope_sha256", "scope_paths"):
    assert source[key] == prior[key], key
print("Task 18 scope membership and both fingerprints match exactly")
