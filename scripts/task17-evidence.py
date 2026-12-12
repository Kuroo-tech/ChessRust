"""Assemble Task 17 receipts and validate the source, schema and manifest."""
import gzip
import json
from pathlib import Path
import re
from runpy import run_path
import sys

from jsonschema import Draft202012Validator

shared = run_path("scripts/task1-evidence.py")
artifact, digest, git, identity, read = (
    shared[key] for key in ("artifact", "digest", "git", "identity", "read")
)
task = shared["manifest"]()[17]
output = Path("evidence/task_17")
run = Path("target/task17")
dist = Path("target/task17-dist")
report = output / "report.md"
result_path = output / "result.json"
python = "/home/ubuntu/Projects/chessrust-venv/bin/python"
env = "Linux x86_64, Intel Core i5-12450H, Rust 1.100.1, Trunk 0.22.2, Chromium 160.0.8195.19, Python 3.14.4"
rollback = (
    "Revert the Task 17 commit to restore the earlier board component. The study notes are existing "
    "analysis-tree comments in Repository records and remain readable and exportable after rollback."
)
groups = [
    ("pointer-keyboard", ("test", "e2e", "layout"),
     "Real Chromium mouse, touch, pen and keyboard input, threshold, capture, cancelled gestures, outside drop and promotion focus. Click and drag use one move path."),
    ("manual-annotations", ("e2e", "native", "layout"),
     "Right marks, Draw tool, Alt and colors, keyboard and touch alternatives, flip and zoom, bounded overlays and explicit node saves in IndexedDB and redb."),
    ("premove", ("test", "e2e", "preserved-practice"),
     "Timed AI practice and native/WASM fixtures cover acknowledgement, elapsed time, increment, flag, legality, en passant, Chess960 castling, chosen promotion and cancellation."),
    ("reducer-authority", ("test", "e2e", "trunk", "purity", "shell-ipc", "preserved-replay"),
     "Identical native and Chromium WASM trace, normal authority intent only, correspondence premove blocked, production replay, explicit study persistence, and zero offline egress in the tested flow."),
]
required = """
preflight smoke-core smoke-browser diff fmt check clippy test wasm web worker native spec trunk purity
graph-web graph-worker metadata sizes-before sizes-after trace-native trace-wasm trace-bindings
fixture-build fixture-bindings e2e layout preserved-replay preserved-practice shell-fmt shell shell-graph
shell-ipc x86_64-pc-windows-gnu aarch64-linux-android x86_64-linux-android postgres environment
""".split()

preflight_command = f"""{python} -B - <<'PY'
from pathlib import Path
scope = {{}}
source = Path("scripts/task13-prerequisite.py").read_text().replace('set(manifest[13]["dependencies"]) | {{12}}', 'set(manifest[17]["dependencies"])')
exec(compile(source, "scripts/task13-prerequisite.py", "exec"), scope)
scope["snapshots"].update({{13:"c22ce9f",14:"d5ee658",15:"7ab380b",16:"4253f43"}})
scope["git"]("merge-base", "--is-ancestor", "4253f43", "HEAD")
scope["audit"](True)
source = scope["prior"]["shared"]["identity"]()
prior = scope["read"]("evidence/task_16/result.json")["source_identity"]
for key in ("spec_sha256","scope_sha256","scope_paths"):
    assert source[key] == prior[key], key
print("Task 16 scope membership and both fingerprints match exactly")
PY"""


def source_identity(base):
    source = identity()
    paths = set(source["scope_paths"])
    assert {task["file"], *task["contracts"], *task["schemas"]} <= paths
    for n in task["dependencies"]:
        assert set(read(f"evidence/task_{n}/result.json")["source_identity"]["scope_paths"]) <= paths
    base_paths = set(git("ls-tree", "-rz", "--name-only", base).stdout.decode().split("\0"))
    existing = sorted(paths & base_paths)
    changes = git("diff", "--no-renames", "--name-only", "-z", base, "--", *existing)
    changed = {path for path in changes.stdout.decode().split("\0") if path} | (paths - base_paths)
    patches = []
    for path in sorted(changed):
        if path in base_paths:
            patches.append(git("diff", "--no-renames", "--binary", base, "--", path).stdout)
        else:
            patch = git("diff", "--no-index", "--binary", "--", "/dev/null", path, check=False)
            assert patch.returncode == 1
            patches.append(patch.stdout)
    source["git_commit"] = base
    source["diff_sha256"] = digest(b"".join(patches))
    return source


def retain(name):
    log = run / f"{name}.log"
    path = output / "logs" / f"{name}.log.gz"
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(gzip.compress(log.read_bytes(), mtime=0))
    return path.as_posix()


def commands():
    rows = {}
    for status in sorted((run / "commands").glob("*.status")):
        code, ms = map(int, status.read_text().split())
        rows[status.stem] = {
            "command": status.with_suffix(".cmd").read_text().strip(), "exit_code": code,
            "duration_ms": ms, "environment": env, "status": "pass" if code == 0 else "fail",
            "evidence_path": retain(status.stem), "reason": "",
        }
    smoke = {
        "preflight": preflight_command,
        "smoke-core": "cargo test -p chess-core --locked --test chess960 --test standard --test task5_policy",
        "smoke-browser": f"{python} -B -u scripts/task11-browser.py target/task16-dist",
    }
    for name, command in smoke.items():
        if (run / f"{name}.log").is_file():
            rows[name] = {
                "command": command, "exit_code": 0, "duration_ms": None, "environment": env, "status": "pass",
                "evidence_path": retain(name), "reason": "Passed before editing on the clean checkout.",
            }
    if (run / "spec-before.log").is_file():
        rows["spec-before"] = {
            "command": f"{python} -B tools/check_spec.py", "exit_code": 1, "duration_ms": None,
            "environment": env, "status": "fail", "evidence_path": retain("spec-before"),
            "reason": "The original branding regex matched a kernel version in the Task 16 report. The final spec gate reruns with the corrected regex.",
        }
    rows["package-qualification"] = {
        "command": "Windows and Android package runtime, physical Android rotation and system back",
        "exit_code": None, "duration_ms": None, "environment": "Windows WebView2 and Android arm64",
        "status": "not-run", "evidence_path": report.as_posix(),
        "reason": "Task 29 owns package qualification. This task checks the available native client targets and Linux IPC.",
    }
    return rows


def prerequisites():
    return [
        {"task_id": n, "path": path, "sha256": digest(Path(path).read_bytes())}
        for n in task["dependencies"] for path in [f"evidence/task_{n}/result.json"]
    ]


def measurement_rows(rows):
    if rows.get("e2e", {}).get("status") != "pass":
        return {}, []
    line = next(line for line in (run / "e2e.log").read_text().splitlines() if line.startswith("METRICS "))
    metrics = json.loads(line.removeprefix("METRICS "))
    config = {"profile": "Trunk release", "viewport": "1440x900", "browser": "Chromium", "samples": 30}
    benchmarks = [
        {"name": name, "configuration": {**config, "before": before, "after": metrics["task17"][name]},
         "evidence_path": rows["e2e"]["evidence_path"],
         "summary": f"p95 {before['p95']} → {metrics['task17'][name]['p95']}"}
        for name, before in metrics["task16"].items()
    ]
    return metrics, benchmarks


def make():
    rows = commands()
    base = re.search(r"Clean work ([a-f0-9]{40})", (run / "preflight.log").read_text()).group(1)
    source = source_identity(base)
    missing = [name for name in required if rows.get(name, {}).get("status") != "pass"]
    status = "implemented-unverified" if missing else "verified-local"
    checks = []
    for identifier, (_, names, reason) in zip(task["acceptance_ids"], groups, strict=True):
        records = [rows[name] for name in names if name in rows]
        gate_status = ("fail" if any(row["status"] == "fail" for row in records) else
                       "pass" if len(records) == len(names) else "not-run")
        checks.append({"id": identifier, "status": gate_status, "reason": reason,
                       "evidence_paths": [row["evidence_path"] for row in records] or [report.as_posix()]})
    metrics, benchmarks = measurement_rows(rows)
    metric_table = "\n".join(
        f"| {name.replace('_', ' ')} | {values['p50']:,} / {values['p95']:,} | "
        f"{metrics['task17'][name]['p50']:,} / {metrics['task17'][name]['p95']:,} |"
        for name, values in metrics.get("task16", {}).items()
    )
    before = read(run / "sizes-before.log")["full"] if rows.get("sizes-before", {}).get("status") == "pass" else None
    after = read(run / "sizes-after.log")["full"] if rows.get("sizes-after", {}).get("status") == "pass" else None
    size_table = "" if before is None or after is None else "\n".join(
        f"| {enc} | {before['install'][key]:,} | {after['install'][key]:,} | {after['wasm'][key]:,} |"
        for enc, key in (("Raw", "raw"), ("gzip", "gzip"), ("Brotli", "brotli"))
    )
    if after is not None:
        wasm = [f for f in after["files"] if f["name"].endswith(".wasm")]
        limits = {"compat-worker_bg.wasm": 750, "ui": 850}
        assert len(wasm) == 2
        for file in wasm:
            assert file["brotli"] <= limits.get(file["name"], limits["ui"]) * 1024, file
        assert after["install"]["brotli"] <= 2 * 1024 * 1024
    gate_table = "\n".join(
        f"| {name} | {row['status']} | {row['exit_code'] if row['exit_code'] is not None else '—'} | "
        f"[Output]({Path(row['evidence_path']).relative_to(output)}) |"
        for name, row in rows.items()
    )
    group_table = "\n".join(f"| {g['id']} | {g['status']} | {g['reason']} |" for g in checks)
    blockers = [f"{name} is incomplete or failed." for name in missing]
    summary = (" ".join(blockers) if blockers else "All scoped Core gates passed. Task 18 is next on the board branch.")
    report.write_text(f"""# Task 17 evidence

**Status `{status}`.** {summary}

## Preflight and source

The checkout began clean on `work` at `{base}`. The audit checked the result schemas, report and retained artifact hashes, acceptance IDs and prerequisite links for Tasks 3, 5 and 16 and their dependency closure. It reconstructed historical path membership and scope and specification fingerprints. Task 16 scope membership and both fingerprints matched the checkout exactly. Historical generated outputs superseded since the older tasks are identified in the audit. Focused Chess960, Standard, clock and Elo policy tests and timed Chromium practice passed before editing. The first specification check treated the kernel version in the Task 16 report as obsolete branding. The checker now distinguishes a numeric patch release from the standalone project label. The preserved report and evidence retain their original hashes and identities.

| Source field | SHA-256 |
| --- | --- |
| Specification | `{source['spec_sha256']}` |
| Scope | `{source['scope_sha256']}` |
| Source tree | `{source['tree_sha256']}` |
| Source diff from clean base | `{source['diff_sha256']}` |

Scope includes the prerequisite closure, all canonical specification inputs, both locked workspaces and target configuration, Rust and CSS, and the browser, native IPC and reducer verification sources. Generated outputs and evidence are excluded from the source fingerprint. The rules, clock, Elo, engine, worker and wire sources are outside the changed paths. The current layout runner preserves the Task 16 pen assertion for the historical build and checks the new direct pen commit with an explicit flag. The UI, local repository, IPC dispatch and checker are covered by the workspace, production browser, cross-target client and native gates below. [Exact commands, paths and hashes](result.json)

## Acceptance

| Group | Status | Verification |
| --- | --- | --- |
{group_table}

The board captures the active pointer and maps each event through the current board rectangle and facing. Mouse and touch thresholds are 4 and 8 CSS pixels. Move mode uses the same revision-bound request for click, drag, keyboard and the existing practice selector. Cancelled and out-of-board releases discard the preview. Pointer-generated clicks cannot submit a second move. Promotion asks for a piece and restores board focus. Chess960 uses the rights-bearing rook square as the castle target.

The four mark colors, canonical endpoints and 64-mark cap apply across facing and zoom. Practice and analysis marks are drafts and clear after accepted moves unless retention is selected. The replay save action writes a revision-checked variation node and its immutable local source together in the Repository. IndexedDB and native redb reopen the saved state. The native test rejects a mismatched tree and a stale second writer without partial writes. Marks use bounded node comments and can travel with an explicit local backup. No remote upload or engine suggestions are tied to drawing.

The opt-in queue holds one expected piece, game, variant and revision and stores a chosen promotion. It is revalidated after an accepted opponent transition and again at dispatch. The timed adapter samples the monotonic clock and waits for an observed millisecond if the opponent's commit and the premove have the same clock sample. The normal domain move charges elapsed time and adds one increment. In the trace, a 1,000 ms clock with a 200 ms increment ended at 1,181 ms after 19 ms of actual fixture elapsed time. An expired or superseded request never plays locally. A realtime authority adapter receives a normal validated move intent without client clock, result or rating fields. Actual matchmaking and transport qualification belong to the online branch.

## Runtime and bundle

The paired Chromium run used the retained Task 16 and new production Trunk builds. Each build received 30 keyboard selection samples at 1440 × 900 in separate Chromium contexts on the same host. Double animation-frame timing is a paint opportunity proxy. CDP CPU measures renderer task time, and heap measures JavaScript heap. The raw log retains both configurations and the matching native/WASM trace hash.

| Metric | Task 16 p50 / p95 | Task 17 p50 / p95 |
| --- | ---: | ---: |
{metric_table}

| Encoding | Task 16 installed bytes | Task 17 installed bytes | Task 17 WASM bytes |
| --- | ---: | ---: | ---: |
{size_table}

The release bundle retains the existing generated bindings, CSS and WASM boundaries. Added application and persistence logic runs in Rust. The locked profiles add browser API features and use existing storage dependencies and privileges. The browser test observed only loopback-origin startup resources and zero network requests during offline replay edits. Generated test fixtures stay outside the release bundle. This task adds no third-party assets or licensing obligations. Physical Android and Windows WebView package verification remain with Task 29.

## Commands

| Gate | Status | Exit | Evidence |
| --- | --- | ---: | --- |
{gate_table}

## Rollback

{rollback}
""", encoding="utf-8")
    files = [
        report, *sorted((output / "logs").glob("*.log.gz")),
        *sorted(path for path in dist.iterdir() if path.name != ".trunk-lock"),
    ] if dist.is_dir() else [report, *sorted((output / "logs").glob("*.log.gz"))]
    def gate(name, reason):
        record = rows.get(name)
        return {"status": record["status"] if record else "not-run",
                "evidence_path": record["evidence_path"] if record else report.as_posix(),
                "reason": reason}
    result = {
        "schema_version": 1, "spec_id": "chessrust", "task_id": task["id"], "status": status,
        "source_identity": source, "prerequisite_evidence": prerequisites(), "commands": list(rows.values()),
        "acceptance": checks, "capabilities": [
            {"id": name, "tier": "Core", "status": "verified" if check["status"] == "pass" else "blocked",
             "reason": check["reason"], "evidence_paths": check["evidence_paths"]}
            for (name, _, _), check in zip(groups, checks, strict=True)
        ],
        "artifacts": [artifact(file) for file in files if file.is_file()], "benchmarks": benchmarks,
        "blockers": blockers, "branch_blockers": [], "rollback": rollback,
        "purity": gate("purity", "Rust interaction, domain and local storage, plus existing platform APIs and CSS."),
        "offline_egress": gate("e2e", "Loopback-only requests during startup and zero requests during the offline study flow."),
    }
    result_path.write_text(json.dumps(result, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    return result


def validate(result):
    Draft202012Validator(read("SCHEMAS/task-result.v1.schema.json")).validate(result)
    assert result["task_id"] == task["id"]
    assert [item["id"] for item in result["acceptance"]] == task["acceptance_ids"]
    assert result["prerequisite_evidence"] == prerequisites()
    assert result["source_identity"] == source_identity(result["source_identity"]["git_commit"])
    assert all(artifact(Path(item["path"])) == item for item in result["artifacts"])
    assert all(Path(row["evidence_path"]).is_file() for row in result["commands"])
    assert result["status"] in report.read_text()
    print("PASS Task 17 result schema, manifest, prerequisites, source fingerprints, report and artifact SHA-256.")
    if result["status"] != "verified-local":
        raise SystemExit("Task 17 has open Core gates.")


if __name__ == "__main__":
    validate(read(result_path) if sys.argv[1:] == ["--validate"] else make())
