"""Validate a blocked native qualification record without promoting incomplete groups."""
import gzip
import json
from pathlib import Path
import platform
import runpy
import sys

from jsonschema import Draft202012Validator

shared = runpy.run_path("scripts/task1-evidence.py")
artifact, identity, read = (shared[k] for k in ("artifact", "identity", "read"))
task = shared["manifest"]()[29]
root = Path("evidence/task_29")
result = root / "result.json"
report = root / "report.md"
run = Path("target/task29")
binary = Path("src-tauri/target/x86_64-pc-windows-msvc/release")
reasons = [
    "Windows isolated volume ENOSPC and machine-disconnected boot pending. Interactive Linux and physical Android install, upgrade, recovery and uninstall pending.",
    "Windows and Chromium exchanged backups. Interactive Linux and Android gameplay, Review, Trainer, Study and portable restore pending.",
    "Windows native picker confirmation timed out. Full disconnected egress, permissions, storage and IPC matrix pending.",
    "Interactive WebKitGTK and physical arm64 Android lifecycle, timing and thermal evidence pending.",
]


def dependencies():
    for number in task["dependencies"]:
        path = Path(f"evidence/task_{number}/result.json")
        value = read(path)
        assert value["task_id"] == number and value["status"] in ("verified-local", "accepted-with-disabled-capabilities")
        assert [a["id"] for a in value["acceptance"] if a["status"] == "pass"] == shared["manifest"]()[number]["acceptance_ids"]
        yield dict(task_id=number, path=path.as_posix(), sha256=artifact(path)["sha256"])


def build():
    logs = root / "logs"
    logs.mkdir(parents=True, exist_ok=True)
    commands = []
    for path in sorted((run / "commands").glob("*.json")):
        record = json.loads(path.read_text(encoding="utf-8-sig"))
        output = logs / (path.stem + ".log.gz")
        output.write_bytes(gzip.compress(path.with_suffix(".log").read_bytes(), mtime=0))
        ok = record["exit_code"] == 0
        environment = record.pop("environment", platform.platform() + " MSVC Rust 1.100.1")
        commands.append(dict(record, environment=environment,
                             status="pass" if ok else "fail", evidence_path=output.as_posix(),
                             reason="" if ok else "See retained output and report."))
    for path in [*run.glob("qualification-*.json"), run / "windows.json", run / "rustsec-workspace.json", *run.glob("*-features.txt")]:
        (logs / (path.name + ".gz")).write_bytes(gzip.compress(path.read_bytes(), mtime=0))
    groups = [dict(id=key, status="not-run", reason=reason, evidence_paths=[report.as_posix()])
              for key, reason in zip(task["acceptance_ids"], reasons, strict=True)]
    capabilities = [dict(id=name, tier="Core", status="blocked", reason=reason, evidence_paths=[report.as_posix()])
                    for name, reason in zip(["native-install", "portable-restore", "native-isolation", "device-matrix"], reasons, strict=True)]
    capabilities.append(dict(id="accelerated-workers", tier="Qualified", status="disabled-with-reason",
                             reason="Scalar compat retained. No qualified SIMD or thread builds.",
                             evidence_paths=[report.as_posix()]))
    files = [report, *logs.iterdir(), *run.glob("qualification-*.exe"),
             *binary.glob("bundle/nsis/*.exe"), *(run / "site").glob("*")]
    benchmarks = []
    for name, label in [("size", "Release WASM"), ("runtime", "Chromium desktop"),
                        ("cold-0.1.1", "Windows fresh WebView2 profile with startup proxy")]:
        raw = (run / "commands" / (name + ".log")).read_text(encoding="utf8")
        if name == "size":
            full = json.loads(raw)["full"]
            summary = f"{full['wasm']} {full['budget']['utilization']}"
        else:
            summary = next((line for line in raw.splitlines() if line.startswith("Summary ms ")), "")
        assert summary
        benchmarks.append(dict(name=label, configuration={"profile":"release compat"},
                               evidence_path=(logs / (name + ".log.gz")).as_posix(), summary=summary))
    return dict(schema_version=1, spec_id="chessrust", task_id=29, status="blocked",
                source_identity=identity(), prerequisite_evidence=list(dependencies()), commands=commands,
                acceptance=groups, capabilities=capabilities, blockers=reasons, branch_blockers=[],
                rollback="Close the development app. Preserve its private directory. Restore baseline source and rebuild. Never downgrade a populated database.",
                purity=dict(status="not-run", reason=reasons[2], evidence_path=report.as_posix()),
                offline_egress=dict(status="not-run", reason=reasons[2], evidence_path=report.as_posix()),
                artifacts=[artifact(p) for p in sorted(files) if p.is_file()], benchmarks=benchmarks)


def validate(value):
    Draft202012Validator(read(task["schemas"][0])).validate(value)
    assert value["task_id"] == task["id"] and value["spec_id"] == "chessrust"
    current = identity()
    original = value["source_identity"]
    shared["git"]("merge-base", "--is-ancestor", original["git_commit"], "HEAD")
    shared["git"]("diff", "--exit-code", original["git_commit"], "--", ".", ":(exclude)evidence")
    assert original["diff_sha256"] is None
    for key in ("tree_sha256", "spec_sha256", "scope_sha256", "scope_paths"):
        assert current[key] == original[key], key
    assert value["prerequisite_evidence"] == list(dependencies())
    assert value["status"] == "blocked" and value["blockers"]
    assert [item["id"] for item in value["acceptance"]] == task["acceptance_ids"]
    for group in value["acceptance"]:
        assert group["status"] != "pass" and group["id"] in report.read_text(encoding="utf8")
    assert all(artifact(Path(a["path"])) == a for a in value["artifacts"])
    for command in value["commands"]:
        assert (command["status"] == "pass") == (command["exit_code"] == 0)
        assert Path(command["evidence_path"]).is_file()
    print("Task 29 blocked record validated", value["source_identity"]["scope_sha256"])


if __name__ == "__main__":
    if "--write" in sys.argv:
        data = build()
        validate(data)
        result.write_bytes((json.dumps(data, indent=2) + "\n").encode())
    validate(read(result))
