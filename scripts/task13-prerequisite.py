"""Audit Task 13 prerequisite receipts and reconstruct historical scope identities."""

import runpy
from pathlib import Path
import subprocess
import sys

prior = runpy.run_path("scripts/task10-prerequisite.py")
git, read, digest, inventory, fingerprint, is_spec = (
    prior[key] for key in ("git", "read", "digest", "inventory", "fingerprint", "is_spec")
)
manifest = prior["manifest"]
validator = prior["validator"]
artifact = prior["shared"]["artifact"]
snapshots = prior["snapshots"] | {10: "c918648", 11: "e389290", 12: "e91deb0"}


def audit(preflight):
    head = git("rev-parse", "HEAD").stdout.decode().strip()
    git("merge-base", "--is-ancestor", "e91deb0", head)
    if preflight:
        assert git("branch", "--show-current").stdout.strip() == b"work"
        assert not git("status", "--porcelain").stdout
        print("Clean work", head)
    pending = set(manifest[13]["dependencies"]) | {12}
    seen = set()
    while pending:
        n = min(pending)
        pending.remove(n)
        seen.add(n)
        result = read(f"evidence/task_{n}/result.json")
        validator.validate(result)
        assert result["task_id"] == n and result["spec_id"] == "chessrust"
        assert result["status"] in {"verified-local", "accepted-with-disabled-capabilities"}
        assert [group["id"] for group in result["acceptance"]] == manifest[n]["acceptance_ids"]
        assert all(group["status"] == "pass" for group in result["acceptance"])
        assert [dep["task_id"] for dep in result["prerequisite_evidence"]] == manifest[n]["dependencies"]
        for dep in result["prerequisite_evidence"]:
            task = dep["task_id"]
            assert dep["path"] == f"evidence/task_{task}/result.json"
            assert digest(Path(dep["path"]).read_bytes()) == dep["sha256"]
            if task not in seen:
                pending.add(task)
        report = f"evidence/task_{n}/report.md"
        report_rev = snapshots.get(n, "41e61a3")
        assert git("show", f"{report_rev}:{report}").stdout == Path(report).read_bytes()
        assert git("show", f"{report_rev}:evidence/task_{n}/result.json").stdout == Path(
            f"evidence/task_{n}/result.json"
        ).read_bytes()
        retained = 0
        superseded = 0
        for item in result["artifacts"]:
            path = Path(item["path"])
            if path.is_file() and artifact(path) == item:
                retained += 1
            else:
                assert str(path).startswith(("target/", "dist/")), path
                superseded += 1
        if n == 1:
            print(n, "accepted via historical chain", retained, "retained", superseded, "superseded")
            continue
        source = result["source_identity"]
        if n in (2, 3, 4):
            historical = read(f"evidence/task_{n+1}/logs/prerequisite-paths.json")
        else:
            rev = snapshots[n]
            historical = {path: digest(git("show", f"{rev}:{path}").stdout) for path in inventory(rev)}
        assert set(historical) == set(source["scope_paths"]) <= inventory(head)
        entries = [
            {"path": path, "mode": historical_mode(n, path), "sha256": sha}
            for path, sha in sorted(historical.items())
        ]
        assert fingerprint(entries) == source["scope_sha256"], n
        assert fingerprint([item for item in entries if is_spec(item["path"])]) == source["spec_sha256"], n
        changed = sorted(path for path, sha in historical.items() if digest(Path(path).read_bytes()) != sha)
        print(n, "scope", source["scope_sha256"], "spec", source["spec_sha256"],
              "retained", retained, "superseded", superseded)
        print("Changed inputs:", changed)
        if n == 12 and preflight and head == git("rev-parse", "e91deb0").stdout.decode().strip():
            assert not changed


def historical_mode(task, path):
    if task >= 7:
        return "0664"
    return "0644" if is_spec(path) or path.startswith("tools/") else "0600"


if __name__ == "__main__":
    try:
        audit("--preflight" in sys.argv)
    except subprocess.CalledProcessError as error:
        raise SystemExit(error.stderr.decode()) from error
