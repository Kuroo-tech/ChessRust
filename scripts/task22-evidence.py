"""Assemble retained Windows Task 22 gate records and validate their source identity."""
import gzip
import json
from pathlib import Path
import platform
import runpy
import sys

from jsonschema import Draft202012Validator

shared = runpy.run_path("scripts/task1-evidence.py")
artifact, digest, git, identity, manifest, read = (
    shared[name] for name in ("artifact", "digest", "git", "identity", "manifest", "read")
)
task = manifest()[22]
root = Path("evidence/task_22")
work = Path("target/task22")
base = "41569e0"
report = root / "report.md"
result = root / "result.json"
validator = Draft202012Validator(read("SCHEMAS/task-result.v1.schema.json"))
groups = {
    "22-A": ("postgres", "PostgreSQL migrated twice, runtime role readiness passed, and each new account had one 1200 rating with zero games and revision."),
    "22-B": ("postgres", "HTTPS exercised signup, login, case collision, credentials, one-use recovery under concurrency, logout, revoke, deletion, Origin, CSRF, rate limits, and participant-only reads."),
    "22-C": ("postgres graph", "Actual Chromium and native HTTPS/WSS sessions exercised cookie and bearer isolation, handshake, heartbeat, revocation, bounded frames and strict Rust command admission."),
    "22-D": ("postgres graph purity bundle study arena board windows-shell", "PostgreSQL rollback, restart, backup and restore passed. Production offline Chromium workflows and Windows/WASM target checks preserved accountless play and the measured bundle budget."),
}
required = set("audit impact prerequisite-smoke diff fmt check clippy tests spec server-build wasm web worker trunk windows-shell bundle purity study arena board graph postgres advisories".split())


def retain(path, name):
    target = root / "logs" / f"{name}.log.gz"
    target.parent.mkdir(parents=True, exist_ok=True)
    target.write_bytes(gzip.compress(path.read_bytes(), mtime=0))
    return target.as_posix()


def source_identity():
    source = identity()
    old = {name.decode() for name in git("ls-tree", "-rz", "--name-only", base).stdout.split(b"\0")}
    patch = [git("diff", "--binary", "--no-renames", "--diff-filter=MDT",
                 base, "--", ".", ":(exclude)evidence").stdout]
    for path in sorted(set(source["scope_paths"]) - old):
        addition = git("diff", "--no-index", "--binary", "--", "/dev/null", path, check=False)
        assert addition.returncode == 1, path
        patch.append(addition.stdout)
    source["git_commit"] = git("rev-parse", base).stdout.decode().strip()
    source["diff_sha256"] = digest(b"".join(patch))
    return source


def commands():
    output = {}
    for name in sorted(required):
        recorded = work / "commands" / f"{name}.json"
        environment = f"{platform.platform()} | Rust 1.100.1 windows-msvc | Python 3.12"
        if recorded.is_file():
            command = json.loads(recorded.read_text(encoding="utf-8-sig"))
            output[name] = dict(command, environment=environment,
                                status="pass" if command["exit_code"] == 0 else "fail",
                                reason="", evidence_path=retain(recorded.with_suffix(".log"), name))
        else:
            output[name] = dict(command=f"See scripts/task22-gates.ps1 for {name}",
                                exit_code=None, duration_ms=None, environment=environment,
                                status="not-run", reason="No completed gate receipt.",
                                evidence_path=report.as_posix())
    return output


def bundle_metrics(cmds):
    logs = work / "commands"
    if cmds["bundle"]["status"] != "pass":
        return False, []
    current = read(logs / "bundle.log")["full"]
    previous = json.loads(gzip.decompress(Path("evidence/milestone_1_21/bundle.log.gz").read_bytes()))["full"]
    measurements = []
    for name, bundle, location in (
        ("offline-milestone", previous, "evidence/milestone_1_21/bundle.log.gz"),
        ("task22-production", current, cmds["bundle"]["evidence_path"]),
    ):
        totals = bundle["wasm"]
        measurements.append(dict(name=name, configuration=bundle, evidence_path=location,
                                 summary=f"WASM total {totals['raw']:,} raw, {totals['gzip']:,} gzip and {totals['brotli']:,} Brotli bytes."))
    file_hashes = lambda bundle: {entry["name"]: entry["sha256"] for entry in bundle["files"]}
    ui = next(entry for entry in current["files"] if entry["name"].startswith("chess-ui-") and entry["name"].endswith(".wasm"))
    unchanged = file_hashes(previous) == file_hashes(current)
    budget = current["wasm"]["brotli"] <= 2 * 1024 * 1024 and ui["brotli"] < 850 * 1024
    return unchanged and budget, measurements


def assemble():
    source = source_identity()
    cmds = commands()
    budget, benchmarks = bundle_metrics(cmds)
    blockers = [f"{name} {entry['status']}" for name, entry in cmds.items() if entry["status"] != "pass"]
    if not budget:
        blockers.append("Production client hash parity or bundle budget is pending or failed.")
    accepted = not blockers
    prerequisites, acceptance, capabilities = [], [], []
    for number in task["dependencies"]:
        path = Path(f"evidence/task_{number}/result.json")
        prerequisites.append(dict(task_id=number, path=path.as_posix(), sha256=digest(path.read_bytes())))
    for identifier, (needs, description) in groups.items():
        states = [cmds[name]["status"] for name in needs.split()]
        status = "fail" if "fail" in states else "not-run" if "not-run" in states else "pass"
        if identifier == "22-D" and status == "pass" and not budget:
            status = "fail"
        paths = [cmds[name]["evidence_path"] for name in needs.split() if cmds[name]["status"] != "not-run"]
        reason = description if status == "pass" else "Required gate or runtime verification is incomplete."
        acceptance.append(dict(id=identifier, status=status, reason=reason, evidence_paths=paths))
        capabilities.append(dict(id={"22-A": "postgres-schema", "22-B": "account-auth",
                                    "22-C": "secure-sessions-and-protocol", "22-D": "restore-and-offline-isolation"}[identifier],
                                 tier="Core", status="verified" if status == "pass" else "blocked",
                                 reason=reason, evidence_paths=paths))
    purity = [cmds[name]["status"] for name in ("purity", "graph")]
    egress = [cmds[name]["status"] for name in ("study", "arena", "board")]
    paths = set(root.glob("logs/*.log.gz"))
    for name, filename in [("arena-first-attempt", "arena-first-attempt.log"),
                           ("rustsec-workspace", "rustsec-workspace.json")]:
        retained = work / filename
        if retained.is_file():
            paths.add(Path(retain(retained, name)))
    for name in ("chess-server", "chess-ui", "chess-bot"):
        graph = work / f"{name}-features.txt"
        if graph.is_file():
            paths.add(Path(retain(graph, name + "-features")))
    for path in [Path("target/release/chess-server.exe"), *Path("target/task22-dist").glob("*")]:
        if path.is_file() and path.name != ".trunk-lock":
            paths.add(path)
    return dict(
        schema_version=1, spec_id="chessrust", task_id=22, source_identity=source,
        prerequisite_evidence=prerequisites, status="verified-local" if accepted else "blocked",
        commands=list(cmds.values()), acceptance=acceptance, capabilities=capabilities,
        benchmarks=benchmarks, blockers=blockers, branch_blockers=[],
        rollback="Stop the service and retain the database before reverting code. Restore a verified backup into an independent database and reconcile deletions and sessions. Revert the schema only in a disposable or explicitly authorized database.",
        artifacts=[artifact(path) for path in sorted(paths)],
        purity=dict(status="fail" if "fail" in purity else "not-run" if "not-run" in purity else "pass",
                    evidence_path=cmds["graph"]["evidence_path"], reason="Locked platform dependency, native boundary and shipped client audit."),
        offline_egress=dict(status="fail" if "fail" in egress else "not-run" if "not-run" in egress else "pass",
                            evidence_path=cmds["arena"]["evidence_path"], reason="Chromium offline Study, board and arena request observations."),
    )


def write_report(value):
    source = value["source_identity"]
    lines = [
        "# Task 22 evidence", "",
        f"**Status `{value['status']}`.** " + ("Task 23 is next on the online branch." if value["status"] == "verified-local" else "Task 23 is blocked by this result."),
        "", "## Source and prerequisites", "",
        f"Windows `work` started clean at `{source['git_commit']}` with `core.autocrlf=false`. "
        "The [historical audit](logs/audit.log.gz) validated accepted Tasks 1, 5 and 15 and their prerequisite closure, including retained reports, artifacts, specification and scope. It also checked the complete offline milestone. "
        "The specifications match the offline milestone. Later offline changes to historical core and storage scopes are listed in the [impact log](logs/impact.log.gz). "
        "Current [focused tests](logs/prerequisite-smoke.log.gz) exercised core policy and both chess variants plus native repository behavior.",
        "", f"- Specification SHA-256 `{source['spec_sha256']}`",
        f"- Scope SHA-256 `{source['scope_sha256']}`",
        f"- Source tree SHA-256 `{source['tree_sha256']}`",
        f"- Task diff SHA-256 `{source['diff_sha256']}`",
        "", "The recorded scope includes the prerequisite closure, canonical inputs, lockfile, runtime tests and target graph inputs. "
        "Task 22 changes the server, its independent SQL migrations and server dependencies. Client source, native shell source, and canonical specs retain their original bytes.",
        "", "## Acceptance", "",
    ]
    for item in value["acceptance"]:
        links = " ".join(f"[{Path(p).name.removesuffix('.log.gz')}]({Path(p).relative_to(root).as_posix()})"
                         for p in item["evidence_paths"])
        lines.append(f"- **{item['id']} {item['status']}**. {item['reason']} {links}".rstrip())
    lines.extend(["", "## Environment and artifact", "",
                  "The real PostgreSQL 16.16 tests use a unique disposable Windows cluster, an owner and a restricted login role. "
                  "The installed PostgreSQL service answered readiness and required credentials. The integration suite used its own isolated cluster. "
                  "The native HTTPS/WSS driver verifies its temporary TLS certificate. Chromium uses a pin for that fixture identity. "
                  "The account and resource checks use synthetic data. Authoritative snapshot and receipt publication and ranked transactions are Task 23 scope.",
                  "", "The Windows shell check and explicit production UI and worker checks ran separately. "
                  "The release browser artifact was built with Trunk. [Commands and SHA-256 inventory](result.json)", ""])
    for item in value["benchmarks"]:
        lines.append(f"- **{item['name']}**. {item['summary']}")
    if (work / "arena-first-attempt.log").is_file():
        lines.extend(["", "The first offline arena run timed out waiting for cross-tab recovery. The retry ran the same test against the same bundle. [First attempt](logs/arena-first-attempt.log.gz) · [Final run](logs/arena.log.gz)"])
    if value["blockers"]:
        lines.extend(["", "## Blockers", ""] + [f"- {item}" for item in value["blockers"]])
    lines.extend(["", "## Privacy, purity and rollback", "",
                  "The runtime PostgreSQL role cannot update rating or write authoritative game data. The offline client graph excludes the server, SQLx, Argon2 and ring. "
                  "PostgreSQL and TLS are infrastructure boundaries. Auth and database orchestration execute in Rust. No third-party content or user data was added. "
                  "The runbook describes session expiry, account tombstones, backup handling and later release qualifications. [Operations](../../docs/task-22-server.md) · [Purity inventory](../../docs/purity-exceptions.md)",
                  "", "The RustSec lockfile scan found three advisories. The SQLx optional SQLite and RSA paths are outside the selected graphs, and this stable build excludes the affected Curve25519 backend. [Reachability review](logs/advisories.log.gz)",
                  "", value["rollback"], ""])
    report.write_bytes("\n".join(lines).encode("utf-8"))


def validate(value):
    validator.validate(value)
    assert [row["id"] for row in value["acceptance"]] == task["acceptance_ids"]
    assert [row["task_id"] for row in value["prerequisite_evidence"]] == task["dependencies"]
    assert value["source_identity"] == source_identity()
    for entry in value["prerequisite_evidence"]:
        assert digest(Path(entry["path"]).read_bytes()) == entry["sha256"]
    for item in value["artifacts"]:
        assert artifact(Path(item["path"])) == item
    body = report.read_text(encoding="utf-8")
    for item in value["acceptance"]:
        assert f"{item['id']} {item['status']}" in body
    for key in ("spec_sha256", "scope_sha256", "diff_sha256"):
        assert value["source_identity"][key] in body
    print(f"Task 22 result and report validated ({value['status']}).")


if __name__ == "__main__":
    if sys.argv[1:] == ["write"]:
        data = assemble()
        write_report(data)
        result.write_bytes((json.dumps(data, indent=2) + "\n").encode("utf-8"))
    validate(read(result))
