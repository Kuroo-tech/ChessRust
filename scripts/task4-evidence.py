"""Run Task 4 checks and assemble and validate their evidence."""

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
ROOT = Path("evidence/task_4")
LOGS = ROOT / "logs"
REPORT = ROOT / "report.md"
RESULT = ROOT / "result.json"
PARENTS = [Path(f"evidence/task_{task}/result.json") for task in (2, 3)]
GROUPS = {
    "04-A": ("canonical-records-and-pgn", ("rules", "reference"), "Exact raw bytes, immutable canonical records, both variants and nested PGN round trips."),
    "04-B": ("strict-portable-validation", ("rules",), "Invalid records, moves, graph links, versions and oversized inputs are rejected."),
    "04-C": ("immutable-analysis-branches", ("rules",), "Stable path IDs, branch edits and promotion leave archived mainline and official references intact."),
    "04-D": ("native-browser-parity", ("rules", "parity", "prior-parity", "purity", "core-graphs"), "Seeded parser mutations, native/browser equivalence and locked Rust dependency profiles."),
}
GATES = (
    "diff", "fmt", "shell-fmt", "check", "clippy", "test", "wasm-check", "profiles",
    "offline-tests", "spec", "prerequisite-after", "prerequisite-smoke", "environment",
    "trunk", "browser-regression", "bundle", "audit", "timing", "shell-lock",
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


def verify_prerequisites():
    tasks = shared["manifest"]()
    current = shared["identity"]()
    before = shared["read"](LOGS / "prerequisite-paths.json")
    receipt = (LOGS / "prerequisite-before.log").read_text()
    for task in (1, 2, 3):
        for name in ("report.md", "result.json"):
            path = Path(f"evidence/task_{task}/{name}")
            assert f"{artifact(path)['sha256']}  {path}" in receipt
    for path in PARENTS:
        prior = shared["read"](path)
        Draft202012Validator(shared["read"]("SCHEMAS/task-result.v1.schema.json")).validate(prior)
        task = tasks[prior["task_id"]]
        assert prior["status"] == "verified-local"
        assert [row["id"] for row in prior["acceptance"]] == task["acceptance_ids"]
        assert all(row["status"] == "pass" for row in prior["acceptance"])
        assert [row["task_id"] for row in prior["prerequisite_evidence"]] == task["dependencies"]
        for row in prior["prerequisite_evidence"]:
            assert artifact(row["path"])["sha256"] == row["sha256"]
        for row in prior["artifacts"]:
            assert artifact(row["path"]) == row
        identity = prior["source_identity"]
        assert current["spec_sha256"] == identity["spec_sha256"]
        assert set(identity["scope_paths"]) <= set(current["scope_paths"])
        if prior["task_id"] == 3:
            assert set(before) == set(identity["scope_paths"])
            entries = [
                {"mode": f"{stat.S_IMODE(Path(path).stat().st_mode):04o}", "path": path, "sha256": digest}
                for path, digest in sorted(before.items(), key=lambda pair: pair[0].encode())
            ]
            encoded = json.dumps(entries, ensure_ascii=False, sort_keys=True, separators=(",", ":")).encode()
            assert shared["digest"](encoded) == identity["scope_sha256"]
    changed = [path for path, sha in before.items() if artifact(path)["sha256"] != sha]
    assert set(changed) == {"Cargo.lock", "src-tauri/Cargo.lock", "crates/chess-core/Cargo.toml",
                            "crates/chess-core/src/lib.rs", "crates/chess-core/src/game.rs",
                            "crates/chess-core/src/variant.rs"}
    print("PASS original Task 3 scope reconstructed and Task 2/3 prerequisite artifacts and chain verified.")
    print("Task 2 historical scope was independently verified by Task 3 before its own changes.")
    print("Impacted prior paths:", *changed, sep="\n  ")
    print("Task 4 scope additions:", *sorted(set(current["scope_paths"]) - before.keys()), sep="\n  ")


def benchmarks():
    path = LOGS / "timing.log"
    if not path.with_suffix(".command").exists() or shared["read"](path.with_suffix(".command"))["status"] != "pass":
        return []
    with path.open(newline="") as stream:
        first, *warm = list(csv.DictReader(stream))
    assert first["sample"] == "0" and len(warm) == 30
    environment = (LOGS / "environment.log").read_text()
    cpu = re.search(r"^Model name:\s*(.+)$", environment, re.MULTILINE)[1]
    rust = re.search(r"^release:\s*(\S+)", environment, re.MULTILINE)[1]
    results = []
    for kind in ("import", "export"):
        key = f"{kind}_ns"
        elapsed = sorted(int(row[key]) for row in warm)
        p50 = elapsed[math.ceil(len(warm) * .5) - 1] / 1e6
        p95 = elapsed[math.ceil(len(warm) * .95) - 1] / 1e6
        results.append({
            "name": f"Native PGN {kind} of 128 mixed-variant games",
            "configuration": {"profile": "release thin LTO", "target": "x86_64-unknown-linux-gnu",
                              "rust": rust, "cpu": cpu, "threads": 1, "warm_samples": 30,
                              "first_samples": 1, "games": int(first["games"]), "nodes": int(first["nodes"]),
                              "input_bytes": int(first["input_bytes"]), "export_bytes": int(first["export_bytes"])},
            "evidence_path": str(path),
            "summary": f"First {int(first[key]) / 1e6:.3f} ms. Warm p50 {p50:.3f} ms, p95 {p95:.3f} ms.",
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
        capabilities.append({"id": capability, "tier": "Core", "status":
                             {"pass": "verified", "fail": "blocked", "not-run": "not-evaluated"}[status],
                             "reason": reason, "evidence_paths": paths})
    gates = {name: commands.get(name, {}).get("status", "not-run") for name in GATES}
    gates.update({row["id"]: row["status"] for row in acceptance})
    blockers = [f"{name} {status}" for name, status in gates.items() if status != "pass"]
    status = "verified-local" if not blockers else "blocked" if "fail" in gates.values() else "implemented-unverified"
    files = [path for path in sorted(LOGS.rglob("*")) if path.is_file()]
    files.extend([REPORT, *(path.with_name("report.md") for path in PARENTS)])
    for folder in ("dist", "parity", "prior-parity"):
        files.extend(path for path in sorted(Path(f"target/task4-{folder}").glob("*")) if path.is_file())
    result = {
        "schema_version": 1, "spec_id": "chessrust", "task_id": 4,
        "prerequisite_evidence": [{"task_id": shared["read"](path)["task_id"], "path": str(path),
                                   "sha256": artifact(path)["sha256"]} for path in PARENTS],
        "source_identity": shared["identity"](), "status": status,
        "commands": list(commands.values()), "acceptance": acceptance, "capabilities": capabilities,
        "artifacts": [artifact(path) for path in files], "benchmarks": benchmarks(),
        "blockers": blockers, "branch_blockers": [],
        "rollback": "Revert the scoped core source changes and both lockfiles, then remove Task 4 modules, tests, tools, evidence and isolated build output.",
        "purity": {"status": commands.get("purity", {}).get("status", "not-run"),
                   "evidence_path": commands.get("purity", {}).get("evidence_path", str(REPORT)),
                   "reason": "Owned PGN, record, hash and tree logic stays in Rust. Python and browser probes are development-only."},
        "offline_egress": {"status": commands.get("browser-regression", {}).get("status", "not-run"),
                           "evidence_path": commands.get("browser-regression", {}).get("evidence_path", str(REPORT)),
                           "reason": "Browser release fixture and native/WASM parity requested only loopback assets."},
    }
    validate(result)
    RESULT.write_text(json.dumps(result, ensure_ascii=False, indent=2) + "\n")


def validate(result):
    Draft202012Validator(shared["read"]("SCHEMAS/task-result.v1.schema.json")).validate(result)
    tasks = shared["manifest"]()
    task = tasks[4]
    assert result["task_id"] == task["id"]
    assert [row["id"] for row in result["acceptance"]] == task["acceptance_ids"]
    assert [row["task_id"] for row in result["prerequisite_evidence"]] == task["dependencies"]
    for row, path in zip(result["prerequisite_evidence"], PARENTS, strict=True):
        assert row["path"] == str(path) and artifact(path)["sha256"] == row["sha256"]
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
    accepted = {1, 2, 3, 4} if result["status"] == "verified-local" else {1, 2, 3}
    return shared["eligibility"](accepted, tasks)


if __name__ == "__main__":
    action, *args = sys.argv[1:]
    if action == "record":
        raise SystemExit(record(args[0], args[1:]))
    if action == "prerequisite":
        verify_prerequisites()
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
              f"Task 4 is {result['status']}. Eligible tasks: {eligible}.")
    else:
        raise SystemExit("expected record, prerequisite, assemble, or validate")
