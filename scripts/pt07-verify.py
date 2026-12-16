"""Verify the Windows prerequisite snapshot and report the implementation delta.

Run at the repo root after committing the tested product. Keep the original
evidence immutable even when a later change requires another regression run.
"""
import json
import runpy
import subprocess
import sys
from pathlib import Path

audit = runpy.run_path("scripts/milestone-audit.py")
root = Path("evidence/product-transformation/pt07/prerequisites")
read = audit["read"]
impact = read(root / "impact.json")
snapshot = "edac668"
scope = impact["current_source"]
manifest = audit["manifest"]
closure = set()


def require(task):
    if task not in closure:
        closure.add(task)
        for parent in manifest[task]["dependencies"]:
            require(parent)


for task in manifest[24]["dependencies"]:
    require(task)
assert sorted(closure) == impact["closure"]
with subprocess.Popen(["git", "cat-file", "--batch"], stdin=subprocess.PIPE, stdout=subprocess.PIPE) as batch:
    try:
        audit["verify_fingerprints"](23, scope, snapshot, batch)
        for task in sorted(closure):
            folder = root / f"task_{task}"
            for name in ("result.json", "report.md"):
                path = folder / name
                assert path.read_bytes() == audit["blob"](batch, snapshot, path.as_posix()), path
            result = read(folder / "result.json")
            audit["validator"].validate(result)
            assert result["task_id"] == task and result["source_identity"] == scope
            assert result["status"] in {"verified-local", "accepted-with-disabled-capabilities"}
            assert [x["id"] for x in result["acceptance"]] == manifest[task]["acceptance_ids"]
            for item in result["acceptance"]:
                assert item["status"] == "pass" and all(Path(p).is_file() for p in item["evidence_paths"])
            for command in result["commands"]:
                assert command["status"] == "pass" and command["exit_code"] == 0
                assert Path(command["evidence_path"]).is_file()
            refs = result["prerequisite_evidence"]
            assert [r["task_id"] for r in refs] == manifest[task]["dependencies"]
            for ref in refs:
                path = root / f"task_{ref['task_id']}" / "result.json"
                assert path.as_posix() == ref["path"] and audit["digest"](path.read_bytes()) == ref["sha256"]
            for item in result["artifacts"]:
                assert item == audit["artifact"](Path(item["path"])), item["path"]
    finally:
        batch.stdin.close()

git = audit["git"]
current = audit["shared"]["shared"]["identity"]()
assert scope["spec_sha256"] == current["spec_sha256"]
changes = git("diff", "--name-only", snapshot, "--").stdout.decode().splitlines()
assert not git("ls-files", "--others", "--exclude-standard", "--", ":!evidence").stdout
data = dict(prerequisites=git("rev-parse", snapshot).stdout.decode().strip(),
            verified_tasks=sorted(closure), source=current,
            changed=[x for x in changes if not x.startswith("evidence/")],
            results={str(n): audit["artifact"](root / f"task_{n}/result.json") for n in sorted(closure)})
Path(sys.argv[1]).write_text(json.dumps(data, indent=2) + "\n", encoding="utf8", newline="\n")
print("Verified 17 supplemental records, original scope, 68 group IDs, evidence and prerequisite hashes")
print("Product delta", *data["changed"], sep="\n")
