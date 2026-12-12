"""Verify the historical prerequisite closure and list current Task 23 impact."""

from pathlib import Path
import runpy
import subprocess


shared = runpy.run_path("scripts/milestone-audit.py")
git, read, digest, manifest, validator, inventory = (
    shared[key] for key in ("git", "read", "digest", "manifest", "validator", "inventory")
)
base = "5459ae1"
root = Path("evidence/task_22")


def check(batch):
    shared["audit"](batch)
    source = read(root / "result.json")
    validator.validate(source)
    assert source["task_id"] == 22 and source["status"] == "verified-local"
    assert [group["id"] for group in source["acceptance"]] == manifest[22]["acceptance_ids"]
    assert all(group["status"] == "pass" for group in source["acceptance"])
    for path in (root / "report.md", root / "result.json"):
        assert path.read_bytes() == shared["blob"](batch, base, path.as_posix()), path
    for entry in source["prerequisite_evidence"]:
        assert digest(Path(entry["path"]).read_bytes()) == entry["sha256"]
    for entry in source["artifacts"]:
        path = Path(entry["path"])
        if not path.as_posix().startswith(("target/", "dist/")):
            assert shared["artifact"](path) == entry, path
    shared["verify_fingerprints"](22, source["source_identity"], base, batch)
    git("merge-base", "--is-ancestor", base, "HEAD")
    git("diff", "--exit-code", base, "--", "AGENTS.md", "docs.md", "CONTRACTS", "SCHEMAS", "TASKS")
    assert git("branch", "--show-current").stdout.strip() == b"work"
    assert git("config", "--get", "core.autocrlf").stdout.strip() == b"false"
    print("Task 22 verified with original report, retained artifacts and historical scope and spec fingerprints")
    current = shared["shared"]["shared"]["identity"]()
    assert current["spec_sha256"] == source["source_identity"]["spec_sha256"]
    for task in manifest[23]["dependencies"]:
        earlier = read(f"evidence/task_{task}/result.json")["source_identity"]
        earlier_scope = set(earlier["scope_paths"])
        original = shared["snapshots"].get(task, base if task == 22 else "41e61a3")
        changed = git("diff", "--name-only", original, "--", *sorted(earlier_scope)).stdout.decode().splitlines()
        added = set(current["scope_paths"]) - earlier_scope
        print(f"Task {task} scope impact: {len(added)} new paths, {len(changed)} changed historical paths")
        print("\n".join(changed))
    print("Windows active specification", current["spec_sha256"])


if __name__ == "__main__":
    with subprocess.Popen(["git", "cat-file", "--batch"], stdin=subprocess.PIPE, stdout=subprocess.PIPE) as process:
        try:
            check(process)
        finally:
            process.stdin.close()
