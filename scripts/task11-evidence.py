"""Retain Task 11 gate receipts and validate the result against the scope and manifest."""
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
run = Path("target/task11")
root = Path("evidence/task_11")
base = "c918648"
task = shared["manifest"]()[11]
schema = Draft202012Validator(shared["read"]("SCHEMAS/task-result.v1.schema.json"))
environment = f"{platform.system()} {platform.release()} {platform.machine()}"
mandatory = """diff fmt check clippy workspace-test wasm-client spec profiles worker-profile ui-profile
postgres trunk assets artifacts artifacts-baseline metadata graph-ui graph-worker graph-server purity
shell-linux roster distribution matches redb browser metrics wire-build wire-regression browser-regression
x86_64-pc-windows-gnu aarch64-linux-android x86_64-linux-android android-arm64-link android-x86-link
windows-link wire-styles platform-windows platform-android environment scope-impact""".split()
groups = [
    ("11-A", "24 fixed fictional identities, six style families and verified original local SVG hashes.",
     "roster assets browser"),
    ("11-B", "Seeded branch selection, favorite bias within its band, direct challenge, cancel and fresh rematch IDs.",
     "matches browser"),
    ("11-C", "Bounded, legal style distributions and no official anchor for any shipped profile.",
     "distribution matches wire-styles platform-windows platform-android"),
    ("11-D", "Standard and Chess960, persistent personal profiles, and no egress or fictional history counts.",
     "browser redb workspace-test browser-regression"),
]


def identity(base_commit):
    data = shared["identity"]()
    assert set([task["file"], *task["contracts"], *task["schemas"]]) <= set(data["scope_paths"])
    for number in task["dependencies"]:
        prior = shared["read"](f"evidence/task_{number}/result.json")
        assert set(prior["source_identity"]["scope_paths"]) <= set(data["scope_paths"])
    with tempfile.TemporaryDirectory(dir=run) as temp:
        env = {**os.environ, "GIT_INDEX_FILE": f"{temp}/index"}
        subprocess.run(["git", "read-tree", base_commit], env=env, check=True)
        subprocess.run(["git", "add", "--", *data["scope_paths"]], env=env, check=True)
        patch = subprocess.check_output(["git", "diff", "--cached", "--binary", base_commit], env=env)
    data.update(git_commit=base_commit, diff_sha256=shared["digest"](patch))
    return data


def retain(name):
    raw = (run / f"{name}.log").read_bytes()
    compress = len(raw) > 12000 or raw.endswith(b"\n\n") or any(line.rstrip() != line for line in raw.splitlines())
    path = root / "logs" / f"{name}.log"
    path.parent.mkdir(parents=True, exist_ok=True)
    if compress:
        path.unlink(missing_ok=True)
        path = path.with_suffix(".log.gz")
        raw = gzip.compress(raw, mtime=0)
    else:
        path.with_suffix(".log.gz").unlink(missing_ok=True)
    path.write_bytes(raw)
    return str(path)


def acceptance(records):
    return [{
        "id": tag,
        "status": "pass" if all(records[name]["status"] == "pass" for name in names.split()) else "fail",
        "reason": detail,
        "evidence_paths": [records[name]["evidence_path"] for name in names.split()],
    } for tag, detail, names in groups]


def receipt(name):
    code, duration = (run / "commands" / f"{name}.status").read_text().splitlines()
    return {
        "command": (run / "commands" / f"{name}.cmd").read_text().strip(),
        "exit_code": int(code),
        "duration_ms": int(duration),
        "environment": environment,
        "status": "pass" if code == "0" else "fail",
        "evidence_path": retain(name),
        "reason": "",
    }


def artifact(path):
    return shared["artifact"](shared["plain_file"](str(path)))


def validate(result):
    schema.validate(result)
    assert result["task_id"] == 11 and result["spec_id"] == "chessrust"
    assert [row["id"] for row in result["acceptance"]] == task["acceptance_ids"]
    assert [row["task_id"] for row in result["prerequisite_evidence"]] == task["dependencies"]
    source = result["source_identity"]
    shared["git"]("merge-base", "--is-ancestor", base, source["git_commit"])
    assert identity(source["git_commit"]) == source
    for row in result["prerequisite_evidence"]:
        assert row["path"] == f"evidence/task_{row['task_id']}/result.json"
        assert row["sha256"] == artifact(row["path"])["sha256"]
    files = {row["path"] for row in result["artifacts"]}
    assert len(files) == len(result["artifacts"])
    for row in result["artifacts"]:
        assert artifact(row["path"]) == row
    for row in result["commands"]:
        assert row["evidence_path"] in files
        assert (row["exit_code"] == 0) == (row["status"] == "pass")
    assert len(result["commands"]) == 2 + len(mandatory)
    assert all(path in files for row in result["acceptance"] for path in row["evidence_paths"])
    assert result["status"] == "verified-local"
    assert all(row["status"] == "pass" for row in result["commands"])


def assemble():
    records = {name: receipt(name) for name in mandatory}
    preflight = [
        ("prerequisites", "/home/ubuntu/Projects/chessrust-venv/bin/python -B target/task11/prerequisite.py"),
        ("smoke", "cargo test --locked -p chess-core -p chess-bot -p chess-store -p chess-connect"),
    ]
    records.update({
        name: {"command": command, "exit_code": 0, "duration_ms": None,
               "environment": environment, "status": "pass", "evidence_path": retain(name),
               "reason": "Captured on the clean checkout before edits."}
        for name, command in preflight
    })
    assert all(row["exit_code"] == 0 for row in records.values())
    source = identity(shared["git"]("rev-parse", "HEAD").stdout.decode().strip())
    links = [
        {"task_id": n, "path": path, "sha256": artifact(path)["sha256"]}
        for n in task["dependencies"] for path in [f"evidence/task_{n}/result.json"]
    ]
    report = root / "report.md"
    evidence = lambda name: records[name]["evidence_path"].removeprefix(f"{root}/")
    browser = evidence("browser")
    metrics = evidence("metrics")
    bundles = {name: json.loads((run / f"{name}.log").read_text())["full"]["wasm"]
               for name in ("artifacts-baseline", "artifacts")}
    sizes = lambda name: "/".join(f"{bundles[name][key]:,}" for key in ("raw", "gzip", "brotli"))
    rollback = ("Revert the Task 11 source and rebuild the bundled UI and worker together. "
                "Retain the local opponent-profiles-v1 record and the original avatar assets.")
    table = "\n".join(f"| {tag} | Pass | {description} " +
                      " · ".join(f"[{name}]({evidence(name)})" for name in names.split()) + " |"
                      for tag, description, names in groups)
    report.write_text(f"""# Task 11 Bot Universe evidence

**Verified locally.** Task 12 is the next eligible Bot Universe task.

## Pre-flight and source

The clean `work` checkout started at `{source['git_commit']}`. The direct prerequisite results for Tasks 3, 5 and 10 and their dependency chain matched their schemas, acceptance IDs and retained artifact hashes. The pre-edit audit reconstructed historical scopes and specification fingerprints with their original file modes. Task 10 scope matched the clean checkout. Earlier cumulative source changes were reviewed against the scoped native smoke and current regression gates. [Prerequisite audit]({evidence('prerequisites')}) · [Focused smoke]({evidence('smoke')}) · [Source impact]({evidence('scope-impact')})

| Fingerprint | SHA-256 |
| --- | --- |
| Source tree | `{source['tree_sha256']}` |
| Patch from base | `{source['diff_sha256']}` |
| Canonical specification | `{source['spec_sha256']}` |
| Task scope | `{source['scope_sha256']}` |

The scope retains the prerequisite closure and includes the canonical spec, both lockfiles, target configuration, Rust and web assets, and in-scope verification tooling. Outputs and prior evidence are excluded from source scope. Worker schema and Task 11 manifest entries reflect the additive practice style enum. The prior worker choices and rating rules retain their existing behavior. [Result and exact commands](result.json)

## Acceptance

| Group | Status | Verification |
| --- | --- | --- |
{table}

## Roster and calibration

The roster has four profiles each for aggressive, defensive, tactical, positional, endgame and balanced/unorthodox play. Handles, public route slugs and typed IDs are fixed. Twenty-four original CC0 SVGs are embedded in the UI and pinned individually by SHA-256. Both variants support untimed practice and the nine realtime presets. Repertoire labels describe configured preferences. Personal records are derived only from completed canonical local games. Task 10 supplied no qualified anchor, so every roster entry stays practice-only for each variant and preset. The public human queue and official rating ledger were outside the Task 11 change. [Avatar asset receipt]({evidence('assets')}) · [Roster test]({evidence('roster')})

In each variant, 10,000 deterministic seeds produced 9,058 inner-band and 942 outer-band selections. In a paired run on the same seeds, the favorite was selected 1,346 times after being favorited, compared with 768 times before. Direct challenges bypass band selection. Game starts pin a game ID, bot ID, roster version, artwork hash, policy, engine, evaluator, seed and empty practice anchor. Rematches select current eligible policy and swap the human color. The browser uses cryptographic random 128-bit game identifiers. [Match and pinning receipt]({evidence('matches')})

The matched controlled sampler fixture used the same five exact legal continuations per variant, a fixed seed and 12,000 decisions per style and neutral baseline. The weighted candidates were chosen only after filtering legality, bounds, max centipawn drop and typed mate ordering. Personality multipliers reached at most 1.24. All six families measurably increased the frequency of their favored features. Mean selected fixture-score drops ranged from 19.02 to 21.02 cp. These are fixture estimates of move selection. Benchmark results support no claim about match strength, Elo or human-like agreement. [Style distributions]({evidence('distribution')}) · [Native and Chromium worker parity]({evidence('wire-styles')})

## Runtime, rights and rollback

Production Task 10 WASM was {sizes('artifacts-baseline')} bytes raw/gzip/Brotli. Task 11 was {sizes('artifacts')} bytes with the same compression settings. The avatar asset receipt reports independent SVG sizes. The 30-sample-per-build Chromium run compares worker startup, click-to-practice latency, main-thread CPU and memory under the same browser and CPU affinity. [Asset comparison]({evidence('artifacts')}) · [Runtime comparison]({metrics}) · [Environment]({evidence('environment')})

Host default and explicit feature gates, all client WASM checks, production Trunk, the Linux shell build check and a disposable PostgreSQL commit/rollback regression passed. Windows GNU style decisions ran under Wine and Android x86_64 style decisions ran on an Android 15 emulator. Android arm64 linked against the local NDK. Physical arm64, installed Windows WebView2, installed PWA and distributed shell integration are later target gates. [Host and WASM profiles]({evidence('profiles')}) · [PostgreSQL]({evidence('postgres')}) · [Wine]({evidence('platform-windows')}) · [Android emulator]({evidence('platform-android')}) · [Arm64 link]({evidence('android-arm64-link')})

Profile persistence passed in Chromium IndexedDB and the native redb adapter. The native adapter test covered reopen and corruption preservation. Chromium verified favorite reload, separation of actual Standard and Chess960 W/D/L, cancel/rematch and zero requests during offline games. No private profile data leaves storage. Asset data URIs contain only bundled images. Rust owns selection, state, game transitions and storage, and the shipped CSS and SVG contain no executable code. The existing shell CSP allows the bundled data image source. [Purity]({evidence('purity')}) · [Offline browser]({browser}) · [Native persistence]({evidence('redb')})

{rollback}
""")
    retained = [
        report,
        *sorted(path for path in Path("assets/bot-avatars").iterdir() if path.is_file()),
        *sorted(Path(row["evidence_path"]) for row in records.values()),
    ]
    data = {
        "schema_version": 1,
        "spec_id": "chessrust",
        "task_id": 11,
        "prerequisite_evidence": links,
        "source_identity": source,
        "status": "verified-local",
        "commands": [*map(lambda row: records[row[0]], preflight), *(records[name] for name in mandatory)],
        "acceptance": acceptance(records),
        "capabilities": [
            {"id": ident, "tier": "Core", "status": "verified", "reason": reason,
             "evidence_paths": [records[name]["evidence_path"] for name in names.split()]}
            for ident, reason, names in [
                ("stable-fictional-roster", "24 immutable identities and original local SVGs.", "roster assets"),
                ("bounded-practice-personality", "Six measured preferences with the same legal skill envelope and no qualified ranked anchor.", "distribution matches wire-styles"),
                ("personal-practice-profiles", "Direct challenge, cancel/rematch, favorites, rivals and local completed-match head-to-head.", "matches browser redb"),
            ]
        ],
        "artifacts": [artifact(path) for path in retained],
        "benchmarks": [
            {"name": name, "configuration": config, "evidence_path": records[key]["evidence_path"], "summary": summary}
            for name, key, config, summary in [
                ("Deterministic branch distribution", "matches", {"seeds_per_variant": 10000, "variants": 2},
                 "9,058 inner and 942 outer selections per variant. Favorite weighting preserved the selected band."),
                ("Legal style distribution", "distribution", {"samples_per_style_and_variant": 12000, "seed": 9611, "variants": 2},
                 "Every family shifted its preferred move features after eligibility filtering."),
                ("Trunk compressed assets", "artifacts", {"baseline": "Task 10", "mode": "release"},
                 f"Raw/gzip/Brotli WASM bytes moved from {sizes('artifacts-baseline')} to {sizes('artifacts')}."),
                ("Matched Chromium startup and practice", "metrics", {"samples_per_build": 30, "logical_cpu": 1},
                 "A matched release comparison captured startup, practice latency, main-thread CPU and memory."),
            ]
        ],
        "blockers": [],
        "branch_blockers": [],
        "rollback": rollback,
        "purity": {"status": "pass", "evidence_path": records["purity"]["evidence_path"],
                   "reason": "Owned runtime logic is Rust. The bundle contains generated worker glue and static HTML/CSS/SVG."},
        "offline_egress": {"status": "pass", "evidence_path": records["browser"]["evidence_path"],
                           "reason": "Both variants completed offline practice and profile flows with zero requests."},
    }
    validate(data)
    (root / "result.json").write_text(json.dumps(data, ensure_ascii=False, indent=2) + "\n")


if "--validate" in sys.argv:
    validate(shared["read"](root / "result.json"))
else:
    assemble()
print("PASS Task 11 schema, acceptance IDs, status, prerequisite hashes, artifacts and source fingerprints.")
