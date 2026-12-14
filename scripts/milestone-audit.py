"""Verify the retained Task 1–21 evidence against its historical source."""

from pathlib import Path
import runpy
from stat import S_IMODE
import subprocess


shared = runpy.run_path("scripts/task10-prerequisite.py")
git, read, digest, inventory, fingerprint, is_spec = (
    shared[name] for name in ("git", "read", "digest", "inventory", "fingerprint", "is_spec")
)
manifest = shared["manifest"]
validator = shared["validator"]
artifact = shared["shared"]["artifact"]
snapshots = shared["snapshots"] | {
    10: "c918648", 11: "e389290", 12: "e91deb0", 13: "c22ce9f", 14: "d5ee658",
    15: "7ab380b", 16: "4253f43", 17: "479e733", 18: "1c08223", 19: "b7e377e",
    20: "31717b3", 21: "f8ebf58",
}


def historical_mode(task, path):
    # Use the original executor's recorded file modes.
    if task >= 19:
        # Historical Windows checkouts had writable regular files, including retired paths.
        return "0666" if not Path(path).exists() else f"{S_IMODE(Path(path).stat().st_mode):04o}"
    if task >= 7:
        return "0664"
    return "0644" if is_spec(path) or path.startswith("tools/") else "0600"


def blob(batch, commit, path):
    batch.stdin.write(f"{commit}:{path}\n".encode())
    batch.stdin.flush()
    fields = batch.stdout.readline().split()
    assert len(fields) == 3 and fields[1] == b"blob", (commit, path, fields)
    data = batch.stdout.read(int(fields[2]))
    assert batch.stdout.read(1) == b"\n"
    return data


def verify_fingerprints(task, source, commit, batch):
    paths = set(source["scope_paths"])
    if task <= 4:
        historical = read(f"evidence/task_{max(task, 2) + 1}/logs/prerequisite-paths.json")
        if task == 1:
            assert paths < set(historical)
            historical = {name: historical[name] for name in paths}
            lib = "crates/chess-core/src/lib.rs"
            probe = blob(batch, commit, lib).decode().split("pub const PROBE_KEY", 1)[1]
            original = ("//! Fixed feasibility fixtures for the selected rule and notation libraries.\n\n"
                        "use cozy_chess::{Board, Move, Piece, Square, util};\n\npub const PROBE_KEY"
                        + probe.replace("let mv: ProbeMove", "let mv: Move"))
            historical[lib] = digest(original.encode())
    else:
        assert paths == inventory(commit), task
        historical = {path: digest(blob(batch, commit, path)) for path in paths}
    assert paths == set(historical), task
    entries = [{"mode": historical_mode(task, path), "path": path, "sha256": historical[path]}
               for path in sorted(paths)]
    assert fingerprint([item for item in entries if is_spec(item["path"])]) == source["spec_sha256"], task
    assert fingerprint(entries) == source["scope_sha256"], task


def audit(batch, revision="HEAD", extra_snapshots=None):
    available = inventory(revision)
    git("diff", "--exit-code", "f8ebf58", "--", "AGENTS.md", "docs.md", "CONTRACTS", "SCHEMAS", "TASKS")
    historical = snapshots | (extra_snapshots or {})
    for task in [*range(1, 22), *(extra_snapshots or {})]:
        commit = historical.get(task, "41e61a3")
        root = Path(f"evidence/task_{task}")
        for name in ("result.json", "report.md"):
            path = root / name
            assert path.read_bytes() == blob(batch, commit, path.as_posix()), path
        result = read(root / "result.json")
        validator.validate(result)
        assert result["task_id"] == task and result["status"] in {
            "verified-local", "accepted-with-disabled-capabilities",
        }
        assert [entry["id"] for entry in result["acceptance"]] == manifest[task]["acceptance_ids"]
        assert all(entry["status"] == "pass" for entry in result["acceptance"])
        assert [entry["task_id"] for entry in result["prerequisite_evidence"]] == manifest[task]["dependencies"]
        for entry in result["prerequisite_evidence"]:
            path = Path(f"evidence/task_{entry['task_id']}/result.json")
            assert entry["path"] == path.as_posix() and entry["sha256"] == digest(path.read_bytes()), entry
        superseded = 0
        for entry in result["artifacts"]:
            path = Path(entry["path"])
            if path.is_file() and artifact(path) == entry:
                continue
            assert path.as_posix().startswith(("target/", "dist/")), path
            superseded += 1
        source = result["source_identity"]
        assert set(source["scope_paths"]) <= available, task
        verify_fingerprints(task, source, commit, batch)
        print(f"Task {task:2d} | four groups passed | scope {source['scope_sha256']} | "
              f"spec {source['spec_sha256']} | {superseded} superseded generated artifacts")


if __name__ == "__main__":
    with subprocess.Popen(["git", "cat-file", "--batch"], stdin=subprocess.PIPE, stdout=subprocess.PIPE) as process:
        try:
            audit(process)
        finally:
            process.stdin.close()
