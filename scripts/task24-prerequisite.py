"""Reconstruct Task 24's prerequisites at the verified Windows baseline."""
from pathlib import Path
import runpy
import subprocess


audit = runpy.run_path("scripts/milestone-audit.py")
blob, digest, git, read = (audit[key] for key in ("blob", "digest", "git", "read"))
baseline = "85dcb44"
original_commits = audit["snapshots"] | {22: "5459ae1", 23: baseline}
task = audit["manifest"][24]


def verify(batch):
    audit["audit"](batch)
    for task_id in task["dependencies"]:
        commit = original_commits[task_id]
        directory = Path(f"evidence/task_{task_id}")
        result = read(directory / "result.json")
        assert result["task_id"] == task_id
        audit["validator"].validate(result)
        assert result["status"] in {"verified-local", "accepted-with-disabled-capabilities"}
        assert [group["id"] for group in result["acceptance"]] == audit["manifest"][task_id]["acceptance_ids"]
        assert all(group["status"] == "pass" for group in result["acceptance"])
        for path in (directory / "result.json", directory / "report.md"):
            assert path.read_bytes() == blob(batch, commit, path.as_posix()), path
        assert [entry["task_id"] for entry in result["prerequisite_evidence"]] == audit["manifest"][task_id]["dependencies"]
        for entry in result["prerequisite_evidence"]:
            verify_hash(entry)
        for entry in result["artifacts"]:
            if not entry["path"].startswith(("target/", "dist/")):
                verify_hash(entry)
        source = result["source_identity"]
        audit["verify_fingerprints"](task_id, source, commit, batch)
        changed = git("diff", "--name-only", commit, baseline, "--", *source["scope_paths"]).stdout.decode().splitlines()
        print(f"Task {task_id} original result, scope {source['scope_sha256']} and spec {source['spec_sha256']} verified")
        print(f"Task {task_id} historically scoped paths changed at Task 24 start: {len(changed)}")
        for path in changed:
            print(f"  {path}")
    git("merge-base", "--is-ancestor", baseline, "HEAD")
    git("diff", "--exit-code", baseline, "--", "AGENTS.md", "docs.md", "CONTRACTS", "SCHEMAS", "TASKS")
    print("Canonical inputs match 85dcb44. Historical results were preserved.")


def verify_hash(value):
    path = Path(value["path"])
    assert digest(path.read_bytes()) == value["sha256"], path


if __name__ == "__main__":
    with subprocess.Popen(["git", "cat-file", "--batch"], stdin=subprocess.PIPE, stdout=subprocess.PIPE) as batch:
        try:
            verify(batch)
        finally:
            batch.stdin.close()
