"""Capture and validate Task 18 command receipts and source identity."""
import gzip
import json
from pathlib import Path
from runpy import run_path
import shutil
import sys

from jsonschema import Draft202012Validator

shared = run_path("scripts/task1-evidence.py")
artifact, digest, git, identity, read = (
    shared[key] for key in ("artifact", "digest", "git", "identity", "read")
)
task = shared["manifest"]()[18]
base = git("rev-parse", "479e733").stdout.decode().strip()
run = Path("target/task18")
dist = Path("target/task18-dist")
out = Path("evidence/task_18")
report = out / "report.md"
result_path = out / "result.json"
output_environment = "Intel Core i5-12450H, Linux x86_64, Rust 1.100.1, Trunk 0.22.2, Chromium 160.0.8195.19, Playwright 1.66.0, Python 3.14.4"
required = """
smoke-core smoke-baseline-browser diff fmt check clippy test wasm web worker native spec
trunk purity graph-web graph-worker metadata sizes-before sizes-after
e2e background preserved-replay preserved-practice schema-fixture restored-schema interactive-board layout
shell-fmt shell shell-graph shell-ipc x86_64-pc-windows-gnu aarch64-linux-android x86_64-linux-android
postgres environment
""".split()
groups = [
    ("offline-play", ("e2e", "native", "test", "preserved-practice"),
     "Real offline Standard and Chess960 sessions reached canonical final outcomes. AI games covered White and Black. Hotseat had no worker searches, and local records created no receipts or Elo writes."),
    ("clock-and-durability", ("e2e", "background", "native", "restored-schema", "shell-ipc"),
     "A one-minute real flag, background projection, paused reload and tab recovery, an aborted IndexedDB finalization, same-payload retry and idempotent redb replay exercised the clock and storage boundary."),
    ("live-navigation", ("e2e", "interactive-board", "preserved-replay"),
     "Cancelable intro, profile clock continuity, replay cursor, rematch ID, premove, stale worker frame, actual worker failure and exact finished-ID Review route exercised the shared arena."),
    ("media-and-offline", ("e2e", "layout", "trunk", "purity"),
     "Gesture-created Web Audio, mute, volume, node cleanup, feature-detected opt-in vibration, Zen clocks and responsive Chromium exercised real browser APIs. Browser play produced zero unauthorized requests."),
]


def retain(name):
    path = out / "logs" / f"{name}.log.gz"
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(gzip.compress((run / f"{name}.log").read_bytes(), mtime=0))
    return path.as_posix()


def conditions():
    assert "Task 17 scope membership and both fingerprints match exactly" in (run / "preflight.log").read_text()
    paths = sorted(set(identity()["scope_paths"]))
    assert {task["file"], *task["contracts"], *task["schemas"]} <= set(paths)
    for n in task["dependencies"]:
        earlier = read(f"evidence/task_{n}/result.json")
        assert earlier["status"] in {"verified-local", "accepted-with-disabled-capabilities"}
        assert set(earlier["source_identity"]["scope_paths"]) <= set(paths)
    return paths


def source_identity():
    paths = conditions()
    existing = set(git("ls-tree", "-rz", "--name-only", base).stdout.decode().split("\0"))
    tracked = sorted(existing & set(paths))
    changed = set(git("diff", "--no-renames", "--name-only", "-z", base, "--", *tracked)
                  .stdout.decode().rstrip("\0").split("\0"))
    diff = []
    for path in sorted(changed - {""} | (set(paths) - existing)):
        if path in existing:
            diff.append(git("diff", "--no-renames", "--binary", base, "--", path).stdout)
        else:
            created = git("diff", "--no-index", "--binary", "--", "/dev/null", path, check=False)
            assert created.returncode == 1
            diff.append(created.stdout)
    source = identity()
    source.update(git_commit=base, diff_sha256=digest(b"".join(diff)))
    return source


def commands():
    rows = {}
    for name in required:
        path = run / "commands" / f"{name}.status"
        if path.is_file():
            code, duration = map(int, path.read_text().split())
            rows[name] = {
                "command": path.with_suffix(".cmd").read_text().strip(),
                "exit_code": code, "duration_ms": duration, "environment": output_environment,
                "status": "pass" if code == 0 else "fail", "evidence_path": retain(name), "reason": "",
            }
        else:
            rows[name] = {
                "command": f"Task 18 gate {name} in scripts/task18-gates.sh",
                "exit_code": None, "duration_ms": None, "environment": output_environment,
                "status": "not-run", "evidence_path": "scripts/task18-gates.sh",
                "reason": "No command receipt is available.",
            }
    rows["preflight"] = {
        "command": "/home/ubuntu/Projects/chessrust-venv/bin/python -B - (inline prerequisite audit reproduced by scripts/task18-prerequisite.py)",
        "exit_code": 0, "duration_ms": None, "environment": output_environment,
        "status": "pass", "evidence_path": retain("preflight"),
        "reason": "The original run audited the clean work checkout before any source changes.",
    }
    return rows


def bundles():
    installs = []
    for name in ("sizes-before", "sizes-after"):
        path = run / f"{name}.log"
        if not path.is_file():
            return []
        installs.append(read(path)["full"]["install"])
    return installs


def write():
    source = source_identity()
    rows = commands()
    acceptance = []
    capabilities = []
    for label, (name, dependencies, reason) in zip(task["acceptance_ids"], groups, strict=True):
        events = [rows[gate]["status"] for gate in dependencies]
        status = "fail" if "fail" in events else "not-run" if "not-run" in events else "pass"
        paths = [rows[gate]["evidence_path"] for gate in dependencies]
        if status != "pass":
            reason = f"Scoped verification incomplete. See the recorded {label} commands."
        acceptance.append(dict(id=label, status=status, reason=reason, evidence_paths=paths))
        capabilities.append(dict(id=name, tier="Core", status="verified" if status == "pass" else "blocked",
                                 reason=reason, evidence_paths=paths))
    blockers = [f"Gate {name} has status {row['status']}." for name, row in rows.items() if row["status"] != "pass"]
    status = "verified-local" if not blockers else (
        "blocked" if any(row["status"] == "fail" for row in rows.values()) else "implemented-unverified"
    )
    for image in ("chess960-end.png", "recovery-paused.png"):
        path = run / "screenshots" / image
        if path.is_file():
            target = out / "screenshots" / image
            target.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(path, target)
    comparison = bundles()
    benchmarks = []
    if comparison:
        benchmarks.append(dict(name="Production release bundle size",
                               configuration={"before": comparison[0], "after": comparison[1]},
                               evidence_path=rows["sizes-after"]["evidence_path"],
                               summary="Same Trunk release profile and raw, gzip and Brotli byte counting on Task 17 and Task 18."))
    if rows["e2e"]["status"] == "pass":
        benchmarks.append(dict(name="Chromium timed offline interactions",
                               configuration={"viewport_css_px": [390, 768], "presets": ["1+0", "3+2"], "search_nodes_cap": 80000},
                               evidence_path=rows["e2e"]["evidence_path"],
                               summary="Observed wall-clock flag, worker reply delay, input-to-observed-move, main-thread task CPU and sampled JS heap."))
    rollback = (
        "Revert the Task 18 commit. Finalized Game records still use V1. Finish or retain a backup of "
        "active practice games before using the earlier client, whose closed snapshot decoder predates the practice pin."
    )
    result = dict(
        schema_version=1, spec_id="chessrust", task_id=18, source_identity=source, status=status,
        prerequisite_evidence=[
            dict(task_id=n, path=f"evidence/task_{n}/result.json",
                 sha256=digest(Path(f"evidence/task_{n}/result.json").read_bytes()))
            for n in task["dependencies"]
        ],
        commands=list(rows.values()), acceptance=acceptance, capabilities=capabilities, artifacts=[],
        benchmarks=benchmarks, blockers=blockers, rollback=rollback, branch_blockers=[],
        purity={key: value for key, value in rows["purity"].items() if key in ("status", "evidence_path", "reason")},
        offline_egress={"status": rows["e2e"]["status"], "evidence_path": rows["e2e"]["evidence_path"],
                        "reason": "Chromium monitored requests against loopback release files and exercised the actual offline flag, play, two-tab and fallback cases."},
    )
    lines = [
        "# Task 18 evidence", "",
        f"Status **{status}**. Base work commit `{base}`.", "",
        "The pre-edit checkout was clean. The historical audit followed the direct Tasks 5, 9, 10, 11, 15, 16 and 17 receipts and their dependency chain. It verified accepted statuses, acceptance IDs, report bytes, prerequisite hashes and retained artifact hashes. It reconstructed the historical file membership, modes and scope and specification hashes. Task 17 matched the clean checkout exactly. Earlier mismatches reflect intervening task changes and are listed in the original audit. The pre-edit Standard, Chess960 and Task 5 policy smoke passed 28 tests. Production Task 17 Chromium practice reproduced both variants and both colors. [Historical audit](logs/preflight.log.gz)", "",
        "The current scope covers the prerequisite closure, canonical inputs, the full locked client and shell workspaces, source, assets and development tools. The storage contract and closed export schema add a backward-compatible optional practice pin. The repository, UI orchestration and browser adapter changed. Current gates exercise the rules, clock, worker policy, both storage adapters and board interaction where they meet the new arena. Prior evidence remains at its original source identity.", "",
        f"Scope SHA-256 `{source['scope_sha256']}`. Specification SHA-256 `{source['spec_sha256']}`. Tree and diff identities are in [the result](result.json).", "",
        "## Acceptance", "",
    ]
    for row in acceptance:
        lines.append(f"- **{row['id']} {row['status']}**. {row['reason']}")
    lines += ["", "## Gates and artifacts", "",
              "Exact commands, exit codes, durations and evidence links are in [the result](result.json). The test profiles cover the host workspace, explicit browser crate and worker, real Trunk build, native redb, Linux Tauri IPC, GNU Windows and both Android Rust client targets. The PostgreSQL regression used a disposable local database. Task 18's gameplay runtime is Chromium. Device package qualification belongs to its release task.",
              ""]
    if comparison:
        before, after = comparison
        lines += [
            f"The same production bundle profile changed from {before['raw']:,} to {after['raw']:,} raw bytes, from {before['gzip']:,} to {after['gzip']:,} gzip bytes, and from {before['brotli']:,} to {after['brotli']:,} Brotli bytes. [Task 17 bundle](logs/sizes-before.log.gz) · [Task 18 bundle](logs/sizes-after.log.gz)", "",
        ]
    lines += [
        "The Chromium build requests loopback release assets to load or reload the document. Play runs with Chromium's network offline. Cold offline installation is a separate PWA qualification. Worker failure and missing release assets leave hotseat available. A failed transaction retains the last committed snapshot and the active document can retry the pending write. Browser lock ownership reduces conflicts between tabs and repository revisions determine commits.", "",
        "The Rust UI uses browser Web Locks, Web Audio and optional vibration as local platform services. The browser invokes no account or rating writes. The arena reuses bundled avatars and keeps gameplay and profile data on the device. The WebAssembly graphs and shipped import inventory are retained with the purity audit.", "",
        f"**Rollback.** {rollback}", "",
        f"**Next offline task.** {'Task 19 is eligible.' if not blockers else 'Task 19 awaits Task 18 Core verification.'}", "",
    ]
    if blockers:
        lines.extend(["## Blockers", ""] + [f"- {item}" for item in blockers] + [""])
    report.write_text("\n".join(lines))
    result["artifacts"] = [
        artifact(path) for path in sorted(
            [report, *out.glob("logs/*.log.gz"), *out.glob("screenshots/*.png"), *dist.glob("*")]
        ) if path.is_file() and path.name != ".trunk-lock"
    ]
    result_path.write_text(json.dumps(result, indent=2, ensure_ascii=False) + "\n")


def validate():
    result = read(result_path)
    Draft202012Validator(read(task["schemas"][0])).validate(result)
    assert result["task_id"] == task["id"]
    assert [item["id"] for item in result["acceptance"]] == task["acceptance_ids"]
    assert [item["task_id"] for item in result["prerequisite_evidence"]] == task["dependencies"]
    assert result["source_identity"] == source_identity()
    assert {report.as_posix(), *(item["evidence_path"] for item in result["commands"]
                                if item["status"] != "not-run")} <= {
        item["path"] for item in result["artifacts"]
    }
    for item in result["prerequisite_evidence"]:
        assert digest(Path(item["path"]).read_bytes()) == item["sha256"]
    for item in result["artifacts"]:
        assert artifact(Path(item["path"])) == item
    print(f"PASS Task 18 result schema, manifest IDs, prerequisite and source fingerprints, and artifact hashes ({result['status']}).")


if sys.argv[1:] != ["--validate-only"]:
    write()
validate()
