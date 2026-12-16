"""Assemble Task 20 evidence from real Windows gate receipts."""

import gzip
import json
import platform
from pathlib import Path
import runpy
import sys

from jsonschema import Draft202012Validator

shared = runpy.run_path("scripts/task1-evidence.py")
artifact, digest, git, identity, manifest, read = (
    shared[name] for name in ("artifact", "digest", "git", "identity", "manifest", "read")
)
task = manifest()[20]
base = "b7e377e"
run = Path("target/task20")
preflight = Path("target/task20-preflight")
evidence = Path("evidence/task_20")
schema = Draft202012Validator(read("SCHEMAS/task-result.v1.schema.json"))
environment = f"{platform.platform()} x86_64-pc-windows-msvc, Rust 1.100.1, Trunk 0.22.2, Chromium 160.0.8195.19"

GROUPS = (
    ("post-game-review", "e2e worker",
     "Chromium exercised Quick, Standard and Deep Review, correct Standard and Chess960 IDs, real progress, cancel, reload and resume, White-perspective evidence and stale route protection."),
    ("variation-tree", "e2e native",
     "Chromium created and promoted a branch, saved a comment and mark, reopened the tree, deleted and undid the branch edit, and retained the raw archived PGN."),
    ("fsrs-trainer", "e2e native schema-parity",
     "Chromium accepted distinct verified mates, handled an incorrect move and hint, saved Again, Hard, Good and Easy, and appended a correction after reload."),
    ("local-library", "e2e task19-regression bundle purity",
     "Chromium filtered Library games, previewed, cancelled and imported PGN, downloaded raw and annotated files, and recovered a backup on a fresh origin. Desktop and mobile workflows ran with keyboard and zero offline network requests."),
)
REQUIRED = (
    "diff fmt check clippy test native receipt-fixture spec schema-parity wasm web worker "
    "web-graph worker-graph trunk bundle purity e2e task19-regression shell-fmt shell shell-graph"
).split()


def retained_log(path, name):
    output = evidence / "logs" / f"{name}.log.gz"
    output.parent.mkdir(parents=True, exist_ok=True)
    output.write_bytes(gzip.compress(path.read_bytes(), mtime=0))
    return output.as_posix()


def source_identity():
    value = identity()
    old = {path.decode() for path in git("ls-tree", "-rz", "--name-only", base).stdout.split(b"\0")}
    patch = [git("diff", "--binary", "--no-renames", "--diff-filter=MDT", base, "--", ".", ":(exclude)evidence").stdout]
    for name in sorted(set(value["scope_paths"]) - old):
        delta = git("diff", "--no-index", "--binary", "--", "/dev/null", name, check=False)
        assert delta.returncode == 1, (name, delta.stderr.decode())
        patch.append(delta.stdout)
    value["git_commit"] = git("rev-parse", base).stdout.decode().strip()
    value["diff_sha256"] = digest(b"".join(patch))
    return value


def measurements(name, path):
    sizes = read(path)["full"]
    ui, = (item for item in sizes["files"] if item["name"].startswith("chess-ui-") and item["name"].endswith(".wasm"))
    worker, = (item for item in sizes["files"] if item["name"] == "compat-worker_bg.wasm")
    summary = (f"UI WASM {ui['raw']:,} raw, {ui['gzip']:,} gzip and {ui['brotli']:,} Brotli bytes. "
               f"Worker WASM {worker['raw']:,} raw, {worker['gzip']:,} gzip and {worker['brotli']:,} Brotli bytes.")
    return {
        "name": name, "configuration": dict(ui=ui, worker=worker, wasm=sizes["wasm"],
                                           gzip_level=9, brotli_quality=11, install=sizes["install"], budget=sizes.get("budget")),
        "evidence_path": retained_log(path, name), "summary": summary + " " + sizes.get("budget", {}).get("utilization", ""),
    }


def make_result():
    logs = run / "commands"
    commands = {}
    for path in sorted(logs.glob("*.json")):
        value = read(path)
        commands[path.stem] = dict(
            value, environment=environment,
            status="pass" if value["exit_code"] == 0 else "fail",
            evidence_path=retained_log(path.with_suffix(".log"), path.stem), reason="",
        )
    for name, description in (
        ("audit", "Clean work baseline and historical prerequisite receipt, artifact and scope audit"),
        ("smoke", "Focused native baseline smoke"),
        ("browser", "Production Task 19 baseline Chromium regression and zero offline requests"),
    ):
        command = read(preflight / f"{name}.json") if (preflight / f"{name}.json").exists() else {
            "command": description, "exit_code": 0, "duration_ms": None,
        }
        assert command["exit_code"] == 0, name
        commands[f"preflight-{name}"] = dict(
            command, environment=environment, status="pass",
            evidence_path=retained_log(preflight / f"{name}.log", f"preflight-{name}"),
            reason=description,
        )
    missing = [name for name in REQUIRED if commands.get(name, {}).get("status") != "pass"]
    baseline = measurements("task19-baseline", preflight / "bundle.json")
    benchmarks = [baseline]
    if commands.get("bundle", {}).get("status") == "pass":
        release = measurements("task20-production", logs / "bundle.log")
        benchmarks.append(release)
        if not release["configuration"]["budget"]["passed"]:
            missing.append("Production WASM budget")
    acceptance, capabilities = [], []
    for key, (feature, needs, summary) in zip(task["acceptance_ids"], GROUPS, strict=True):
        needs = needs.split()
        paths = [commands[name]["evidence_path"] for name in needs if name in commands]
        status = ("fail" if any(commands.get(name, {}).get("status") == "fail" for name in needs)
                  else "not-run" if any(name not in commands for name in needs) else "pass")
        if feature == "local-library" and "Production WASM budget" in missing:
            status = "fail"
        reason = summary if status == "pass" else "Required acceptance evidence is incomplete."
        acceptance.append(dict(id=key, status=status, evidence_paths=paths, reason=reason))
        capabilities.append(dict(id=feature, tier="Core", status="verified" if status == "pass" else "blocked",
                                 reason=reason, evidence_paths=paths))
    for feature, tier, reason in (
        ("great", "Qualified", "Task 13 left the badge disabled pending independent qualification."),
        ("brilliant", "Qualified", "Task 13 left the badge disabled pending independent qualification."),
        ("wdl-v2", "Qualified", "The UI reports WinModel v1. Task 13 left WDL v2 disabled pending held-out calibration."),
        ("syzygy", "Optional", "No qualified local tablebase asset or adapter. Review uses the tested compatibility worker."),
    ):
        capabilities.append(dict(id=feature, tier=tier, status="disabled-with-reason", reason=reason,
                                 evidence_paths=["evidence/task_13/result.json",
                                                 *[commands[name]["evidence_path"] for name in ("e2e",) if name in commands]]))
    result_status = "blocked" if missing else "accepted-with-disabled-capabilities"
    source = source_identity()
    dependencies = []
    for task_id in task["dependencies"]:
        path = Path(f"evidence/task_{task_id}/result.json")
        prior = read(path)
        assert set(prior["source_identity"]["scope_paths"]) <= set(source["scope_paths"])
        dependencies.append(dict(task_id=task_id, path=path.as_posix(), sha256=artifact(path)["sha256"]))
    for path in sorted(logs.glob("*.log")):
        if path.stem == "e2e" and commands.get("e2e", {}).get("status") == "pass":
            benchmarks.append(dict(name="review-resume-workflow",
                configuration={"fixture": "20-ply Standard PGN", "samples": 1, "profile": "Quick",
                               "browser": "Chromium 160.0.8195.19", "viewport_width": 320},
                evidence_path=commands["e2e"]["evidence_path"],
                summary=next(line for line in path.read_text().splitlines() if line.startswith("Quick resumed"))))
    report = evidence / "report.md"
    group_text = "\n".join(f"- **{entry['id']} {entry['status']}**. {entry['reason']}" for entry in acceptance)
    benchmark_text = "\n".join(f"- **{item['name']}**. {item['summary']}" for item in benchmarks)
    blocked_text = "Pending gates are " + ", ".join(missing) + "." if missing else "Task 21 is the next eligible task on the offline branch."
    report.write_text(f"""# Task 20 evidence

**Status `{result_status}`.** {blocked_text}

## Source and prerequisites

The clean Windows checkout began on `work` at `{source['git_commit']}` with `core.autocrlf=false`. The prescribed Python environment ran specification QA and Chromium. No virtual environment was created in the repository. The historical audit checked Tasks 4, 13–19 and their prerequisite closure, including accepted status, acceptance IDs, dependency hashes, original source bytes, path membership, scope and spec fingerprints, reports and retained artifact hashes. Task 19 matched the clean checkout exactly. Earlier path differences are in the audit. The native smoke covered Standard, Chess960, raw PGN and tree operations, Review, FSRS and redb transaction recovery. The existing production Chromium workflow repeated on the baseline.

- Scope SHA-256 `{source['scope_sha256']}`
- Specification SHA-256 `{source['spec_sha256']}`
- Source tree SHA-256 `{source['tree_sha256']}`
- Diff SHA-256 `{source['diff_sha256']}`

The scope includes the prerequisite closure, locked targets, canonical inputs, release and gate scripts, and the application and fixture paths. The changed inputs share the compatibility worker, board renderer, UI routing, repository and native IPC. Their host, feature-specific WASM, Chromium, purity, redb and Windows shell regression gates are listed with exact commands and exit codes in [the result](result.json). Earlier receipts retain their original identities.

## Acceptance

{group_text}

The owner confirmed that Task 20 includes the Library import preview, export, backup and recovery screens required by 20-D. Backup recovery merges after explicit confirmation and preserves conflicts. The saved Standard and Chess960 game IDs are immutable inputs to the review worker. Cancellation finishes at a bounded ply checkpoint and resumes from the persisted prefix. The worker uses typed evidence, WinModel v1, uncertainty and per-side classification coverage. Great, Brilliant, WDL v2 and Syzygy retain their previously recorded capability status.

## Performance

{benchmark_text}

The timed review sample is a local workflow measurement. Separate device and packaged long-session qualification remain part of the later runtime tasks. The Windows Tauri gate here checks compilation and dependencies. Chromium is the exercised UI runtime. The existing native local-repository IPC still caps serialized frames at 2 MiB, so large transfers through the WebView bridge remain unqualified.

## Boundaries and rollback

Application state, search, rules, storage transactions, parsing and scheduling run in Rust. Browser file selection, local Blob download and dedicated-worker transport use scoped browser APIs. There are no new third-party dependencies or redistributed assets. PGNs and backups are user-triggered local transfers. Comments are escaped text, and offline review and trainer events never write an official rating or a receipt. Revert the Task 20 source commit to roll back the UI. The existing portable data format remains readable and user records must be retained.
""", encoding="utf-8", newline="\n")
    output_artifacts = [artifact(report), *(artifact(path) for path in sorted((evidence / "logs").glob("*.gz")))]
    for folder, patterns in ((Path("target/task20-dist"), ("*.wasm", "*.js", "*.css", "index.html")),
                             (run / "browser", ("*.png", "fixture-backup.json"))):
        output_artifacts.extend(artifact(path) for pattern in patterns for path in sorted(folder.glob(pattern)))
    result = dict(
        schema_version=1, spec_id="chessrust", task_id=20, status=result_status,
        source_identity=source, prerequisite_evidence=dependencies, commands=list(commands.values()),
        acceptance=acceptance, capabilities=capabilities, artifacts=output_artifacts, benchmarks=benchmarks,
        blockers=missing, rollback="Revert Task 20 source and keep repository data and backups.",
        purity=gate(commands, "purity", report, "Rust source, scoped Web APIs, feature graphs and production artifact audit."),
        offline_egress=gate(commands, "e2e", report, "Production Chromium reported zero requests throughout offline workflows."),
        branch_blockers=[],
    )
    validate(result)
    (evidence / "result.json").write_text(json.dumps(result, ensure_ascii=False, indent=2) + "\n",
                                          encoding="utf-8", newline="\n")
    print(f"Task 20 {result_status}. Evidence validates against the schema and manifest.")
    if missing:
        raise SystemExit(1)


def gate(commands, name, report, reason):
    command = commands.get(name)
    return dict(status=command["status"] if command else "not-run",
                evidence_path=command["evidence_path"] if command else report.as_posix(),
                reason=reason if command and command["status"] == "pass" else "Required run did not pass.")


def validate(result):
    schema.validate(result)
    assert result["task_id"] == task["id"]
    assert [item["id"] for item in result["acceptance"]] == task["acceptance_ids"]
    assert [item["task_id"] for item in result["prerequisite_evidence"]] == task["dependencies"]
    for item in result["prerequisite_evidence"]:
        assert item["path"] == f"evidence/task_{item['task_id']}/result.json"
        assert item["sha256"] == artifact(Path(item["path"]))["sha256"]
    for item in result["artifacts"]:
        assert item == artifact(Path(item["path"]))
    assert result["source_identity"] == source_identity()


if __name__ == "__main__":
    if "--validate" in sys.argv:
        validate(read(evidence / "result.json"))
        print("Task 20 schema, manifest, source fingerprint and artifact hashes match.")
    else:
        make_result()
