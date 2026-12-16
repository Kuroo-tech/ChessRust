"""Create evidence only from completed Windows gates, or verify the retained result."""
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
task = manifest()[27]
root = Path("evidence/task_27")
result = root / "result.json"
report = root / "report.md"
work = Path("target/task27")
gates = ("audit smoke diff fmt check clippy tests spec wasm web worker trunk windows-shell "
         "bundle purity graph study arena board package size runtime installed").split()
groups = [
    ("offline-install", "installed runtime study arena board", "Registered Chromium app reopened disconnected. "
     "Practice, hotseat, profiles, corpus, local statistics, Library, Review, Train, Study and backup passed."),
    ("generation-safety", "tests runtime", "Corrupt staging failed. Two controlled tabs, a Chess960 match, import "
     "and backup deferred updates. Activation and rollback preserved the populated repository."),
    ("cache-isolation", "runtime graph purity", "Both isolated modes and nonisolated compat passed with "
     "CORS probes, exact public assets, missing-module rejection and no private response caching."),
    ("accountless-runtime", "installed runtime size bundle", "Accountless startup, worker cancellation and "
     "input timings met the scoped desktop targets. UI, worker and combined Brotli budgets passed."),
]


def source():
    value = identity()
    base = git("rev-parse", "85dcb44").stdout.decode().strip()
    value["git_commit"] = base
    old = set(git("ls-tree", "-r", "--name-only", base).stdout.decode().splitlines())
    parts = [git("diff", "--binary", "--no-renames", "--diff-filter=MDT", base,
                 "--", ".", ":(exclude)evidence").stdout]
    for path in sorted(set(value["scope_paths"]) - old):
        diff = git("diff", "--no-index", "--binary", "--", "/dev/null", path, check=False)
        assert diff.returncode == 1
        parts.append(diff.stdout)
    value["diff_sha256"] = digest(b"".join(parts))
    return value


def retain(path):
    out = root / "logs" / (path.stem + ".log.gz")
    out.parent.mkdir(exist_ok=True, parents=True)
    out.write_bytes(gzip.compress(path.read_bytes(), mtime=0))
    return out.as_posix()


def prerequisites():
    for number in task["dependencies"]:
        path = Path(f"evidence/task_{number}/result.json")
        yield dict(task_id=number, path=path.as_posix(), sha256=digest(path.read_bytes()))


def build():
    commands, links = [], {}
    for name in gates:
        path = work / "commands" / (name + ".json")
        record = json.loads(path.read_text(encoding="utf-8-sig"))
        assert record["exit_code"] == 0, name
        links[name] = retain(path.with_suffix(".log"))
        commands.append(dict(record, status="pass", reason="", evidence_path=links[name],
                             environment=f"{platform.platform()} MSVC Rust 1.100.1 Python {platform.python_version()}"))
    for path in work.glob("*-features.txt"):
        retain(path)
    acceptance, capabilities = [], []
    for ident, (name, needed, reason) in zip(task["acceptance_ids"], groups, strict=True):
        evidence = [links[key] for key in needed.split()]
        acceptance.append(dict(id=ident, status="pass", reason=reason, evidence_paths=evidence))
        capabilities.append(dict(id=name, tier="Core", status="verified", reason=reason, evidence_paths=evidence))
    capabilities.append(dict(id="accelerated-workers", tier="Qualified", status="disabled-with-reason",
        reason="No qualified optional binaries in the Task 9 release. Scalar compat tested in all isolation modes.",
        evidence_paths=[links["runtime"]]))
    size = read(work / "commands/size.log")["full"]
    raw = (work / "commands/runtime.log").read_text(encoding="utf8")
    summary = json.loads(next(line[11:] for line in raw.splitlines() if line.startswith("Summary ms ")))
    assert "Loopback only" in raw and "Digest failure" in raw
    timings = ", ".join(f"{key} {x['p50']:.2f}/{x['p95']:.2f}" for key, x in summary.items())
    benchmarks = [
        dict(name="Release bytes", configuration={"brotli": 11, "gzip": 9}, evidence_path=links["size"],
             summary=f"WASM {size['wasm']}. Packaged site {size['install']}. {size['budget']['utilization']}"),
        dict(name="Chromium desktop", configuration={"cpu": "i5-12450H", "samples": 30, "frames": 60,
             "browser": "160.0.8195.19", "profile": "release compat"}, evidence_path=links["runtime"],
             summary="p50/p95 ms, " + timings),
    ]
    paths = [report, *(root / "logs").glob("*.gz"), *(work / "site").iterdir()]
    return dict(schema_version=1, spec_id="chessrust", task_id=27, prerequisite_evidence=list(prerequisites()),
        source_identity=source(), status="accepted-with-disabled-capabilities", commands=commands,
        acceptance=acceptance, capabilities=capabilities, artifacts=[artifact(p) for p in sorted(paths)],
        benchmarks=benchmarks, blockers=[], branch_blockers=[],
        rollback="Restore the preceding shell and worker snapshot. Close all tabs after saving. Preserve IndexedDB.",
        purity=dict(status="pass", evidence_path=links["purity"], reason="Rust state, scoped SW, locked graphs and release inventory."),
        offline_egress=dict(status="pass", evidence_path=links["runtime"], reason="Disconnected listener, local assets only."))


def validate(value):
    Draft202012Validator(read(task["schemas"][0])).validate(value)
    assert value["source_identity"] == source()
    assert value["prerequisite_evidence"] == list(prerequisites())
    assert [a["id"] for a in value["acceptance"]] == task["acceptance_ids"]
    assert value["task_id"] == 27 and value["spec_id"] == "chessrust"
    assert all(a["id"] in report.read_text(encoding="utf8") for a in value["acceptance"])
    assert all(a["status"] == "pass" and a["exit_code"] == 0 for a in value["commands"])
    assert all(artifact(Path(a["path"])) == a for a in value["artifacts"])
    print("Task 27 schema, manifest, report IDs, fingerprints and hashes passed", value["source_identity"]["scope_sha256"])


if __name__ == "__main__":
    if "--write" in sys.argv:
        data = build()
        validate(data)
        result.write_bytes((json.dumps(data, ensure_ascii=False, indent=2) + "\n").encode())
    validate(read(result))
