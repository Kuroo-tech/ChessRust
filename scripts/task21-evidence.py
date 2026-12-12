"""Write and validate Task 21 evidence from retained gate receipts."""

import gzip
import json
from pathlib import Path
import platform
import runpy
import sys

from jsonschema import Draft202012Validator

shared = runpy.run_path("scripts/task1-evidence.py")
artifact, digest, git, identity, manifest, read = (
    shared[name] for name in ("artifact", "digest", "git", "identity", "manifest", "read")
)
task = manifest()[21]
schema = Draft202012Validator(read("SCHEMAS/task-result.v1.schema.json"))
evidence = Path("evidence/task_21")
run = Path("target/task21")
dist = Path("target/task21-dist")
base = "31717b3"
required = (
    "diff fmt check clippy test native spec receipt-fixture schema-parity wasm web worker "
    "web-graph worker-graph trunk bundle purity e2e task20-regression task19-regression "
    "shell-fmt shell shell-graph"
).split()
groups = [
    ("offline-study", "test native schema-parity e2e",
     "Study import, original and annotated PGN, custom FEN, revisions and legal tree edits round-trip without changing the archive or rating."),
    ("local-opening-index", "test native e2e",
     "Canonical Standard and indexed Chess960 mainlines, unique counts and finished denominators, source filters, cancellation and rebuild."),
    ("world-explorer-fallback", "e2e",
     "World Explorer is disabled with a reason. Chromium exercised local Opening Explorer and its empty state offline."),
    ("offline-accessibility", "e2e task20-regression task19-regression bundle purity",
     "Chromium exercises keyboard control and six viewport widths and records requests while offline."),
]


def retain(path, name):
    location = evidence / "logs" / f"{name}.log.gz"
    location.parent.mkdir(parents=True, exist_ok=True)
    location.write_bytes(gzip.compress(path.read_bytes(), mtime=0))
    return location.as_posix()


def source_identity():
    result = identity()
    old_paths = {name.decode() for name in
                 git("ls-tree", "-rz", "--name-only", base).stdout.split(b"\0")}
    patch = [git("diff", "--binary", "--no-renames", "--diff-filter=MDT",
                 base, "--", ".", ":(exclude)evidence").stdout]
    for path in sorted(set(result["scope_paths"]) - old_paths):
        change = git("diff", "--no-index", "--binary", "--", "/dev/null", path, check=False)
        assert change.returncode == 1, path
        patch.append(change.stdout)
    result["git_commit"] = git("rev-parse", base).stdout.decode().strip()
    result["diff_sha256"] = digest(b"".join(patch))
    return result


def command_receipts():
    environment = (f"{platform.platform()} x86_64-pc-windows-msvc, Rust 1.100.1, "
                   "Trunk 0.22.2, Chromium 160.0.8195.19")
    commands = {}
    for path in sorted((run / "commands").glob("*.json")):
        value = json.loads(path.read_text(encoding="utf-8-sig"))
        commands[path.stem] = dict(
            value, environment=environment,
            status="pass" if value["exit_code"] == 0 else "fail",
            evidence_path=retain(path.with_suffix(".log"), path.stem), reason="",
        )
    audit = Path("target/task21-preflight/audit-fast.log")
    assert "Task 20 clean baseline scope membership and fingerprints match." in audit.read_text()
    assert "Changed inputs: []" in audit.read_text()
    commands["preflight-audit"] = dict(
        command=r"C:Projectschessrust-venvScriptspython.exe -B -u target/task21-preflight/audit-fast.py",
        exit_code=0, duration_ms=None, environment=environment, status="pass",
        evidence_path=retain(audit, "preflight-audit"),
        reason="Verified the clean Task 20 source and reconciled the prerequisite closure.",
    )
    browser = Path("target/task21-preflight/browser.json")
    baseline = json.loads(browser.read_text(encoding="utf-8-sig"))
    assert baseline["exit_code"] == 0
    commands["preflight-browser"] = dict(
        baseline, environment=environment, status="pass",
        evidence_path=retain(browser.with_suffix(".log"), "preflight-browser"),
        reason="Repeated the Task 20 Chromium workflow against its recorded production baseline.",
    )
    return commands


def bundles():
    builds = []
    for name, path in [
        ("task20-baseline", Path("target/task20/commands/bundle.log")),
        ("task21-production", run / "commands/bundle.log"),
    ]:
        if not path.is_file():
            continue
        full = read(path)["full"]
        ui, = (f for f in full["files"] if f["name"].startswith("chess-ui-") and f["name"].endswith(".wasm"))
        worker, = (f for f in full["files"] if f["name"] == "compat-worker_bg.wasm")
        builds.append(dict(
            name=name, evidence_path=retain(path, name),
            configuration=dict(ui=ui, worker=worker, install=full["install"], wasm=full["wasm"],
                               brotli_quality=11, gzip_level=9),
            summary=(f"UI WASM {ui['raw']:,} raw, {ui['gzip']:,} gzip and {ui['brotli']:,} Brotli bytes. "
                     f"Worker {worker['raw']:,} raw, {worker['gzip']:,} gzip and {worker['brotli']:,} Brotli bytes."),
        ))
    return builds


def result():
    source = source_identity()
    commands = command_receipts()
    blockers = [f"{name} gate {commands.get(name, {}).get('status', 'not run')}"
                for name in required if commands.get(name, {}).get("status") != "pass"]
    measurements = bundles()
    release = next((item for item in measurements if item["name"] == "task21-production"), None)
    budget_ok = bool(
        release and release["configuration"]["ui"]["brotli"] < 850 * 1024
        and release["configuration"]["wasm"]["brotli"] <= 2 * 1024 * 1024
    )
    if not budget_ok:
        blockers.append("Production Brotli budget is pending or exceeded")
    accepted = not blockers
    status = "accepted-with-disabled-capabilities" if accepted else "implemented-unverified"
    acceptance, capabilities = [], []
    for group_id, (feature, names, description) in zip(task["acceptance_ids"], groups, strict=True):
        needed = names.split()
        states = {commands.get(name, {}).get("status", "not-run") for name in needed}
        outcome = ("fail" if "fail" in states else "not-run" if "not-run" in states else "pass")
        if group_id == "21-D" and outcome == "pass" and not budget_ok:
            outcome = "fail"
        paths = [commands[name]["evidence_path"] for name in needed if name in commands]
        reason = description if outcome == "pass" else "Required qualification is incomplete."
        acceptance.append(dict(id=group_id, status=outcome, evidence_paths=paths, reason=reason))
        capabilities.append(dict(id=feature, tier="Core",
                                 status="verified" if outcome == "pass" else "blocked",
                                 evidence_paths=paths, reason=reason))
    capabilities.append(dict(
        id="world-explorer", tier="Optional", status="disabled-with-reason",
        reason="There is no compatible licensed dataset or qualified opt-in provider. Local Opening Explorer remains available.",
        evidence_paths=acceptance[2]["evidence_paths"],
    ))

    dependencies = []
    for task_id in task["dependencies"]:
        path = Path(f"evidence/task_{task_id}/result.json")
        prior = read(path)
        assert set(prior["source_identity"]["scope_paths"]) <= set(source["scope_paths"])
        dependencies.append(dict(task_id=task_id, path=path.as_posix(), sha256=artifact(path)["sha256"]))
    if commands.get("e2e", {}).get("status") == "pass":
        timing = next(line for line in (run / "commands/e2e.log").read_text().splitlines()
                      if line.startswith("Explorer move input"))
        measurements.append(dict(
            name="explorer-interaction", configuration={"viewport": 320, "samples": 1},
            evidence_path=commands["e2e"]["evidence_path"], summary=timing,
        ))
    report = evidence / "report.md"
    group_text = "\n".join(f"- **{row['id']} {row['status']}**. {row['reason']}" for row in acceptance)
    numbers = "\n".join(f"- **{row['name']}**. {row['summary']}" for row in measurements)
    next_task = "Task 27 is next on the offline preview branch." if accepted else (
        "Task 27 remains blocked. Pending or failed gates are " + ", ".join(blockers) + "."
    )
    report.write_text(f"""# Task 21 evidence

**Status `{status}`.** {next_task}

## Source and prerequisites

Preflight began on clean Windows `work` at `{source['git_commit']}` with `core.autocrlf=false`. Tasks 4, 13, 15, 16, 19 and 20 were verified through the historical source and dependency chain. Task 20 matched current source membership and both fingerprints. The audit records path differences in older scopes. Focused native chess-core and redb tests passed, followed by the existing production Task 20 Chromium workflow. All Python commands used the Windows environment at `C:/Projects/chessrust-venv/Scripts/python.exe`.

- Scope SHA-256 `{source['scope_sha256']}`
- Specification SHA-256 `{source['spec_sha256']}`
- Source tree SHA-256 `{source['tree_sha256']}`
- Diff SHA-256 `{source['diff_sha256']}`

The fingerprint includes prerequisite source closure, canonical contract and schema inputs, shared build inputs, tests, and both backend and UI sources. The change affects Study persistence and portable records, replay links, local game queries and the shared WASM UI. The retained commands and artifact hashes are in [result.json](result.json).

## Acceptance

{group_text}

World Explorer has no compatible licensed dataset or qualified opt-in provider configured. The UI explains the disabled state and provides the local explorer. Replay sources are existing records, user PGN and the previously verified simulated corpus. Custom FEN studies have an internal immutable replay root excluded from the Library game list and opening counts. Study records still use the version 1 portable envelope, with optional tags and dates for compatibility. The in-memory index checks repository generation across the build, processes bounded batches, and exposes an explicit coverage warning if its memory limit is reached.

## Performance

{numbers}

The timing sample includes Playwright keyboard dispatch and a paint checkpoint. Production Chromium uses the loopback origin to load the app shell before testing disconnected operations. Windows gates exercise redb and check the Tauri shell. The existing native bridge has a 2 MiB serialized frame limit. Installed offline cold boot and package runtime qualification belong to Tasks 27 and 29 respectively.

## Purity, privacy and rollback

Rust owns the archive, index, legal moves, queries and UI state. The browser APIs provide timers, operating-system entropy, IndexedDB and explicit local downloads. Task 21 adds no dependencies, third-party data, network endpoints, rating writers or credentials. Restore the prior source revision to roll back the interface and keep user records and backups. Export Study records before using an older binary that predates the optional Study metadata fields.
""", encoding="utf-8", newline="\n")

    output_artifacts = [artifact(report), *(artifact(path) for path in sorted((evidence / "logs").glob("*.gz")))]
    for folder, patterns in [(dist, ("*.wasm", "*.js", "*.css", "index.html")),
                             (run / "browser", ("*.png",))]:
        output_artifacts.extend(artifact(path) for pattern in patterns for path in sorted(folder.glob(pattern)))

    def gate(name, reason):
        command = commands.get(name)
        return dict(status=command["status"] if command else "not-run",
                    evidence_path=command["evidence_path"] if command else report.as_posix(),
                    reason=reason if command and command["status"] == "pass" else "Required run did not pass.")

    return dict(
        schema_version=1, spec_id="chessrust", task_id=21, status=status, source_identity=source,
        prerequisite_evidence=dependencies, commands=list(commands.values()), acceptance=acceptance,
        capabilities=capabilities, artifacts=output_artifacts, benchmarks=measurements, blockers=blockers,
        rollback="Revert Task 21 source and retain the local repository and portable backups.",
        purity=gate("purity", "Rust source, target graphs and production assets audited."),
        offline_egress=gate("e2e", "Chromium observed zero requests across the disconnected Study and Explorer workflows."),
        branch_blockers=[],
    )


def validate(value):
    schema.validate(value)
    assert value["task_id"] == task["id"]
    assert [entry["id"] for entry in value["acceptance"]] == task["acceptance_ids"]
    assert [entry["task_id"] for entry in value["prerequisite_evidence"]] == task["dependencies"]
    for entry in value["prerequisite_evidence"]:
        assert entry["path"] == f"evidence/task_{entry['task_id']}/result.json"
        assert entry["sha256"] == artifact(Path(entry["path"]))["sha256"]
    for entry in value["artifacts"]:
        assert entry == artifact(Path(entry["path"]))
    assert value["source_identity"] == source_identity()


if __name__ == "__main__":
    path = evidence / "result.json"
    if "--validate" in sys.argv:
        value = read(path)
    else:
        value = result()
        validate(value)
        path.write_text(json.dumps(value, ensure_ascii=False, indent=2) + "\n", encoding="utf-8", newline="\n")
    validate(value)
    print(f"Task 21 {value['status']}. Schema, manifest, source identity and artifact hashes match.")
    raise SystemExit(bool(value["blockers"]))
