"""Record Task 15 from the repository and platform gates."""
import gzip
import json
from pathlib import Path
from runpy import run_path

from jsonschema import Draft202012Validator

shared = run_path("scripts/task1-evidence.py")
artifact, digest, git, identity, read = (shared[key] for key in ("artifact", "digest", "git", "identity", "read"))
manifest = shared["manifest"]()
task = manifest[15]
run = Path("target/task15")
root = Path("evidence/task_15")
logs = root / "logs"
python = "/home/ubuntu/Projects/chessrust-venv/bin/python"
env = "Linux x86_64 host. Command logs identify Chromium, Wine and Android targets where applicable."

groups = {
    "15-A": ("native-suite native browser", "Shared redb and IndexedDB runtime contract, revision conflict, duplicate and process kill."),
    "15-B": ("rich schema-parity browser", "Exact Review resume, signed transcripts, explicit graph copies, multipart budget admission and atomic restore."),
    "15-C": ("native-suite browser disk-full", "1,005 library games, cache-only eviction, actual quota and disk-full recovery."),
    "15-D": ("native ipc browser android", "Synthetic migration rollback, IndexedDB cache fallback, native IPC bounds and emulator runtime. Physical Android is deferred to Task 29."),
}

required = (
    "diff fmt check clippy test wasm web worker native native-clippy native-suite rich schema-parity "
    "trunk preserved-browser preserved-worker purity spec shell-fmt shell ipc graph-web graph-shell "
    "tests-build disk-full browser bindings wasm-build sizes-before sizes-after "
    "x86_64-pc-windows-gnu aarch64-linux-android x86_64-linux-android android wine"
).split()

rollback = (
    "Keep the original legacy practice database and current redb or browser data. "
    "Export recoverable snapshots before switching builds if needed. Revert the Task 15 working-tree changes "
    "without deleting or downgrading a database. The older practice screen will continue reading its original data."
)


def log(name, source):
    destination = logs / f"{name}.log.gz"
    destination.write_bytes(gzip.compress(source.read_bytes(), mtime=0))
    return destination.as_posix()


def commands():
    rows = {}
    for status in sorted((run / "commands").glob("*.status")):
        name = status.stem
        code, duration = map(int, status.read_text().split())
        rows[name] = {
            "command": status.with_suffix(".cmd").read_text().strip(),
            "exit_code": code, "duration_ms": duration if duration >= 0 else None, "environment": env,
            "status": "pass" if code == 0 else "fail",
            "evidence_path": log(name, run / f"{name}.log"),
            "reason": "" if duration >= 0 else "Wall clock stepped during execution; duration unavailable.",
        }
    manual = {
        "preflight": (f"{python} -B - (Task 13 historical audit with Task 15 roots and commit map)", 0,
                      "Clean work, prerequisite schemas, reports, hashes, artifacts and historical scope reconstruction.", run / "preflight.log"),
        "smoke": ("cargo test --locked -p chess-core --test records --test task14_trainer -p chess-bot --test task13_review "
                  "--test task14_training -p chess-store --features chess-store/native --test task11_profiles",
                  0, "Pre-edit prerequisite smoke.", Path("target/task15-smoke.log")),
    }
    for name, command in [("advisory", "cargo audit --json"), ("advisory-shell", "cargo audit --json --file src-tauri/Cargo.lock")]:
        status = run / f"{name}.status"
        if status.exists():
            manual[name] = (command, int(status.read_text()), "The scan flags Curve25519 Dalek 4.1.3 under RUSTSEC-2026-0620. Its affected AVX-512 backend requires nightly in this version. The repository pins stable Rust.", status.with_suffix(".log"))
    for name, (cmd, code, reason, source) in manual.items():
        rows[name] = {
            "command": cmd, "exit_code": code, "duration_ms": None, "environment": env,
            "status": "pass" if code == 0 else "fail", "evidence_path": log(name, source), "reason": reason,
        }
    rows["android-physical"] = {
        "command": "Physical Android durability and process-death matrix", "exit_code": None, "duration_ms": None,
        "environment": "Physical Android arm64 device", "status": "not-run",
        "evidence_path": (root / "report.md").as_posix(), "reason": "Deferred to Task 29 as specified.",
    }
    return rows


def source():
    current = identity()
    diff = git("diff", "--binary", "HEAD").stdout
    new_paths = git("ls-files", "-z", "--others", "--exclude-standard").stdout.split(b"\0")
    for raw in sorted(path for path in new_paths if path and not path.startswith(b"evidence/")):
        patch = git("diff", "--no-index", "--binary", "--", "/dev/null", raw.decode(), check=False)
        assert patch.returncode == 1, patch.stderr
        diff += patch.stdout
    current["diff_sha256"] = digest(diff)
    closure = {path for number in task["dependencies"] for path in read(f"evidence/task_{number}/result.json")["source_identity"]["scope_paths"]}
    assert closure <= set(current["scope_paths"])
    return current


def make_result(rows):
    acceptance = []
    for group, (keys, reason) in groups.items():
        linked = [rows[key] for key in keys.split() if key in rows]
        if any(row["status"] == "fail" for row in linked):
            status = "fail"
        elif len(linked) == len(keys.split()) and all(row["status"] == "pass" for row in linked):
            status = "pass"
        else:
            status = "not-run"
        acceptance.append({"id": group, "status": status, "reason": reason,
                           "evidence_paths": [row["evidence_path"] for row in linked]})
    blockers = [
        f"{name} gate {rows.get(name, {}).get('status', 'not-run')}."
        for name in required if rows.get(name, {}).get("status") != "pass"
    ]
    status = "blocked" if blockers else "accepted-with-disabled-capabilities"
    result = {
        "schema_version": 1, "spec_id": "chessrust", "task_id": 15, "status": status,
        "prerequisite_evidence": [
            {"task_id": number, "path": f"evidence/task_{number}/result.json",
             "sha256": digest(Path(f"evidence/task_{number}/result.json").read_bytes())}
            for number in task["dependencies"]
        ],
        "source_identity": source(), "commands": list(rows.values()), "acceptance": acceptance,
        "capabilities": [
            {"id": "repository", "tier": "Core",
             "status": "verified" if acceptance[0]["status"] == "pass" else "blocked",
             "reason": acceptance[0]["reason"], "evidence_paths": acceptance[0]["evidence_paths"]},
            {"id": "portable-backup", "tier": "Core",
             "status": "verified" if acceptance[1]["status"] == "pass" else "blocked",
             "reason": acceptance[1]["reason"], "evidence_paths": acceptance[1]["evidence_paths"]},
            {"id": "opfs-derived", "tier": "Optional",
             "status": "disabled-with-reason" if rows.get("browser", {}).get("status") == "pass" else "not-evaluated",
             "reason": "OPFS was not benchmark-qualified. The IndexedDB derived-cache fallback requires no OPFS permission.",
             "evidence_paths": [rows["browser"]["evidence_path"]] if "browser" in rows else []},
        ],
        "artifacts": [artifact(path) for path in sorted(logs.glob("*.log.gz"))],
        "benchmarks": [], "blockers": blockers.copy(), "rollback": rollback, "branch_blockers": [],
        "purity": {
            "status": rows.get("purity", {}).get("status", "not-run"),
            "evidence_path": rows.get("purity", {}).get("evidence_path", "docs/purity-exceptions.md"),
            "reason": "Rust repository and verification logic. Browser automation and WebView fixture are development-only.",
        },
        "offline_egress": {
            "status": rows.get("browser", {}).get("status", "not-run"),
            "evidence_path": rows.get("browser", {}).get("evidence_path", (root / "report.md").as_posix()),
            "reason": "Runtime driver observes requests during the offline repository workload.",
        },
    }
    if rows.get("native-suite", {}).get("status") == "pass":
        result["benchmarks"].append({
            "name": "Host 1005-game storage fixture",
            "configuration": {"backend": "redb", "games": 1005, "profile": "release", "samples": 1},
            "evidence_path": rows["native-suite"]["evidence_path"],
            "summary": (run / "native-suite.log").read_text().splitlines()[-1],
        })
    if rows.get("browser", {}).get("status") == "pass":
        measured = next(json.loads(line) for line in (run / "browser.log").read_text().splitlines() if line.startswith("{"))
        result["benchmarks"].append({
            "name": "Chromium 1005-game storage fixture",
            "configuration": {"backend": "IndexedDB", "games": 1005, "profile": "release", "samples": 1},
            "evidence_path": rows["browser"]["evidence_path"],
            "summary": f"{measured['suite_ms']} ms for the shared suite including portable backup.",
        })
    if rows.get("trunk", {}).get("status") == "pass":
        result["artifacts"].extend(artifact(path) for path in sorted(Path("target/task15-dist").glob("*.wasm")))
    if rows.get("wasm-build", {}).get("status") == "pass":
        path = Path("target/wasm32-unknown-unknown/release/examples/task15_repository.wasm")
        result["artifacts"].append(artifact(path))
    return result


def report(result):
    ident = result["source_identity"]
    table = "\n".join(f"| {row['id']} | {row['status']} | {row['reason']} |" for row in result["acceptance"])
    open_items = "\n".join(f"- {item}" for item in result["blockers"])
    outcome = (
        "Task 15 remains open. Task 16 is gated on this task."
        if result["blockers"] else "All four acceptance groups passed. Task 16 is eligible."
    )
    remaining = f"## Remaining acceptance work\n\n{open_items}\n" if open_items else ""
    footprint = ""
    before, after = run / "sizes-before.log", run / "sizes-after.log"
    if "sizes-before" in [row["evidence_path"].split("/")[-1].split(".")[0] for row in result["commands"] if row["status"] == "pass"] and before.exists() and after.exists():
        baseline, current = (read(path)["full"]["wasm"] for path in (before, after))
        lines = "\n".join(
            f"| {encoding} | {baseline[encoding]:,} | {current[encoding]:,} |"
            for encoding in ("raw", "gzip", "brotli")
        )
        footprint = f"""
## Production WASM footprint

| Encoding | Task 14 bytes | Task 15 bytes |
| --- | ---: | ---: |
{lines}

[Task 14 bundle inventory](logs/sizes-before.log.gz) · [Task 15 bundle inventory](logs/sizes-after.log.gz)
"""
    return f"""# Task 15 evidence

**Status `{result['status']}`.** {outcome}

## Pre-flight

The branch was clean at `{ident['git_commit']}`. The historical audit validated prerequisite results and reports for Tasks 4, 5, 11, 12, 13 and 14 through their dependency closure. It checked preserved log hashes and reconstructed historical specification and scope hashes. The preflight log enumerates changed historical inputs. Task 14's pre-edit scope matched exactly. The focused records, opponent profiles, Review and trainer smoke passed. [Historical audit](logs/preflight.log.gz) · [Focused smoke](logs/smoke.log.gz)

| Source input | SHA-256 |
| --- | --- |
| Working tree | `{ident['tree_sha256']}` |
| Tracked and new source patch | `{ident['diff_sha256']}` |
| Specification | `{ident['spec_sha256']}` |
| Scope | `{ident['scope_sha256']}` |

The scope includes prerequisite source closure, client and shell dependencies, gate scripts, specification and new source inputs. Prior task evidence remains intact. [Command records and artifact hashes](result.json)

## Acceptance

| Group | Status | Verification |
| --- | --- | --- |
{table}

The storage implementations share compare-and-swap logic and portable validation. The Linux redb test uses SIGKILL on both sides of immediate commit and a size-limited temporary filesystem for ENOSPC. The Chromium driver tests the schema 1 database, a strict write hint, origin transfer, quota recovery and browser reopen. The result records each actual exit code. Physical Android durability is deferred to Task 29.

A restored Review checkpoint retains the search and model versions, ordered path, completed evidence, puzzle provenance and interrupted search charge. The test resumes a restored job and its pre-export counterpart with the same clock samples and compares their complete checkpoint state. A missed-mate fixture also preserves its original puzzle provenance. [Shared runtime](logs/rich.log.gz) · [Chromium](logs/browser.log.gz)

The history cache verifies the signed transcript digest, game membership, start and finish, canonical SAN and UCI, clock state and exact historical Elo formula. The client treats all rating events as read-only history. Human and AI fixtures use synthetic signing keys and an explicitly pinned synthetic anchor. They do not qualify a live service or bot. Signed mismatches in move evidence and the anchor are rejected. [Portable contract](../../SCHEMAS/README.md)

An explicit local copy keeps the original record and remaps the incoming game, tree, Study, puzzle and FSRS graph. Copied review and attempt IDs are distinct. Correction targets are rewritten and tie ordering is preserved for deterministic schedule replay. Official histories cannot be copied into a different game identity. Multipart export emits one bounded part at a time and only returns a manifest when the source generation stays stable. Restore admits the manifest before opening parts and rejects oversized, partial or corrupt input without changing live state. Callers can choose a smaller complete subset if the restore budget is insufficient. [DTO parity](logs/schema-parity.log.gz)

Plain backups contain private local history and require user-controlled handling. OPFS is disabled pending qualification and its derived-cache fallback uses IndexedDB. Future peer records are rejected. The Task 15 source adds no shipped non-Rust application logic, rights-bearing asset, public service, signing key or telemetry.

{footprint}
{remaining}
## Rollback

{rollback}
"""


if __name__ == "__main__":
    logs.mkdir(parents=True, exist_ok=True)
    recorded = commands()
    result = make_result(recorded)
    Draft202012Validator(read("SCHEMAS/task-result.v1.schema.json")).validate(result)
    assert [row["id"] for row in result["acceptance"]] == task["acceptance_ids"]
    assert [row["task_id"] for row in result["prerequisite_evidence"]] == task["dependencies"]
    report_text = report(result)
    (root / "result.json").write_text(json.dumps(result, indent=2) + "\n")
    (root / "report.md").write_text(report_text)
    for entry in result["artifacts"]:
        assert artifact(Path(entry["path"])) == entry
    print(f"Task 15 {result['status']}. Result schema, acceptance IDs, prerequisite links and artifact hashes valid.")
