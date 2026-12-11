"""Check historical receipts and the clean Task 11 starting checkout."""
from pathlib import Path
import runpy

audit = runpy.run_path("scripts/task10-prerequisite.py")
git, read, digest, fingerprint, inventory, is_spec = (
    audit[k] for k in ("git", "read", "digest", "fingerprint", "inventory", "is_spec")
)
shared, manifest, validator = (audit[k] for k in ("shared", "manifest", "validator"))
head = git("rev-parse", "HEAD").stdout.decode().strip()
assert git("branch", "--show-current").stdout.strip() == b"work"
assert not git("status", "--porcelain").stdout
git("merge-base", "--is-ancestor", "c918648", head)
print(f"Clean work at {head}")
revisions = audit["snapshots"] | {10: "c918648"}
pending = set(manifest[11]["dependencies"])
seen = set()
while pending:
    task = min(pending)
    pending.remove(task)
    seen.add(task)
    result = read(f"evidence/task_{task}/result.json")
    validator.validate(result)
    assert result["task_id"] == task and result["spec_id"] == "chessrust"
    assert result["status"] in {"verified-local", "accepted-with-disabled-capabilities"}
    assert [row["id"] for row in result["acceptance"]] == manifest[task]["acceptance_ids"]
    assert all(row["status"] == "pass" for row in result["acceptance"])
    links = result["prerequisite_evidence"]
    assert [row["task_id"] for row in links] == manifest[task]["dependencies"]
    for row in links:
        n = row["task_id"]
        assert row["path"] == f"evidence/task_{n}/result.json"
        assert digest(Path(row["path"]).read_bytes()) == row["sha256"]
        if n not in seen:
            pending.add(n)
    report = f"evidence/task_{task}/report.md"
    assert Path(report).read_text().startswith(f"# Task {task}")
    assert any(report == a["path"] for a in result["artifacts"]) or any(
        report == a["path"] for a in read(f"evidence/task_{task+1}/result.json")["artifacts"]
    )
    superseded = []
    for a in result["artifacts"]:
        path = Path(a["path"])
        if path.is_file() and shared["artifact"](path) == a:
            continue
        assert a["path"].startswith(("dist/", "target/")), path
        superseded.append(a["path"])
    print(f"Task {task}: schema, acceptance, dependency chain, report and retained artifacts pass. "
          f"{len(superseded)} historical generated artifacts superseded.")
    revision = revisions.get(task)
    if not revision and task not in (2, 3, 4):
        continue
    source = result["source_identity"]
    if revision:
        historical = {p: digest(git("show", f"{revision}:{p}").stdout) for p in inventory(revision)}
    else:
        historical = read(f"evidence/task_{task+1}/logs/prerequisite-paths.json")
    assert set(historical) == set(source["scope_paths"]) <= inventory(head)
    entries = []
    for path, sha in sorted(historical.items()):
        mode = "0664" if task >= 7 else ("0644" if is_spec(path) or path.startswith("tools/") else "0600")
        entries.append({"path": path, "mode": mode, "sha256": sha})
    assert fingerprint(entries) == source["scope_sha256"], task
    assert fingerprint([e for e in entries if is_spec(e["path"])]) == source["spec_sha256"], task
    changed = sorted(p for p, sha in historical.items() if digest(Path(p).read_bytes()) != sha)
    print(f"  scope {source['scope_sha256']}, spec {source['spec_sha256']}")
    print(f"  historical paths changed at checkout: {changed}")
assert shared["identity"]()["spec_sha256"] == read("evidence/task_10/result.json")["source_identity"]["spec_sha256"]
assert shared["identity"]()["scope_sha256"] == read("evidence/task_10/result.json")["source_identity"]["scope_sha256"]
