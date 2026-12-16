"""Assemble and validate Task 10 evidence, without touching prior evidence."""
import gzip
import json
import os
from pathlib import Path
import runpy
import subprocess
import sys
import tempfile

from jsonschema import Draft202012Validator

SHARED = runpy.run_path("scripts/task1-evidence.py")
ROOT = Path("evidence/task_10")
RUN = Path("target/task10")
REPORT = ROOT / "report.md"
RESULT = ROOT / "result.json"
BASE = "54960312ddcc118ff2793912e68c0708fe9d3129935d440d4e7a174b4895d5bb"
TASK = SHARED["manifest"]()[10]
REQUIRED = set("""
environment diff fmt check clippy workspace-test wasm-client spec profiles compat-feature ui-feature
x86_64-pc-windows-gnu aarch64-linux-android x86_64-linux-android trunk artifacts-baseline artifacts
metadata graph-ui graph-worker graph-server purity tools-build wire wire-regression browser
browser-regression browser-baseline calibration-native calibration-compat shell-linux android-arm64-link
android-link android-engine windows-link windows-engine scalar-native scalar-wasm scalar-bindings
scalar-regression source-impact
""".split())
REPORT_BODY = """# Task 10 bot policy and calibration

**Status accepted with disabled capabilities.** Standard and Chess960 bot practice use policy v1. Every measured configuration remains practice-only. Polyglot and the Maia-style prior are disabled. Task 11, Stable Bot Universe identity, avatars and personality, is next eligible.

## Pre-flight verification

The checkout started clean on work at @git_commit@. The audit reconstructed the original source scope and specification fingerprints for Tasks 5–9 using the original file modes. It verified the acceptance IDs, dependency chain, reports and retained artifact hashes. Ignored historical builds for Tasks 1–5 had been superseded. The Task 9 scope fingerprint matched the pre-edit checkout. [Historical scope audit](@prerequisites@) · [Pre-edit smoke](@smoke@)

The additive worker messages affect Task 9's scheduler and protocol. The native policy reads Task 5's existing clock and draw state. Workspace tests exercised the reducer and ranking guards. The Task 6 native/WASM replay reproduced its original 63-line hash. The only Cargo.lock change is the server test's edge to the existing bot crate. Earlier evidence was preserved. [Impact inventory](@source-impact@) · [Prior scalar trace](@scalar-regression@) · [Workspace tests](@workspace-test@)

| Identity | SHA-256 |
| --- | --- |
| Source tree | @tree_sha256@ |
| Patch from base | @diff_sha256@ |
| Specification | @spec_sha256@ |
| Scope | @scope_sha256@ |

Scope includes the prerequisite closure, canonical specification, shared build inputs, code and verification tools. The release manifest records the generated artifact hashes. [Source paths and receipts](result.json) · [Artifact manifest](@artifacts@)

## Acceptance

| Group | Status | Verification |
| --- | --- | --- |
| 10-A | Pass | Tier thresholds, exact legal candidates, max drop, mate ordering, draw and resign rules, a one-node legal fallback, a timed native reducer and suppression of late worker decisions. [Workspace tests](@workspace-test@) · [Chromium](@browser@) |
| 10-B | Pass | Compatible licensed book data and a qualified licensed Maia-style prior were unavailable. Bookless scalar search ran in both variants. The asset manifest contains neither optional asset. [Fallback traces](@browser@) · [Asset manifest](@artifacts@) |
| 10-C | Pass | 160 paired games and per-configuration confidence intervals support practice-only for all 40 measured cells. [Native](@calibration-native@) · [Chromium compat](@calibration-compat@) |
| 10-D | Pass | The same typed Rust decision runs in the dedicated worker and from the native server test target. The AI practice UI uses no real-person identity or external requests. [Native server test](@workspace-test@) · [Offline browser](@browser@) |

## Policy and clocks

Policy v1 uses the canonical tier table for depth, total nodes, candidate width, temperature and max drop. It validates legal root candidates, excludes search bounds, applies max drop before sampling and breaks score ties by canonical UCI. Tactical and quiet styles adjust weights by up to 20%, with reduced bias in sparse positions and no bias in check. Winning mate lines prefer the shortest mate, centipawn lines outrank losing mate lines, and all-losing mate lines prefer the longest survival. Search uses the last complete iteration, with a verified legal partial fallback at depth zero.

The bot receives a monotonic clock and returns an earliest play time and exclusive cutoff. Native admission rechecks game ID, revision, live state and the clock before producing a reducer command. Chromium checks identity, move legality and time before the practice result is rendered. Under ten seconds, search caps depth at two, increases temperature by 0.5, and schedules 150–400 ms thinking time when the deadline permits it. Search time counts toward the schedule. No win/loss history changes the policy.

A legal saving draw claim takes precedence. The bot can accept an opponent offer with an exact non-positive assessment or forced loss. Resignation requires a seed tier target of 1000 or higher, 40 actual plies, an exact loss of at least 850 cp on three consecutive bot turns, and an opposing queen or rook. With an opponent clock of 15 seconds or less, the policy preserves a practical flag chance. The native streak follows committed turns of the same game and policy. The practice policy rejects ranked inputs. Existing ranked admission continues to require a qualified pinned anchor.

## Calibration and decision metrics

All unmeasured runtime, variant and time-control combinations remain practice-only. Each row has two fixed opening/seed pairs with colors reversed. The fixed-node cap was 8,000 with a simulated 1+0 clock. The fixed-time job window was 45 ms with a simulated 3+2 clock. Standard uses the orthodox initial position and Chess960 uses index 314. Each variant also has a material-imbalanced endgame fixture. Stockfish 17.1 used one thread and 8 MiB hash. The reference job caps were 1,600 or 8,000 nodes and 15 or 45 ms. The harness stops at 36 plies and records unfinished games separately. An expired job window leaves a match unresolved.

The 95% score intervals use 4,000 resamples of paired outcomes. In each resample, an unfinished game's possible score spans a loss to a win. The intervals describe this small diagnostic set. With two pairs per cell, nominal coverage is weak. The gate requires at least 100 resolved pairs per configuration, paired interval width at most 0.20, no adjacent inversion outside uncertainty, and the Task 24 common-scale pilot. The seed numbers are tier inputs. The report supplies zero numeric Elo anchors.

CPL compares the independent root analysis with a restricted search of the selected move, using only positions whose two reference scores are centipawns. Mate errors count missed or newly allowed reference mates. Opening diversity uses 30 seeds, and scramble timing uses the first ten. The time distribution is the scheduled delay inclusive of search. The browser trace separately measures actual delivery. No human move corpus was used.

@CALIBRATION@

## Runtime, asset rights and rollback

The calibration ran the locked release artifacts on the same logical CPU 3 of an Intel Core i5-12450H, with scalar HCE and one search thread. Chromium 160 ran the worker. Runtime regression tests ran on CPU 1. Windows GNU policy parity ran under Wine 10, Android x86_64 ran in an Android 15 emulator, and the Android arm64 binary linked against the NDK. Physical ARM64, installed Windows WebView2, installed PWA and distributable package testing remain later milestone checks. The Task 10 scope did not exercise an official match or production database. [Environment](@environment@) · [Android runtime](@android-engine@) · [Windows runtime](@windows-engine@)

@BUNDLE@

@RUNTIME@

The first Task 9 regression replay timed out in a cancellation sample while other gates were running. The isolated rerun used the unchanged harness and passed all 30 samples. [Initial diagnostic](@browser-regression-under-load@)

The production Trunk build ships two separate WASM modules within allocation. The source and runtime dependency audit found no external policy engine or worker database edge. Rust owns policy, validation and timing. Shipped JavaScript consists of existing generated loader and binding code. Stockfish is GPLv3 and used only as a local development reference. AI practice emitted no network requests when run offline on its resident worker. No storage schema, account mutation, permissions, assets, tracking or private data collection were added. Revert Task 10 and rebuild the UI and worker together to roll back. [Purity audit](@purity@) · [Baseline browser](@browser-baseline@) · [Current browser](@browser-regression@)
"""
GROUPS = [
    ("10-A", "Legal exact sampling and deadline, draw and resign behavior on the worker and native reducer.",
     "workspace-test wire browser"),
    ("10-B", "No compatible licensed data or qualified model. Search fallback works in both variants.",
     "artifacts browser"),
    ("10-C", "Paired reference games and metrics justify practice-only in all measured cells.",
     "calibration-native calibration-compat"),
    ("10-D", "Shared Rust decision in the dedicated worker and native server test target. No external practice traffic.",
     "browser workspace-test android-engine windows-engine"),
]


def identity():
    data = SHARED["identity"]()
    assert set(TASK["contracts"] + TASK["schemas"] + [TASK["file"]]) <= set(data["scope_paths"])
    for number in TASK["dependencies"]:
        paths = SHARED["read"](f"evidence/task_{number}/result.json")["source_identity"]["scope_paths"]
        assert set(paths) <= set(data["scope_paths"])
    with tempfile.TemporaryDirectory(dir=RUN) as temporary:
        isolated = dict(os.environ, GIT_INDEX_FILE=f"{temporary}/index")
        subprocess.run(["git", "read-tree", BASE], env=isolated, check=True)
        subprocess.run(["git", "add", "--", *data["scope_paths"]], env=isolated, check=True)
        patch = subprocess.check_output(["git", "diff", "--cached", "--binary", BASE], env=isolated)
    data.update(git_commit=BASE, diff_sha256=SHARED["digest"](patch))
    return data


def artifact(path):
    return SHARED["artifact"](SHARED["plain_file"](str(path)))


def retain(name):
    raw = (RUN / f"{name}.log").read_bytes()
    if name in REQUIRED:
        assert SHARED["digest"](raw) == (RUN / f"{name}.sha256").read_text().strip()
    path = ROOT / "logs" / f"{name}.log"
    lines = raw.splitlines()
    compressed = path.with_suffix(".log.gz")
    if len(raw) > 16_000 or raw.endswith(b"\n\n") or any(line.rstrip() != line for line in lines):
        path.unlink(missing_ok=True)
        path = compressed
        path.write_bytes(gzip.compress(raw, mtime=0))
    else:
        compressed.unlink(missing_ok=True)
        path.write_bytes(raw)
    return str(path)


def read_log(name):
    return SHARED["read"](RUN / f"{name}.log")


def calibration(runtime):
    rows = [json.loads(row) for row in (RUN / f"calibration-{runtime}.log").read_text().splitlines()]
    cells = [row for row in rows if row["type"] == "matches"]
    metrics = [row for row in rows if row["type"] == "metrics"]
    ordering = [row for row in rows if row["type"] == "monotonicity"]
    assert (len(cells), len(metrics), len(ordering)) == (20, 10, 4)
    assert all(len(row["games"]) == 4 and row["summary"]["qualification"] == "practice_only"
               for row in cells)
    return cells, metrics, ordering


def display(value):
    return "—" if value is None else f"{value:.2f}"


def calibration_tables(data):
    lines = ["| Runtime | Variant | Budget | Seed tier | W/D/L/U | Resolved score | Paired 95% interval |",
             "| --- | --- | --- | ---: | --- | ---: | --- |"]
    for cells, _, _ in data:
        for row in cells:
            s = row["summary"]
            counts = "/".join(str(s[k]) for k in ("wins", "draws", "losses", "unfinished"))
            low, high = map(display, s["paired_bootstrap_95"])
            lines.append(f"| {row['runtime']} | {row['variant']} | {row['regime']} | {row['target']} | "
                         f"{counts} | {display(s['observed_complete_score'])} | {low}–{high} |")
    lines += ["", "| Runtime | Variant | Budget | Adjacent tier inversions in observed scores |",
              "| --- | --- | --- | --- |"]
    for _, _, ordering in data:
        for row in ordering:
            inversions = ", ".join(f"{a} → {b}" for a, b in row["point_inversions"])
            lines.append(f"| {row['runtime']} | {row['variant']} | {row['regime']} | {inversions or 'None among resolved scores'} |")
    lines += ["", "| Runtime | Variant | Seed tier | Mean CPL (n) | Mate errors / 7 | First moves / 30 | Regular p50/p95 ms | Scramble p50/p95 ms |",
              "| --- | --- | ---: | --- | ---: | ---: | --- | --- |"]
    for _, metrics, _ in data:
        for row in metrics:
            regular = "/".join(map(str, row["regular_ms_p50_p95"]))
            scramble = "/".join(map(str, row["scramble_ms_p50_p95"]))
            lines.append(f"| {row['runtime']} | {row['variant']} | {row['target']} | {row['cpl_mean']:.1f} ({row['cpl_samples']}) | "
                         f"{sum(row['mate_errors'].values())} | {len(row['opening_first_moves'])} | {regular} | {scramble} |")
    return "\n".join(lines)


def runtime_table(baseline, bundle):
    lines = ["| Production bundle | Task 9 bytes | Task 10 bytes |", "| --- | ---: | ---: |"]
    for key in ("raw", "gzip", "brotli"):
        lines.append(f"| Total WASM {key} | {baseline['wasm'][key]:,} | {bundle['wasm'][key]:,} |")
    lines.append(f"| Full install Brotli | {baseline['install']['brotli']:,} | {bundle['install']['brotli']:,} |")
    return "\n".join(lines)


def timings(baseline, current):
    lines = ["| Chromium measurement | Task 9 | Task 10 |", "| --- | ---: | ---: |"]
    labels = {"cold_ui": "Cold UI", "cold_worker": "Cold worker",
              "warm_ui": "Warm UI", "warm_worker": "Warm worker"}
    for name, label in labels.items():
        values = [x["startup_summary_ms"][name]["p95"] for x in (baseline, current)]
        lines.append(f"| {label} p95 ms | {values[0]:.1f} | {values[1]:.1f} |")
    for name, label in (("ack", "Cancellation acknowledgment"), ("recreate", "Replacement worker ready")):
        values = [x["cancel_summary_ms"][name]["p95"] for x in (baseline, current)]
        lines.append(f"| {label} p95 ms | {values[0]:.1f} | {values[1]:.1f} |")
    for name, label in (("ready", "Worker memory at ready"), ("after_play", "Worker memory after Play")):
        values = [x["compat_worker_linear_bytes"][name] for x in (baseline, current)]
        lines.append(f"| {label}, bytes | {values[0]:,} | {values[1]:,} |")
    return "\n".join(lines)


def assemble():
    paths = {name: retain(name) for name in sorted(REQUIRED | {"prerequisites", "smoke", "browser-regression-under-load"})}
    commands = []
    for name in sorted(REQUIRED):
        record = SHARED["read"](RUN / "commands" / f"{name}.json")
        assert record["exit_code"] == 0 and record["status"] == "pass", record
        commands.append({**record, "evidence_path": paths[name]})
    for name, command in [
        ("prerequisites", "/home/ubuntu/Projects/chessrust-venv/bin/python -B target/task10/task10-prerequisite.py"),
        ("smoke", "cargo test --locked -p chess-core -p chess-bot -p chess-connect -p chess-store"),
    ]:
        commands.append(dict(command=command, exit_code=0, duration_ms=None, environment="Linux x86_64 pre-edit work",
                             status="pass", reason="Pre-edit receipt retained verbatim.", evidence_path=paths[name]))
    assert "63 lines identical | SHA-256 33b853c6f82937581289b170831e7483744963cd927e41ff2c731173d7f4da3f" in (
        RUN / "scalar-regression.log").read_text()
    for name in ("graph-ui", "graph-worker"):
        graph = (RUN / f"{name}.log").read_text()
        assert all(term not in graph for term in ("chess-server", "redb", "sqlx", "tauri"))
    assert "Offline practice" in (RUN / "browser.log").read_text()
    source = identity()
    bundle, baseline = (read_log(name)["full"] for name in ("artifacts", "artifacts-baseline"))
    assert bundle["budget"]["passed"]
    runtimes = ("native", "compat")
    data = tuple(map(calibration, runtimes))
    report = REPORT_BODY
    for key, value in paths.items():
        report = report.replace(f"@{key}@", str(Path(value).relative_to(ROOT)))
    report = report.replace("@CALIBRATION@", calibration_tables(data)).replace("@BUNDLE@", runtime_table(baseline, bundle) + "\n\n" + bundle['budget']['utilization'])
    report = report.replace("@RUNTIME@", timings(read_log("browser-baseline"), read_log("browser-regression")))
    for key in ("git_commit", "diff_sha256", "spec_sha256", "scope_sha256", "tree_sha256"):
        report = report.replace(f"@{key}@", source[key])
    REPORT.write_text(report)

    def capability(id_, tier, status, reason, names):
        return dict(id=id_, tier=tier, status=status, reason=reason, evidence_paths=[paths[n] for n in names.split()])

    result = {
        "schema_version": 1, "spec_id": "chessrust", "task_id": 10,
        "prerequisite_evidence": [
            dict(task_id=i, path=str(p), sha256=artifact(p)["sha256"])
            for i in TASK["dependencies"] for p in [Path(f"evidence/task_{i}/result.json")]
        ],
        "source_identity": source, "status": "accepted-with-disabled-capabilities", "commands": commands,
        "acceptance": [dict(id=i, status="pass", reason=reason, evidence_paths=[paths[n] for n in names.split()])
                       for i, reason, names in GROUPS],
        "capabilities": [
            capability("bot-policy-v1", "Core", "verified", "Same policy, legal decisions and deadline checking in both runtimes.", "browser workspace-test"),
            capability("polyglot-book", "Qualified", "disabled-with-reason", "No compatible licensed and qualified book. Bookless search tested in both variants.", "artifacts browser"),
            capability("maia-style-prior", "Optional", "disabled-with-reason", "No qualified licensed prior. Seeded legal candidate search is active.", "browser"),
            capability("paired-calibration-practice-fallback", "Core", "verified", "Every measured cell is practice-only. The native practice constructor rejects ranked games.", "calibration-native calibration-compat"),
        ],
        "artifacts": [artifact(p) for p in [REPORT, *paths.values()]],
        "benchmarks": [
            dict(name=f"Stockfish paired comparison and decision fixtures ({runtime})",
                 configuration=dict(runtime=runtime, games=80, cells=20, ply_cap=36, node_cap=8000,
                                    fixed_time_ms=45, paired_resamples=4000),
                 evidence_path=paths[f"calibration-{runtime}"],
                 summary=f"80 games, {sum(r['summary']['unfinished'] for r in cells)} unfinished. All 20 cells remain practice-only.")
            for runtime, (cells, _, _) in zip(runtimes, data, strict=True)
        ] + [
            dict(name="Production Trunk asset comparison", configuration=dict(browser="Chromium 160.0.8195.19"),
                 summary=f"WASM raw/gzip/Brotli bytes: {bundle['wasm']['raw']}/{bundle['wasm']['gzip']}/{bundle['wasm']['brotli']}.",
                 evidence_path=paths["artifacts"])
        ],
        "blockers": [], "branch_blockers": [],
        "rollback": "Revert Task 10 and rebuild both Trunk modules together.",
        "purity": dict(status="pass", evidence_path=paths["purity"],
                       reason="Rust owns policy and transport. Shipped files and independent profile graphs were audited."),
        "offline_egress": dict(status="pass", evidence_path=paths["browser"],
                               reason="Only same-origin static assets loaded. Offline practice emitted no requests."),
    }
    RESULT.write_text(json.dumps(result, indent=2) + "\n")
    validate()


def validate():
    result = SHARED["read"](RESULT)
    Draft202012Validator(SHARED["read"]("SCHEMAS/task-result.v1.schema.json")).validate(result)
    assert result["task_id"] == 10 and result["source_identity"] == identity()
    assert [row["id"] for row in result["acceptance"]] == TASK["acceptance_ids"]
    assert [link["task_id"] for link in result["prerequisite_evidence"]] == TASK["dependencies"]
    for link in result["prerequisite_evidence"]:
        assert link["path"] == f"evidence/task_{link['task_id']}/result.json"
        assert link["sha256"] == artifact(link["path"])["sha256"]
    paths = {row["path"] for row in result["artifacts"]}
    assert str(REPORT) in paths
    for row in result["artifacts"]:
        assert row == artifact(row["path"])
    for section in ("commands", "benchmarks"):
        assert all(row["evidence_path"] in paths for row in result[section])
    for section in ("acceptance", "capabilities"):
        assert all(set(row["evidence_paths"]) <= paths for row in result[section])
    print("Task 10 result schema, manifest IDs, prerequisite hashes, source fingerprints and evidence hashes passed.")


if __name__ == "__main__":
    {"assemble": assemble, "validate": validate}[sys.argv[1]]()
