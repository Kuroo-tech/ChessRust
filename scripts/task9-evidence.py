"""Record commands and assemble the Task 9 verification result."""

import json
import os
from pathlib import Path
import runpy
import subprocess
import sys
import tempfile

from jsonschema import Draft202012Validator

ROOT = Path("evidence/task_9")
LOGS = ROOT / "logs"
RECORDS = Path("target/task9/commands")
previous = runpy.run_path("scripts/task8-evidence.py")
record = previous["record"]
record.__globals__.update(LOGS=LOGS, RECORDS=RECORDS)
shared = previous["SHARED"]
environment = previous["ENVIRONMENT"]


if __name__ == "__main__" and len(sys.argv) >= 4 and sys.argv[1] == "record":
    raise SystemExit(record(sys.argv[2], sys.argv[3:]))

REQUIRED = {
    "diff", "fmt", "check", "clippy", "workspace-test", "wasm-client", "spec", "profiles",
    "compat-feature", "ui-feature", "x86_64-pc-windows-gnu", "aarch64-linux-android",
    "x86_64-linux-android", "trunk", "metadata", "graph-ui", "graph-worker", "purity",
    "artifacts", "wire-build", "wire", "shell-linux", "chromium", "android-link",
    "android-engine", "legacy-ui-browser", "legacy-artifacts", "scalar-native-build",
    "scalar-wasm-build", "scalar-bindings", "scalar-regression",
}
PYTHON = "/home/ubuntu/Projects/chessrust-venv/bin/python"


def log(name):
    path = LOGS / f"{name}.log"
    if not path.exists():
        path = path.with_suffix(".log.gz")
    assert path.is_file(), path
    return path.as_posix()


def receipt(command, name, reason, status="pass"):
    return {
        "command": command, "exit_code": 0 if status == "pass" else None, "duration_ms": None,
        "environment": environment, "status": status, "evidence_path": log(name), "reason": reason,
    }


def artifact(path):
    return shared["artifact"](shared["plain_file"](str(path)))


def identity(parent):
    source = shared["identity"]()
    with tempfile.TemporaryDirectory(dir=RECORDS.parent) as temp:
        isolated = dict(os.environ, GIT_INDEX_FILE=f"{temp}/index")
        subprocess.run(["git", "read-tree", parent], env=isolated, check=True)
        subprocess.run(["git", "add", "--", *source["scope_paths"]], env=isolated, check=True)
        diff = subprocess.check_output(["git", "diff", "--cached", "--binary", parent], env=isolated)
    source["git_commit"] = parent
    source["diff_sha256"] = shared["digest"](diff)
    return source


def runtime_summary():
    browser = shared["read"](log("chromium"))
    wire = shared["read"](log("wire"))
    android = shared["read"](log("android-engine"))
    bundle = shared["read"](log("artifacts"))["full"]
    packages = {name: Path(log(name)).read_text() for name in ("graph-ui", "graph-worker")}
    assert all(name not in packages["graph-ui"] for name in ("chess-server", "chess-bot", "sqlx", "redb", "tauri"))
    assert all(name not in packages["graph-worker"] for name in ("chess-server", "chess-store", "chess-ui", "sqlx", "redb", "tauri"))
    assert "63 lines identical | SHA-256 33b853c6f82937581289b170831e7483744963cd927e41ff2c731173d7f4da3f" in Path(log("scalar-regression")).read_text()
    assert android["identical_to_host"] and android["fixture_count"] == wire["native_search_fixtures"]
    assert len(browser["native_worker_parity"]) == wire["native_search_fixtures"]
    assert len(browser["cancel_ms"]) == 30 and all(len(samples) == 30 for samples in browser["startup_ms"].values())
    assert browser["scheduler"]["review_queued_behind_play"] and browser["startup_watchdog"]["fresh_worker_after_explicit_retry"]
    assert browser["cancel_summary_ms"]["ack"]["p95"] <= 150
    assert browser["cancel_summary_ms"]["recreate"]["p95"] <= 500
    # The original six Trunk artifacts now ship with one shared stylesheet.
    css = [f for f in bundle["files"] if f["name"].endswith(".css")]
    assert len(css) == 1 and css[0]["name"].startswith("opponents-")
    assert len(bundle["files"]) == 7 and bundle["budget"]["passed"]
    assert all(not profile["wasm_probe"]["isolated"] if key == "none"
               else profile["wasm_probe"]["total"] == 4 and profile["two_worker_probe"]["total"] == 2
               for key, profile in browser["profiles"].items())
    return browser, wire, android, bundle


def assemble():
    browser, wire, android, bundle = runtime_summary()
    records = {file.stem: shared["read"](file) for file in RECORDS.glob("*.json")}
    assert REQUIRED == records.keys(), (REQUIRED - records.keys(), records.keys() - REQUIRED)
    assert all(records[key]["status"] == "pass" and records[key]["exit_code"] == 0 for key in REQUIRED)
    commands = [
        receipt(f"{PYTHON} -B scripts/task9-prerequisite.py", "prerequisite",
                "Before edits, run from target/task9 while the worktree was clean."),
        receipt(f"{PYTHON} -B tools/check_spec.py", "spec-preflight", "Pre-edit structural validation."),
        receipt("cargo test -p chess-bot -p chess-core --locked", "smoke-preflight", "Pre-edit focused smoke."),
        receipt("Physical Android/WebView and packaged Windows runtime", "android-engine",
                "Native protocol parity executed on the API 35 x86_64 emulator. Packaged WebView, physical Android and Windows runtime qualification belong to the packaging and integrated gates.", "not-run"),
        receipt("Matched SIMD, shared search and native acceleration qualification", "chromium",
                "SIMD and atomic VM probes executed. No search kernels or aggregate shared-search implementation qualified for shipment.", "not-run"),
        receipt("Authenticated account/game service over an isolated browser", "chromium",
                "Actual same-origin cookie handling and cross-origin restrictions exercised with disposable loopback fixtures. The online service belongs to Tasks 22–26 and 28.", "not-run"),
    ]
    commands.extend({**records[key], "evidence_path": log(key)} for key in sorted(REQUIRED))
    groups = [
        ("09-A", "Real Trunk worker readiness, typed wire round trips, active terminate/recreate, Play priority, stale rejection and startup/search watchdogs.",
         ("chromium", "wire", "workspace-test")),
        ("09-B", "Compat fixed-budget native, Chromium and Android parity; actual SIMD and 2-/4-worker shared-memory probes. Optional engine profiles disabled.",
         ("chromium", "android-engine", "scalar-regression", "wire")),
        ("09-C", "Independent UI and worker graphs; six shipped files measured; startup, cancel and linear memory measured; search exercised in browser offline mode.",
         ("artifacts", "legacy-artifacts", "chromium", "graph-ui", "graph-worker")),
        ("09-D", "No-isolation and isolated compat checks, same-origin cookie and cross-origin restriction, Rust-only owned logic, generated local bootstrap.",
         ("chromium", "purity", "graph-worker")),
    ]
    acceptance = [{"id": key, "status": "pass", "reason": reason, "evidence_paths": [log(name) for name in files]}
                  for key, reason, files in groups]
    capabilities = [
        ("compat", "Core", "verified", "Only the scalar engine worker ships, with distinct UI and worker modules, one engine job and a fresh TT.", ("chromium", "graph-worker", "artifacts")),
        ("worker-protocol-v1", "Core", "verified", "Closed Rust v1 messages verified against the schema and actual worker. Stale, preempted and timed-out replies are rejected.", ("chromium", "wire")),
        ("simd128", "Qualified", "disabled-with-reason", "An actual SIMD128 module instantiated. No optimized search kernel cleared scalar parity and measurable performance qualification.", ("chromium",)),
        ("wasm-threads", "Qualified", "disabled-with-reason", "Shared atomic Wasm executed in bounded probes. No aggregate shared-search implementation or performance qualified.", ("chromium",)),
        ("native-acceleration", "Qualified", "disabled-with-reason", "The host and Android emulator passed scalar parity. No scope-qualified packaged native engine bridge or acceleration benefit.", ("android-engine", "shell-linux")),
    ]
    caps = [{"id": key, "tier": tier, "status": state, "reason": why, "evidence_paths": [log(n) for n in files]}
            for key, tier, state, why, files in capabilities]
    def bench(name, configuration, path, summary):
        return {"name": name, "configuration": configuration, "evidence_path": log(path), "summary": summary}

    a = browser["cancel_summary_ms"]["ack"]["p95"]
    r = browser["cancel_summary_ms"]["recreate"]["p95"]
    warm = browser["startup_summary_ms"]["warm_worker"]["p95"]
    parent = shared["git"]("rev-parse", "HEAD").stdout.decode().strip()
    paths = sorted(path for path in ROOT.rglob("*") if path.is_file() and path.name != "result.json")
    result = {
        "schema_version": 1, "spec_id": "chessrust", "task_id": 9,
        "prerequisite_evidence": [
            {"task_id": task, **{k: v for k, v in artifact(f"evidence/task_{task}/result.json").items() if k != "bytes"}}
            for task in (6, 7, 8)
        ],
        "source_identity": identity(parent), "status": "accepted-with-disabled-capabilities",
        "commands": commands, "acceptance": acceptance, "capabilities": caps,
        "artifacts": [artifact(path) for path in paths],
        "benchmarks": [
            bench("Compat production bundle", {"files": len(bundle["files"]), "profile": "Trunk release", "budget": bundle["budget"]},
                  "artifacts", f"Total WASM {bundle['wasm']['raw']:,} raw, {bundle['wasm']['gzip']:,} gzip and {bundle['wasm']['brotli']:,} Brotli bytes; full install {bundle['install']['brotli']:,} Brotli bytes. {bundle['budget']['utilization']}"),
            bench("Compat worker startup and true cancellation", {"browser": browser["browser"], "samples_each": 30, "logical_cpu": 0, "watchdog_ms": [2500, 10000]},
                  "chromium", f"Warm worker p95 {warm:.2f} ms; acknowledgement p95 {a:.2f} ms and recreated worker readiness p95 {r:.2f} ms."),
            bench("Native, dedicated Chromium worker and Android parity", {"fixtures": android["fixture_count"], "max_nodes": 3200, "depth_cap": 4, "requested_thread_cap": 4, "effective_search_threads": 1, "memory_cap_bytes": 1310720},
                  "chromium", "Identical fixed-node search results apart from elapsed time across native and compat worker. Native Android matched the Linux reference."),
        ],
        "blockers": [], "branch_blockers": [],
        "rollback": "Revert the Task 9 commit and rebuild both Trunk modules as one asset set. No persisted schema, rating or storage migration.",
        "purity": {"status": "pass", "evidence_path": log("purity"),
                   "reason": "All owned scheduling and wire logic is Rust. UI and worker have independently checked Cargo dependency graphs, and shipped scripts are generated bootstraps and bindings."},
        "offline_egress": {"status": "pass", "evidence_path": log("chromium"),
                           "reason": "Compat used only the shipped local files. Resident worker completed a real search with Chromium networking disabled. Isolation and cross-origin probes used only disposable loopback origins."},
    }
    (ROOT / "result.json").write_text(json.dumps(result, indent=2) + "\n")
    validate()


def validate():
    result = shared["read"](ROOT / "result.json")
    schema = shared["read"]("SCHEMAS/task-result.v1.schema.json")
    Draft202012Validator.check_schema(schema)
    Draft202012Validator(schema).validate(result)
    task = shared["manifest"]()[9]
    assert result["task_id"] == task["id"]
    assert [group["id"] for group in result["acceptance"]] == task["acceptance_ids"]
    assert [row["task_id"] for row in result["prerequisite_evidence"]] == task["dependencies"]
    source = result["source_identity"]
    assert source == identity(source["git_commit"])
    assert {task["file"], *task["contracts"], *task["schemas"]} <= set(source["scope_paths"])
    for link in result["prerequisite_evidence"]:
        assert artifact(link["path"])["sha256"] == link["sha256"]
        prior = shared["read"](link["path"])
        assert set(prior["source_identity"]["scope_paths"]) <= set(source["scope_paths"])
    hashes = {row["path"]: row for row in result["artifacts"]}
    assert len(hashes) == len(result["artifacts"]) and (ROOT / "report.md").as_posix() in hashes
    for path, item in hashes.items():
        assert artifact(path) == item
    for row in (*result["commands"], *result["benchmarks"], result["purity"], result["offline_egress"]):
        assert row["evidence_path"] in hashes
    for row in (*result["acceptance"], *result["capabilities"]):
        assert set(row["evidence_paths"]) <= hashes.keys()
    runtime_summary()
    print("Task 9 result schema, semantic task IDs, dependency hashes, artifact hashes and source identity passed.")


if __name__ == "__main__":
    match sys.argv[1:]:
        case ["assemble"]:
            assemble()
        case ["validate"]:
            validate()
        case _:
            raise SystemExit("expected record, assemble or validate")
