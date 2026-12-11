"""Check the historical Task 6 and 7 evidence against this checkout before Task 8."""
import json
import runpy
from pathlib import Path

from jsonschema import Draft202012Validator

shared = runpy.run_path("scripts/task1-evidence.py")
read = shared["read"]
git = shared["git"]
digest = shared["digest"]
plain_file = shared["plain_file"]
validator = Draft202012Validator(read("SCHEMAS/task-result.v1.schema.json"))
tasks = shared["manifest"]()


def inventory(tree):
    return {
        p.decode() for p in git("ls-tree", "-rz", "--name-only", tree).stdout.split(b"\0")
        if p and p != b"README.md" and not p.startswith(b"evidence/")
    }


def is_spec(path):
    return path in ("AGENTS.md", "docs.md") or path.startswith(("CONTRACTS/", "SCHEMAS/", "TASKS/"))


def historical_modes(path):
    return "0644" if is_spec(path) or path.startswith("tools/") else "0600"


def identity(paths, mode):
    entries = [
        {"path": path, "mode": mode(path), "sha256": digest(plain_file(path).read_bytes())}
        for path in sorted(paths)
    ]
    return digest(json.dumps(entries, ensure_ascii=False, sort_keys=True, separators=(",", ":")).encode())


def audit(task_id, destination, mode, seen):
    path = f"evidence/task_{task_id}/result.json"
    result = read(path)
    if task_id in seen:
        return result
    seen.add(task_id)
    validator.validate(result)
    task = tasks[task_id]
    assert result["task_id"] == task_id
    assert result["status"] in ("verified-local", "accepted-with-disabled-capabilities")
    assert [group["id"] for group in result["acceptance"]] == task["acceptance_ids"]
    assert all(group["status"] == "pass" for group in result["acceptance"])
    assert [row["task_id"] for row in result["prerequisite_evidence"]] == task["dependencies"]
    for row in result["prerequisite_evidence"]:
        child = row["task_id"]
        assert row["path"] == f"evidence/task_{child}/result.json"
        assert digest(plain_file(row["path"]).read_bytes()) == row["sha256"]
        audit(child, None, None, seen)
    report = Path(f"evidence/task_{task_id}/report.md")
    assert report.read_text().startswith(f"# Task {task_id}")
    manifest = {item["path"]: item for item in result["artifacts"]}
    if destination:
        assert str(report) in manifest
    missing_generated = []
    for item in result["artifacts"]:
        artifact_path = Path(item["path"])
        actual = shared["artifact"](plain_file(item["path"])) if artifact_path.is_file() else None
        if actual != item and item["path"].startswith(("target/", "dist/")):
            assert not destination, item["path"]
            missing_generated.append(item["path"])
            continue
        assert actual == item, item["path"]
    print(f"Task {task_id} schema, prerequisite links, groups, report and retained artifacts verified."
          f" Historical generated artifacts absent: {len(missing_generated)}.")
    if destination:
        source = result["source_identity"]
        paths = set(source["scope_paths"])
        assert paths == inventory(destination)
        git("merge-base", "--is-ancestor", destination, "HEAD")
        assert not git("diff", "--name-only", destination, "HEAD", "--", *sorted(paths)).stdout
        spec = {p for p in inventory("HEAD") if is_spec(p)}
        assert spec <= paths
        assert identity(paths, mode) == source["scope_sha256"]
        assert identity(spec, mode) == source["spec_sha256"]
        print(f"Task {task_id} scope {source['scope_sha256']} and spec {source['spec_sha256']} reproduced.")


if __name__ == "__main__":
    assert git("branch", "--show-current").stdout.strip() == b"work"
    git("merge-base", "--is-ancestor", "fad6c6c", "HEAD")
    assert not git("status", "--porcelain", "--untracked-files=no").stdout
    seen = set()
    audit(6, "34fc7e0", historical_modes, seen)
    audit(7, "fad6c6c", lambda p: f"{plain_file(p).stat().st_mode & 0o777:04o}", seen)
    assert inventory("HEAD") - inventory("34fc7e0") == {
        "scripts/task7-replay.sh", "scripts/task7-summary.py"
    }
