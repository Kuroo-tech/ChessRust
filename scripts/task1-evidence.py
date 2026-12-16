"""Assemble and validate the Task 1 evidence and canonical content fingerprints."""
import argparse
import hashlib
import json
from pathlib import Path, PurePosixPath
import stat
import subprocess

from jsonschema import Draft202012Validator

ROOT = Path("evidence/task_1")
REPORT = (ROOT / "report.md").as_posix()
RESULT = ROOT / "result.json"
CORE_LOGS = {
    "bundle", "browser", "dependency-audit", "difference", "environment", "gates",
    "native-build", "purity", "redb", "release", "spec", "ablation",
    "rustsec-workspace", "rustsec-shell",
}
COMMAND_REASONS = {
    "native-sdk": "Cargo stopped at the missing glib-2.0 pkg-config development dependency.",
}
BRANCHES = [
    (29, "Linux x86_64 Tauri host",
     "GTK3/GLib, WebKitGTK 4.1 and libsoup development SDK unavailable in the Cloud host.",
     "Build and run the app, confirm its window-scoped bridge and private redb, "
     "then smoke-test the AppImage offline.",
     "cargo run --manifest-path src-tauri/Cargo.toml --locked; verify local IPC and AppImage offline"),
    (29, "Windows x86_64 MSVC and WebView2",
     "The current executor is Linux and has no Windows runtime or MSVC SDK.",
     "Build and run the Windows package with WebView2, then validate offline launch, IPC and storage.",
     "cargo check --manifest-path src-tauri/Cargo.toml --target x86_64-pc-windows-msvc --locked; run package on Windows"),
    (29, "Android SDK/NDK, arm64 device and x86_64 emulator",
     "No Android SDK/NDK, adb, emulator, KVM or attached qualifying device.",
     "Build APKs, verify scoped IPC and app-private redb on emulator and physical arm64, "
     "and kill/relaunch the process to check durability.",
     "Build aarch64-linux-android and x86_64-linux-android APKs; use adb on each for IPC and process-death checks"),
]


def read(path):
    return json.loads(Path(path).read_text())


def git(*args, check=True):
    return subprocess.run(["git", *args], check=check, capture_output=True)


def digest(data):
    return hashlib.sha256(data).hexdigest()


def plain_file(value):
    posix = PurePosixPath(value)
    assert not posix.is_absolute() and ".." not in posix.parts and posix.as_posix() == value, value
    path = Path(value)
    assert all(not directory.is_symlink() for directory in [path, *path.parents]), value
    assert path.is_file(), value
    return path


def canonical_hash(files):
    serial = []
    for value in sorted(files, key=lambda s: s.encode("utf-8")):
        path = plain_file(value)
        serial.append({"mode": f"{stat.S_IMODE(path.stat().st_mode):04o}", "path": value,
                       "sha256": digest(path.read_bytes())})
    data = json.dumps(serial, ensure_ascii=False, sort_keys=True, separators=(",", ":")).encode()
    return digest(data)


def identity():
    entries = git("ls-files", "-z", "--cached", "--others", "--exclude-standard").stdout
    tree = sorted({entry.decode() for entry in entries.split(b"\0") if entry
                   and not entry.startswith(b"evidence/")})
    spec = [path for path in tree if path in {"AGENTS.md", "docs.md"}
            or path.split("/")[0] in {"CONTRACTS", "SCHEMAS", "TASKS"}]
    # The structural gate reads the full spec. Host gates build the whole workspace.
    # README is presentation and the compatibility shell has its own lockfile and source inputs.
    scope = [path for path in tree if path != "README.md"]
    head = git("rev-parse", "--verify", "HEAD", check=False)
    change = git("diff", "--binary", "HEAD").stdout if head.returncode == 0 else b""
    return {
        "git_commit": head.stdout.decode().strip() if head.returncode == 0 else None,
        "tree_sha256": canonical_hash(tree), "diff_sha256": digest(change) if change else None,
        "spec_sha256": canonical_hash(spec), "scope_sha256": canonical_hash(scope),
        "scope_paths": scope,
    }


def manifest():
    value = read("TASKS/tasks_manifest.json")
    Draft202012Validator(read("SCHEMAS/task-manifest.schema.json")).validate(value)
    tasks = {entry["id"]: entry for entry in value["tasks"]}
    assert set(tasks) == set(range(1, value["task_count"] + 1))
    assert tasks[1]["dependencies"] == []
    return tasks


def eligibility(accepted, tasks):
    return sorted(key for key, item in tasks.items() if key not in accepted and
                  set(item["dependencies"]) <= accepted)


def log_path(name):
    return (ROOT / "logs" / f"{name}.log").as_posix()


def run_records():
    directories = ROOT / "logs"
    for receipt in sorted(directories.glob("*.command")):
        rec = read(receipt)
        rec["reason"] = COMMAND_REASONS.get(receipt.stem, rec["reason"])
        yield receipt.stem, rec


def check_result(result, check_files=True):
    schema = read("SCHEMAS/task-result.v1.schema.json")
    Draft202012Validator(schema).validate(result)
    tasks = manifest()
    task = tasks[1]
    assert result["task_id"] == 1 and not result["prerequisite_evidence"]
    assert [row["id"] for row in result["acceptance"]] == task["acceptance_ids"]
    assert set([task["file"], *task["contracts"], *task["schemas"]]) <= set(result["source_identity"]["scope_paths"])
    assert len({row["id"] for row in result["capabilities"]}) == len(result["capabilities"])
    assert len({row["path"] for row in result["artifacts"]}) == len(result["artifacts"])
    assert all(row["owner_task"] == 29 for row in result["branch_blockers"])
    for command in result["commands"]:
        if command["status"] == "not-run":
            assert command["exit_code"] is None and command["duration_ms"] is None and command["reason"]
        else:
            assert command["duration_ms"] is not None
            assert command["exit_code"] is not None
            assert (command["exit_code"] == 0) == (command["status"] == "pass")
    if check_files:
        assert result["source_identity"] == identity(), "Source identity or scope changed"
        for a in result["artifacts"]:
            assert artifact(plain_file(a["path"])) == a, a["path"]
        paths = [item["evidence_path"] for item in
                 [*result["commands"], *result["benchmarks"], result["purity"], result["offline_egress"]]]
        for item in [*result["acceptance"], *result["capabilities"]]:
            paths.extend(item["evidence_paths"])
        for path in paths:
            plain_file(path)

    accepted = {1} if result["status"] in {"verified-local", "accepted-with-disabled-capabilities"} else set()
    return eligibility(accepted, tasks)


def artifact(path):
    with path.open("rb") as stream:
        sha256 = hashlib.file_digest(stream, "sha256").hexdigest()
    return {"path": path.as_posix(), "sha256": sha256, "bytes": path.stat().st_size}


def group(identifier, commands, records, reason, extras=()):
    items = [records.get(name) for name in commands]
    if all(item and item["status"] == "pass" for item in items):
        status = "pass"
    elif any(item and item["status"] == "fail" for item in items):
        status = "fail"
    else:
        status = "not-run"
    return {"id": f"01-{identifier}", "status": status, "reason": reason,
            "evidence_paths": [item["evidence_path"] for item in items if item] + list(extras)}


def make_result():
    records = dict(run_records())
    groups = [
        group("A", ("spec", "difference", "gates", "native-build", "purity"), records,
              "Canonical spec, locked greenfield host/client compile, Clippy and tests."),
        group("B", ("gates", "release", "browser", "dependency-audit"), records,
              "Independent UI and worker WASM, native and browser fixtures for both variants and nested PGN."),
        group("C", ("redb", "browser", "postgres", "server-runtime"), records,
              "Browser reload, host kill at both redb boundaries, and local server/DB. Native targets are scoped branch blockers."),
        group("D", ("spec", "purity", "dependency-audit", "ablation", "bundle", "browser",
                    "rustsec-workspace", "rustsec-shell"), records,
              "Manifest/ADR, profile and FFI inventory, rights, actual sizes and startup samples.",
              ["docs/task-1-adr.md", "docs/purity-exceptions.md"]),
    ]
    blockers = [f"{name}: {records.get(name, {}).get('status', 'not-run')}"
                for name in sorted(CORE_LOGS | {"server-runtime", "postgres"})
                if records.get(name, {}).get("status") != "pass"]
    statuses = {row["status"] for row in groups}
    status = "verified-local" if statuses == {"pass"} and not blockers else (
        "blocked" if "fail" in statuses else "implemented-unverified")
    commands = list(records.values())
    branch_blockers = []
    for owner, environment, reason, verification, command in BRANCHES:
        branch_blockers.append({"owner_task": owner, "environment": environment, "reason": reason,
                                "required_verification": verification})
        commands.append({"command": command, "environment": environment, "reason": reason,
                         "status": "not-run", "exit_code": None, "duration_ms": None,
                         "evidence_path": log_path("environment")})

    capabilities = []
    for identifier, tier, cmd, note in [
        ("shared-native-rules", "Core", "gates", "Task 1 fixed Standard and Chess960 fixtures."),
        ("pgn-codec-candidate", "Core", "browser", "Fixed RAV round trip verified, production codec selected later."),
        ("browser-worker-idb", "Core", "browser", "Independent CSR/Worker WASM and IndexedDB reload on Chromium."),
        ("host-redb", "Core", "redb", "Host process killed before and after commit, then database reopened."),
        ("local-axum-https-wss", "Core", "server-runtime", "Loopback health, WSS handshake and negative Origin."),
        ("local-postgres", "Core", "postgres", "Disposable PostgreSQL commit/rollback test."),
        ("tauri-linux", "Core", None, BRANCHES[0][2]),
        ("tauri-windows", "Core", None, BRANCHES[1][2]),
        ("tauri-android", "Core", None, BRANCHES[2][2]),
    ]:
        verified = cmd and records.get(cmd, {}).get("status") == "pass"
        capabilities.append({"id": identifier, "tier": tier, "reason": note,
                             "status": "verified" if verified else "blocked",
                             "evidence_paths": [log_path(cmd)] if cmd and cmd in records else [log_path("environment")]})
    artifacts = []
    for folder in (ROOT / "logs", ROOT / "deps", Path("dist")):
        if folder.exists():
            artifacts.extend(artifact(path) for path in sorted(folder.iterdir())
                             if path.is_file() and path.suffix != ".command")
    server = Path("target/debug/chess-server")
    if server.is_file():
        artifacts.append(artifact(server))
    benchmarks = []
    if records.get("browser", {}).get("status") == "pass":
        browser = read(log_path("browser"))
        benchmarks.append({
            "name": "Chromium cold/warm fixture latency",
            "configuration": {"browser": browser["browser"], "cold_samples": len(browser["cold"]),
                              "warm_samples": len(browser["warm"]), "profile": "Trunk release"},
            "evidence_path": log_path("browser"),
            "summary": json.dumps(browser["summary_ms"], separators=(",", ":")),
        })
    if records.get("bundle", {}).get("status") == "pass":
        bundle = read(log_path("bundle"))
        benchmarks.append({
            "name": "UI and worker WASM size and PGN ablation",
            "configuration": {"profile": "Trunk release thin LTO without wasm-opt", "gzip": 9, "brotli": 11},
            "evidence_path": log_path("bundle"),
            "summary": json.dumps({"wasm_bytes": bundle["full"]["wasm"], "pgn_delta_bytes": bundle["pgnDelta"],
                                   "utilization": bundle["full"]["budget"]["utilization"]}),
        })
    return {
        "schema_version": 1, "spec_id": "chessrust", "task_id": 1, "prerequisite_evidence": [],
        "source_identity": identity(), "status": status, "commands": commands,
        "acceptance": groups, "capabilities": capabilities, "artifacts": artifacts, "benchmarks": benchmarks,
        "blockers": blockers, "branch_blockers": branch_blockers,
        "rollback": "Remove the Task 1 implementation paths and generated artifacts while preserving the imported spec. "
                    "Close the test browser and remove its temporary origin data. Tests stop the loopback service and disposable DB.",
        "purity": {"status": records.get("purity", {}).get("status", "not-run"),
                   "evidence_path": "docs/purity-exceptions.md",
                   "reason": "Rust owns fixture behavior. Generated JS and ring TLS platform code have narrowed boundaries."},
        "offline_egress": {"status": records.get("browser", {}).get("status", "not-run"),
                           "evidence_path": log_path("browser"),
                           "reason": "Observed only same-origin static requests in the browser fixture. Product offline egress is a later gate."},
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("action", choices=("assemble", "validate"))
    command = parser.parse_args().action
    if command == "assemble":
        result = make_result()
        check_result(result, check_files=False)
        RESULT.write_text(json.dumps(result, ensure_ascii=False, indent=2) + "\n")
    else:
        result = read(RESULT)
        next_tasks = check_result(result)
        mutated = {**result, "acceptance": [*result["acceptance"]]}
        mutated["acceptance"][0] = {**mutated["acceptance"][0], "id": "01-B"}
        try:
            check_result(mutated, check_files=False)
        except AssertionError:
            pass
        else:
            raise AssertionError("Semantic validation accepted a duplicate acceptance ID.")
        print(f"PASS: task schema, manifest IDs, negative acceptance mutation, artifact hashes and scope. "
              f"Task {result['task_id']} is {result['status']}. Eligible tasks: {next_tasks}.")


if __name__ == "__main__":
    main()
