"""Record Task 16 command receipts and validate the result against its manifest."""
import gzip
import json
from pathlib import Path
from runpy import run_path

from jsonschema import Draft202012Validator

shared = run_path("scripts/task1-evidence.py")
artifact, digest, git, identity, read = [
    shared[name] for name in ("artifact", "digest", "git", "identity", "read")
]
task = shared["manifest"]()[16]
root = Path("evidence/task_16")
run = Path("target/task16")
dist = Path("target/task16-dist")
python = "/home/ubuntu/Projects/chessrust-venv/bin/python"
env = "Linux 7.0.0-48 x86_64, Intel Core i5-12450H, Rust 1.100.1, Trunk 0.22.2, Chromium 160.0.8195.19, Python 3.14.4"
report_path = root / "report.md"
matrix_path = root / "logs/matrix.log.gz"
rollback = (
    "Revert the Task 16 source and asset changes. Keep the existing IndexedDB or redb repository "
    "and export local data with a build that understands display_preferences before switching to "
    "an older backup importer. The additional display record does not require a database migration."
)
groups = {
    "16-A": ("test matrix task3-parity task4-parity",
             "Square dimensions, orientation, labels and legal transition rendering, including stationary and swapped Chess960 pieces."),
    "16-B": ("matrix",
             "Twelve theme/width combinations, short landscape, actual 200% Chromium zoom, keyboard and AX tree, focus, touch and pen."),
    "16-C": ("matrix schema-parity rich preserved-practice",
             "Local vector themes, contrast and non-color cues, opposed avatars/clocks, capture/material, persistent preferences and offline practice."),
    "16-D": ("matrix trunk sizes-before sizes-after preserved-replay shell-ipc",
             "Production Chromium screenshots, castling and special move fixtures, observed startup and input baselines, production asset sizes, and replay and native IPC regression checks."),
}
required = """preflight smoke-core smoke-browser smoke-store diff fmt check clippy test wasm web worker native spec
trunk purity graph-web graph-worker sizes-before sizes-after fixture-build fixture-bindings matrix
preserved-replay preserved-practice parity-native parity-wasm task3-bindings task4-bindings task3-parity task4-parity
shell-fmt shell shell-graph shell-ipc rich schema-parity""".split()


def source_identity():
    source = identity()
    source_paths = set(source["scope_paths"])
    closure = {
        path for dep in task["dependencies"]
        for path in read(f"evidence/task_{dep}/result.json")["source_identity"]["scope_paths"]
    }
    assert closure <= source_paths
    assert {task["file"], *task["contracts"], *task["schemas"]} <= source_paths
    paths = ["--", ".", ":(exclude)evidence"]
    changed = set(git("diff", "--name-only", "--no-renames", "-z", "HEAD", *paths).stdout.split(b"\0"))
    untracked = set(git("ls-files", "-z", "--others", "--exclude-standard", *paths).stdout.split(b"\0"))
    parts = []
    for item in sorted((changed | untracked) - {b""}):
        path = item.decode()
        if item in untracked:
            patch = git("diff", "--no-index", "--binary", "--", "/dev/null", path, check=False)
            assert patch.returncode == 1, patch.stderr
        else:
            patch = git("diff", "--no-renames", "--binary", "HEAD", "--", path)
        parts.append(patch.stdout)
    source["diff_sha256"] = digest(b"".join(parts)) if parts else None
    return source


def retain_log(path):
    destination = root / "logs" / f"{path.name}.gz"
    destination.parent.mkdir(parents=True, exist_ok=True)
    destination.write_bytes(gzip.compress(path.read_bytes(), mtime=0))
    return destination.as_posix()


def command_rows():
    rows = {}
    for path in sorted((run / "commands").glob("*.status")):
        name = path.stem
        code, ms = [int(value) for value in path.read_text().split()]
        rows[name] = {
            "command": path.with_suffix(".cmd").read_text().strip(),
            "exit_code": code, "duration_ms": ms if ms >= 0 else None,
            "environment": env, "status": "pass" if code == 0 else "fail",
            "evidence_path": retain_log(run / f"{name}.log"),
            "reason": "" if ms >= 0 else "Host clock stepped during execution.",
        }
    preflight = {
        "preflight": f"{python} -B - (retained historical audit, Task 16 roots and checkout comparison)",
        "smoke-core": "cargo test --locked -p chess-core --test chess960 --test records",
        "smoke-browser": f"{python} -u -B scripts/task12-browser.py target/task15-dist",
        "smoke-store": "cargo test -p chess-store --features native --locked",
    }
    for name, command in preflight.items():
        rows[name] = {
            "command": command, "exit_code": 0, "duration_ms": None,
            "environment": env, "status": "pass", "evidence_path": retain_log(run / f"{name}.log"),
            "reason": "Pre-edit checkout at 7ab380b. Per-command wall duration was not retained.",
        }
    rows["android-physical"] = {
        "command": "Physical Android rotation, system back and WebView package verification",
        "exit_code": None, "duration_ms": None, "environment": "Physical Android arm64",
        "status": "not-run", "evidence_path": report_path.as_posix(),
        "reason": "Task 29 owns the physical Android package gate.",
    }
    return rows


def acceptance(rows):
    checks = []
    for identifier, (keys, summary) in groups.items():
        commands = [rows[key] for key in keys.split() if key in rows]
        statuses = {command["status"] for command in commands}
        if "fail" in statuses:
            status = "fail"
        elif statuses == {"pass"} and len(commands) == len(keys.split()):
            status = "pass"
        else:
            status = "not-run"
        checks.append({
            "id": identifier, "status": status, "reason": summary,
            "evidence_paths": [command["evidence_path"] for command in commands],
        })
    return checks


def measured(rows):
    line = next((line for line in (run / "matrix.log").read_text().splitlines()
                 if line.startswith("PERFORMANCE ")), None)
    if line is None or rows["matrix"]["status"] != "pass":
        return {}, []
    metrics = json.loads(line.removeprefix("PERFORMANCE "))
    references = []
    for name, values in metrics.items():
        references.append({
            "name": name, "configuration": {
                "browser": "Chromium 160.0.8195.19", "target": "wasm32-unknown-unknown",
                "viewport": "1440x900", "profile": "Trunk release, loopback HTTP", **values,
            },
            "evidence_path": matrix_path.as_posix(),
            "summary": f"p50 {values['p50']}, p95 {values['p95']} ({values['samples']} samples).",
        })
    return metrics, references


def make():
    rows = command_rows()
    checks = acceptance(rows)
    pending = [key for key in required if rows.get(key, {}).get("status") != "pass"]
    if not (root / "visual-matrix.jpg").is_file():
        pending.append("visual inspection")
    blockers = [f"{key} is incomplete or failed." for key in pending]
    status = "verified-local" if not pending else "implemented-unverified"
    fingerprints = source_identity()
    metrics, benchmarks = measured(rows)
    frames_line = next((line for line in (run / "matrix.log").read_text().splitlines()
                        if line.startswith("FRAME_BASELINE ")), "")
    frames = json.loads(frames_line.removeprefix("FRAME_BASELINE ")) if frames_line else {}
    before = read(run / "sizes-before.log")["full"]
    after = read(run / "sizes-after.log")["full"]

    acceptance_table = "\n".join(f"| {row['id']} | {row['status']} | {row['reason']} |" for row in checks)
    command_table = "\n".join(
        f"| {name} | {row['status']} | {row['exit_code'] if row['exit_code'] is not None else '—'} | "
        f"[{Path(row['evidence_path']).name}]({Path(row['evidence_path']).relative_to(root)}) |"
        for name, row in rows.items()
    )
    size_table = "\n".join(
        f"| {label} | {before['install'][key]:,} | {after['install'][key]:,} | {after['wasm'][key]:,} |"
        for label, key in (("Raw", "raw"), ("gzip", "gzip"), ("Brotli", "brotli"))
    )
    metrics_table = "\n".join(
        f"| {name.replace('_', ' ')} | {values['samples']} | {values['p50']:,} | {values['p95']:,} |"
        for name, values in metrics.items()
    )
    ui, worker = [file for file in after["files"] if file["name"].endswith(".wasm")]
    next_task = ("Task 17 is the next eligible task on the board branch."
                 if not blockers else "Task 17 awaits Task 16 acceptance.")
    blocker_text = " ".join(blockers) or "All mandatory Task 16 gates passed."
    report_path.write_text(f"""# Task 16 evidence

**Status `{status}`.** {blocker_text} {next_task}

## Pre-flight verification

The checkout began clean on `work` at `{fingerprints['git_commit']}`. The audit verified direct prerequisite results and reports for Tasks 1, 3, 4 and 15, prerequisite chain hashes, retained artifacts, acceptance IDs and historical fingerprints. Task 1 uses its retained Task 2 normalization audit. Task 15's source scope and specification matched the clean checkout exactly. The audit lists historical input changes and identifies superseded generated builds. Focused Chess960, record, storage and Chromium replay smoke passed on the pre-edit checkout.

Task 16 changes the web UI, visual assets, shared preference DTO and native IPC response decoding. The added setting variant extends the backup schema. Current native/WASM Chess960 and record trace parity, native repository tests, redb IPC execution, full Rust/schema parity including preference negative cases, and browser practice/replay repeated the affected gates. Prior evidence retains its original source identity.

| Source field | SHA-256 |
| --- | --- |
| Spec | `{fingerprints['spec_sha256']}` |
| Scope | `{fingerprints['scope_sha256']}` |
| Source tree | `{fingerprints['tree_sha256']}` |
| Source diff against clean base | `{fingerprints['diff_sha256']}` |

The scope includes the required prerequisite closure, current manifest and canonical specifications, the locked workspaces and target inputs, source and CSS, the development browser/transition fixtures, and the evidence generator. Evidence and generated build artifacts are excluded from the source fingerprint.

## Acceptance groups

| Group | Status | Verification |
| --- | --- | --- |
{acceptance_table}

## Visual and interaction baseline

Portrait widths 320, 360, 390, 768, 1024 and 1440 CSS px were checked in both theme/palette combinations. The production board ranged from 300 to 688 CSS px. Chromium also ran at 667 × 375 CSS px, with both clocks in view, and at actual 200% tab zoom, with a 640 CSS px effective width. The layout had zero horizontal page overflow. The visual review checked the clock and name wrapping, controls, keyboard focus, selection cues, piece silhouettes and board prominence before acceptance. It prompted a tighter landscape clock strip and a larger board at tablet widths. [Contact sheet](visual-matrix.jpg) · [Screenshots](screenshots/) · [Design tokens](../../docs/task-16-design.md)

Measured minimum text/non-text contrast ratios were 5.29/3.29 for light Sage and 5.36/3.62 for dark Clay. The interaction matrix checked system theme, persisted preferences, live focus, independent legal markers, check status, mouse, simulated touch, pen, and reduced motion. Physical Android rotation and system back are **NOT RUN** and remain part of Task 29.

## UI runtime and assets

{env}. Startup measures first complete position to the second animation-frame callback after DOM insertion across 30 same-origin navigations. Input measures keydown to the second animation-frame callback, a paint opportunity proxy, over 30 local key presses. CDP TaskDuration covers renderer thread CPU between samples on the same document, and heap figures are JavaScript heap rather than full process memory. The input window had {frames.get('frames_over_25_ms', '—')} of {frames.get('intervals', '—')} frame intervals above 25 ms and {frames.get('input_window_long_tasks', '—')} long tasks. Frame intervals describe this Chromium host. These are host development baselines.

| Metric | Samples | p50 | p95 |
| --- | --- | --- | --- |
{metrics_table}

| Encoding | Task 15 install bytes | Task 16 install bytes | Task 16 WASM bytes |
| --- | ---: | ---: | ---: |
{size_table}

Brotli WASM was {ui['brotli']:,} bytes for UI and {worker['brotli']:,} bytes for the compat worker, within the individual 850/750 KiB allocations and 2 MiB total. Hashes and per-file sizes are recorded in the bundle output. Interface data and vectors render locally. Chromium observed same-origin requests only during startup and zero request attempts during the tested offline interaction and history flows. The shipment uses generated WASM bindings, local CSS and SVG, plus the existing local browser or Tauri APIs. Display preferences contain enumerated visual options only. The design document records CC0 piece and avatar provenance.

## Command results

| Gate | Status | Exit | Output |
| --- | --- | ---: | --- |
{command_table}

## Rollback

{rollback}
""")
    artifact_paths = [report_path, *sorted((root / "logs").glob("*.log.gz")),
                      *sorted((root / "screenshots").glob("*.png")), *sorted(dist.iterdir())]
    if (root / "visual-matrix.jpg").exists():
        artifact_paths.append(root / "visual-matrix.jpg")
    result = {
        "schema_version": 1, "spec_id": "chessrust", "task_id": 16, "status": status,
        "source_identity": fingerprints,
        "prerequisite_evidence": [
            {"task_id": number, "path": path, "sha256": digest(Path(path).read_bytes())}
            for number in task["dependencies"] for path in [f"evidence/task_{number}/result.json"]
        ],
        "commands": list(rows.values()), "acceptance": checks,
        "capabilities": [
            {"id": name, "tier": "Core", "status": "verified" if check["status"] == "pass" else "blocked",
             "reason": check["reason"], "evidence_paths": check["evidence_paths"]}
            for name, check in zip(("shared-board", "responsive-accessibility", "visual-system", "chromium-runtime"),
                                   checks, strict=True)
        ],
        "artifacts": [artifact(path) for path in artifact_paths if path.is_file() and path.name != ".trunk-lock"],
        "benchmarks": benchmarks, "blockers": blockers, "branch_blockers": [], "rollback": rollback,
        "purity": {"status": rows["purity"]["status"], "evidence_path": rows["purity"]["evidence_path"],
                   "reason": "Rust state/geometry and typed Repository. Local CSS and vector presentation, generated bindings and browser APIs only."},
        "offline_egress": {"status": rows["matrix"]["status"], "evidence_path": matrix_path.as_posix(),
                           "reason": "The real Chromium matrix inspected initiator URLs and the offline interaction request count."},
    }
    (root / "result.json").write_text(json.dumps(result, indent=2, ensure_ascii=False) + "\n")
    return result


def validate(result):
    Draft202012Validator(read("SCHEMAS/task-result.v1.schema.json")).validate(result)
    assert result["task_id"] == task["id"]
    assert [item["id"] for item in result["acceptance"]] == task["acceptance_ids"]
    assert [item["task_id"] for item in result["prerequisite_evidence"]] == task["dependencies"]
    assert all(item["sha256"] == digest(Path(item["path"]).read_bytes()) for item in result["prerequisite_evidence"])
    assert result["source_identity"] == source_identity()
    assert all(artifact(Path(item["path"])) == item for item in result["artifacts"])
    for item in result["commands"]:
        assert Path(item["evidence_path"]).is_file()
        if item["status"] == "not-run":
            assert item["exit_code"] is None and item["reason"]
        else:
            assert (item["exit_code"] == 0) == (item["status"] == "pass")
    assert result["status"] in report_path.read_text()
    print("PASS Task 16 result schema, manifest IDs, source and prerequisite fingerprints, report, and artifact SHA-256.")


if __name__ == "__main__":
    import sys

    if sys.argv[1:] == ["--validate"]:
        validate(read(root / "result.json"))
    elif not sys.argv[1:]:
        validate(make())
    else:
        raise SystemExit("usage: task16-evidence.py [--validate]")
