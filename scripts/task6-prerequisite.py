import json
from pathlib import Path
import runpy
import sys
from jsonschema import Draft202012Validator

shared = runpy.run_path("scripts/task1-evidence.py")
tasks = shared["manifest"]()
results = {n: shared["read"](f"evidence/task_{n}/result.json") for n in range(1, 6)}
current = shared["identity"]()
spec = [p for p in current["scope_paths"] if p in {"AGENTS.md","docs.md"} or p.startswith(("CONTRACTS/","SCHEMAS/","TASKS/"))]
def restored_mode(path):
    return "0644" if path in spec or path.startswith("tools/") else "0600"

def fingerprint(digests):
    entries = [{"path": p, "mode": restored_mode(p), "sha256": digests[p]} for p in sorted(digests)]
    return shared["digest"](json.dumps(entries, ensure_ascii=False, sort_keys=True, separators=(",", ":")).encode())

def artifact(path):
    return shared["artifact"](shared["plain_file"](str(path)))

latest = results[5]["source_identity"]
if len(sys.argv) == 2:
    base = sys.argv[1]
    base_paths = {
        path.decode() for path in shared["git"]("ls-tree", "-r", "--name-only", "-z", base).stdout.split(b"\0")
        if path and not path.startswith(b"evidence/") and path != b"README.md"
    }
    assert base_paths == set(latest["scope_paths"])
    now = {p: shared["digest"](shared["git"]("show", f"{base}:{p}").stdout) for p in base_paths}
    assert current["spec_sha256"] == latest["spec_sha256"]
    changed = {p for p in base_paths if now[p] != artifact(p)["sha256"]}
    assert changed == {
        "crates/chess-bot/src/lib.rs", "crates/chess-core/src/game.rs",
        "crates/chess-core/src/lib.rs", "crates/chess-core/src/position.rs",
    }, changed
    assert set(latest["scope_paths"]) <= set(current["scope_paths"])
    assert not shared["git"]("diff", base, "--", "evidence/task_1", "evidence/task_2", "evidence/task_3", "evidence/task_4", "evidence/task_5").stdout
    print("Base", base)
    print("Task 6 edited shared inputs:", *sorted(changed), sep="\n  ")
    print("Task 6 scope additions:", *sorted(set(current["scope_paths"]) - base_paths), sep="\n  ")
else:
    assert current["scope_paths"] == latest["scope_paths"]
    now = {p: artifact(p)["sha256"] for p in latest["scope_paths"]}
assert fingerprint({p: now[p] for p in spec}) == latest["spec_sha256"]
print("Specification", latest["spec_sha256"], "matches after restoring original POSIX mode metadata.")
snapshots = {n: shared["read"](f"evidence/task_{n+1}/logs/prerequisite-paths.json") for n in (2,3,4)} | {5: now}
transition_paths = {
    2: {"crates/chess-core/src/lib.rs", "crates/chess-core/src/game.rs", "crates/chess-core/src/position.rs"},
    3: {"Cargo.lock","crates/chess-core/Cargo.toml","crates/chess-core/src/game.rs","crates/chess-core/src/lib.rs","crates/chess-core/src/variant.rs","src-tauri/Cargo.lock"},
    4: {"Cargo.lock","crates/chess-bot/Cargo.toml","crates/chess-bot/src/lib.rs","crates/chess-core/src/game.rs","crates/chess-core/src/lib.rs"},
}
validator = Draft202012Validator(shared["read"]("SCHEMAS/task-result.v1.schema.json"))
new_trace = Path("evidence/task_6/logs/prerequisite-browser.log").read_text()
for n, result in results.items():
    validator.validate(result)
    assert result["task_id"] == n and result["status"] == "verified-local"
    assert [r["id"] for r in result["acceptance"]] == tasks[n]["acceptance_ids"]
    assert all(r["status"] == "pass" for r in result["acceptance"])
    assert [r["task_id"] for r in result["prerequisite_evidence"]] == tasks[n]["dependencies"]
    for row in result["prerequisite_evidence"]:
        assert row["path"] == f'evidence/task_{row["task_id"]}/result.json'
        assert artifact(row["path"])["sha256"] == row["sha256"]
    report = f"evidence/task_{n}/report.md"
    assert Path(report).read_text().startswith(f"# Task {n}")
    assert report in {a["path"] for r in results.values() for a in r["artifacts"]}
    absent = []
    for entry in result["artifacts"]:
        if not Path(entry["path"]).is_file():
            assert entry["path"].startswith(("target/", "dist/"))
            absent.append(entry["path"])
        else:
            assert entry == artifact(entry["path"]), entry["path"]
    assert result["source_identity"]["spec_sha256"] == latest["spec_sha256"]
    print(f"Task {n} schema, acceptance IDs/status, prerequisite chain, report, and all retained command logs/artifact hashes pass.")
    print(f"Task {n} historical generated files absent ({len(absent)}):", *absent, sep="\n  ")
    if n not in snapshots:
        continue
    history = snapshots[n]
    scope = result["source_identity"]
    assert set(history) == set(scope["scope_paths"]) <= set(now)
    assert fingerprint(history) == scope["scope_sha256"]
    print(f'Task {n} canonical scope matches {scope["scope_sha256"]}.')
    if n < 5:
        newer = snapshots[n + 1]
        changed = {p for p in history if history[p] != newer[p]}
        assert changed == transition_paths[n], changed
        print("Recorded path changes for the following task:", *sorted(changed), sep="\n  ")
    original = Path(f"evidence/task_{n}/logs/parity.log").read_text().splitlines()
    identical = next(line.rsplit("sha256 ", 1)[1] for line in original if "identical" in line and "sha256 " in line)
    assert identical in new_trace, (n, identical)
    print(f"Task {n} native and live Chromium trace reproduces historical SHA-256 {identical}.")
