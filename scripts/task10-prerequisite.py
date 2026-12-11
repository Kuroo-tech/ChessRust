"""Validate retained evidence against the historical inputs and the pre-task tree."""
import json
from pathlib import Path
import runpy

from jsonschema import Draft202012Validator

shared = runpy.run_path("scripts/task1-evidence.py")
git, read, digest = (shared[key] for key in ("git", "read", "digest"))
manifest = shared["manifest"]()
validator = Draft202012Validator(read("SCHEMAS/task-result.v1.schema.json"))
snapshots = {5: "41e61a3", 6: "34fc7e0", 7: "fad6c6c", 8: "b33045c", 9: "5496031"}

def is_spec(path):
    return path in {"AGENTS.md", "docs.md"} or path.startswith(("CONTRACTS/", "SCHEMAS/", "TASKS/"))

def inventory(commit):
    return {raw.decode() for raw in git("ls-tree", "-rz", "--name-only", commit).stdout.split(b"\0")
            if raw and raw != b"README.md" and not raw.startswith(b"evidence/")}

def fingerprint(entries):
    return digest(json.dumps(entries, sort_keys=True, ensure_ascii=False, separators=(",", ":")).encode())

def main():
    assert git("branch", "--show-current").stdout.strip() == b"work"
    assert not git("status", "--porcelain").stdout
    git("merge-base", "--is-ancestor", snapshots[9], "HEAD")
    print(git("status", "--short", "--branch").stdout.decode().strip())
    print(git("rev-parse", "HEAD").stdout.decode().strip())
    pending = set(manifest[10]["dependencies"])
    seen = set()
    while pending:
        task = min(pending)
        pending.remove(task)
        seen.add(task)
        result = read(f"evidence/task_{task}/result.json")
        validator.validate(result)
        assert result["task_id"] == task and result["spec_id"] == "chessrust"
        assert result["status"] in {"verified-local", "accepted-with-disabled-capabilities"}
        assert [a["id"] for a in result["acceptance"]] == manifest[task]["acceptance_ids"]
        assert all(a["status"] == "pass" for a in result["acceptance"])
        assert [a["task_id"] for a in result["prerequisite_evidence"]] == manifest[task]["dependencies"]
        for link in result["prerequisite_evidence"]:
            n = link["task_id"]
            assert link["path"] == f"evidence/task_{n}/result.json"
            assert digest(Path(link["path"]).read_bytes()) == link["sha256"]
            if n not in seen:
                pending.add(n)
        report = f"evidence/task_{task}/report.md"
        assert Path(report).read_text().startswith(f"# Task {task}")
        if task >= 5:
            assert any(a["path"] == report for a in result["artifacts"])
        superseded = 0
        for artifact in result["artifacts"]:
            path = Path(artifact["path"])
            actual = shared["artifact"](path) if path.is_file() else None
            if actual != artifact and artifact["path"].startswith(("target/", "dist/")):
                superseded += 1
            else:
                assert actual == artifact, path
        print(f"Task {task}: accepted, groups and dependency chain pass, "
              f"{len(result['artifacts']) - superseded} retained artifacts, {superseded} superseded builds")
        if task not in snapshots:
            continue
        revision = snapshots[task]
        source = result["source_identity"]
        paths = source["scope_paths"]
        assert set(paths) == inventory(revision)
        entries = []
        for path in sorted(paths):
            mode = "0664"
            if task <= 6:
                mode = "0644" if is_spec(path) or path.startswith("tools/") else "0600"
            entries.append({"path": path, "mode": mode, "sha256": digest(git("show", f"{revision}:{path}").stdout)})
        assert fingerprint(entries) == source["scope_sha256"]
        assert fingerprint([e for e in entries if is_spec(e["path"])]) == source["spec_sha256"]
        assert set(p for p in paths if is_spec(p)) == {p for p in inventory("HEAD") if is_spec(p)}
        changed = git("diff", "--name-only", revision, "HEAD", "--", *paths).stdout.decode().splitlines()
        print(f"  scope {source['scope_sha256']} spec {source['spec_sha256']}")
        print(f"  historical paths changed at checkout: {changed}")
    assert shared["identity"]()["scope_sha256"] == read("evidence/task_9/result.json")["source_identity"]["scope_sha256"]

if __name__ == "__main__":
    main()
