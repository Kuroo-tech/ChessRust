"""Verify original fingerprints separately from the current Task 22/23 closure."""
import json
import runpy
import subprocess
import sys
from pathlib import Path

history = runpy.run_path("scripts/milestone-audit.py")
manifest = history["manifest"]
source = history["shared"]["shared"]["identity"]()
snapshots = history["snapshots"] | {22: "5459ae1", 23: "85dcb44", 27: "704ba99", 29: "4155461"}
closure = set()


def require_task(task):
    if task not in closure:
        closure.add(task)
        for dependency in manifest[task]["dependencies"]:
            require_task(dependency)


native = "--native" in sys.argv[2:]
for root in ([24, *manifest[29]["dependencies"]] if native else manifest[24]["dependencies"]):
    require_task(root)
if native:
    snapshots[24] = "fe93a13"
    assert closure == {*range(1, 25), 27}
else:
    assert closure == {*range(1, 16), 22, 23}
scope = set(source["scope_paths"])
result = {"current_source": source, "closure": sorted(closure), "retained": {}}
digest = history["digest"]
with subprocess.Popen(["git", "cat-file", "--batch"], stdin=subprocess.PIPE, stdout=subprocess.PIPE) as batch:
    try:
        for task in sorted(manifest):
            path = Path(f"evidence/task_{task}/result.json")
            if task == 24 and not native:  # Retain the historical PT-07 audit mode.
                continue
            if not path.exists():
                assert task not in closure
                continue
            original = snapshots.get(task, "41e61a3")
            record = json.loads(path.read_text(encoding="utf8"))
            history["validator"].validate(record)
            assert task == record["task_id"]
            if task in closure:
                assert record["status"] in {"verified-local", "accepted-with-disabled-capabilities"}
                assert all(a["status"] == "pass" for a in record["acceptance"])
            assert [a["id"] for a in record["acceptance"]] == manifest[task]["acceptance_ids"]
            deps = record["prerequisite_evidence"]
            assert [d["task_id"] for d in deps] == manifest[task]["dependencies"]
            for d in deps:
                ref = Path(f"evidence/task_{d['task_id']}/result.json")
                assert ref.as_posix() == d["path"] and digest(ref.read_bytes()) == d["sha256"]
            for p in (path, path.with_name("report.md")):
                assert p.read_bytes() == history["blob"](batch, original, p.as_posix()), p
            superseded = []
            for item in record["artifacts"]:
                p = Path(item["path"])
                if p.is_file() and digest(p.read_bytes()) == item["sha256"]:
                    continue
                assert item["path"].startswith(("target/", "dist/", "src-tauri/target/")), p
                superseded.append(p.as_posix())
            identity = record["source_identity"]
            history["verify_fingerprints"](task, identity, original, batch)
            paths = set(identity["scope_paths"])
            changes = set(history["git"]("diff", "--name-only", original, "--").stdout.decode().splitlines())
            result["retained"][task] = {
                "snapshot": original, "original_scope": identity["scope_sha256"],
                "original_spec": identity["spec_sha256"], "sha256": digest(path.read_bytes()),
                "status": record["status"], "superseded": superseded,
                "removed": sorted(paths - scope), "added": sorted(scope - paths),
                "changed": sorted(changes & paths & scope), "unchanged": paths == scope and
                identity["scope_sha256"] == source["scope_sha256"],
            }
            print(task, original, record["status"], len(superseded), "generated outputs superseded", flush=True)
    finally:
        batch.stdin.close()
assert len(result["retained"]) == (26 if native else 25)
Path(sys.argv[1]).write_text(json.dumps(result, indent=2) + "\n", encoding="utf8", newline="\n")
