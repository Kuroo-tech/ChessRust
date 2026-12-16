"""Audit retained task evidence without changing any canonical results."""

import hashlib
import json
import runpy
import subprocess
import sys
from pathlib import Path

from jsonschema import Draft202012Validator

shared = runpy.run_path("scripts/task1-evidence.py")
manifest = shared["manifest"]()
schema = Draft202012Validator(json.loads(Path("SCHEMAS/task-result.v1.schema.json").read_text()))
source = shared["identity"]()
out = {"working_tree": {k: v for k, v in source.items() if k != "scope_paths"}, "tasks": {}}


def digest(path):
    return hashlib.sha256(Path(path).read_bytes()).hexdigest() if Path(path).is_file() else None


baseline = sys.argv[1]
changed = set(subprocess.check_output(["git", "diff", "--name-only", baseline]).decode().splitlines())
changed.update(
    subprocess.check_output(["git", "ls-files", "--others", "--exclude-standard"]).decode().splitlines()
)
for i in sorted(manifest):
    p = Path(f"evidence/task_{i}/result.json")
    if not p.is_file():
        continue
    d = json.loads(p.read_text(encoding="utf8"))
    task = manifest[i]
    schema_errors = [e.message for e in schema.iter_errors(d)]
    deps = d["prerequisite_evidence"]
    ids = [x["id"] for x in d["acceptance"]]
    files = d["artifacts"]
    paths = d["source_identity"]["scope_paths"]
    missing = [s for s in paths if not Path(s).is_file()]
    present = [s for s in paths if s not in missing]
    status = {
        "status": d["status"],
        "schema_errors": schema_errors,
        "ids_match": d["task_id"] == i and ids == task["acceptance_ids"],
        "dependencies_match": sorted(x["task_id"] for x in deps) == sorted(task["dependencies"]),
        "broken_dependencies": [x["task_id"] for x in deps if digest(x["path"]) != x["sha256"]],
        "groups": {a["id"]: a["status"] for a in d["acceptance"]},
        "artifacts": len(files),
        "missing_artifacts": sum(not Path(a["path"]).is_file() for a in files),
        "changed_artifacts": [
            a["path"] for a in files if Path(a["path"]).is_file() and digest(a["path"]) != a["sha256"]
        ],
        "scope_intersection": sorted(changed.intersection(paths)),
        "missing_scope_files": len(missing),
        "current_retained_subset": shared["canonical_hash"](present),
        "original_scope": d["source_identity"]["scope_sha256"],
    }
    status["reusable_scope"] = (
        not missing and status["current_retained_subset"] == status["original_scope"]
    )
    out["tasks"][i] = status
    print(
        i,
        status["status"],
        len(schema_errors),
        status["ids_match"],
        status["dependencies_match"],
        status["broken_dependencies"],
        status["missing_artifacts"],
        len(status["changed_artifacts"]),
        status["reusable_scope"],
        flush=True,
    )
Path(sys.argv[2]).write_text(json.dumps(out, indent=2) + "\n", newline="\n")

assert all(
    not t["schema_errors"]
    and t["ids_match"]
    and t["dependencies_match"]
    and not t["broken_dependencies"]
    for t in out["tasks"].values()
)
