"""Assemble the local Windows Task 24 gates with the human pilot explicitly deferred."""
from collections import defaultdict
import csv
import gzip
import json
from pathlib import Path
import platform
import re
import runpy

from jsonschema import Draft202012Validator


shared = runpy.run_path("scripts/task1-evidence.py")
artifact, digest, git, identity, manifest, read = (
    shared[name] for name in ("artifact", "digest", "git", "identity", "manifest", "read")
)
task = manifest()[24]
root = Path("evidence/task_24")
work = Path("target/task24")
logs = root / "logs"
report = root / "report.md"
result = root / "result.json"
environment = f"{platform.platform()} | Rust 1.100.1 x86_64-pc-windows-msvc | Python {platform.python_version()}"
gates = ("audit postgres-listener installed-sql prerequisite-smoke diff fmt check clippy tests spec "
         "server-build wasm web worker trunk windows-shell bundle purity study arena-initial arena-baseline "
         "arena-retry0 arena board graph postgres match-postgres admission-postgres advisories "
         "fixture-build fixture-clippy bots capacity-retry0 capacity soak").split()
historical = {
    "installed-sql": "Installed cluster required credentials. SQL exercises used disposable PostgreSQL 16.16 clusters.",
    "arena-initial": "Earlier cross-tab recovery timeout. Comparison run and repeat succeeded.",
    "arena-retry0": "Timed out waiting for the practice resignation control. Repeated the unchanged suite.",
    "capacity-retry0": "Handshake timeout during connection ramp. Repeated with bounded retry on connection timeout.",
}


def source_identity():
    source = identity()
    assert source["spec_sha256"] == read("evidence/task_23/result.json")["source_identity"]["spec_sha256"]
    assert source["git_commit"].startswith("85dcb44")
    tracked = set(git("ls-tree", "-rz", "--name-only", "HEAD").stdout.decode().split("\0"))
    patch = [git("diff", "--binary", "--no-renames", "HEAD", "--", ".", ":(exclude)evidence").stdout]
    for name in sorted(set(source["scope_paths"]) - tracked):
        item = git("diff", "--no-index", "--binary", "--", "/dev/null", name, check=False)
        assert item.returncode == 1
        patch.append(item.stdout)
    source["diff_sha256"] = digest(b"".join(patch))
    return source


def gate_records():
    logs.mkdir(exist_ok=True, parents=True)
    records = {}
    for name in gates:
        path = work / "commands" / f"{name}.json"
        command = json.loads(path.read_text(encoding="utf-8-sig"))
        target = logs / f"{name}.log.gz"
        target.write_bytes(gzip.compress(path.with_suffix(".log").read_bytes(), mtime=0))
        status = "pass" if command["exit_code"] == 0 else "fail"
        assert status == "pass" or name in historical, name
        records[name] = dict(command, environment=environment, status=status,
                             reason=historical.get(name, ""), evidence_path=target.as_posix())
    return records


def summarize(label):
    raw = (work / f"{label}.txt.gz").read_bytes()
    (logs / f"{label}.txt.gz").write_bytes(raw)
    metrics = defaultdict(list)
    for row in gzip.decompress(raw).decode().splitlines():
        name, sample = row.split()
        metrics[name].append(int(sample))
    # One sequential human command stream per phase. Ingress-to-reply includes
    # admission, the mailbox and delivery of the assembled ACK to the dispatcher.
    metrics["actor_to_reply_us"] = [
        end - queue for end, queue in zip(metrics["ingress_ack_us"], metrics["queue_us"], strict=True)
    ]
    data = {}
    for key, values in metrics.items():
        ordered = sorted(values)
        data[key] = dict(n=len(values), maximum=max(values))
        for p in (50, 95, 99):
            data[key][f"p{p}"] = ordered[(len(values)*p + 99)//100 - 1]
    assert data["wss_us"]["n"] == data["actor_commit_us"]["n"]
    return data


def measurements():
    bundle = read(work / "commands/bundle.log")["full"]
    baseline = json.loads(gzip.decompress(Path("evidence/task_23/logs/bundle.log.gz").read_bytes()))["full"]
    assert bundle == baseline and bundle["wasm"]["brotli"] <= 2 * 1024 * 1024
    for item in bundle["files"]:
        assert artifact(Path("target/task24-dist") / item["name"])["sha256"] == item["sha256"]
    timings = {phase: summarize(phase) for phase in ("idle", "saturated")}
    text = (work / "commands/soak.log").read_text()
    match = re.search(r"saturated (\d+) cycles completed in ([\d.]+) seconds", text)
    assert match and float(match[2]) >= 1800
    assert timings["saturated"]["occupied_slots"]["maximum"] == 4
    assert timings["saturated"]["nodes"]["n"] == int(match[1]) * 4
    with (work / "resources.csv").open(encoding="utf-8-sig") as stream:
        rows = list(csv.DictReader(stream))
    (logs / "resources.csv.gz").write_bytes(gzip.compress((work / "resources.csv").read_bytes(), mtime=0))
    resources = dict(peak_working_set_bytes=max(int(row["peak_bytes"]) for row in rows),
                     cpu_s=float(rows[-1]["cpu_s"].replace(",", ".")), samples=len(rows))
    return [
        dict(name="production-wasm", configuration=bundle["wasm"], evidence_path="evidence/task_24/logs/bundle.log.gz",
             summary="Every production file matches Task 23. Combined Brotli size is 1,103,606 bytes."),
        dict(name="local-bullet-pool", configuration=dict(cpu="Intel Core i5-12450H", postgres="16.16",
             slots=4, interval_s=12, cycles=int(match[1]), duration_s=float(match[2]), timings=timings, **resources),
             summary="Human WSS bullet play with periodic simultaneous native Standard and Chess960 fixture turns. "
                     "The synthetic policy tests provide no human calibration observations.",
             evidence_path="evidence/task_24/logs/soak.log.gz"),
        dict(name="human-capacity", configuration=dict(sockets=100, games=50, moves=300),
             summary="Loopback human bullet games through authenticated WSS. Two accounts per game and signed receipts.",
             evidence_path="evidence/task_24/logs/capacity.log.gz"),
    ]


def assemble():
    source = source_identity()
    records = gate_records()
    metrics = measurements()
    blocker = ("No approved staging or consented human pilot. Zero qualified anchors. "
               "Section 4.6 requires a qualified set for Core ranked AI.")
    acceptance = []
    capabilities = []
    for id_, (name, status, keys, reason) in zip(task["acceptance_ids"], [
        ("human-queue", "pass", "admission-postgres tests", "Distinct account matching, duplicate sessions, cancellation, expiry, requeue, settings and guest casual checks passed."),
        ("friend-invites", "pass", "admission-postgres match-postgres", "Private confirmation, expiry, revocation, concurrent redemption, Chess960 terms and signed shared Elo passed."),
        ("ranked-ai", "not-run", "bots admission-postgres soak", "Local fixture execution and practice fallback passed. " + blocker),
        ("eligibility-and-load", "pass", "admission-postgres bots capacity soak match-postgres", "Human and anchor limits, self-match prevention, cross-mode locks, failure, cancellation, human traffic and pool saturation passed locally."),
    ], strict=True):
        paths = [records[key]["evidence_path"] for key in keys.split()]
        acceptance.append(dict(id=id_, status=status, reason=reason, evidence_paths=paths))
        capabilities.append(dict(id=name, tier="Core", status="verified" if status == "pass" else "blocked",
                                 reason=reason, evidence_paths=paths))
    capabilities.extend([
        dict(id="native-executor-fixture", tier="Core", status="verified",
             reason="Isolated native execution and failure path only.", evidence_paths=[records["bots"]["evidence_path"]]),
        dict(id="human-calibration-pilot", tier="Core", status="not-evaluated",
             reason="Deferred by owner. No consented population, authorized staging or human results.",
             evidence_paths=[report.as_posix()]),
        dict(id="live-ranked-ai-admission", tier="Core", status="disabled-with-reason",
             reason="Practice-only fallback verified. Disabled Core capability blocks acceptance.",
             evidence_paths=[records["admission-postgres"]["evidence_path"]]),
    ])
    pilot = dict(command="Task 24 consented human pilot on authorized staging", status="not-run",
                 exit_code=None, duration_ms=None, environment=environment, reason=blocker, evidence_path=report.as_posix())
    prerequisites = []
    for number in task["dependencies"]:
        path = Path(f"evidence/task_{number}/result.json")
        prerequisites.append(dict(task_id=number, path=path.as_posix(), sha256=digest(path.read_bytes())))
    paths = [report, Path("target/release/chess-server.exe"), work / "fixture.exe", *sorted(logs.glob("*.gz"))]
    paths.extend(path for path in Path("target/task24-dist").glob("*") if path.is_file() and path.name != ".trunk-lock")
    return dict(schema_version=1, spec_id="chessrust", task_id=24, status="blocked",
                source_identity=source, prerequisite_evidence=prerequisites,
                commands=[*records.values(), pilot], acceptance=acceptance, capabilities=capabilities,
                benchmarks=metrics, artifacts=[artifact(path) for path in paths], blockers=[blocker], branch_blockers=[],
                rollback="Quiesce and back up before reversing migration 3. Preserve official rating events and receipts. Discard fixture clusters.",
                purity=dict(status="pass", evidence_path=records["purity"]["evidence_path"],
                            reason="Rust-only engine and orchestration, restricted PostgreSQL and TLS boundaries, isolated fixture executable."),
                offline_egress=dict(status="pass", evidence_path=records["arena"]["evidence_path"],
                                    reason="Production Chromium arena, board and study passed with zero unauthorized requests."))


if __name__ == "__main__":
    value = assemble()
    validator = Draft202012Validator(read("SCHEMAS/task-result.v1.schema.json"))
    validator.validate(value)
    assert [item["id"] for item in value["acceptance"]] == task["acceptance_ids"]
    assert [item["task_id"] for item in value["prerequisite_evidence"]] == task["dependencies"]
    assert all(item["id"] in report.read_text(encoding="utf-8") for item in value["acceptance"])
    assert all(Path(item["evidence_path"]).is_file() for item in value["commands"])
    assert source_identity() == value["source_identity"]
    result.write_bytes((json.dumps(value, ensure_ascii=False, indent=2) + "\n").encode())
    validator.validate(read(result))
    print("Validated Task 24 blocked status, report, manifest, fingerprints and", len(value["artifacts"]), "artifacts")
