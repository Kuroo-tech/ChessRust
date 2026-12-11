"""Verify Task 9 prerequisites from their original committed source snapshots."""
import json
from pathlib import Path
import runpy

from jsonschema import Draft202012Validator

shared = runpy.run_path("scripts/task1-evidence.py")
git, read, digest = (shared[name] for name in ("git", "read", "digest"))
schema = Draft202012Validator(read("SCHEMAS/task-result.v1.schema.json"))
tasks = shared["manifest"]()
snapshots = {6: "34fc7e0", 7: "fad6c6c", 8: "b33045c"}


def inventory(commit):
    return {
        entry.decode() for entry in git("ls-tree", "-rz", "--name-only", commit).stdout.split(b"\0")
        if entry and entry != b"README.md" and not entry.startswith(b"evidence/")
    }


def spec_path(path):
    return path in {"AGENTS.md", "docs.md"} or path.startswith(("TASKS/", "SCHEMAS/", "CONTRACTS/"))


def fingerprint(data):
    return digest(json.dumps(data, ensure_ascii=False, sort_keys=True, separators=(",", ":")).encode())


def verify_snapshot(task_id, result):
    commit = snapshots[task_id]
    identity = result["source_identity"]
    paths = identity["scope_paths"]
    assert set(paths) == inventory(commit)
    entries = []
    for path in sorted(paths):
        mode = "0664"
        if task_id == 6:
            mode = "0644" if spec_path(path) or path.startswith("tools/") else "0600"
        entries.append({
            "path": path, "mode": mode,
            "sha256": digest(git("show", f"{commit}:{path}").stdout),
        })
    scope_hash = fingerprint(entries)
    spec_hash = fingerprint([entry for entry in entries if spec_path(entry["path"])])
    assert identity["scope_sha256"] == scope_hash
    assert identity["spec_sha256"] == spec_hash
    assert {p for p in paths if spec_path(p)} == {p for p in inventory("HEAD") if spec_path(p)}
    changed = set(git("diff", "--name-only", commit, "HEAD", "--", *paths).stdout.decode().splitlines())
    assert changed <= {
        "crates/chess-bot/src/eval.rs", "crates/chess-bot/src/search/mod.rs",
        "crates/chess-bot/src/matchmaking.rs",
    } if task_id < 8 else not changed
    print(f"Task {task_id} source scope {scope_hash}, spec {spec_hash}. Subsequent changes: {sorted(changed)}")


def audit(task_id, seen):
    if task_id in seen:
        return
    seen.add(task_id)
    result = read(f"evidence/task_{task_id}/result.json")
    schema.validate(result)
    assert result["task_id"] == task_id and result["status"] in {
        "verified-local", "accepted-with-disabled-capabilities",
    }
    assert [entry["id"] for entry in result["acceptance"]] == tasks[task_id]["acceptance_ids"]
    assert [entry["task_id"] for entry in result["prerequisite_evidence"]] == tasks[task_id]["dependencies"]
    for entry in result["prerequisite_evidence"]:
        child = entry["task_id"]
        assert entry["path"] == f"evidence/task_{child}/result.json"
        assert digest(Path(entry["path"]).read_bytes()) == entry["sha256"]
        audit(child, seen)
    report = f"evidence/task_{task_id}/report.md"
    assert Path(report).read_text().startswith(f"# Task {task_id}")
    if task_id in snapshots:
        assert report in {entry["path"] for entry in result["artifacts"]}
    superseded = []
    for entry in result["artifacts"]:
        path = Path(entry["path"])
        actual = shared["artifact"](path) if path.is_file() else None
        if actual != entry and entry["path"].startswith(("target/", "dist/")):
            assert task_id not in snapshots, path
            superseded.append(path)
        else:
            assert actual == entry, path
    print(f"Task {task_id} report, schema, dependency links and {len(result['artifacts']) - len(superseded)} retained artifacts verified; {len(superseded)} historical generated files unavailable.")
    if task_id in snapshots:
        verify_snapshot(task_id, result)


assert git("branch", "--show-current").stdout.strip() == b"work"
assert not git("status", "--porcelain").stdout
git("merge-base", "--is-ancestor", "b33045c", "HEAD")
print("Clean work checkout at " + git("rev-parse", "HEAD").stdout.decode().strip())
seen = set()
for task_id in snapshots:
    audit(task_id, seen)
