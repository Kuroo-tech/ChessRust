"""Record Task 6 command outcomes and validate the resulting evidence."""

import csv
import json
from pathlib import Path
import platform
import runpy
import shlex
import subprocess
import sys
import time

from jsonschema import Draft202012Validator

shared = runpy.run_path("scripts/task1-evidence.py")
ROOT = Path("evidence/task_6")
LOGS = ROOT / "logs"
RESULT = ROOT / "result.json"
MANIFEST = shared["manifest"]()
TASK = MANIFEST[6]
GROUPS = {
    "06-A": ("Focused legality, terminal and mate fixtures, exact MultiPV, cancellation and deadline.", ("final-scalar-tests", "baseline-reference")),
    "06-B": ("TT bounds and history identity, exact aggregate node/memory limits, bitboard deltas and rollback.", ("final-scalar-tests",)),
    "06-C": ("Scalar parity in a Chromium worker and native, independent comparison, and raw benchmark samples.", ("baseline-reference", "browser-scalar-final", "native-metrics-final", "baseline-size")),
    "06-D": ("Same reusable Rust crate for synchronous consumers with injected control and no I/O or secondary runtime engine.", ("final-scalar-tests", "purity-final", "graphs")),
}
GATES = {
    "final-diff", "final-fmt", "final-check", "final-clippy", "final-test", "final-wasm-check", "final-profiles", "spec",
    "prerequisite-integrity", "prerequisite-smoke", "prerequisite-browser",
    "impact", "final-trunk", "final-browser-regression", "final-bundle", "purity-final", "graphs", "environment",
    "prerequisite-after-traces", "shell-lock",
}


def record(name, command):
    assert name.replace("-", "").isalnum() and command
    LOGS.mkdir(parents=True, exist_ok=True)
    log = LOGS / f"{name}.log"
    receipt = log.with_suffix(".command")
    assert not receipt.exists(), receipt
    start = time.monotonic()
    with log.open("wb") as output:
        code = subprocess.run(command, stdout=output, stderr=subprocess.STDOUT).returncode
    receipt.write_text(json.dumps({
        "command": shlex.join(command),
        "exit_code": code,
        "duration_ms": round((time.monotonic() - start) * 1000),
        "environment": f"{platform.system()} {platform.release()} {platform.machine()} Codex Cloud",
        "status": "pass" if code == 0 else "fail",
        "evidence_path": str(log),
        "reason": "" if code == 0 else "See the captured output.",
    }, indent=2) + "\n")
    if code:
        sys.stderr.write(log.read_text(errors="replace")[-10_000:])
    else:
        print(f"{name} passed. {log}")
    return code


def artifact(path):
    return shared["artifact"](shared["plain_file"](str(path)))


def hash_source():
    current = shared["identity"]()
    base = shared["read"]("evidence/task_5/result.json")["source_identity"]
    assert set(base["scope_paths"]) <= set(current["scope_paths"])
    return current


def evidence_path(name):
    return (LOGS / f"{name}.log").as_posix()


def summarize(path, runtime):
    rows = []
    contents = Path(path).read_text().splitlines()
    start = next(i for i, line in enumerate(contents) if line.startswith("fixture,mode,sample,"))
    for row in csv.DictReader(contents[start:start + 187]):
        assert row["status"] in {"Partial(Nodes)", "Partial(Deadline)", "Complete"}
        rows.append(row)
    assert len(rows) == 186
    benchmarks = []
    environment = (LOGS / "environment.log").read_text().splitlines()
    cpu = next(line.split(":", 1)[1].strip() for line in environment if line.startswith("Model name:"))
    for fixture, mode in sorted({(r["fixture"], r["mode"]) for r in rows}):
        subset = [r for r in rows if r["fixture"] == fixture and r["mode"] == mode]
        assert [int(r["sample"]) for r in subset] == list(range(31))
        warm = subset[1:]
        nps = sorted(int(r["nps"]) for r in warm)
        elapsed = sorted(float(r["elapsed_ms"]) for r in warm)
        depth = [int(r["depth"]) for r in warm]
        nodes = [int(r["nodes"]) for r in warm]
        assert all(n <= (12_000 if mode == "fixed-node" else 500_000) for n in nodes)
        benchmarks.append({
            "name": f"{runtime} {fixture} {mode}",
            "configuration": {
                "runtime": runtime, "cpu": cpu, "fixture": fixture, "mode": mode, "depth_cap": 9,
                "nodes_cap": 12_000 if mode == "fixed-node" else 500_000,
                "deadline_ms": 35 if mode == "fixed-time" else None,
                "threads": 1, "multi_pv": 1, "first_samples": 1, "warm_samples": 30,
                "reserved_bytes": int(subset[0]["memory_bytes"]),
                "tt_bytes": int(subset[0]["tt_bytes"]),
            },
            "evidence_path": str(path),
            "summary": f"Warm p50 NPS {(nps[14] + nps[15]) / 2:,.0f}, elapsed p50 {(elapsed[14] + elapsed[15]) / 2:.3f} ms and p95 {elapsed[28]:.3f} ms, depth {min(depth)}–{max(depth)}, nodes {min(nodes)}–{max(nodes)}.",
        })
    return benchmarks


def assemble():
    receipts = {path.stem: shared["read"](path) for path in sorted(LOGS.glob("*.command"))}
    required = GATES | {name for _, names in GROUPS.values() for name in names}
    assert required <= receipts.keys(), required - receipts.keys()
    assert all(receipts[name]["status"] == "pass" for name in required)
    files = [p for p in LOGS.rglob("*") if p.is_file()] + [ROOT / "report.md", ROOT / ".gitattributes"]
    files += [Path(f"evidence/task_{n}/report.md") for n in TASK["dependencies"]]
    acceptance = [
        {"id": identifier, "status": "pass", "evidence_paths": [evidence_path(n) for n in names], "reason": reason}
        for identifier, (reason, names) in GROUPS.items()
    ]
    result = {
        "schema_version": 1,
        "spec_id": "chessrust",
        "task_id": 6,
        "prerequisite_evidence": [
            {"task_id": n, "path": f"evidence/task_{n}/result.json", "sha256": artifact(f"evidence/task_{n}/result.json")["sha256"]}
            for n in TASK["dependencies"]
        ],
        "source_identity": hash_source(),
        "status": "verified-local",
        "commands": list(receipts.values()),
        "acceptance": acceptance,
        "capabilities": [
            {"id": name, "tier": "Core", "status": "verified", "reason": item["reason"], "evidence_paths": item["evidence_paths"]}
            for name, item in zip(("scalar-search", "tt-and-position-delta", "scalar-runtime-parity", "shared-engine-api"), acceptance)
        ],
        "artifacts": [artifact(path) for path in sorted(files)],
        "benchmarks": summarize(evidence_path("native-metrics-final"), "native") + summarize(evidence_path("browser-scalar-final"), "Chromium WASM"),
        "blockers": [],
        "rollback": "Revert the Task 6 commit and remove ignored Task 6 build directories. Task 1–5 evidence and source behavior are preserved.",
        "purity": {"status": "pass", "evidence_path": evidence_path("purity-final"), "reason": "Engine and evaluator are pure Rust over the existing locked bitboard backend. Reference and browser fixtures are development-only."},
        "offline_egress": {"status": "pass", "evidence_path": evidence_path("browser-scalar-final"), "reason": "The Chromium scalar worker executed using exclusively loopback fixtures. The core search accepts positions and control samples and performs no I/O."},
        "branch_blockers": [],
    }
    RESULT.write_text(json.dumps(result, ensure_ascii=False, indent=2) + "\n")
    validate(result)


def validate(result):
    Draft202012Validator(shared["read"]("SCHEMAS/task-result.v1.schema.json")).validate(result)
    assert result["task_id"] == TASK["id"]
    assert [row["id"] for row in result["acceptance"]] == TASK["acceptance_ids"]
    assert [row["task_id"] for row in result["prerequisite_evidence"]] == TASK["dependencies"]
    saved, current = result["source_identity"], hash_source()
    for name in ("tree_sha256", "spec_sha256", "scope_sha256", "scope_paths"):
        assert saved[name] == current[name], name
    for row in result["prerequisite_evidence"]:
        assert row["path"] == f'evidence/task_{row["task_id"]}/result.json'
        assert row["sha256"] == artifact(row["path"])["sha256"]
    by_path = {row["path"]: row for row in result["artifacts"]}
    assert len(by_path) == len(result["artifacts"])
    assert str(ROOT / "report.md") in by_path
    report = (ROOT / "report.md").read_text()
    assert report.startswith("# Task 6 evidence")
    assert all(identifier in report for identifier in TASK["acceptance_ids"])
    for path in by_path:
        assert artifact(path) == by_path[path], path
    for command in result["commands"]:
        assert command["evidence_path"] in by_path
        assert command["status"] == ("not-run" if command["exit_code"] is None else "pass" if command["exit_code"] == 0 else "fail")
    for item in result["acceptance"] + result["capabilities"]:
        assert set(item["evidence_paths"]) <= by_path.keys()
    for item in result["benchmarks"] + [result["purity"], result["offline_egress"]]:
        assert item["evidence_path"] in by_path
    print("PASS Task 6 schema, manifest/IDs, scope, report, prerequisites and artifact hashes.")
    eligible = shared["eligibility"](set(range(1, 7)), MANIFEST)
    assert eligible == [7]
    print("Next eligible task:", *eligible)


if __name__ == "__main__":
    if sys.argv[1] == "record":
        raise SystemExit(record(sys.argv[2], sys.argv[3:]))
    if sys.argv[1] == "assemble":
        assemble()
    elif sys.argv[1] == "validate":
        validate(shared["read"](RESULT))
    else:
        raise SystemExit("expected record, assemble or validate")
