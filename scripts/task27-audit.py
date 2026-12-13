"""Verify prerequisite identities and enumerate changes against the active Windows scope."""
import runpy
import subprocess

audit = runpy.run_path("scripts/milestone-audit.py")
git, read = audit["git"], audit["read"]
base = "85dcb44"
assert git("branch", "--show-current").stdout.strip() == b"work"
assert git("config", "core.autocrlf").stdout.strip() == b"false"
git("merge-base", "--is-ancestor", base, "HEAD")
with subprocess.Popen(["git", "cat-file", "--batch"], stdin=subprocess.PIPE, stdout=subprocess.PIPE) as batch:
    try:
        audit["audit"](batch)
        baseline = read("evidence/task_23/result.json")["source_identity"]
        audit["verify_fingerprints"](23, baseline, base, batch)
    finally:
        batch.stdin.close()
current = audit["shared"]["shared"]["identity"]()
assert current["spec_sha256"] == baseline["spec_sha256"]
for task in audit["manifest"][27]["dependencies"]:
    original = read(f"evidence/task_{task}/result.json")["source_identity"]
    paths = set(original["scope_paths"])
    changed = git("diff", "--name-only", audit["snapshots"][task], "--", *sorted(paths)).stdout.decode().splitlines()
    print(task, "changed", changed, "added", sorted(set(current["scope_paths"]) - paths))
print("Current", current["spec_sha256"], current["scope_sha256"])
