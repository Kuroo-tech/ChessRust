"""Record and assemble Task 8 evidence from the measured local runs."""
import json
import ast
from collections import Counter, defaultdict
import csv
import math
import os
import re
import runpy
from statistics import median
import tempfile
from pathlib import Path
import platform
import shlex
import subprocess
import sys
import time

ROOT = Path("evidence/task_8")
LOGS = ROOT / "logs"
RECORDS = Path("target/task8-data/commands")
ENVIRONMENT = f"{platform.platform()} | {platform.freedesktop_os_release()['PRETTY_NAME']} | Intel Core i5-12450H"


def record(name, command):
    RECORDS.mkdir(parents=True, exist_ok=True)
    LOGS.mkdir(parents=True, exist_ok=True)
    output = LOGS / f"{name}.log"
    start = time.monotonic()
    with output.open("wb") as stream:
        try:
            code = subprocess.run(command, stdout=stream, stderr=subprocess.STDOUT).returncode
        except FileNotFoundError as error:
            stream.write(str(error).encode())
            code = 127
    data = {
        "command": shlex.join(command),
        "exit_code": code,
        "duration_ms": round((time.monotonic() - start) * 1000),
        "environment": ENVIRONMENT,
        "status": "pass" if code == 0 else "fail",
        "evidence_path": str(output),
        "reason": "" if code == 0 else "See captured output.",
    }
    (RECORDS / f"{name}.json").write_text(json.dumps(data, indent=2) + "\n")
    print(f"{name}: {code}", flush=True)
    if code:
        print(output.read_text(errors="replace")[-4500:])
    return code


SHARED = runpy.run_path("scripts/task1-evidence.py")
PYTHON = "/home/ubuntu/Projects/chessrust-venv/bin/python"
REQUIRED = {
    "diff", "fmt", "check", "clippy", "workspace-test", "wasm-check", "spec-final",
    "profiles", "shell-linux", "x86_64-pc-windows-gnu", "aarch64-linux-android",
    "x86_64-linux-android", "trunk", "native-build", "wasm-build", "bindings",
    "graphs", "metadata", "bundle-before", "bundle", "probe-sizes", "native-before", "native",
    "browser-before", "browser", "production-browser-before", "production-browser",
    "android-runtime", "tuning-final", "android-build-final",
}


def log(name):
    path = LOGS / f"{name}.log"
    return (path if path.exists() else path.with_suffix(".log.gz")).as_posix()


def read_log(name):
    return Path(log(name)).read_text()


def capture_metrics():
    runtimes = {}
    for name in ("native-before", "native", "browser-before", "browser", "android-runtime"):
        raw = read_log(name)
        header = next(line for line in raw.splitlines() if line.startswith("fixture,mode,sample"))
        data = [line for line in raw.splitlines() if line.startswith(("standard,", "chess960-333,", "kiwipete,"))]
        cells = defaultdict(list)
        for row in csv.DictReader([header, *data]):
            cells[(row["fixture"], row["mode"])].append(row)
        assert len(cells) == 6
        groups = {}
        for (fixture, regime), rows in sorted(cells.items()):
            assert [int(row["sample"]) for row in rows] == list(range(31))
            warm = rows[1:]
            elapsed = sorted(float(row["elapsed_ms"]) for row in warm)
            groups[f"{fixture}/{regime}"] = {
                "first_search_ms": float(rows[0]["elapsed_ms"]),
                "p50_ms": median(elapsed),
                "p95_ms": elapsed[math.ceil(len(elapsed) * 0.95) - 1],
                "median_nodes_per_second": median(int(row["nps"]) for row in warm),
                "completed_depths": sorted({int(row["depth"]) for row in warm}),
                "nodes_min": min(int(row["nodes"]) for row in warm),
                "nodes_max": max(int(row["nodes"]) for row in warm),
                "tt_hits_min": min(int(row["tt_hits"]) for row in warm),
                "tt_hits_max": max(int(row["tt_hits"]) for row in warm),
                "tt_bytes": int(rows[0]["tt_bytes"]),
                "search_reserved_bytes": int(rows[0]["memory_bytes"]),
            }
        runtimes[name] = {"fixtures": groups}
        if name.startswith("browser"):
            runtimes[name].update(
                wasm_linear_bytes=int(re.search(r"linear bytes after benchmark: (\d+)", raw)[1]),
                process_high_water_kib=ast.literal_eval(re.search(r"by type: (.*)", raw)[1]),
            )
        else:
            runtimes[name]["max_rss_kib"] = int(re.search(r"(?:Maximum resident set size \(kbytes\)|Max RSS \(KiB\)): (\d+)", raw)[1])
    android = read_log("android-runtime")
    launches = sorted(float(value) * 1000 for value in re.findall(r"^real ([0-9.]+)", android, re.M))
    assert len(launches) == 30
    runtimes["android-runtime"]["process_launch_ms"] = {
        "p50": median(launches), "p95": launches[28],
    }
    browser = read_log("browser")
    trace = re.search(r"63 lines identical \| SHA-256 (\w+)", browser)[1]
    for comparison in (read_log("browser-before"), android,
                       Path("evidence/task_7/logs/scalar-browser.log").read_text()):
        assert trace in comparison
    production_before = json.loads(read_log("bundle-before"))["full"]
    production = json.loads(read_log("bundle"))["full"]
    assert production_before == production
    reference = [json.loads(line) for line in (LOGS / "reference.jsonl").read_text().splitlines()]
    tactics = [row for row in reference if "correct" in row]
    assert len(tactics) == 8 and all(row["correct"] for row in tactics)
    games = [row for row in reference if "result" in row]
    assert len(games) == 24
    matches = {}
    outcome_value = {"W": 1, "D": 0.5, "L": 0, "U": 0}
    for mode in ("fixed-node", "fixed-time"):
        pairs = defaultdict(list)
        variants = defaultdict(Counter)
        for game in (row for row in games if row["regime"] == mode):
            variant = game["variant"]
            pairs[(variant, game["pair"])].append(game)
            variants[variant][game["result"]] += 1
        assert len(pairs) == 6
        bounds = []
        for pair in pairs.values():
            assert {row["ours"] for row in pair} == {"white", "black"}
            assert pair[0]["start"] == pair[1]["start"]
            lower = sum(outcome_value[row["result"]] for row in pair) / 2
            upper = lower + sum(row["result"] == "U" for row in pair) / 2
            bounds.append((lower, upper))
        radius = math.sqrt(math.log(2 / 0.05) / (2 * len(bounds)))
        matches[mode] = {
            "colors_reversed_opening_pairs": len(bounds),
            "by_variant_WDLU": variants,
            "all_games_WDLU": sum(variants.values(), Counter()),
            "conservative_paired_95_score_interval": [
                max(0, sum(lo for lo, _ in bounds) / len(bounds) - radius),
                min(1, sum(hi for _, hi in bounds) / len(bounds) + radius),
            ],
        }
    tuning = json.loads(read_log("tuning-final"))
    assert not tuning["passed"]
    startup = {name: json.loads(read_log(name))["summary_ms"]
               for name in ("production-browser-before", "production-browser")}
    document = {
        "evaluated_version": "scalar-hce-1",
        "parity_trace_sha256": trace,
        "configuration": {"threads": 1, "depth_cap": 9, "desktop_affinity": 0,
                          "fixed_nodes": 12000, "fixed_time_ms": 35, "timed_node_safety_cap": 500000,
                          "cold_samples": 1, "warm_samples": 30},
        "runtime": runtimes,
        "production_bundle": production,
        "production_browser_startup": startup,
        "tuning": tuning,
        "reference": {"tactics_correct": len(tactics), "matches": matches},
    }
    (ROOT / "metrics.json").write_text(json.dumps(document, indent=2) + "\n")
    return document


def source_identity(parent):
    identity = SHARED["identity"]()
    with tempfile.TemporaryDirectory(dir=RECORDS.parent) as temp:
        env = dict(os.environ, GIT_INDEX_FILE=f"{temp}/index")
        def isolated_git(*args):
            return subprocess.check_output(["git", *args], env=env)
        isolated_git("read-tree", parent)
        isolated_git("add", "--", *identity["scope_paths"])
        diff = isolated_git("diff", "--cached", "--binary", parent)
    identity["git_commit"] = parent
    identity["diff_sha256"] = SHARED["digest"](diff)
    return identity


def attach(path):
    return SHARED["artifact"](SHARED["plain_file"](str(path)))


def entry(command, name, exit_code, reason):
    return {
        "command": command, "environment": ENVIRONMENT, "duration_ms": None,
        "exit_code": exit_code, "status": "not-run" if exit_code is None else "pass" if exit_code == 0 else "fail",
        "reason": reason, "evidence_path": log(name),
    }


def assemble():
    metrics = capture_metrics()
    receipts = {path.stem: json.loads(path.read_text()) for path in RECORDS.glob("*.json")}
    assert REQUIRED <= receipts.keys()
    assert all(receipts[name]["status"] == "pass" for name in REQUIRED)
    commands = [
        entry(f"{PYTHON} -B scripts/task8-prerequisite.py", "prerequisite", 0, "Preflight prerequisite audit."),
        entry(f"{PYTHON} tools/check_spec.py", "spec", 0, "Preflight structural verification."),
        entry("cargo test -p chess-bot -p chess-core --locked", "preflight-smoke", 0, "Before editing Rust."),
        entry("trunk build --release --locked --dist target/task8-before", "trunk-before", 0, "Pre-change production artifact."),
        entry("cargo build --release --locked -p chess-bot --example task6_scalar", "native-before-build", 0, "Pre-change native probe."),
        entry("cargo build --release --locked -p chess-bot --example task6_scalar --target wasm32-unknown-unknown --features web-worker", "wasm-before-build", 0, "Pre-change worker probe, followed by wasm-bindgen --target web."),
        entry("node scripts/task1-bundles.mjs target/task8-before", "bundle-lock-first-attempt", 1, "Trunk build lock moved out of the output directory before the successful rerun."),
        {
            **entry(f"taskset -c 1 {PYTHON} -B -u scripts/task8-reference.py reference target/release/examples/task8_eval target/task8-data/stockfish/usr/games/stockfish",
                    "reference", 0, "Independent tactical and paired reference checks."),
            "evidence_path": (LOGS / "reference.jsonl").as_posix(),
        },
        entry("Physical Android thermal / power and packaged WebView startup", "android-runtime", None,
              "Android API 35 x86_64 emulator measured. No representative physical device connected."),
        entry("Play candidate versus scalar in fixed-node and fixed-time regimes", "tuning-final", None,
              "The HCE candidate failed the preregistered data screen. No compact NNUE model met the compatibility/provenance inlet."),
    ]
    commands.extend({**receipts[name], "evidence_path": log(name)} for name in sorted(REQUIRED))
    metrics_path = (ROOT / "metrics.json").as_posix()
    metadata = (
        ("08-A", "Baseline retained after grouped CC0 calibration screen and independent reference checks.", ("tuning-final",)),
        ("08-B", "No compatible, provenance-complete NNUE asset selected. Missing and rejected assets use scalar in practice.", ("provenance", "workspace-test")),
        ("08-C", "Selected scalar benchmarked on native, real Chromium and Android emulator; paired reference diagnostics are inconclusive for Elo.", ("native", "browser", "android-runtime", "bundle")),
        ("08-D", "Both variants exercise version pins, a fresh job TT, versioned Review cache namespace, fallback and the Rust-only dependency graph.", ("workspace-test", "profiles", "graphs", "browser")),
    )
    groups = [{"id": key, "status": "pass", "reason": reason, "evidence_paths": [metrics_path, *(log(name) for name in names)]}
              for key, reason, names in metadata]
    capabilities = [
        {"id": "scalar-hce", "tier": "Core", "status": "verified", "reason": "Original integer evaluation and scores retained; native, Chromium worker and Android traces agree.", "evidence_paths": [log("browser"), log("android-runtime"), metrics_path]},
        {"id": "tuned-hce", "tier": "Qualified", "status": "disabled-with-reason", "reason": "The +20 cp bishop-pair candidate missed the validation threshold in both variants and its grouped test interval contains zero.", "evidence_paths": [log("tuning-final"), metrics_path]},
        {"id": "compact-nnue", "tier": "Qualified", "status": "disabled-with-reason", "reason": "No compatible licensed weights with verified provenance and architecture selected. No inference or asset accepted.", "evidence_paths": [log("provenance"), log("workspace-test")]},
        {"id": "evaluator-pinning-and-cache-namespace", "tier": "Core", "status": "verified", "reason": groups[3]["reason"], "evidence_paths": groups[3]["evidence_paths"]},
    ]
    config = metrics["configuration"]
    assert metrics["reference"]["tactics_correct"] == 8
    parent = SHARED["git"]("rev-parse", "HEAD").stdout.decode().strip()
    paths = sorted(path for path in ROOT.rglob("*") if path.is_file() and path.name != "result.json")
    result = {
        "schema_version": 1, "spec_id": "chessrust", "task_id": 8,
        "prerequisite_evidence": [
            {"task_id": task, **{k: v for k, v in attach(f"evidence/task_{task}/result.json").items() if k != "bytes"}}
            for task in (6, 7)
        ],
        "source_identity": source_identity(parent), "status": "accepted-with-disabled-capabilities", "commands": commands,
        "acceptance": groups, "capabilities": capabilities, "artifacts": [attach(path) for path in paths],
        "benchmarks": [
            {"name": "Bishop-pair candidate calibration", "configuration": {"objective": "expected-score MSE", "positions": metrics["tuning"]["positions"], "partitions": "60/20/20 by source game", "bootstrap_draws": 2000}, "evidence_path": log("tuning-final"), "summary": "The train-selected 20 cp adjustment missed the validation threshold; its held-out 95% loss-reduction interval spans zero."},
            {"name": "Paired fixed-node and fixed-time reference diagnostics", "configuration": {"opponent": "Stockfish 17.1", "variants": ["Standard", "Chess960"], "node_cap": 1200, "time_cap_ms": 3, "games": 24, "ply_cap": 64, "seed": 812026}, "evidence_path": metrics_path, "summary": "8/8 authored tactical/color/variant cases solved. Paired results include unresolved games and do not establish an Elo estimate."},
            {"name": "Scalar search native, Chromium worker and Android emulator", "configuration": config, "evidence_path": metrics_path, "summary": "63 native/WASM/Android lines reproduce the Task 7 trace. Reports first-call and warm latency, nodes, depth, TT metrics, process memory and Android probe launch."},
            {"name": "Locked production Trunk web artifacts and startup", "configuration": {"startup_samples": 30, "browser": "Chromium 160.0.8195.19"}, "evidence_path": metrics_path, "summary": "Byte-identical production Trunk assets; 0 added model bytes. Raw, gzip and Brotli sizes and cold/warm startup samples recorded."},
        ],
        "blockers": [], "branch_blockers": [],
        "rollback": "Revert Task 8 to return to the Task 7 API and ranked-anchor admission. Source weights, dependency locks and production Trunk assets are identical to the parent. No storage migration or asset removal is needed.",
        "purity": {"status": "pass", "reason": "Shipped changes are Rust; existing dependency graph, native permissions and web assets unchanged.", "evidence_path": log("graphs")},
        "offline_egress": {"status": "pass", "reason": "The actual Chromium dedicated worker and release smoke used loopback only; evaluation performs no I/O.", "evidence_path": log("browser")},
    }
    (ROOT / "result.json").write_text(json.dumps(result, indent=2) + "\n")
    validate()


def validate():
    from jsonschema import Draft202012Validator

    result = SHARED["read"](ROOT / "result.json")
    Draft202012Validator(SHARED["read"]("SCHEMAS/task-result.v1.schema.json")).validate(result)
    task = SHARED["manifest"]()[8]
    assert result["task_id"] == task["id"]
    assert [group["id"] for group in result["acceptance"]] == task["acceptance_ids"]
    assert [row["task_id"] for row in result["prerequisite_evidence"]] == task["dependencies"]
    for row in result["prerequisite_evidence"]:
        assert attach(row["path"])["sha256"] == row["sha256"]
    identity = result["source_identity"]
    assert identity == source_identity(identity["git_commit"])
    assert set([task["file"], *task["contracts"], *task["schemas"]]) <= set(identity["scope_paths"])
    for prerequisite in (6, 7):
        paths = SHARED["read"](f"evidence/task_{prerequisite}/result.json")["source_identity"]["scope_paths"]
        assert set(paths) <= set(identity["scope_paths"])
    paths = {item["path"] for item in result["artifacts"]}
    assert len(paths) == len(result["artifacts"])
    assert (ROOT / "report.md").as_posix() in paths
    for item in result["artifacts"]:
        assert attach(item["path"]) == item
    for item in (*result["commands"], *result["benchmarks"], result["purity"], result["offline_egress"]):
        assert item["evidence_path"] in paths
    for item in (*result["acceptance"], *result["capabilities"]):
        assert set(item["evidence_paths"]) <= paths
    assert all((row["exit_code"] is None if row["status"] == "not-run" else
                (row["exit_code"] == 0) == (row["status"] == "pass")) for row in result["commands"])
    print("Task 8 result schema, acceptance and dependency IDs, source fingerprints, and artifact checksums passed.")


if __name__ == "__main__":
    match sys.argv[1:]:
        case ["record", name, *command]:
            sys.exit(record(name, command))
        case ["assemble"]:
            assemble()
        case ["validate"]:
            validate()
        case ["metrics"]:
            capture_metrics()
        case _:
            raise SystemExit("expected record, assemble, validate or metrics")
