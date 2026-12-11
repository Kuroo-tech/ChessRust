"""Record Task 2 commands and validate the result against schema, manifest and files."""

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
ROOT = Path("evidence/task_2")
LOGS = ROOT / "logs"
RESULT = ROOT / "result.json"
REPORT = ROOT / "report.md"
PREREQUISITE = Path("evidence/task_1/result.json")

GROUPS = {
    "02-A": (("standard", "reference", "perft-timing"), "Golden Perft, independently compared move generation, Standard castling, promotion, en passant and notation."),
    "02-B": (("standard",), "Terminal state, draw claims, automatic draws, injected clocks, no-mate and uncertain flags, and failed-command atomicity."),
    "02-C": (("standard", "reference"), "Seeded legal replay, FEN/SAN/UCI, counters, repetition, stale revisions and bounded malformed input."),
    "02-D": (("parity", "reference", "purity", "wasm-feature-tree"), "Identical native and Chromium WASM traces, independent test-only reference and locked pure core graph."),
}
CAPABILITIES = ["standard-legality", "standard-game-and-clock", "validated-standard-notation", "native-browser-rules-parity"]
GATES = (
    "diff", "fmt", "shell-fmt", "check", "clippy", "test", "wasm-check",
    "profile-gates", "spec", "trunk", "browser-regression", "bundle", "audit",
    "task1-smoke", "prerequisite-integrity", "environment", "offline-tests",
)


def record(name, command):
    assert name.replace("-", "").isalnum() and command
    LOGS.mkdir(parents=True, exist_ok=True)
    log = LOGS / f"{name}.log"
    receipt = LOGS / f"{name}.command"
    assert not receipt.exists(), f"preserve previous run of {name}, use a new name"
    start = time.monotonic()
    with log.open("wb") as output:
        result = subprocess.run(command, stdout=output, stderr=subprocess.STDOUT)
    elapsed = round((time.monotonic() - start) * 1000)
    receipt.write_text(json.dumps({
        "command": shlex.join(command),
        "exit_code": result.returncode,
        "duration_ms": elapsed,
        "environment": f"{platform.system()} {platform.release()} {platform.machine()} Codex Cloud",
        "status": "pass" if result.returncode == 0 else "fail",
        "evidence_path": log.as_posix(),
        "reason": "" if result.returncode == 0 else "See command output.",
    }, indent=2) + "\n")
    sys.stdout.buffer.write(log.read_bytes())
    return result.returncode


def load_json(path):
    return json.loads(path.read_text())


def path_for(name):
    return (LOGS / f"{name}.log").as_posix()


def verify_prerequisite():
    prior = load_json(PREREQUISITE)
    shared["check_result"](prior, check_files=False)
    assert prior["status"] == "verified-local"
    assert all(group["status"] == "pass" for group in prior["acceptance"])
    for artifact in prior["artifacts"]:
        assert shared["artifact"](shared["plain_file"](artifact["path"])) == artifact

    receipt = (LOGS / "prerequisite.log").read_text()
    for path in [PREREQUISITE, Path("evidence/task_1/report.md")]:
        assert f"{shared['artifact'](path)['sha256']}  {path}" in receipt
    previous = prior["source_identity"]
    current = shared["identity"]()
    assert current["spec_sha256"] == previous["spec_sha256"]
    assert set(previous["scope_paths"]) <= set(current["scope_paths"])

    # Normalize the module wiring to its Task 1 form and verify the original fingerprint.
    # This checks that Task 1 behavior, fixtures and all other original scope inputs survived.
    lib_path = "crates/chess-core/src/lib.rs"
    lib = Path(lib_path).read_text().replace(
        "Canonical chess rules and the preserved Task 1 feasibility probes.",
        "Fixed feasibility fixtures for the selected rule and notation libraries.",
    ).replace("mod adjudication;\nmod game;\nmod position;\n\n", "").replace(
        "use cozy_chess::{Board, Move as ProbeMove, util};\npub use game::*;\npub use position::*;",
        "use cozy_chess::{Board, Move, Piece, Square, util};",
    ).replace("let mv: ProbeMove", "let mv: Move")
    entries = []
    for value in sorted(previous["scope_paths"], key=lambda path: path.encode()):
        file = shared["plain_file"](value)
        data = lib.encode() if value == lib_path else file.read_bytes()
        entries.append({"mode": f"{stat.S_IMODE(file.stat().st_mode):04o}", "path": value,
                        "sha256": shared["digest"](data)})
    serialized = json.dumps(entries, ensure_ascii=False, sort_keys=True, separators=(",", ":"))
    assert shared["digest"](serialized.encode()) == previous["scope_sha256"]
    print("PASS previous report and result hashes, original artifacts, unchanged spec and normalized Task 1 scope.")
    print("Task 1 path impacted by module wiring:", lib_path)
    print("Task 2 scope additions:")
    for path in sorted(set(current["scope_paths"]) - set(previous["scope_paths"])):
        print(f"  {path}")


def benchmark_samples():
    with (LOGS / "perft-timing.log").open(newline="") as stream:
        reader = csv.DictReader(stream)
        rows = list(reader)
    environment = (LOGS / "environment.log").read_text()
    cpu = re.search(r"^Model name:\s*(.+)$", environment, re.MULTILINE)[1]
    rust = re.search(r"^release:\s*(\S+)", environment, re.MULTILINE)[1]
    metrics = []
    for fixture in ("start", "kiwipete"):
        group = [row for row in rows if row["fixture"] == fixture]
        cold, *warm = group
        assert cold["sample"] == "0" and len(warm) == 30
        elapsed = sorted(int(row["elapsed_ns"]) for row in warm)
        median = elapsed[math.ceil(len(warm) * 0.5) - 1] / 1e6
        tail = elapsed[math.ceil(len(warm) * 0.95) - 1] / 1e6
        nodes = int(cold["nodes"])
        metrics.append({
            "name": f"Standard {fixture} Perft",
            "configuration": {"target": "x86_64-unknown-linux-gnu", "profile": "release thin LTO",
                              "rust": rust, "cpu": cpu, "threads": 1,
                              "depth": int(cold["depth"]), "first_samples": 1, "warm_samples": 30,
                              "nodes_per_sample": nodes},
            "evidence_path": path_for("perft-timing"),
            "summary": f"First {int(cold['elapsed_ns']) / 1e6:.3f} ms. Warm p50 {median:.3f} ms, "
                       f"p95 {tail:.3f} ms. Throughput at p50 {nodes / (median / 1000):,.0f} nodes/s.",
        })
    return metrics


def assemble():
    records = {path.stem: load_json(path) for path in sorted(LOGS.glob("*.command"))}
    acceptance = []
    capabilities = []
    for (identifier, (names, reason)), capability in zip(GROUPS.items(), CAPABILITIES, strict=True):
        statuses = [records.get(name, {}).get("status", "not-run") for name in names]
        status = "fail" if "fail" in statuses else ("not-run" if "not-run" in statuses else "pass")
        paths = [path_for(name) for name in names if name in records]
        acceptance.append({"id": identifier, "status": status, "reason": reason, "evidence_paths": paths})
        capabilities.append({"id": capability, "tier": "Core", "reason": reason, "evidence_paths": paths,
                             "status": {"pass": "verified", "fail": "blocked", "not-run": "not-evaluated"}[status]})
    gates = {name: records.get(name, {}).get("status", "not-run") for name in GATES}
    blockers = [f"{name} {status}" for name, status in gates.items() if status != "pass"]
    blockers += [f"{row['id']} {row['status']}" for row in acceptance if row["status"] != "pass"]
    status = "verified-local" if not blockers else ("blocked" if any(b.endswith(" fail") for b in blockers)
                                                    else "implemented-unverified")
    scopes = shared["identity"]()
    prerequisites = [{"task_id": 1, "path": PREREQUISITE.as_posix(),
                      "sha256": shared["artifact"](PREREQUISITE)["sha256"]}]
    if "perft-timing" in records and records["perft-timing"]["status"] == "pass":
        samples = benchmark_samples()
    else:
        samples = []
    artifacts = [p for p in sorted(LOGS.rglob("*")) if p.is_file()]
    artifacts.extend([REPORT, Path("evidence/task_1/report.md")])
    for directory in ("target/task2-dist", "target/task2-parity"):
        artifacts.extend(path for path in sorted(Path(directory).glob("*")) if path.is_file())

    result = {
        "schema_version": 1, "spec_id": "chessrust", "task_id": 2,
        "prerequisite_evidence": prerequisites, "source_identity": scopes, "status": status,
        "commands": list(records.values()), "acceptance": acceptance, "capabilities": capabilities,
        "artifacts": [shared["artifact"](path) for path in artifacts], "benchmarks": samples,
        "blockers": blockers, "branch_blockers": [],
        "rollback": "Remove Task 2 source, example, tooling and evidence paths. Revert only the Task 2 module declarations and probe import alias in chess-core/src/lib.rs. Generated Task 2 builds and browser fixtures are isolated under target/task2-*.",
        "purity": {"status": records.get("purity", {}).get("status", "not-run"),
                   "evidence_path": path_for("purity") if "purity" in records else REPORT.as_posix(),
                   "reason": "Rust-only board/reducer; independent Python reference and browser harness are dev-only."},
        "offline_egress": {"status": records.get("browser-regression", {}).get("status", "not-run"),
                           "evidence_path": path_for("browser-regression") if "browser-regression" in records else REPORT.as_posix(),
                           "reason": "Existing browser release smoke observed only local-origin UI/worker assets."},
    }
    validate(result)
    RESULT.write_text(json.dumps(result, ensure_ascii=False, indent=2) + "\n")


def validate(result):
    schema = shared["read"]("SCHEMAS/task-result.v1.schema.json")
    Draft202012Validator(schema).validate(result)
    tasks = shared["manifest"]()
    task = tasks[2]
    assert result["task_id"] == task["id"]
    assert [row["id"] for row in result["acceptance"]] == task["acceptance_ids"]
    assert [row["task_id"] for row in result["prerequisite_evidence"]] == task["dependencies"]
    assert set([task["file"], *task["contracts"], *task["schemas"]]) <= set(result["source_identity"]["scope_paths"])
    assert result["source_identity"] == shared["identity"]()
    previous = load_json(PREREQUISITE)
    shared["check_result"](previous, check_files=False)
    assert previous["status"] in {"verified-local", "accepted-with-disabled-capabilities"}
    assert previous["source_identity"]["spec_sha256"] == result["source_identity"]["spec_sha256"]
    assert set(previous["source_identity"]["scope_paths"]) <= set(result["source_identity"]["scope_paths"])
    for row in result["prerequisite_evidence"]:
        assert row["path"] == PREREQUISITE.as_posix()
        assert shared["artifact"](shared["plain_file"](row["path"]))["sha256"] == row["sha256"]
    assert len({row["id"] for row in result["capabilities"]}) == len(result["capabilities"])
    assert len({row["path"] for row in result["artifacts"]}) == len(result["artifacts"])
    for row in result["artifacts"]:
        assert shared["artifact"](shared["plain_file"](row["path"])) == row
    for command in result["commands"]:
        assert (command["exit_code"] == 0) == (command["status"] == "pass")
    referenced = [row["evidence_path"] for row in
                  [*result["commands"], *result["benchmarks"], result["purity"], result["offline_egress"]]]
    referenced += [p for row in [*result["acceptance"], *result["capabilities"]] for p in row["evidence_paths"]]
    for path in referenced:
        shared["plain_file"](path)
    report = REPORT.read_text()
    assert result["status"] in report
    assert all(identifier in report for identifier in task["acceptance_ids"])
    accepted = {1, 2} if result["status"] == "verified-local" else {1}
    return shared["eligibility"](accepted, tasks)


if __name__ == "__main__":
    action, *arguments = sys.argv[1:]
    if action == "record":
        raise SystemExit(record(arguments[0], arguments[1:]))
    if action == "prerequisite":
        verify_prerequisite()
    elif action == "assemble":
        assemble()
    elif action == "validate":
        result = load_json(RESULT)
        eligible = validate(result)
        malformed = {**result, "acceptance": [result["acceptance"][0]] * 4}
        try:
            validate(malformed)
        except AssertionError:
            pass
        else:
            raise AssertionError("duplicate acceptance IDs were accepted")
        print(f"PASS schema, manifest, negative duplicate ID, source identity and artifact hashes. "
              f"Task 2 is {result['status']}. Eligible tasks: {eligible}.")
    else:
        raise SystemExit("expected record, prerequisite, assemble, or validate")
