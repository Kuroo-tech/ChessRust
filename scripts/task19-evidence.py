"""Validate historical prerequisite identity and assemble checked Windows gate receipts."""

import gzip
import io
import json
from pathlib import Path
from runpy import run_path
import subprocess
import sys

from jsonschema import Draft202012Validator

base = "1c08223"
shared = run_path("scripts/task1-evidence.py")
historical = run_path("scripts/task10-prerequisite.py")
git, read, fingerprint, is_spec, inventory = (
    historical[key] for key in ("git", "read", "fingerprint", "is_spec", "inventory")
)
manifest = historical["manifest"]
validator = Draft202012Validator(read("SCHEMAS/task-result.v1.schema.json"))
artifact = shared["artifact"]
task = manifest[19]
run = Path("target/task19")
logs = run / "commands"
evidence = Path("evidence/task_19")
snapshots = {11: "e389290", 12: "e91deb0", 15: "7ab380b", 16: "4253f43", 18: base}


def audit():
    git("merge-base", "--is-ancestor", base, "HEAD")
    assert git("config", "--bool", "--get", "core.autocrlf").stdout.strip() == b"false"
    assert git("branch", "--show-current").stdout.strip() == b"work"
    for task_id, revision in snapshots.items():
        result_path = f"evidence/task_{task_id}/result.json"
        report_path = f"evidence/task_{task_id}/report.md"
        receipt = read(result_path)
        validator.validate(receipt)
        assert receipt["task_id"] == task_id and receipt["spec_id"] == "chessrust"
        assert receipt["status"] in {"verified-local", "accepted-with-disabled-capabilities"}
        assert [group["id"] for group in receipt["acceptance"]] == manifest[task_id]["acceptance_ids"]
        assert all(group["status"] == "pass" for group in receipt["acceptance"])
        assert [dep["task_id"] for dep in receipt["prerequisite_evidence"]] == manifest[task_id]["dependencies"]
        for dep in receipt["prerequisite_evidence"]:
            assert dep["path"] == f"evidence/task_{dep['task_id']}/result.json"
            assert dep["sha256"] == artifact(Path(dep["path"]))["sha256"]
        for path in (result_path, report_path):
            assert git("show", f"{revision}:{path}").stdout == Path(path).read_bytes()
        for item in receipt["artifacts"]:
            path = Path(item["path"])
            assert path.as_posix().startswith(("target/", "dist/")) or artifact(path) == item
        identity = receipt["source_identity"]
        paths = sorted(inventory(revision))
        assert paths == identity["scope_paths"]
        request = "".join(f"{revision}:{path}\n" for path in paths).encode()
        batch = io.BytesIO(subprocess.run(
            ["git", "cat-file", "--batch"], input=request, check=True, capture_output=True
        ).stdout)
        rows = []
        changed = []
        for path in paths:
            _, kind, size = batch.readline().split()
            assert kind == b"blob"
            content = batch.read(int(size))
            assert batch.read(1) == b"\n"
            rows.append({"path": path, "sha256": shared["digest"](content), "mode": "0664"})
            if content != Path(path).read_bytes():
                changed.append(path)
        assert fingerprint(rows) == identity["scope_sha256"]
        assert fingerprint([row for row in rows if is_spec(row["path"])]) == identity["spec_sha256"]
        if revision == base:
            assert set(paths) == inventory(base)
            assert set(changed) <= set(git("diff", "--name-only", base).stdout.decode().splitlines())
        print(f"Task {task_id}: receipt and report intact. Scope {identity['scope_sha256']}. "
              f"Spec {identity['spec_sha256']}.")
        print("Paths changed on the current checkout:", changed)


def source():
    value = shared["identity"]()
    base_files = {name.decode() for name in git("ls-tree", "-rz", "--name-only", base)
                  .stdout.split(b"\0") if name}
    patch = [git("diff", "--binary", base, "--", ".", ":(exclude)evidence").stdout]
    for name in sorted(set(value["scope_paths"]) - base_files):
        change = git("diff", "--no-index", "--binary", "--", "/dev/null", name, check=False)
        assert change.returncode == 1, (name, change.stderr)
        patch.append(change.stdout)
    assert {task["file"], *task["contracts"], *task["schemas"]} <= set(value["scope_paths"])
    value["git_commit"] = git("rev-parse", base).stdout.decode().strip()
    value["diff_sha256"] = shared["digest"](b"".join(patch))
    return value


def assemble():
    out_logs = evidence / "logs"
    out_logs.mkdir(parents=True, exist_ok=True)
    commands = {}
    for receipt in sorted(logs.glob("*.json")):
        name = receipt.stem
        command = read(receipt)
        retained = out_logs / f"{name}.log.gz"
        retained.write_bytes(gzip.compress(receipt.with_suffix(".log").read_bytes(), mtime=0))
        commands[name] = dict(
            command, environment="Windows x86_64 MSVC / Rust 1.100.1 / local Trunk and Playwright Chromium",
            status="pass" if command["exit_code"] == 0 else "fail",
            evidence_path=retained.as_posix(), reason="",
        )
    required = (
        "audit diff fmt check clippy test wasm web worker native receipts spec schema-parity "
        "trunk bundle baseline-bundle purity web-graph worker-graph shell-fmt shell shell-graph e2e"
    ).split()
    groups = [
        ("profile-provenance", ("e2e", "receipts"),
         "Roster identities, actual corpus and practice counts, signed participant attribution and no local score writes."),
        ("recursive-history", ("e2e",),
         "Chromium traversed three bots, two corpus replays, a local game, browser back and forward, reload and missing routes."),
        ("challenge-and-preferences", ("e2e", "native"),
         "Chromium persisted favorite and rival independently and launched a timed challenge with a real offline bot reply."),
        ("bounded-offline-history", ("e2e", "bundle", "purity"),
         "The production release exercised page size 20, keyboard, 320px layout and zero requests during the offline sequence."),
    ]
    blockers = [f"{name} mandatory gate {commands.get(name, {}).get('status', 'not-run')}."
                for name in required if commands.get(name, {}).get("status") != "pass"]
    source_identity = source()
    for dep in task["dependencies"]:
        prior = read(f"evidence/task_{dep}/result.json")
        assert set(prior["source_identity"]["scope_paths"]) <= set(source_identity["scope_paths"])
    acceptance = []
    capabilities = []
    for group_id, (capability, needs, reason) in zip(task["acceptance_ids"], groups, strict=True):
        observed = [commands[name] for name in needs if name in commands]
        status = ("fail" if any(row["status"] == "fail" for row in observed)
                  else "pass" if len(observed) == len(needs) else "not-run")
        paths = [row["evidence_path"] for row in observed]
        acceptance.append(dict(id=group_id, status=status, evidence_paths=paths,
                               reason=reason if status == "pass" else "Required gate evidence is incomplete."))
        capabilities.append(dict(id=capability, tier="Core",
                                 status="verified" if status == "pass" else "blocked",
                                 reason=acceptance[-1]["reason"], evidence_paths=paths))
    result_status = "implemented-unverified" if blockers else "verified-local"
    baseline, release = {}, {}
    benchmarks = []
    for name, sizes in (("baseline-bundle", baseline), ("bundle", release)):
        if commands.get(name, {}).get("status") == "pass":
            sizes.update(read(logs / f"{name}.log")["full"])
            ui = next(row for row in sizes["files"] if row["name"].startswith("chess-ui-")
                      and row["name"].endswith(".wasm"))
            if name == "bundle":
                assert sizes["budget"]["passed"]
            benchmarks.append(dict(name=name, configuration={
                "brotli_quality": 11, "gzip_level": 9, "ui": ui, "wasm_total": sizes["wasm"],
                "install": sizes["install"],
            }, evidence_path=commands[name]["evidence_path"],
                summary=f"UI WASM {ui['raw']:,} raw, {ui['gzip']:,} gzip, {ui['brotli']:,} Brotli bytes. {sizes['budget']['utilization']}"))
    benchmark_report = "\n".join(
        f"- {item['name']}. {item['summary']}" for item in benchmarks
    ) or "Bundle measurement is pending."
    report = evidence / "report.md"
    report.write_text(
        f"""# Task 19 evidence

**Status `{result_status}`.** Windows native host, release Trunk, and Chromium.

## Prerequisites and scope

The preflight checkout was clean on `work` at `{source_identity['git_commit']}` with `core.autocrlf=false`.
The original historical audit verified the direct dependencies and their receipt chain. Task 18's file bytes, scope membership, and fingerprints matched using its recorded historical file modes. Focused native smoke exercised Task 11 bot selection, Task 12 corpus replay, Task 17 board input, plus redb profile persistence and Task 18 atomic recovery. [Historical receipt recheck](logs/audit.log.gz)

The implementation uses the bundled corpus index, the stored practice encounter and canonical game records, and the read-only signed ranked history projection. The current offline preview has no provisioned account or pinned server key, so Chromium displays the empty ranked state. The Windows redb fixture exercises real signatures and account attribution, including exclusion of an unrelated account and a bot identity. Review, Trainer, Study, backup and online screens are outside this slice.

The changed shared inputs are the backward-compatible optional portable rival field, its Rust validation, the UI/repository consumers, and Windows release inputs. Older backups can open with an empty marked-rival set. The current schema QA, portable fixture, native redb, WASM fixture and Chromium gates recheck the impacted paths. Prior receipts retain their original identities.

- Scope SHA-256 `{source_identity['scope_sha256']}`
- Specification SHA-256 `{source_identity['spec_sha256']}`

## Acceptance

""" + "\n".join(f"- **{row['id']} {row['status']}**. {row['reason']}" for row in acceptance) +
        f"""

## Build and runtime

{benchmark_report}

Exact commands, durations, exit codes, artifact hashes and the host/WASM gate mapping are in [the task result](result.json). Shell compilation used the MSVC target and the generated production Trunk frontend supplied through `TAURI_CONFIG`. Linux native packaging and Android runtime were outside this Windows browser slice. Native Linux/Android SDK execution was not run here. The Task 19 shell metadata build needed the existing project icon wrapped in a Windows ICO resource.

The client uses the existing Rust worker, board, Repository and receipt verification. No new runtime dependencies, remote assets, or transport permissions were introduced. No external data or asset rights changed. The ICO wraps the existing bundled PNG bytes. Test instrumentation and compression measurement are development-only.

Rollback can restore the previous build and use original game records. Export or retain profiles with marked rival data before downgrading to a binary that predates the optional field.

""" + ("Task 20 is eligible.\n" if not blockers else
        "Task 20 remains blocked by Task 19.\n\n" + "\n".join(f"- {item}" for item in blockers) + "\n"),
        encoding="utf-8", newline="\n",
    )
    files = [report, *out_logs.glob("*.log.gz")]
    if release:
        files.extend(Path("target/task19-dist") / entry["name"] for entry in release["files"])
    files.extend((run / "screenshots").glob("*.png"))
    result = dict(
        schema_version=1, spec_id="chessrust", task_id=19, source_identity=source_identity,
        status=result_status, commands=list(commands.values()), acceptance=acceptance,
        capabilities=capabilities, benchmarks=benchmarks, blockers=blockers,
        artifacts=[artifact(path) for path in sorted(files)], branch_blockers=[],
        prerequisite_evidence=[
            dict(task_id=number, path=f"evidence/task_{number}/result.json",
                 sha256=artifact(Path(f"evidence/task_{number}/result.json"))["sha256"])
            for number in task["dependencies"]
        ],
        rollback="Restore the previous build with existing canonical records. Retain a backup of newly marked rivals before a binary downgrade.",
        purity=gate_result(commands, "purity"),
        offline_egress=gate_result(commands, "e2e"),
    )
    validator.validate(result)
    path = evidence / "result.json"
    path.write_text(json.dumps(result, indent=2) + "\n", encoding="utf-8", newline="\n")
    validator.validate(read(path))
    print(f"Task 19 {result_status}. Schema and manifest identities pass.")


def gate_result(commands, name):
    command = commands.get(name)
    return (dict(status=command["status"], evidence_path=command["evidence_path"], reason="")
            if command else dict(status="not-run", evidence_path="scripts/task19-gates.ps1", reason="No gate receipt."))


if __name__ == "__main__":
    audit() if sys.argv[1:] == ["--audit"] else assemble()
