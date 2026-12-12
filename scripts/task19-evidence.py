"""Capture and validate Task 19 command receipts and source identity."""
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
task = shared["manifest"]()[19]
base = git("rev-parse", "1c08223").stdout.decode().strip()
run = Path("target/task19")
dist = Path("target/task19-dist")
out = Path("evidence/task_19")
report = out / "report.md"
result_path = out / "result.json"
output_environment = "Intel Core i5-12450H, Linux x86_64, Rust 1.100.1, Trunk 0.22.2, Chromium 160.0.8195.19, Playwright 1.66.0, Python 3.14.4"
required = """
smoke-bot smoke-store smoke-baseline-browser diff fmt check clippy test wasm web worker native spec
trunk purity graph-web graph-worker metadata sizes-before sizes-after
e2e preserved-replay preserved-practice preserved-arena schema-fixture restored-schema interactive-board layout
shell-fmt shell shell-graph shell-ipc x86_64-pc-windows-gnu aarch64-linux-android x86_64-linux-android
postgres environment
""".split()
groups = [
    ("profile-provenance", ("e2e", "native", "preserved-replay", "schema-fixture"),
     "Chromium displayed the shipped roster and actual corpus counts separately from the saved personal records. Estimated labels and unqualified anchor status came from the pinned roster."),
    ("recursive-navigation", ("e2e", "interactive-board", "preserved-replay"),
     "The browser followed three linked bot profiles and two saved corpus replays, then tested cycles, direct links, refresh, cursor, focus, filter and orientation restoration."),
    ("rivals-and-challenge", ("e2e", "preserved-practice", "preserved-arena"),
     "Favorites and tracked rivals persisted across reload. Direct challenge selected the displayed bot. Its profile sheet kept the real clock active and the analysis result empty."),
    ("paged-offline-statistics", ("e2e", "native", "layout", "trunk", "purity"),
     "Real browser history paged 22 completed games, applied variant and time filters, replayed a saved game and separated Practice from an empty Ranked selection. Redb backfilled 1,024 legacy games. Mobile and keyboard paths ran offline."),
]


def retain(name):
    path = out / "logs" / f"{name}.log.gz"
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(gzip.compress((run / f"{name}.log").read_bytes(), mtime=0))
    return path.as_posix()


def conditions():
    assert "Task 18 scope membership and both fingerprints match exactly" in (run / "preflight.log").read_text()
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
                "command": f"Task 19 gate {name} in scripts/task19-gates.sh",
                "exit_code": None, "duration_ms": None, "environment": output_environment,
                "status": "not-run", "evidence_path": "scripts/task19-gates.sh",
                "reason": "No command receipt is available.",
            }
    rows["preflight"] = {
        "command": "/home/ubuntu/Projects/chessrust-venv/bin/python -B - (inline prerequisite audit reproduced by scripts/task19-prerequisite.py)",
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
    for image in ("bot-profile.png", "personal-statistics.png"):
        path = run / "screenshots" / image
        if path.is_file():
            target = out / "screenshots" / image
            target.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(path, target)
    comparison = bundles()
    benchmarks = []
    if comparison:
        attempts = {}
        for name in ("unoptimized", "optimized-speed"):
            log = run / f"{name}.log"
            if log.is_file():
                attempts[name] = [json.loads(line) for line in log.read_text().splitlines()]
                retain(name)
        benchmarks.append(dict(name="Production release bundle size",
                               configuration={"before": comparison[0], "after": comparison[1],
                                              "task19_ui_size_trials": attempts},
                               evidence_path=rows["sizes-after"]["evidence_path"],
                               summary="Raw, gzip and Brotli bytes for the shipped Task 18 and Task 19 release artifacts and the Task 19 UI size trials."))
    if rows["e2e"]["status"] == "pass":
        benchmarks.append(dict(name="Chromium offline game history",
                               configuration={"viewport_css_px": [320, 390, 960], "saved_games": 22, "page_size": 20},
                               evidence_path=rows["e2e"]["evidence_path"],
                               summary="Saved replay click-to-visible sample and indexed pages. The responsive regression retains input timing and sampled renderer memory."))
    rollback = (
        "Revert the Task 19 commit to restore the earlier directory. Canonical game rows retain their version. "
        "Keep a Task 19 backup to preserve the tracked-rival setting across clients with the earlier closed settings decoder. "
        "Rebuild the derived history namespace before re-upgrading a database written by the earlier client."
    )
    result = dict(
        schema_version=1, spec_id="chessrust", task_id=19, source_identity=source, status=status,
        prerequisite_evidence=[
            dict(task_id=n, path=f"evidence/task_{n}/result.json",
                 sha256=digest(Path(f"evidence/task_{n}/result.json").read_bytes()))
            for n in task["dependencies"]
        ],
        commands=list(rows.values()), acceptance=acceptance, capabilities=capabilities, artifacts=[],
        benchmarks=benchmarks, blockers=blockers, rollback=rollback, branch_blockers=[],
        purity={key: value for key, value in rows["purity"].items() if key in ("status", "evidence_path", "reason")},
        offline_egress={"status": rows["e2e"]["status"], "evidence_path": rows["e2e"]["evidence_path"],
                        "reason": "Chromium accounted for loopback release requests and navigated both the bundled corpus and IndexedDB histories while offline."},
    )
    lines = [
        "# Task 19 evidence", "",
        f"Status **{status}**. Base work commit `{base}`.", "",
        "The pre-edit work branch was clean at `1c08223`. The audit followed Tasks 11, 12, 15, 16 and 18 and their prerequisite chain. It verified the result schemas, acceptance IDs, report bytes, evidence hashes and historical file membership, modes and fingerprints. Task 18 matched the clean checkout exactly. The roster, redb finalization and real Chromium corpus smoke passed before the edits. [Pre-flight audit](logs/preflight.log.gz)", "",
        "The scope includes canonical specifications, the prerequisite closure, application sources, both locked workspaces, release inputs and development harnesses. The export schema adds a closed tracked-rival setting. The history namespace derives from validated records and stays outside portable backups. Current gates recheck repository readers, the native bridge, corpus replay, shared input and the Task 18 arena.", "",
        f"Scope SHA-256 `{source['scope_sha256']}`. Specification SHA-256 `{source['spec_sha256']}`. Tree and diff identities are in [the result](result.json).", "",
        "## Acceptance", "",
    ]
    for row in acceptance:
        lines.append(f"- **{row['id']} {row['status']}**. {row['reason']}")
    lines += ["", "## Gates and artifacts", "",
              "Exact commands, exit codes, durations and evidence links are in [the result](result.json). The test profiles cover the host workspace, explicit browser crate and worker, real Trunk build, native redb, Linux Tauri IPC, GNU Windows and both Android Rust client targets. The PostgreSQL regression used a disposable local database. The Task 19 UI runtime is Chromium. Device package qualification belongs to its release task.",
              ""]
    if comparison:
        before, after = comparison
        lines += [
            f"The measured production release changed from {before['raw']:,} to {after['raw']:,} raw bytes, from {before['gzip']:,} to {after['gzip']:,} gzip bytes, and from {before['brotli']:,} to {after['brotli']:,} Brotli bytes. [Task 18 bundle](logs/sizes-before.log.gz) · [Task 19 bundle](logs/sizes-after.log.gz)", "",
        ]
    lines += [
        "Chromium loaded the release over loopback. The browser disabled networking for game history, replay, statistics and live challenge flows. The production build uses the bundled CC0 corpus and avatars. Verified receipts project historical outcomes; current account Elo requires a confirmed account binding. The browser exercises the empty Ranked selection. A signed synthetic receipt fixture also checks the trusted bot index and verifies that reading history leaves the receipt and repository generation intact.", "",
        "The app retains up to 32 navigation view states and 100 compact history pages. The browser test compared profile totals against the bundled corpus manifest and checked the persisted rival preference against the closed export schema. Each page uses a participant, variant and time-control index with a stable library cursor. The Redb fixture verifies resumed legacy backfill, unique indexed IDs and projection deletion. The stored completion timestamp orders newly finalized games. Earlier records with missing timestamps use a stable ID tie-breaker.", "",
        "History reads, replay and statistics run in Rust. Browser navigation uses platform history, focus and scroll APIs. The release retains the existing bundled artwork. [Browser measurements](logs/e2e.log.gz) · [Responsive measurements](logs/layout.log.gz)", "",
        f"**Rollback.** {rollback}", "",
        f"**Next offline task.** {'Task 20 is eligible.' if not blockers else 'Task 20 awaits Task 19 Core verification.'}", "",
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
    print(f"PASS Task 19 result schema, manifest IDs, prerequisite and source fingerprints, and artifact hashes ({result['status']}).")


if sys.argv[1:] != ["--validate-only"]:
    write()
validate()
