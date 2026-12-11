"""Assemble and validate Task 12 evidence against the result schema and task DAG."""
import gzip
import json
import os
from pathlib import Path
import platform
import runpy
import subprocess
import sys
import tempfile

from jsonschema import Draft202012Validator

shared = runpy.run_path("scripts/task1-evidence.py")
run = Path("target/task12")
root = Path("evidence/task_12")
assets = Path("assets/bot-corpus/v1")
base = shared["git"]("rev-parse", "e389290").stdout.decode().strip()
task = shared["manifest"]()[12]
schema = Draft202012Validator(shared["read"]("SCHEMAS/task-result.v1.schema.json"))
environment = f"{platform.system()} {platform.release()} {platform.machine()}"
mandatory = """preflight prerequisite-reports pre-spec smoke author diff fmt check clippy tests wasm profiles worker ui
postgres spec corpus regenerate repeat sizes avatar-licenses trunk browser browser-regression metrics
baseline distribution purity shell environment metadata graph-ui graph-worker graph-server
x86_64-pc-windows-gnu aarch64-linux-android x86_64-linux-android x86_64-pc-windows-gnu-link
aarch64-linux-android-link x86_64-linux-android-link wine android""".split()
groups = [
    ("12-A", "24 distinct legal simulations cover both variants and all 24 bots in one connected graph.",
     "corpus author browser wine android"),
    ("12-B", "Repeated release authoring reproduces every asset byte. Canonical PGN and canonical moves replay to the recorded outcomes. Personal history remains distinct.",
     "corpus regenerate repeat browser browser-regression"),
    ("12-C", "The indexed CC0 assets fit the initial budget. Browser corruption fallback preserves local practice and the retained snapshot keeps its original Study tree binding.",
     "sizes avatar-licenses corpus browser trunk"),
    ("12-D", "Generation runs explicitly through a native Cargo example. The offline shipped reader remains usable with extra generation disabled.",
     "author browser distribution purity graph-ui graph-worker"),
]


def source_identity():
    identity = shared["identity"]()
    current = set(identity["scope_paths"])
    assert {task["file"], *task["contracts"], *task["schemas"]} <= current
    for dependency in task["dependencies"]:
        prior = shared["read"](f"evidence/task_{dependency}/result.json")
        assert set(prior["source_identity"]["scope_paths"]) <= current
    with tempfile.TemporaryDirectory(dir=run) as directory:
        env = {**os.environ, "GIT_INDEX_FILE": str(Path(directory) / "index")}
        subprocess.run(["git", "read-tree", base], env=env, check=True)
        subprocess.run(["git", "add", "--", *identity["scope_paths"]], env=env, check=True)
        subprocess.run(["git", "diff", "--cached", "--check", base], env=env, check=True)
        patch = subprocess.check_output(["git", "diff", "--cached", "--binary", base], env=env)
    return identity | {"git_commit": base, "diff_sha256": shared["digest"](patch)}


def log(name):
    data = (run / f"{name}.log").read_bytes()
    # Preserve the raw bytes even when external tool output has trailing whitespace.
    path = root / "logs" / f"{name}.log.gz"
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(gzip.compress(data, mtime=0))
    return str(path)


def commands():
    records = {}
    for name in mandatory:
        command = run / "commands" / f"{name}.cmd"
        status = run / "commands" / f"{name}.status"
        if not status.exists():
            records[name] = {
                "command": command.read_text().strip() if command.exists() else name,
                "exit_code": None, "duration_ms": None, "environment": environment,
                "status": "not-run", "evidence_path": str(root / "report.md"),
                "reason": "No completed receipt for this mandatory gate.",
            }
            continue
        code_text, duration = status.read_text().splitlines()
        code = int(code_text)
        records[name] = {
            "command": command.read_text().strip(), "exit_code": code, "duration_ms": int(duration) if duration.isdecimal() else None,
            "environment": environment, "status": "pass" if code == 0 else "fail",
            "evidence_path": log(name), "reason": "" if code == 0 else "See captured command output.",
        }
    return records


def validate(result):
    schema.validate(result)
    assert result["task_id"] == 12
    assert result["source_identity"] == source_identity()
    assert [r["id"] for r in result["acceptance"]] == task["acceptance_ids"]
    assert [r["task_id"] for r in result["prerequisite_evidence"]] == task["dependencies"]
    artifacts = {a["path"]: a for a in result["artifacts"]}
    assert len(artifacts) == len(result["artifacts"])
    for name, artifact in artifacts.items():
        assert shared["artifact"](shared["plain_file"](name)) == artifact
    for item in result["prerequisite_evidence"]:
        assert shared["digest"](Path(item["path"]).read_bytes()) == item["sha256"]
    for item in result["commands"]:
        assert item["evidence_path"] in artifacts
        if item["exit_code"] is None:
            assert item["status"] == "not-run" and item["duration_ms"] is None
        else:
            assert (item["exit_code"] == 0) == (item["status"] == "pass")
    for item in result["acceptance"] + result["capabilities"]:
        assert all(path in artifacts for path in item["evidence_paths"])
    assert (root / "report.md").read_text().startswith("# Task 12 ")
    if "--require-pass" in sys.argv:
        assert result["status"] == "accepted-with-disabled-capabilities"
        assert all(item["status"] == "pass" for item in result["commands"])
    print("Task 12 result schema, acceptance IDs, prerequisite hashes, source identity and artifact hashes validated.")


def assemble():
    records = commands()
    blockers = [f"{name}: {r['status']}" for name, r in records.items() if r["status"] != "pass"]
    identity = source_identity()
    acceptance = []
    for tag, reason, names in groups:
        items = [records[name] for name in names.split()]
        status = "fail" if any(r["status"] == "fail" for r in items) else (
            "not-run" if any(r["status"] == "not-run" for r in items) else "pass"
        )
        acceptance.append({
            "id": tag, "status": status, "reason": reason if status == "pass" else "See scoped gate receipts.",
            "evidence_paths": sorted({r["evidence_path"] for r in items}),
        })
    status = "accepted-with-disabled-capabilities" if not blockers else (
        "blocked" if any(r["status"] == "fail" for r in records.values()) else "implemented-unverified"
    )
    files = {Path(r["evidence_path"]) for r in records.values()}
    files |= set(assets.iterdir()) | {assets.parent / "README.md", root / "report.md"}
    files |= {p for p in Path("target/task12-dist").iterdir() if p.is_file() and not p.name.startswith(".")}
    prerequisites = []
    for number in task["dependencies"]:
        path = Path(f"evidence/task_{number}/result.json")
        prerequisites.append({"task_id": number, "path": str(path), "sha256": shared["digest"](path.read_bytes())})
    rollback = ("Revert Task 12 and rebuild the UI and worker. Preserve version 1 assets or the pinned "
                "game snapshot paired with the study tree. The corpus does not write profile or rating data.")
    report = (root / "report.md")
    rows = "\n".join(
        f"| {r['id']} | {r['status']} | {r['reason']} |" for r in acceptance
    )
    sizes = ". ".join((run / "sizes.log").read_text().splitlines())
    baseline = shared["read"](run / "baseline.log")["full"]["wasm"]
    shipped = shared["read"](run / "distribution.log")["full"]["wasm"]
    bundle = " / ".join(f"{baseline[key]:,} → {shipped[key]:,}" for key in ("raw", "gzip", "brotli"))
    metrics = (run / "metrics.log").read_text().splitlines()[1:]
    metrics_summary = "\n".join(metrics)
    metrics_rows = "\n".join(f"- {line.split(': ', 1)[1]}" for line in metrics)
    coverage = next((line for line in (run / "corpus.log").read_text().splitlines() if "unique games" in line), "")
    report.write_text(f"""# Task 12 Legal AI-vs-AI history corpus

**{status}.** The next eligible task is Task 13.

## Pre-flight and source

The clean `work` checkout was `{base}`. Task 4, 6, 10 and 11 result schemas, acceptance IDs, dependency receipts, retained artifact hashes and historical scope/spec fingerprints were verified. Task 11 scope matched the checkout. The pre-flight logs list changed earlier inputs. Focused notation, search and Bot Universe tests ran before the edit. Host, per-profile and cross-target regressions rechecked shared integration after the edit.

| Identity | SHA-256 |
| --- | --- |
| Source tree | `{identity['tree_sha256']}` |
| Patch from base | `{identity['diff_sha256']}` |
| Canonical spec | `{identity['spec_sha256']}` |
| Task scope | `{identity['scope_sha256']}` |

Scope includes the prerequisite closure, full structural spec inputs, workspace, native shell, locks, fixtures, browser tools and corpus assets. Evidence and generated outputs are excluded from source hashes. Exact commands, environment, exit codes and artifact hashes are in [result.json](result.json).

## Acceptance

| Group | Status | Result |
| --- | --- | --- |
{rows}

## Corpus and bounds

{coverage}. Both bots use their pinned practice styles and targets with one scalar search thread. The harness limits each turn to 8,000 nodes, each attempt to 512 plies and 30 seconds, each pair to four attempts, and the full run to 240 seconds. Wall time only cancels attempts. All published games completed on the first attempt. The single draw was automatic fivefold repetition. The assets record untimed games, pinned practice-only anchors, actual terminations, replayable transcripts and canonical PGN. Source SHA-256, compiler, versions, seed, sequence and per-game checksums are in the asset manifest.

{sizes}. The roster component uses all of the Rust source file as a conservative bound. Actual production WASM bytes across UI and worker were {bundle} (raw, gzip and Brotli, before and after). The reader verifies the manifest and pack when opened, pages 20 summaries and decodes one selected record. The Chromium comparison uses 30 samples per release build on the same host and CPU affinity. Task 11 is listed first. [Raw metrics](logs/metrics.log.gz)

{metrics_rows}

## Purity, storage and rollback

The data is original engine self-play under CC0-1.0. The static assets and Rust replay add no runtime dependency, external engine, worker request, user data upload, or official rating event. No PGN contains an invented date or clock. Browser corruption testing verifies that practice and favorites still save through the existing IndexedDB path. The canonical Study tree remains bound to a self-contained snapshot of the original game across a corpus version change. Full Study authoring and backup integration belong to their owning tasks.

Extra generation is disabled because cancel, thermal and active-rated checks do not yet have a qualified in-app path. The tested fallback is the immutable offline corpus. Windows GNU and Android x86_64 replay tests run under Wine and an Android emulator. Android arm64 is compile/link tested. Physical Android arm64, installed Windows WebView2, installed PWA and distributed shell runtime are later package qualifications.

{rollback}
""" + ("\nCurrent gate blockers: " + ", ".join(blockers) + ".\n" if blockers else ""))
    result = {
        "schema_version": 1, "spec_id": "chessrust", "task_id": 12, "status": status,
        "prerequisite_evidence": prerequisites, "source_identity": identity,
        "commands": list(records.values()), "acceptance": acceptance,
        "capabilities": [
            {"id": "bundled-self-play-history", "tier": "Core", "status": "verified" if not blockers else "blocked",
             "reason": "The released-size corpus, canonical replay and offline browser fallback are covered by the scoped gates.",
             "evidence_paths": [records[n]["evidence_path"] for n in ("corpus", "repeat", "browser")]},
            {"id": "generate-more-ai-games", "tier": "Optional", "status": "disabled-with-reason",
             "reason": "Runtime cancellation, thermal control and protection of rated play are outside this slice. Browsing and replay of the immutable corpus are the tested fallback.",
             "evidence_paths": [records["browser"]["evidence_path"]]},
        ],
        "artifacts": [shared["artifact"](p) for p in sorted(files)],
        "benchmarks": [
            {"name": "Self-play coverage", "configuration": {"nodes_per_ply": 8000, "ply_cap": 512, "threads": 1},
             "summary": coverage, "evidence_path": records["corpus"]["evidence_path"]},
            {"name": "Initial roster and corpus size", "configuration": {"gzip_level": 9, "brotli_quality": 11},
             "summary": sizes, "evidence_path": records["sizes"]["evidence_path"]},
            {"name": "Matched Chromium build comparison", "configuration": {"samples_per_build": 30, "logical_cpu": 1},
             "summary": metrics_summary,
             "evidence_path": records["metrics"]["evidence_path"]},
        ],
        "blockers": blockers, "branch_blockers": [], "rollback": rollback,
        "purity": {"status": records["purity"]["status"], "evidence_path": records["purity"]["evidence_path"],
                   "reason": "Rust owns legality, corpus parsing, checksums and replay. The shipped bundle contains only runtime glue and assets."},
        "offline_egress": {"status": records["browser"]["status"], "evidence_path": records["browser"]["evidence_path"],
                           "reason": "The Chromium suite observes corpus browsing and replay while offline."},
    }
    (root / "result.json").write_text(json.dumps(result, ensure_ascii=False, indent=2) + "\n")
    return result


if __name__ == "__main__":
    result = shared["read"](root / "result.json") if "--validate" in sys.argv else assemble()
    validate(result)
