"""Verify locked Windows and WASM reachability, and record selected licenses and native build surfaces."""
import json
import os
from pathlib import Path
import subprocess
import sys

out = Path(os.environ.get("CHESSRUST_GATE_RUN", "target/task22"))
out.mkdir(exist_ok=True, parents=True)

def cargo(*args):
    return subprocess.run(["cargo", *args], check=True, capture_output=True, text=True).stdout


metadata = json.loads(cargo("metadata", "--format-version", "1", "--locked", "--filter-platform",
                            "x86_64-pc-windows-msvc"))
packages = {(p["name"], p["version"]): p for p in metadata["packages"]}
profiles = [
    ("chess-server", "x86_64-pc-windows-msvc", []),
    ("chess-ui", "wasm32-unknown-unknown", ["--features", "web"]),
    ("chess-bot", "wasm32-unknown-unknown", ["--features", "web-worker"]),
]
reachable = set()
for root, target, features in profiles:
    flags = ["-p", root, "--target", target, "--locked", *features]
    graph = cargo("tree", *flags, "--edges", "normal,build", "--prefix", "none", "--format", "{p}")
    names = {line.split()[0] for line in graph.splitlines() if line}
    reachable.update(names)
    if target == "wasm32-unknown-unknown":
        assert not names & {"chess-server", "sqlx", "sqlx-postgres", "argon2", "redb", "tauri", "ring"}
    else:
        assert {"chess-core", "sqlx-postgres", "argon2", "rustls", "ring"} <= names
        assert not names & {"leptos", "tauri", "sqlx-sqlite", "libsqlite3-sys", "sqlx-mysql", "rsa", "aws-lc-rs"}
        selected = {tuple(line.split()[:2]) for line in graph.splitlines() if line}
        for name, version in sorted(selected):
            package = packages[name, version.removeprefix("v")]
            assert package["license"] or package["license_file"] or not package["source"]
            build = any("custom-build" in target["kind"] for target in package["targets"])
            print(f"{name} {version} | {package['license']} | links={package['links']} | build={build}")
    path = out / f"{root}-features.txt"
    path.write_text(cargo("tree", *flags, "--edges", "features,no-dev"), encoding="utf-8")
    print(f"{root} {target}: {len(names)} reachable packages, {path}")

if sys.argv[1:] == ["--advisories"]:
    audit = Path(os.environ["CHESSRUST_AUDIT_ROOT"])
    executable = next(audit.glob("cargo-audit-*-v0.23.0/cargo-audit.exe"))
    database = audit / "advisory-db"
    check = subprocess.run([executable, "audit", "--no-fetch", "--db", database, "--json", "-f", "Cargo.lock"],
                           capture_output=True, text=True)
    assert check.returncode in (0, 1)
    result = json.loads(check.stdout)
    revision = subprocess.check_output(["git", "-C", database, "rev-parse", "HEAD"], text=True).strip()
    print(f"cargo-audit 0.23.0 exit {check.returncode}, RustSec database {revision}")
    (out / "rustsec-workspace.json").write_text(check.stdout, encoding="utf-8")
    rust = subprocess.check_output(["rustc", "--version"], text=True)
    for item in result["vulnerabilities"]["list"]:
        advisory, package = item["advisory"]["id"], item["package"]
        name, version = package["name"], package["version"]
        if name not in reachable:
            print(f"{advisory} {name} {version}: inactive in the server and production WASM profiles")
        else:
            assert (advisory, name, version) == ("RUSTSEC-2026-0620", "curve25519-dalek", "4.1.3"), item
            assert rust.startswith("rustc 1.100.1 ") and "nightly" not in rust
            print(f"{advisory} {name} {version}: affected AVX-512 requires nightly for this version; pinned stable build")
    for findings in result["warnings"].values():
        for finding in findings:
            print(f"Warning {finding['advisory']['id']}: {finding['package']['name']}")
