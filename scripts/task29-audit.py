"""Reconstruct the pre-consolidation scope, then report current invalidations."""
import runpy
import subprocess

history = runpy.run_path("scripts/milestone-audit.py")
git = history["git"]
base = "704ba99"
git("merge-base", "--is-ancestor", base, "HEAD")
assert git("config", "core.autocrlf").stdout.strip() == b"false"
with subprocess.Popen(["git", "cat-file", "--batch"], stdin=subprocess.PIPE, stdout=subprocess.PIPE) as batch:
    try:
        history["audit"](batch, base, {27: base})
    finally:
        batch.stdin.close()
current = history["shared"]["shared"]["identity"]()
previous = history["read"]("evidence/task_27/result.json")["source_identity"]
assert current["spec_sha256"] == previous["spec_sha256"]
for task in history["manifest"][29]["dependencies"]:
    previous = history["read"](f"evidence/task_{task}/result.json")["source_identity"]
    paths = set(previous["scope_paths"])
    commit = base if task == 27 else history["snapshots"].get(task, "41e61a3")
    print(task, "changed", git("diff", "--name-only", commit, "--", *sorted(paths)).stdout.decode().splitlines(),
          "added", sorted(set(current["scope_paths"]) - paths))
print("Current", current["spec_sha256"], current["scope_sha256"])
