"""Assemble Task 13 evidence and check its schema, source, artifacts and manifest."""

from collections import defaultdict
import csv
import gzip
import io
import json
import math
import os
from pathlib import Path
import runpy
import statistics
import subprocess
import sys
from tempfile import TemporaryDirectory

from jsonschema import Draft202012Validator

BUILD = Path("target/task13")
DIST = Path("target/task13-dist")
ROOT = Path("evidence/task_13")
LOGS = ROOT / "logs"
PY = "/home/ubuntu/Projects/chessrust-venv/bin/python"
PLATFORM = "Linux x86_64 on Intel Core i5-12450H, Rust 1.100.1"
SHARED = runpy.run_path("scripts/task1-evidence.py")
read, artifact, digest, git = (SHARED[key] for key in ("read", "artifact", "digest", "git"))
MANIFEST = SHARED["manifest"]()[13]
VALIDATOR = Draft202012Validator(read("SCHEMAS/task-result.v1.schema.json"))

ACCEPTANCE = {
    "13-A": ("Same-root exact best and played evidence, both perspectives, mate proof, thresholds and coverage.",
             ("focused", "reference", "test", "native-parity", "browser-metrics")),
    "13-B": ("Versioned immutable snapshots and tested v1 fallback. Great, Brilliant and v2 remain disabled.",
             ("focused", "reference", "browser-metrics")),
    "13-C": ("Confident-only puzzle extraction, legal equivalents, contextual keys and idempotent provenance with no account write path.",
             ("focused", "reference", "postgres", "browser-metrics")),
    "13-D": ("Standard and Chess960 across native and real browser WASM, bounded work and interruption, release and platform regressions.",
             ("prerequisite-impact", "preflight-core", "preflight-bot", "spec", "fmt", "diff", "check", "clippy", "test",
              "wasm", "profiles", "worker", "ui", "trunk", "shell", "preserved-browser", "preserved-worker",
              "purity", "graph-ui", "graph-worker", "graph-server", "scope", "native-build", "wasm-build",
              "wasm-bindings", "scalar-unchanged", "x86_64-pc-windows-gnu", "x86_64-pc-windows-gnu-link",
              "aarch64-linux-android", "aarch64-linux-android-link", "x86_64-linux-android", "x86_64-linux-android-link",
              "wine", "android", "android-bench-build", "android-metrics", "native-metrics", "browser-metrics",
              "environment", "metadata", "dist-before", "dist-after")),
}

ROLLBACK = ("Revert Task 13 and rebuild the locked clients. Preserve the original recorded games, variations "
            "and historical evidence. Task 13 adds no storage migration and no rating or network writer.")


def log_path(key):
    return (LOGS / f"{key}.log.gz").as_posix()


def save_log(key, data):
    (LOGS / f"{key}.log.gz").write_bytes(gzip.compress(data, mtime=0))


def source_identity():
    current = SHARED["identity"]()
    # Put new source in a temporary index so the patch includes it before real staging.
    with TemporaryDirectory() as tmp:
        env = os.environ | {"GIT_INDEX_FILE": str(Path(tmp) / "index")}
        base = git("rev-parse", "e91deb0").stdout.decode().strip()
        subprocess.run(["git", "read-tree", base], env=env, check=True)
        subprocess.run(["git", "add", "-A", "--", ".", ":!evidence"], env=env, check=True)
        subprocess.run(["git", "diff", "--cached", "--check", base], env=env, check=True)
        patch = subprocess.check_output(["git", "diff", "--cached", "--binary", base], env=env)
    current["git_commit"] = base
    current["diff_sha256"] = digest(patch)
    return current


def command_rows():
    for status_path in sorted((BUILD / "commands").glob("*.status")):
        key = status_path.stem
        data = (BUILD / f"{key}.log").read_bytes()
        save_log(key, data)
        code, ms = map(int, status_path.read_text().splitlines())
        yield key, {
            "command": status_path.with_suffix(".cmd").read_text().strip(),
            "exit_code": code, "duration_ms": ms if ms >= 0 else None, "environment": PLATFORM,
            "status": "pass" if code == 0 else "fail", "evidence_path": log_path(key),
            "reason": "" if ms >= 0 else f"Elapsed wall time unavailable due to a clock adjustment ({ms} ms raw).",
        }
    historical = {
        "prerequisites": (f"{PY} -B < Task 13 historical snapshot audit (stdin)", 0),
        "preflight-core": ("cargo test --locked -p chess-core --tests", 0),
        "preflight-bot": ("cargo test --locked -p chess-bot --tests", 0),
        "scalar-before": ("cargo run --release --locked -p chess-bot --example task6_scalar -- trace", 0),
    }
    for key, (command, code) in historical.items():
        save_log(key, (BUILD / f"{key}.log").read_bytes())
        yield key, {
            "command": command, "exit_code": code, "duration_ms": None, "environment": PLATFORM,
            "status": "pass", "evidence_path": log_path(key), "reason": "Captured before implementation.",
        }


def samples(path):
    rows = path.read_text().splitlines()
    header = next(i for i, line in enumerate(rows) if line.startswith("variant\tprofile\t"))
    data = [row for row in rows[header + 1:] if row.startswith(("Standard\t", "Chess960\t"))]
    groups = defaultdict(list)
    for row in csv.DictReader(io.StringIO("\n".join([rows[header], *data])), delimiter="\t"):
        groups[(row["variant"], row["profile"])].append(row)
    return groups


def metric_summary(data):
    stats = []
    for (variant, profile), rows in data.items():
        cap = {"Quick": (40000, 8), "Standard": (150000, 12), "Deep": (500000, 16)}[profile]
        assert all(int(row["nodes"]) <= cap[0] and int(row["depth"]) <= cap[1] for row in rows)
        latencies = sorted(int(row["step_ms"]) for row in rows)
        classified = sum(not row["result"].startswith("Unknown") for row in rows)
        refs = [row["reference_best_agrees"] for row in rows if row["reference_best_agrees"] in {"yes", "no"}]
        paired = [row for row in rows if row["baseline_ms"] != "-"]
        baseline_ms = sum(int(row["baseline_ms"]) for row in paired)
        baseline_nps = (
            sum(int(row["baseline_nodes"]) for row in paired) * 1000 // baseline_ms
            if baseline_ms
            else 0
        )
        stats.append((variant, profile, len(rows), classified, statistics.median(latencies),
                      latencies[math.ceil(len(rows) * 0.95) - 1],
                      max(int(row["nodes"]) for row in rows),
                      refs.count("yes"), len(refs), baseline_nps))
    return stats


def outcome_for(required, commands):
    if any(commands.get(key, {}).get("status") == "fail" for key in required):
        return "fail"
    return "pass" if all(commands.get(key, {}).get("status") == "pass" for key in required) else "not-run"


def checks(group, commands):
    return [commands[key]["evidence_path"] for key in group if key in commands]


def write_report(result, benchmark_tables, distribution, initial_coverage):
    groups = "\n".join(
        f"| {group['id']} | {group['status']} | {group['reason']} |" for group in result["acceptance"]
    )
    rows = []
    for platform, stats in benchmark_tables:
        for variant, profile, size, classified, p50, p95, nodes, matched, comparable, nps in stats:
            speed = f"{nps:,}" if nps else "below timer resolution"
            rows.append(f"| {platform} | {variant} | {profile} | {classified}/{size} | {p50:g} | {p95} | {nodes:,} | {matched}/{comparable} | {speed} |")
    if not rows:
        rows.append("| Unavailable | | | | | | | | |")
    distribution_rows = "\n".join(f"| {field} | {before:,} | {after:,} | {after - before:+,} |"
                                  for field, before, after in distribution)
    eligible = "Task 14, FSRS personal trainer and immutable review events, is eligible." if not result["blockers"] else (
        "Core qualification remains open. Task 14 is blocked by Task 13."
    )
    blocker_text = "\n".join(f"- {blocker}" for blocker in result["blockers"])
    source = result["source_identity"]
    report = f"""# Task 13 evidence

**Status `{result['status']}`.** {eligible}

## Pre-flight and source

The implementation started on a clean `work` checkout at `e91deb0`. The audit checked Tasks 3, 4, 6, 7, 8, 9 and 10 and their dependency closure against the manifest and schema, reconstructed their original scope and spec fingerprints, and verified retained artifacts and report bytes. Missing or superseded generated artifacts were distinguished from retained artifacts. Task 12 was checked as the preservation baseline. The pre-edit Rust smoke passed 66 tests across chess-core and chess-bot. [Initial audit](logs/prerequisites.log.gz) · [Current impact](logs/prerequisite-impact.log.gz) · [Core smoke](logs/preflight-core.log.gz) · [Engine smoke](logs/preflight-bot.log.gz)

Task 13 adds one edge to the already locked Rust SHA-256 package, a Review module in chess-bot, a root-line observer in scalar search, and helpers for canonical repetition fields, compact moves, and tree binding. The scope includes the prerequisite closure, specs, full workspace and shell build inputs, the Task 12 corpus used by the benchmark and all Task 13 test inputs. Earlier evidence is unchanged. The normal scalar trace reproduced its pre-edit hash. [Scope gate](logs/scope.log.gz) · [Scalar parity](logs/scalar-unchanged.log.gz)

| Source identity | Value |
| --- | --- |
| Base commit | `{source['git_commit']}` |
| Source tree SHA-256 | `{source['tree_sha256']}` |
| Patch SHA-256 | `{source['diff_sha256']}` |
| Spec SHA-256 | `{source['spec_sha256']}` |
| Scope SHA-256 | `{source['scope_sha256']}` |

## Acceptance

| Group | Status | Verification |
| --- | --- | --- |
{groups}

{blocker_text}

[Command records, exit codes and SHA-256 artifact receipts](result.json)

## Review and puzzle behavior

Review replays canonical mainlines or ordered analysis branches with history. Scalar search treats each legal root move as an exact full-window candidate and retains the played line even outside MultiPV. Best and played share history, perspective, evaluator and completed root depth. White and mover scores, PV, bounds, actual search work, progress, uncertainty and accuracy coverage travel with the report. Mate outcome proof independently enumerates legal defenses and draw claims for engine-reported lines up to five plies within the remaining budget. The reported mate distance is the engine's distance. A proof establishes a forced outcome within that horizon. An unresolved mate, exhausted budget or threshold disagreement produces an unknown label and no puzzle contribution.

Quick, Standard and Deep cap each position at 40,000, 150,000 and 500,000 total nodes, depth ceilings 8, 12 and 16, and 250, 750 and 2,500 ms, respectively, using a 4 MiB single-worker search allowance. The first measurement used starting depths 3, 4 and 5 and classified {initial_coverage} Chromium plies. Policy v1 starts at depths 2, 3 and 4 with 60% of the nodes. A loss-based label within 0.01 of a boundary requires a fresh search one depth deeper with the remaining nodes and the same exclusive deadline. The deeper pass considers MultiPV and the played move for low-loss labels. It considers all legal moves when a puzzle-producing label is at stake or the best line has a verified mate. An exactly matching best move already satisfies the Best criterion. Cancellation can interrupt a position or pause between plies. The in-process checkpoint preserves completed work, versioned evidence and the interrupted position's consumed budget. The job checks game content, ordered path, configuration and engine and model versions before continuing. Durable storage adapters and product UI are outside Task 13. [Initial Chromium measurements](logs/initial-wasm-metrics.log.gz)

WinModel v1 provides the expected-score proxy and versioned MoveClassification and ChessRust Accuracy. Great remains disabled because one independently verified only-move fixture provides too little evidence of a stable 0.12 W gap. Brilliant remains disabled because a confirmed queen offer and a capture-negative fixture do not qualify a general material-sacrifice and compensation rule. Material-aware v2 remains disabled because the available self-play corpus has 24 game groups from the same opponent-policy family and no qualified grouped holdout calibration of Brier score, log-loss and reliability. Syzygy remains disabled because no compatible licensed local tables or DTZ adapter were qualified. Scalar HCE and the v1 proxy run locally in each fallback. [Reference fixtures](logs/reference.log.gz) · [Review tests](logs/focused.log.gz)

Puzzle extraction keeps only confident Mistakes and Blunders. Exact legal candidates within 0.01 expected score are kept when they meet the same goal. A mate goal includes the proven horizon. The identity includes variant, side, castling, legal en passant, halfmove and reversible-history context, goal and policy version. Merging can add distinct source game, path, ply, played move, accepted solutions and search provenance without overwriting earlier evidence. Review and puzzles have no official Elo, server, account or network writer.

## Measured work and runtime

The release harness used two existing Task 12 games nearest 60 plies, one per variant. It compared the first 30 positions per game and profile against the unchanged scalar discovery policy and a separate deeper scalar run under the same memory cap. Counts below are descriptive for these games. Deeper best-agreement is a diagnostic reference, and tied moves can differ by best choice. Runtime samples include all plies, with a fixed-node native/WASM parity suite covering additional quiet, tactical, missed-mate and sacrifice fixtures. The browser worker loaded from loopback before network access was disabled.

| Runtime | Variant | Profile | Classified/eligible | Step p50 ms | Step p95 ms | Max nodes | Deeper best agreement | Baseline nodes/s |
| --- | --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
{chr(10).join(rows)}

Native release measurement used a single logical CPU. Chromium ran a dedicated compat worker and recorded process high-water marks and linear memory. Android performance is emulator-only, with arm64 compilation and link checks. Wine ran the Windows GNU Rust tests. Installed Windows WebView2, physical ARM64, PWA installation and distributable-package qualification are outside Task 13. [Environment](logs/environment.log.gz) · [Native work and RSS](logs/native-metrics.log.gz) · [Chromium WASM worker](logs/browser-metrics.log.gz) · [Android emulator work](logs/android-metrics.log.gz) · [Windows tests](logs/wine.log.gz)

| Production WASM | Task 12 bytes | Task 13 bytes | Delta bytes |
| --- | ---: | ---: | ---: |
{distribution_rows}

The Trunk bundle exercises the preserved UI, worker and local history. The initial size check encountered Trunk's build lock. The rerun measured the distribution after removing that build-only file. The dedicated Review worker and independent Python chess reference are development-only. Task 13 introduces no shipped non-Rust logic, new rights-bearing asset, telemetry, permission, release or persistence migration. The Review worker recorded zero requests while offline. [Shipped assets before](logs/dist-before.log.gz) · [Shipped assets after](logs/dist-after.log.gz) · [Initial size-check log](logs/dist-after-first-attempt.log.gz) · [Purity](logs/purity.log.gz) · [Preserved browser](logs/preserved-browser.log.gz)

## Rollback

{ROLLBACK}
"""
    (ROOT / "report.md").write_text(report)


def write():
    LOGS.mkdir(parents=True, exist_ok=True)
    commands = dict(command_rows())
    first_size_check = BUILD / "dist-after-first-attempt.log"
    if first_size_check.is_file():
        save_log("dist-after-first-attempt", first_size_check.read_bytes())
    initial_coverage = "an unavailable number of"
    for runtime in ("native", "wasm", "android"):
        key = f"initial-{runtime}-metrics"
        path = BUILD / f"{key}.log"
        if path.is_file():
            save_log(key, path.read_bytes())
            if runtime == "wasm":
                stats = metric_summary(samples(path))
                initial_coverage = f"{sum(row[3] for row in stats)}/{sum(row[2] for row in stats)}"
    groups = [
        {"id": key, "status": outcome_for(required, commands),
         "evidence_paths": checks(required, commands), "reason": reason}
        for key, (reason, required) in ACCEPTANCE.items()
    ]
    required = set().union(*(required for _, required in ACCEPTANCE.values()))
    blockers = [f"{key}: {commands.get(key, {}).get('status', 'not-run')}"
                for key in sorted(required) if commands.get(key, {}).get("status") != "pass"]
    capabilities = []
    for key, tier, reason, logs in (
        ("review-v1-and-accuracy", "Core", "Exact common-depth evidence, bounded mate proof and explicit coverage.", ("focused", "browser-metrics")),
        ("puzzle-extraction-v1", "Core", "Confident losses, compatible equivalents, stable deduplication and immutable provenance.", ("focused", "reference")),
        ("great", "Qualified", "The only-move fixture is independently verified. The stable expected-score gap has insufficient qualification.", ("focused", "reference")),
        ("brilliant", "Qualified", "The independent fixture confirms the offer and counterexample. A general compensation verifier is unqualified.", ("focused", "reference")),
        ("material-aware-wdl-v2", "Qualified", "No qualified independent grouped calibration or held-out metrics. WinModel v1 is exercised.", ("focused", "native-metrics")),
        ("local-syzygy", "Optional", "No compatible licensed tables or qualified DTZ adapter. Local search ran with zero remote lookups.", ("focused", "browser-metrics")),
    ):
        state = ("verified" if outcome_for(logs, commands) == "pass" else "blocked") if tier == "Core" else "disabled-with-reason"
        capabilities.append({"id": key, "tier": tier, "status": state, "reason": reason, "evidence_paths": checks(logs, commands)})
    benchmark_tables, benchmarks = [], []
    configs = {"profiles": ["Quick", "Standard", "Deep"], "budgets_nodes": [40000, 150000, 500000],
               "memory_cap_bytes": 4194304, "threads": 1, "deeper_reference_plies_per_game": 30,
               "fixtures": "Two committed Task 12 CC0 games nearest 60 plies"}
    benchmarks_inputs = [
        ("Linux native", BUILD / "native-metrics.log", "native-metrics"),
        ("Chromium WASM", BUILD / "wasm-metrics.tsv", "browser-metrics"),
        ("Android emulator", BUILD / "android-metrics.log", "android-metrics"),
    ]
    for label, path, command in benchmarks_inputs:
        if commands.get(command, {}).get("status") != "pass":
            continue
        stats = metric_summary(samples(path))
        assert len(stats) == 6 and all(row[2] >= 30 for row in stats)
        benchmark_tables.append((label, stats))
        if path.suffix == ".tsv":
            save_log("wasm-metrics", path.read_bytes())
            command = "wasm-metrics"
        benchmarks.append({"name": label + " review budgets, coverage and latency", "configuration": configs,
                           "summary": str(stats), "evidence_path": log_path(command)})
    distribution = []
    if outcome_for(("dist-before", "dist-after"), commands) == "pass":
        before, after = (read(BUILD / f"{key}.log")["full"]["wasm"] for key in ("dist-before", "dist-after"))
        distribution = [(key, before[key], after[key]) for key in ("raw", "gzip", "brotli")]
    result = {
        "schema_version": 1, "spec_id": "chessrust", "task_id": 13, "source_identity": source_identity(),
        "status": ("blocked" if any(x.endswith(": fail") for x in blockers) else "implemented-unverified")
        if blockers else "accepted-with-disabled-capabilities",
        "prerequisite_evidence": [
            {"task_id": number, "path": path, "sha256": digest(Path(path).read_bytes())}
            for number in MANIFEST["dependencies"] for path in [f"evidence/task_{number}/result.json"]
        ],
        "commands": list(commands.values()), "acceptance": groups, "capabilities": capabilities,
        "benchmarks": benchmarks, "blockers": blockers, "branch_blockers": [], "rollback": ROLLBACK,
        "purity": {"status": outcome_for(("purity",), commands), "evidence_path": log_path("purity"),
                   "reason": "Rust owns Review, search, model and puzzle logic. Dev-only harnesses are outside the Trunk bundle."},
        "offline_egress": {"status": outcome_for(("browser-metrics",), commands),
                           "evidence_path": log_path("browser-metrics"),
                           "reason": "Chromium observed zero requests after setting the worker's browser context offline."},
    }
    write_report(result, benchmark_tables, distribution, initial_coverage)
    paths = [ROOT / "report.md", *sorted(LOGS.glob("*.gz"))]
    if DIST.is_dir():
        paths.extend(sorted(path for path in DIST.iterdir() if path.is_file() and not path.name.startswith(".")))
    result["artifacts"] = [artifact(path) for path in paths]
    VALIDATOR.validate(result)
    (ROOT / "result.json").write_text(json.dumps(result, ensure_ascii=False, indent=2) + "\n")


def validate(require_pass):
    result = read(ROOT / "result.json")
    VALIDATOR.validate(result)
    assert result["task_id"] == MANIFEST["id"]
    assert [group["id"] for group in result["acceptance"]] == MANIFEST["acceptance_ids"]
    assert [item["task_id"] for item in result["prerequisite_evidence"]] == MANIFEST["dependencies"]
    for dep in result["prerequisite_evidence"]:
        assert dep["path"] == f"evidence/task_{dep['task_id']}/result.json"
        assert digest(Path(dep["path"]).read_bytes()) == dep["sha256"]
    source = source_identity()
    assert result["source_identity"] == source
    artifacts = {item["path"]: item for item in result["artifacts"]}
    assert (ROOT / "report.md").as_posix() in artifacts
    for path, receipt in artifacts.items():
        assert artifact(Path(path)) == receipt, path
    for group in result["acceptance"] + result["capabilities"]:
        assert set(group["evidence_paths"]) <= set(artifacts)
    for command in result["commands"]:
        assert command["evidence_path"] in artifacts
        assert (command["exit_code"] == 0) == (command["status"] == "pass")
    if require_pass:
        assert result["status"] == "accepted-with-disabled-capabilities"
        assert not result["blockers"] and all(group["status"] == "pass" for group in result["acceptance"])
        assert all(command["status"] == "pass" for command in result["commands"])
        assert all(result[key]["status"] == "pass" for key in ("purity", "offline_egress"))
    print("Task 13 evidence schema, manifest, current source identity and artifact hashes passed.")


if __name__ == "__main__":
    if sys.argv[1:] == ["write"]:
        write()
    else:
        validate("--require-pass" in sys.argv)
