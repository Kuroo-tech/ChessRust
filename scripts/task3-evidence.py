"""Record and validate the Task 3 acceptance and prerequisite evidence."""

import csv
import json
import math
from pathlib import Path
import platform
import re
import runpy
import shlex
import stat
import subprocess
import sys
import time

from jsonschema import Draft202012Validator

shared = runpy.run_path("scripts/task1-evidence.py")
ROOT = Path("evidence/task_3")
LOGS = ROOT / "logs"
REPORT = ROOT / "report.md"
RESULT = ROOT / "result.json"
PRIOR = Path("evidence/task_2/result.json")
PRIOR_REPORT = PRIOR.with_name("report.md")
GROUPS = {
    "03-A": ("indexed-starts", ("rules", "reference"), "All 960 starts, constraints, inverse index and injected uniform selection."),
    "03-B": ("chess960-castling", ("rules", "reference"), "Both colors and wings, overlapping endpoints, check, paths, rights loss and canonical notation."),
    "03-C": ("variant-replay", ("rules", "reference", "baseline", "perft-timing"), "Published and differential Perft, seeded legal replay, special moves and malformed FEN."),
    "03-D": ("variant-identity-and-parity", ("rules", "parity", "standard-parity", "purity", "core-graphs"), "Variant and history identities, actual browser WASM parity and unchanged Standard regression."),
}
GATES = (
    "diff", "fmt", "shell-fmt", "check", "clippy", "test", "wasm-check", "profiles",
    "offline-tests", "spec", "prerequisite-after", "prerequisite-smoke", "environment",
    "trunk", "browser-regression", "bundle", "audit",
)


def artifact(path):
    return shared["artifact"](shared["plain_file"](str(path)))


def record(name, command):
    assert name.replace("-", "").isalnum() and command
    log = LOGS / f"{name}.log"
    receipt = log.with_suffix(".command")
    assert not receipt.exists(), receipt
    start = time.monotonic()
    with log.open("wb") as stream:
        code = subprocess.run(command, stdout=stream, stderr=subprocess.STDOUT).returncode
    receipt.write_text(json.dumps({
        "command": shlex.join(command), "exit_code": code,
        "duration_ms": round((time.monotonic() - start) * 1000),
        "environment": f"{platform.system()} {platform.release()} {platform.machine()} Codex Cloud",
        "status": "pass" if code == 0 else "fail",
        "evidence_path": str(log), "reason": "" if code == 0 else "See command output.",
    }, indent=2) + "\n")
    sys.stdout.buffer.write(log.read_bytes())
    return code


def verify_prerequisite():
    prior = shared["read"](PRIOR)
    Draft202012Validator(shared["read"]("SCHEMAS/task-result.v1.schema.json")).validate(prior)
    tasks = shared["manifest"]()
    assert prior["status"] == "verified-local"
    assert [row["id"] for row in prior["acceptance"]] == tasks[2]["acceptance_ids"]
    assert all(row["status"] == "pass" for row in prior["acceptance"])
    for row in prior["artifacts"]:
        assert artifact(row["path"]) == row
    receipt = (LOGS / "prerequisite-before.log").read_text()
    for path in (PRIOR, PRIOR_REPORT, Path("evidence/task_1/result.json"), Path("evidence/task_1/report.md")):
        assert f"{artifact(path)['sha256']}  {path}" in receipt
    parent = prior["prerequisite_evidence"]
    assert len(parent) == 1 and parent[0]["task_id"] == 1
    assert artifact(parent[0]["path"])["sha256"] == parent[0]["sha256"]
    current = shared["identity"]()
    original = prior["source_identity"]
    assert current["spec_sha256"] == original["spec_sha256"]
    assert set(original["scope_paths"]) <= set(current["scope_paths"])
    previous_paths = shared["read"](LOGS / "prerequisite-paths.json")
    assert set(previous_paths) == set(original["scope_paths"])
    entries = []
    changed = []
    for path, digest in sorted(previous_paths.items(), key=lambda pair: pair[0].encode()):
        file = shared["plain_file"](path)
        entries.append({"mode": f"{stat.S_IMODE(file.stat().st_mode):04o}", "path": path, "sha256": digest})
        if artifact(path)["sha256"] != digest:
            changed.append(path)
    encoded = json.dumps(entries, ensure_ascii=False, sort_keys=True, separators=(",", ":")).encode()
    assert shared["digest"](encoded) == original["scope_sha256"]
    assert set(changed) == {f"crates/chess-core/src/{name}.rs" for name in ("lib", "position", "game")}
    additions = sorted(set(current["scope_paths"]) - set(original["scope_paths"]))
    print("PASS original Task 2 scope reconstructed, prior artifacts and chain verified, spec unchanged.")
    print("Impacted previous scope paths:", *changed, sep="\n  ")
    print("New Task 3 scope paths:", *additions, sep="\n  ")
    print("Impact: rerun Standard legality, reducer, Perft, replay, native/WASM and browser smoke.")


def benchmarks():
    results = []
    environment = (LOGS / "environment.log").read_text()
    cpu = re.search(r"^Model name:\s*(.+)$", environment, re.MULTILINE)[1]
    rust = re.search(r"^release:\s*(\S+)", environment, re.MULTILINE)[1]
    for name in ("baseline", "perft-timing"):
        path = LOGS / f"{name}.log"
        if not path.with_suffix(".command").exists() or shared["read"](path.with_suffix(".command"))["status"] != "pass":
            continue
        with path.open(newline="") as stream:
            rows = list(csv.DictReader(stream))
        for fixture in dict.fromkeys(row["fixture"] for row in rows):
            cold, *warm = [row for row in rows if row["fixture"] == fixture]
            assert cold["sample"] == "0" and len(warm) == 30
            elapsed = sorted(int(row["elapsed_ns"]) for row in warm)
            p50 = elapsed[math.ceil(len(warm) * .5) - 1] / 1e6
            p95 = elapsed[math.ceil(len(warm) * .95) - 1] / 1e6
            nodes = int(cold["nodes"])
            results.append({
                "name": f"{name} {fixture}",
                "configuration": {"profile": "release thin LTO", "target": "x86_64-unknown-linux-gnu",
                                  "rust": rust, "cpu": cpu, "threads": 1, "warm_samples": 30,
                                  "first_samples": 1, "depth": int(cold["depth"]), "nodes": nodes},
                "evidence_path": str(path),
                "summary": f"First {int(cold['elapsed_ns']) / 1e6:.3f} ms. "
                           f"Warm p50 {p50:.3f} ms, p95 {p95:.3f} ms. {nodes / (p50 / 1000):,.0f} nodes/s at p50.",
            })
    return results


def assemble():
    commands = {path.stem: shared["read"](path) for path in sorted(LOGS.glob("*.command"))}
    acceptance, capabilities = [], []
    for identifier, (capability, names, reason) in GROUPS.items():
        statuses = [commands.get(name, {}).get("status", "not-run") for name in names]
        status = "fail" if "fail" in statuses else "not-run" if "not-run" in statuses else "pass"
        paths = [commands[name]["evidence_path"] for name in names if name in commands]
        acceptance.append({"id": identifier, "status": status, "evidence_paths": paths, "reason": reason})
        capabilities.append({
            "id": capability, "tier": "Core", "status": {"pass": "verified", "fail": "blocked",
            "not-run": "not-evaluated"}[status], "reason": reason, "evidence_paths": paths,
        })
    gates = {name: commands.get(name, {}).get("status", "not-run") for name in GATES}
    gates.update({row["id"]: row["status"] for row in acceptance})
    blockers = [f"{name} {status}" for name, status in gates.items() if status != "pass"]
    status = "verified-local" if not blockers else "blocked" if "fail" in gates.values() else "implemented-unverified"
    files = [path for path in sorted(LOGS.rglob("*")) if path.is_file()]
    files.extend([REPORT, PRIOR_REPORT])
    for folder in ("dist", "parity", "standard-parity"):
        files.extend(path for path in sorted(Path(f"target/task3-{folder}").glob("*")) if path.is_file())
    result = {
        "schema_version": 1, "spec_id": "chessrust", "task_id": 3,
        "prerequisite_evidence": [{"task_id": 2, "path": str(PRIOR), "sha256": artifact(PRIOR)["sha256"]}],
        "source_identity": shared["identity"](), "status": status,
        "commands": list(commands.values()), "acceptance": acceptance, "capabilities": capabilities,
        "artifacts": [artifact(path) for path in files], "benchmarks": benchmarks(),
        "blockers": blockers, "branch_blockers": [],
        "rollback": "Revert Task 3 edits in chess-core/src/lib.rs, position.rs and game.rs and remove the Task 3-only files listed in the scope audit. Remove Task 3 evidence and isolated build outputs.",
        "purity": {"status": commands.get("purity", {}).get("status", "not-run"),
                   "evidence_path": commands.get("purity", {}).get("evidence_path", str(REPORT)),
                   "reason": "Shared Rust-only rules backend. Independent Python reference and WASM harness are development tools."},
        "offline_egress": {"status": commands.get("browser-regression", {}).get("status", "not-run"),
                           "evidence_path": commands.get("browser-regression", {}).get("evidence_path", str(REPORT)),
                           "reason": "Browser release and parity fixtures observed only loopback-origin requests."},
    }
    validate(result)
    RESULT.write_text(json.dumps(result, ensure_ascii=False, indent=2) + "\n")


def validate(result):
    Draft202012Validator(shared["read"]("SCHEMAS/task-result.v1.schema.json")).validate(result)
    tasks = shared["manifest"]()
    task = tasks[3]
    assert result["task_id"] == task["id"]
    assert [row["id"] for row in result["acceptance"]] == task["acceptance_ids"]
    assert [row["task_id"] for row in result["prerequisite_evidence"]] == task["dependencies"]
    for row in result["prerequisite_evidence"]:
        assert row["path"] == str(PRIOR)
        assert artifact(row["path"])["sha256"] == row["sha256"]
    assert result["source_identity"] == shared["identity"]()
    assert set([task["file"], *task["contracts"], *task["schemas"]]) <= set(result["source_identity"]["scope_paths"])
    assert len({row["id"] for row in result["capabilities"]}) == len(result["capabilities"])
    assert len({row["path"] for row in result["artifacts"]}) == len(result["artifacts"])
    for row in result["artifacts"]:
        assert artifact(row["path"]) == row
    for row in result["commands"]:
        assert (row["exit_code"] == 0) == (row["status"] == "pass")
    referenced = [row["evidence_path"] for row in
                  [*result["commands"], *result["benchmarks"], result["purity"], result["offline_egress"]]]
    referenced += [path for row in [*result["acceptance"], *result["capabilities"]] for path in row["evidence_paths"]]
    for path in referenced:
        shared["plain_file"](path)
    report = REPORT.read_text()
    assert result["status"] in report and all(identifier in report for identifier in task["acceptance_ids"])
    accepted = {1, 2, 3} if result["status"] == "verified-local" else {1, 2}
    return shared["eligibility"](accepted, tasks)


if __name__ == "__main__":
    action, *args = sys.argv[1:]
    if action == "record":
        raise SystemExit(record(args[0], args[1:]))
    if action == "prerequisite":
        verify_prerequisite()
    elif action == "assemble":
        assemble()
    elif action == "validate":
        result = shared["read"](RESULT)
        eligible = validate(result)
        try:
            validate({**result, "acceptance": [result["acceptance"][0]] * 4})
        except AssertionError:
            pass
        else:
            raise AssertionError("duplicate acceptance IDs were accepted")
        print(f"PASS schema, manifest, negative duplicate ID, source identity and artifact hashes. "
              f"Task 3 is {result['status']}. Eligible tasks: {eligible}.")
    else:
        raise SystemExit("expected record, prerequisite, assemble, or validate")
