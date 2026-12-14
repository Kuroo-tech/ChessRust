"""Inventory the locked shell, including transitive native build inputs."""
import json
import os
from pathlib import Path
import subprocess

def run(*args):
    return subprocess.check_output(args, text=True, encoding="utf8")

flags = ["--manifest-path", "src-tauri/Cargo.toml", "--locked"]
target = "x86_64-pc-windows-msvc"
packages = json.loads(run("cargo", "metadata", *flags, "--format-version", "1",
                          "--filter-platform", target))["packages"]
graph = run("cargo", "tree", *flags, "--target", target, "--edges", "normal,build",
            "--prefix", "none", "--format", "{p}")
selected = {tuple(line.split()[:2]) for line in graph.splitlines()}
names = {name for name, _ in selected}
assert {"tauri", "redb", "chess-store", "chess-core"} <= names
assert not names.intersection({"chess-server", "sqlx", "tauri-plugin-shell", "tauri-plugin-http",
                               "tauri-plugin-fs", "tauri-plugin-updater"})
for p in packages:
    if (p["name"], "v" + p["version"]) in selected:
        print(p["name"], p["version"], p["license"], p["license_file"], p["links"])
        assert p["license"] or p["license_file"] or not p["source"]
print(run("cargo", "tree", *flags, "--target", target, "--edges", "features,no-dev"))
audit = Path(os.environ["CHESSRUST_AUDIT_ROOT"])
tool = next(audit.glob("cargo-audit-*-v0.23.0/cargo-audit.exe"))
db = audit / "advisory-db"
print(run("git", "-C", db, "rev-parse", "HEAD"))
result = subprocess.run([tool, "audit", "--no-fetch", "--db", db, "--json",
                         "-f", "src-tauri/Cargo.lock"], capture_output=True, text=True)
print(result.returncode, result.stdout)
assert result.returncode in (0, 1)
for finding in json.loads(result.stdout)["vulnerabilities"]["list"]:
    assert (finding["advisory"]["id"], finding["package"]["name"], finding["package"]["version"]) == (
        "RUSTSEC-2026-0620", "curve25519-dalek", "4.1.3")
    assert run("rustc", "--version").startswith("rustc 1.100.1 ")
    print("Pinned stable toolchain excludes this version's nightly AVX-512 backend.")
