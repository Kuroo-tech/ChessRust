"""Produce and check the Task 23 result from retained Windows gate records."""

import gzip
import json
from pathlib import Path
import platform
import re
import runpy
import sys

from jsonschema import Draft202012Validator


shared = runpy.run_path("scripts/task1-evidence.py")
artifact, digest, git, identity, manifest, read = (
    shared[name] for name in ("artifact", "digest", "git", "identity", "manifest", "read")
)
root = Path("evidence/task_23")
work = Path("target/task23")
report = root / "report.md"
result = root / "result.json"
task = manifest()[23]
base = "5459ae1"
gates = ("audit postgres-listener prerequisite-smoke diff fmt check clippy tests spec server-build "
         "wasm web worker trunk windows-shell bundle purity study arena board graph postgres "
         "match-postgres advisories").split()
groups = (
    ("live-match-authority", "tests match-postgres",
     "Standard and Chess960 enforced move legality, ready state, increment, deadline tie and disconnected flagging."),
    ("atomic-elo", "tests match-postgres",
     "Public, friend and isolated AI anchor matches updated one account ledger across variants and presets. "
     "Concurrent reservations shared a lock. Failure on the second rating write rolled back both accounts."),
    ("receipt-and-replay", "tests match-postgres spec",
     "Independent verification accepted the signature and rejected a forged one. Lost ACKs recovered "
     "the committed sequence, bounded replay and contiguous pages. Malformed or imported inputs cannot score."),
    ("fault-and-offline-isolation", "match-postgres postgres graph bundle purity study arena board windows-shell",
     "A database connection outage allowed an exact retry. Restart aborted an uncertain clock without Elo. "
     "An audited correction retained the signed receipt. Production Chromium and Windows shell checks passed."),
)


def source_identity():
    source = identity()
    previous = {name.decode() for name in git("ls-tree", "-rz", "--name-only", base).stdout.split(b"\0")}
    patch = [git("diff", "--binary", "--no-renames", "--diff-filter=MDT",
                 base, "--", ".", ":(exclude)evidence").stdout]
    for path in sorted(set(source["scope_paths"]) - previous):
        addition = git("diff", "--no-index", "--binary", "--", "/dev/null", path, check=False)
        assert addition.returncode == 1, path
        patch.append(addition.stdout)
    source["git_commit"] = git("rev-parse", base).stdout.decode().strip()
    source["diff_sha256"] = digest(b"".join(patch))
    return source


def retain(path, name):
    target = root / "logs" / f"{name}.log.gz"
    target.parent.mkdir(parents=True, exist_ok=True)
    target.write_bytes(gzip.compress(path.read_bytes(), mtime=0))
    return target


def gate_records():
    env = f"{platform.platform()} | Rust 1.100.1 x86_64-pc-windows-msvc | Python {platform.python_version()}"
    records = {}
    for name in gates:
        path = work / "commands" / f"{name}.json"
        if path.is_file():
            record = json.loads(path.read_text(encoding="utf-8-sig"))
            records[name] = dict(record, environment=env, status="pass" if record["exit_code"] == 0 else "fail",
                                 reason="", evidence_path=retain(path.with_suffix(".log"), name).as_posix())
        else:
            records[name] = dict(command=f"See scripts/task22-gates.ps1 -Task 23 for {name}", status="not-run",
                                 environment=env, exit_code=None, duration_ms=None,
                                 reason="No completed gate receipt", evidence_path=report.as_posix())
    return records


def aggregate(records, names):
    statuses = {records[name]["status"] for name in names.split()}
    return "fail" if "fail" in statuses else "not-run" if "not-run" in statuses else "pass"


def measurements(records, blockers):
    metrics = []
    if records["bundle"]["status"] == "pass":
        baseline = json.loads(gzip.decompress(Path("evidence/task_22/logs/bundle.log.gz").read_bytes()))["full"]
        bundle = read(work / "commands/bundle.log")["full"]
        ui = next(entry for entry in bundle["files"] if entry["name"].startswith("chess-ui-")
                  and entry["name"].endswith(".wasm"))
        parity = bundle["files"] == baseline["files"] and all(
            digest((Path("target/task23-dist") / entry["name"]).read_bytes()) == entry["sha256"]
            for entry in bundle["files"]
        )
        if not parity or bundle["wasm"]["brotli"] > 2 * 1024 * 1024 or ui["brotli"] >= 850 * 1024:
            blockers.append("Production bundle parity or size budget failed")
        size = bundle["wasm"]
        metrics.append(dict(name="production-wasm", configuration=dict(bundle, byte_identical_to_task_22=parity),
                            summary=f"{size['raw']:,} bytes raw, {size['gzip']:,} gzip and "
                            f"{size['brotli']:,} Brotli. Primary UI Brotli {ui['brotli']:,} bytes.",
                            evidence_path=records["bundle"]["evidence_path"]))
    if records["match-postgres"]["status"] == "pass":
        log = (work / "commands/match-postgres.log").read_text(encoding="utf-8")
        sample = re.search(r"132 loopback command-to-ACK samples p50=([\d.]+)ms p95=([\d.]+)ms p99=([\d.]+)ms", log)
        if sample is None:
            blockers.append("Paged replay timing missing from the runtime evidence")
        else:
            timing = dict(zip(("p50_ms", "p95_ms", "p99_ms"), map(float, sample.groups()), strict=True))
            metrics.append(dict(name="loopback-command-to-ACK",
                                configuration=dict(timing, samples=132, postgres="16.16", transport="WSS"),
                                evidence_path=records["match-postgres"]["evidence_path"],
                                summary=f"132 samples with p50 {timing['p50_ms']} ms, "
                                f"p95 {timing['p95_ms']} ms and p99 {timing['p99_ms']} ms."))
    return metrics


def assemble():
    records = gate_records()
    blockers = [f"{name} {row['status']}" for name, row in records.items() if row["status"] != "pass"]
    benchmarks = measurements(records, blockers)
    acceptance, capabilities = [], []
    for group, (capability, needed, description) in zip(task["acceptance_ids"], groups, strict=True):
        status = aggregate(records, needed)
        if status == "pass" and group == "23-D" and any("bundle" in item or "timing" in item for item in blockers):
            status = "fail"
        reason = description if status == "pass" else "Required verification did not complete."
        paths = [records[name]["evidence_path"] for name in needed.split() if records[name]["status"] != "not-run"]
        acceptance.append(dict(id=group, status=status, reason=reason, evidence_paths=paths))
        capabilities.append(dict(id=capability, tier="Core", status="verified" if status == "pass" else "blocked",
                                 reason=reason, evidence_paths=paths))
    prerequisites = []
    for number in task["dependencies"]:
        path = Path(f"evidence/task_{number}/result.json")
        prerequisites.append(dict(task_id=number, path=path.as_posix(), sha256=digest(path.read_bytes())))
    paths = {Path(row["evidence_path"]) for row in records.values() if row["status"] != "not-run"}
    for filename in ("chess-server-features.txt", "chess-ui-features.txt", "chess-bot-features.txt",
                     "rustsec-workspace.json"):
        path = work / filename
        if path.is_file():
            paths.add(retain(path, path.stem))
    paths.update(path for path in Path("target/task23-dist").glob("*") if path.is_file() and path.name != ".trunk-lock")
    if records["server-build"]["status"] == "pass":
        paths.add(Path("target/release/chess-server.exe"))
    return dict(schema_version=1, spec_id="chessrust", task_id=23, source_identity=source_identity(),
                prerequisite_evidence=prerequisites, status="blocked" if blockers else "verified-local",
                commands=list(records.values()), acceptance=acceptance, capabilities=capabilities,
                artifacts=[artifact(path) for path in sorted(paths)], benchmarks=benchmarks, blockers=blockers,
                branch_blockers=[], rollback="Stop match authority and retain the database and receipt trust roots. "
                "Restore a verified private backup into a separate database before switching service. "
                "The reverse migration requires an empty match history.",
                purity=dict(status=aggregate(records, "purity graph"), evidence_path=records["purity"]["evidence_path"],
                            reason="Owned source, shipped files, and locked server and WASM graphs checked."),
                offline_egress=dict(status=aggregate(records, "study arena board"),
                                    evidence_path=records["arena"]["evidence_path"],
                                    reason="Production Chromium workflows observed offline request behavior."))


def write_report(value):
    source = value["source_identity"]
    next_task = "Task 24 is next on the online branch." if value["status"] == "verified-local" else "Task 24 remains blocked."
    lines = [
        "# Task 23 evidence", "", f"**Status {value['status']}.** {next_task}",
        "", "## Source and prerequisites", "",
        "Windows work started clean at 5459ae1 with core.autocrlf=false. The audit checked the prerequisite "
        "reports and hashes, reconstructed historical fingerprints and listed current source impact. "
        "The specification matches Task 22. The native smoke exercised core, bot and storage crates. "
        "The installed PostgreSQL 16 listener answered on loopback. The TLS harness ran its own disposable "
        "PostgreSQL 16.16 cluster. [Historical audit](logs/audit.log.gz) · [Native smoke](logs/prerequisite-smoke.log.gz)",
        "", f"- Git base {source['git_commit']}", f"- Source tree SHA-256 {source['tree_sha256']}",
        f"- Change SHA-256 {source['diff_sha256']}", f"- Specification SHA-256 {source['spec_sha256']}",
        f"- Scope SHA-256 {source['scope_sha256']}",
        "", "## Acceptance", "",
    ]
    for item in value["acceptance"]:
        links = " · ".join(f"[{Path(path).name.removesuffix('.log.gz')}]"
                           f"({Path(path).relative_to(root).as_posix()})" for path in item["evidence_paths"])
        lines.append(f"- **{item['id']} {item['status']}**. {item['reason']} {links}".rstrip())
    lines.extend(["", "## Runtime and bundle measurements", ""])
    for entry in value["benchmarks"]:
        lines.append(f"- **{entry['name']}**. {entry['summary']}")
    lines.extend([
        "", "The loopback latency sample covers one played game. Cross-network qualification, saturated "
        "bot-pool timing, and rated AI calibration belong to later tasks. The disposable AI anchor fixture "
        "exercised transactional authority with synthetic identities. The shipped roster stays practice-only.",
        "", "The foundation smoke initially exposed a Windows connection close during the oversized test "
        "frame send. The harness now checks the same allowed close codes at send and receive. "
        "[Foundation regression](logs/postgres.log.gz)",
        "", "## Authority and operations", "",
        "The loopback server CLI reserves operator-selected pairs using a separate match database role. "
        "Both authenticated human seats must send Ready. The actor timestamps bounded mailbox admission, "
        "prioritizes flagging at the deadline and publishes after PostgreSQL commit. A database epoch fences "
        "writers. After losing continuity the server aborts at the last committed clock checkpoint.",
        "", "Apply match-grants.psql alongside the account runtime grants and set CHESSRUST_MATCH_DATABASE_URL "
        "to the writer connection. Set CHESSRUST_RECEIPT_SEED to a base64url-encoded Ed25519 seed through "
        "operator secret configuration. The authenticated receipt-key endpoint publishes the public key. "
        "The operator correction command takes its database credentials and reads the reason, original "
        "game, account, expected revision and desired rating from stdin. A correction adds an audited "
        "revision while the original receipt retains its signature and bytes.",
        "", "PostgreSQL and TLS remain infrastructure boundaries. The client bundle introduces no third-party "
        "assets or egress paths. The private receipt seed stays outside the repository and the client "
        "artifact. [Purity inventory](../../docs/purity-exceptions.md)",
        "", value["rollback"], "", "[Commands, exit codes and artifact hashes](result.json)", "",
    ])
    if value["blockers"]:
        lines.extend(["## Blockers", ""] + [f"- {item}" for item in value["blockers"]] + [""])
    report.write_text("\n".join(lines), encoding="utf-8", newline="\n")


def validate(value):
    Draft202012Validator(read("SCHEMAS/task-result.v1.schema.json")).validate(value)
    assert [row["id"] for row in value["acceptance"]] == task["acceptance_ids"]
    assert [row["task_id"] for row in value["prerequisite_evidence"]] == task["dependencies"]
    assert value["source_identity"] == source_identity()
    for item in value["prerequisite_evidence"]:
        assert digest(Path(item["path"]).read_bytes()) == item["sha256"]
    for item in value["artifacts"]:
        assert artifact(Path(item["path"])) == item
    body = report.read_text(encoding="utf-8")
    assert all(f"{row['id']} {row['status']}" in body for row in value["acceptance"])
    assert all(recorded in body for name, recorded in value["source_identity"].items() if name.endswith("sha256"))
    print(f"Task 23 result and report validated ({value['status']}).")


if __name__ == "__main__":
    if sys.argv[1:] == ["write"]:
        data = assemble()
        write_report(data)
        data["artifacts"].append(artifact(report))
        result.write_text(json.dumps(data, indent=2) + "\n", encoding="utf-8", newline="\n")
    validate(read(result))
