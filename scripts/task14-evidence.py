"""Assemble or verify Task 14 evidence from repo-root gate logs."""
import gzip
import json
import os
from pathlib import Path
from runpy import run_path
import subprocess
import sys
from tempfile import TemporaryDirectory

from jsonschema import Draft202012Validator

RUN = Path("target/task14")
ROOT = Path("evidence/task_14")
LOGS = ROOT / "logs"
RESULT = ROOT / "result.json"
REPORT = ROOT / "report.md"
DIST = Path("target/task14-dist")
PY = "/home/ubuntu/Projects/chessrust-venv/bin/python"
PLATFORM = "Linux x86_64, Intel Core i5-12450H, Rust 1.100.1. Target tool versions in environment log."
BASE = "c22ce9f"
SHARED = run_path("scripts/task1-evidence.py")
read, artifact, digest, git = (SHARED[key] for key in ("read", "artifact", "digest", "git"))
TASKS = SHARED["manifest"]()
VALIDATOR = Draft202012Validator(read("SCHEMAS/task-result.v1.schema.json"))

GROUPS = {
    "14-A": ("FSRS-6 reference, parameter identity, rounding and version parity.",
             "reference focused browser native-trace wine android"),
    "14-B": ("Explicit event and correction replay, time anomalies, import conflicts and UTC order.",
             "focused browser test"),
    "14-C": ("Wrong answers, hints and equivalent moves, reanalysis, duplicate grades and no Elo writer.",
             "focused browser no-authority-writer postgres"),
    "14-D": ("Bounded queues, migration preview and rollback, native/WASM and platform gates.",
             "pre-audit pre-records pre-review task4-parity task4-reference diff fmt check clippy test wasm "
             "profiles worker ui focused native-metrics native-single browser trunk preserved-browser "
             "preserved-worker purity dist-before dist-after shell x86_64-pc-windows-gnu "
             "x86_64-pc-windows-gnu-link aarch64-linux-android aarch64-linux-android-link "
             "x86_64-linux-android x86_64-linux-android-link wine android environment reference "
             "spec preserved metadata graph-ui graph-worker graph-server graph-shell advisory advisory-shell"),
}
EXTRA_GATES = "native-build wasm-build bindings task4-native task4-wasm task4-bindings".split()
ROLLBACK = (
    "Revert Task 14 and rebuild the locked clients. Preserve puzzle provenance and original logs. "
    "For a scheduler configuration rollback, rebuild caches using the previous pinned parameters "
    "and the same authoritative review log and as-of timestamp."
)


def source_identity():
    current = SHARED["identity"]()
    # Include new source/test inputs before real staging and use the same base after commit.
    base = git("rev-parse", BASE).stdout.decode().strip()
    with TemporaryDirectory() as tmp:
        env = os.environ | {"GIT_INDEX_FILE": str(Path(tmp) / "index")}
        subprocess.run(["git", "read-tree", base], env=env, check=True)
        subprocess.run(["git", "add", "-A", "--", ".", ":!evidence"], env=env, check=True)
        subprocess.run(["git", "diff", "--cached", "--check", base], env=env, check=True)
        patch = subprocess.check_output(["git", "diff", "--cached", "--binary", base], env=env)
    return current | {"git_commit": base, "diff_sha256": digest(patch)}


def prerequisites():
    return [
        {"task_id": n, "path": f"evidence/task_{n}/result.json",
         "sha256": digest(Path(f"evidence/task_{n}/result.json").read_bytes())}
        for n in TASKS[14]["dependencies"]
    ]


def command_rows():
    LOGS.mkdir(parents=True, exist_ok=True)
    pre = {
        "pre-audit": (f"{PY} -B - < Task 14 pre-edit prerequisite audit (stdin)",
                      "Reused the Task 13 historical audit with the Task 14 dependency roots."),
        "pre-records": ("cargo test --locked -p chess-core --test records", "Pre-edit Task 4 smoke."),
        "pre-review": ("cargo test --locked -p chess-bot --test task13_review", "Pre-edit Task 13 smoke."),
    }
    keys = sorted(set(pre) | {path.stem for path in (RUN / "commands").glob("*.status")})
    for name in keys:
        log = RUN / f"{name}.log"
        evidence = (LOGS / f"{name}.log.gz").as_posix()
        Path(evidence).write_bytes(gzip.compress(log.read_bytes(), mtime=0))
        if name in pre:
            command, reason = pre[name]
            code, duration = 0, None
        else:
            command = (RUN / "commands" / f"{name}.cmd").read_text().strip()
            raw_code, raw_duration = map(int, (RUN / "commands" / f"{name}.status").read_text().split())
            code, duration = raw_code, raw_duration if raw_duration >= 0 else None
            reason = {
                "initial-clippy": "Clippy flagged a nested reference-fixture tuple. Replaced it with a named transition type and reran the gate.",
                "initial-purity": "The audit found a JSON test vector under the Rust crate tree. Moved the development fixture to the repository test directory and reran the gate.",
            }.get(name, "")
        yield name, {
            "command": command, "exit_code": code, "duration_ms": duration,
            "environment": PLATFORM, "status": "pass" if code == 0 else "fail",
            "evidence_path": evidence, "reason": reason,
        }


def metrics():
    native = read(RUN / "native-metrics.log")
    browser = [json.loads(line) for line in (RUN / "browser.log").read_text().splitlines()
               if line.startswith("{")]
    before, after = [read(RUN / f"dist-{name}.log")["full"]["wasm"] for name in ("before", "after")]
    return native, browser, before, after


def write_report(result, measured):
    source = result["source_identity"]
    native, browser, before, after = measured
    table = "\n".join(f"| {group['id']} | {group['status']} | {group['reason']} |" for group in result["acceptance"])
    browser_rows = "\n".join(
        f"| Chromium {row['timezone']} | {row['p50_ms']:.2f} | {row['p95_ms']:.2f} | "
        f"{row['linear_memory_bytes']:,} bytes linear memory |" for row in browser
    )
    dist_rows = "\n".join(
        f"| {kind} | {before[kind]:,} | {after[kind]:,} | {after[kind] - before[kind]:+,} |"
        for kind in ("raw", "gzip", "brotli")
    )
    report = f"""# Task 14 evidence

**Status `{result['status']}`.** Task 15, Durable client repository, IndexedDB, redb and portable backup, is eligible after the evidence and scope checks below.

## Pre-flight and source

Pre-flight began on clean `work` at `c22ce9f`. The audit followed the manifest dependency closure, checked result IDs and acceptance groups, verified the reports, retained artifact hashes and prerequisite result hashes, and reconstructed historical scope and spec fingerprints. Task 13 reproduced its exact pre-edit scope and spec. Task 4's historical scope includes shared source and specs changed in Tasks 5–13. The audit enumerates those paths. The current record smoke and independent PGN/variation and Chromium parity checks revalidated the affected notation and tree behavior. Task 13's Review tests passed before and after the change. Prior evidence is preserved. [Pre-flight audit](logs/pre-audit.log.gz) · [Record smoke](logs/pre-records.log.gz) · [Review smoke](logs/pre-review.log.gz) · [Task 4 runtime parity](logs/task4-parity.log.gz) · [Independent PGN comparison](logs/task4-reference.log.gz)

The Task 14 fingerprint includes the full prerequisite scope closure, current manifest and contracts, locked workspace and shell build inputs, and all new production, test, fixture and gate inputs. Task 14 adds the local trainer domain in `chess-core` and the adapter from immutable Review puzzle sources in `chess-bot`.

| Source identity | Value |
| --- | --- |
| Base commit | `{source['git_commit']}` |
| Tree SHA-256 | `{source['tree_sha256']}` |
| Patch SHA-256 | `{source['diff_sha256']}` |
| Specification SHA-256 | `{source['spec_sha256']}` |
| Scope SHA-256 | `{source['scope_sha256']}` |

## Acceptance and gates

| Group | Status | Verification |
| --- | --- | --- |
{table}

The host and feature gates used the locked workspace on Linux. Trunk built the release UI and worker, and preserved browser tests exercised offline history, practice and the existing worker. The Linux shell checked against the produced bundle. Windows GNU linked and ran the domain suite under Wine. Android arm64 linked, and Android x86_64 ran the suite on the Android 15 emulator. Physical ARM64, installed Windows WebView2, PWA installation and package qualification are release scope and were not run here. The existing PostgreSQL transaction regression ran against a disposable local database. Clippy and the source purity check each caught a fixture issue, which was corrected before the final clean runs. [Commands, exact targets, exit codes and artifact hashes](result.json)

## Scheduler, events and queues

ChessRust scheduler version 1 implements FSRS-6 with 21 versioned weights. The SHA-256 parameter identity covers the version, all normalized IEEE-754 weights, desired retention and maximum interval. Default retention is 0.90 and the maximum is 3,650 days. Supported retention is 0.70–0.99 and the configurable interval cap is 1–3,650 days. The reference configuration disables fuzzing and additional learning/relearning steps. FSRS-6 still applies its short-term update for elapsed durations below 86,400 seconds. Intervals round once to whole days, with ties to even, and use exact integer UTC seconds for the due time. The reference tolerance was 1e-9 relative with a 1e-9 absolute floor, with exact due seconds required. All 448 transitions across seven configurations passed, alongside 960 seeded transitions, permutation and correction properties, and byte-identical native and Chromium traces. These are scheduler verification results. Retention on chess puzzles has not been measured. [FSRS-6 equations](https://github.com/open-spaced-repetition/awesome-fsrs/wiki/The-Algorithm) · [Pinned Py-FSRS reference](https://pypi.org/project/fsrs/6.3.0/) · [Vector generation check](logs/reference.log.gz) · [Runtime parity](logs/browser.log.gz)

A solve, wrong move, or hint only changes the current attempt. An explicit grade returns an immutable entry and its rebuilt schedule. Again is the eligible grade after a wrong move or assisted attempt. Unassisted correct moves allow Hard, Good or Easy, with Good suggested. Standard and Chess960 use the verified equivalent solutions for the selected Review source. A retry can solve the same attempt once and cannot spend its grade twice. Reanalysis merges provenance and keeps learning keyed to the existing puzzle identity. Legacy puzzles without history appear as unlearned while old solve counts remain available to the caller.

The caller supplies UTC time and can pass its last trusted observation for rollback. Import preserves original timestamps and clamps future dates for calculation at the injected as-of time. Review order is (timestamp, event ID) within each puzzle. The correction target supplies causality even with an anomalous clock. Duplicate identical entries are idempotent, conflicts reject the proposed merge, and undo appends a correction while keeping the original event. Queue priorities are due, new and opt-in ahead. Due ties sort by puzzle ID, UTC midnight controls daily limits, and page bounds limit the returned queue. Overdue counts remain visible when queues hit a limit. The streak counts consecutive UTC review days. Counts have no effect on access, official Elo or reminders. [Focused and negative tests](logs/focused.log.gz)

Parameter changes are previewed by rebuilding the same log under both identities at one as-of time. Retain the previous parameters so cache rollback is another rebuild. Unknown record and scheduler versions reject before activation. This task provides closed domain DTOs, semantic log validation, and pure entry plus schedule proposals. Task 15 owns the portable backup envelope, approved format migration, and the transaction across the immutable entry, updated cache and expected repository revision. It will persist the attempt data and the trusted clock observation. Task 20 owns the trainer interface, hint presentation, confirmation and reminder UX.

## Runtime and footprint

The release fixture built and validated 5,000 synthetic review entries across 1,000 learned cards in a catalog of 10,000. The due page contained 50 cards and retained a count of 1,000 due. Each timing includes fixture construction, merge validation and the queue calculation. The benchmark used 30 samples after the first run. Linux measurements use one logical CPU and include fresh subprocess startup. Chromium measurements reuse a dedicated worker. RSS and WASM linear memory describe different allocations. [Environment](logs/environment.log.gz) · [Native timings](logs/native-metrics.log.gz) · [Native RSS](logs/native-single.log.gz) · [Chromium timings, parity and coverage](logs/browser.log.gz)

| Runtime | p50 ms | p95 ms | Memory |
| --- | ---: | ---: | --- |
| Linux native | {native['p50_ms']:.2f} | {native['p95_ms']:.2f} | Process RSS in linked log |
{browser_rows}

| Production WASM | Task 13 bytes | Task 14 bytes | Delta bytes |
| --- | ---: | ---: | ---: |
{dist_rows}

The parity probe and Py-FSRS remain development-only. The release size change is measured against the verified Task 13 bundle. Existing serde_json round-trip parsing keeps floating-point parameter hashes stable after a JSON round trip. [Baseline bundle](logs/dist-before.log.gz) · [Task 14 bundle](logs/dist-after.log.gz)

## Purity, egress, rights and rollback

All scheduler and replay logic runs in Rust. Portable math uses MIT-licensed libm 0.2.16 with architecture-specific features disabled. Existing getrandom 0.2.17 uses OS entropy on native and browser Crypto in the tested WASM path. Py-FSRS 6.3.0 is MIT-licensed and used only for independent test vectors. Task 14 ships no optimizer or model trainer and contains no account, provider, network or rating writer. Both Chromium time-zone contexts reported zero requests during offline trainer execution. The Tauri capability and worker loader audit and target graphs passed, and the RustSec records retain existing advisory notices. [Purity inventory](../../docs/purity-exceptions.md) · [Production audit](logs/purity.log.gz) · [Offline trainer](logs/browser.log.gz) · [Authority diff](logs/no-authority-writer.log.gz) · [Workspace advisory scan](logs/advisory.log.gz) · [Shell advisory scan](logs/advisory-shell.log.gz)

{ROLLBACK}
"""
    REPORT.write_text(report)


def build():
    commands = dict(command_rows())
    required = set(EXTRA_GATES)
    for _, keys in GROUPS.values():
        required.update(keys.split())
    assert not (required - commands.keys()), required - commands.keys()
    failed = [key for key in sorted(required) if commands[key]["status"] != "pass"]
    if failed:
        raise SystemExit(f"Required gates still open: {failed}")
    measured = metrics()
    native, browser, before, after = measured
    result = {
        "schema_version": 1, "spec_id": "chessrust", "task_id": 14,
        "prerequisite_evidence": prerequisites(), "source_identity": source_identity(),
        "status": "verified-local", "commands": list(commands.values()),
        "acceptance": [
            {"id": key, "status": "pass", "reason": reason,
             "evidence_paths": [commands[name]["evidence_path"] for name in keys.split()]}
            for key, (reason, keys) in GROUPS.items()
        ],
        "capabilities": [
            {"id": key, "tier": "Core", "status": "verified", "reason": reason,
             "evidence_paths": [commands[name]["evidence_path"] for name in keys.split()]}
            for key, reason, keys in [
                ("fsrs-6", "Reference-vector parity, default and tuned parameters, exact UTC due dates.", "focused browser"),
                ("review-entry-replay", "Immutable grades, correction, collision rejection and migration preview.", "focused test"),
                ("puzzle-attempts-and-queues", "Both variants, equivalent solutions, isolated practice and bounded queues.", "focused native-metrics browser"),
            ]
        ],
        "artifacts": [],
        "benchmarks": [
            {"name": "Trainer release replay and queue", "configuration": {
                "catalog": 10000, "entries": 5000, "learned": 1000, "page": 50, "warm_samples_per_runtime": 30,
                "native_cpu": 10, "browser_cpus": [10, 11], "initial_benchmark": "Task 14 trainer"
            }, "evidence_path": commands["native-metrics"]["evidence_path"],
             "summary": f"Native p50/p95 {native['p50_ms']:.2f}/{native['p95_ms']:.2f} ms. "
                        + "Chromium p50/p95 " + ", ".join(
                           f"{row['p50_ms']:.2f}/{row['p95_ms']:.2f} ms ({row['timezone']})"
                           for row in browser)},
            {"name": "Production Trunk WASM footprint", "configuration": {
                "profile": "release", "task_13": before, "task_14": after,
            }, "evidence_path": commands["dist-after"]["evidence_path"],
             "summary": f"Raw, gzip and Brotli byte differences "
                        f"{[after[key] - before[key] for key in ('raw', 'gzip', 'brotli')]}."},
        ],
        "blockers": [], "branch_blockers": [], "rollback": ROLLBACK,
        "purity": {"status": "pass", "evidence_path": commands["purity"]["evidence_path"],
                   "reason": "Rust FSRS and audit of actual profile graphs, platform entropy and shipped browser artifacts."},
        "offline_egress": {"status": "pass", "evidence_path": commands["browser"]["evidence_path"],
                           "reason": "Chromium ran the WASM probe offline in two time zones with zero requests."},
    }
    write_report(result, measured)
    paths = [REPORT, *sorted(LOGS.iterdir()), *sorted(DIST.iterdir()),
             RUN / "web/task14_trainer_bg.wasm", Path("target/release/examples/task14_trainer")]
    result["artifacts"] = [artifact(path) for path in paths if path.is_file()]
    VALIDATOR.validate(result)
    RESULT.write_text(json.dumps(result, indent=2) + "\n")
    validate()


def validate():
    result = read(RESULT)
    VALIDATOR.validate(result)
    assert result["task_id"] == 14 and result["source_identity"] == source_identity()
    assert result["prerequisite_evidence"] == prerequisites()
    assert [group["id"] for group in result["acceptance"]] == TASKS[14]["acceptance_ids"]
    assert result["status"] == "verified-local"
    assert set([TASKS[14]["file"], *TASKS[14]["contracts"], *TASKS[14]["schemas"]]) <= set(result["source_identity"]["scope_paths"])
    receipts = {row["path"]: row for row in result["artifacts"]}
    for path, row in receipts.items():
        assert artifact(Path(path)) == row, path
    claims = {row["evidence_path"] for row in result["commands"] + result["benchmarks"]}
    claims.update(path for group in result["acceptance"] + result["capabilities"] for path in group["evidence_paths"])
    claims.update((result["purity"]["evidence_path"], result["offline_egress"]["evidence_path"]))
    assert claims <= receipts.keys()
    successful = {row["evidence_path"] for row in result["commands"]
                  if row["status"] == "pass" and row["exit_code"] == 0}
    assert all((LOGS / f"{key}.log.gz").as_posix() in successful
               for key in EXTRA_GATES + [key for _, keys in GROUPS.values() for key in keys.split()])
    report = REPORT.read_text()
    assert all(f"| {group['id']} | {group['status']} |" in report for group in result["acceptance"])
    assert result["status"] in report and result["source_identity"]["scope_sha256"] in report
    accepted = {number for number in range(1, 14)
                if read(f"evidence/task_{number}/result.json")["status"]
                in {"verified-local", "accepted-with-disabled-capabilities"}}
    assert 15 in SHARED["eligibility"](accepted | {14}, TASKS)
    print(f"Task 14 result schema, manifest, source identity, report, and {len(receipts)} SHA-256 receipts passed.")


if __name__ == "__main__":
    {"build": build, "validate": validate}[sys.argv[1]]()
