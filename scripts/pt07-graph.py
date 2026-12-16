"""Show lock-only advisory reachability and prevent accidental SQL backends on client targets."""
import hashlib
import subprocess
import sys
import tomllib
from pathlib import Path

packages = tomllib.loads(Path("Cargo.lock").read_text())["package"]
for name in ["rsa","sqlx-mysql"]:
    entry, = [p for p in packages if p["name"] == name]
    parents = sorted(p["name"] for p in packages
                     if any(dep.split(" ")[0] == name for dep in p.get("dependencies", ())))
    print(name, entry["version"], "lockfile parents", parents)
web = "wasm32-unknown-unknown"
native = ["x86_64-pc-windows-msvc","x86_64-unknown-linux-gnu"]
profiles = [(p, t, []) for p in ["chess-server","chess-connect"] for t in native]
profiles.extend([("chess-ui",web,["--features","web"]), ("chess-bot",web,["--features","web-worker"])])
if "--account" in sys.argv:
    profiles.append(("chess-ui",web,["--features","account"]))
    profiles.append(("chess-ui",web,["--features","multiplayer"]))
for t in [*native,"aarch64-linux-android","x86_64-linux-android"]:
    profiles.append(("shell", t, []))
for name, target, features in profiles:
    flags = ["--manifest-path","src-tauri/Cargo.toml"] if name=="shell" else ["-p",name]
    args = ["cargo","tree","--locked","--target",target,"--edges","normal,build","--prefix","none",
            "--format","{p}",*flags,*features]
    tree = subprocess.check_output(args,text=True)
    names = {line.split()[0] for line in tree.splitlines()}
    assert not names & {"rsa","sqlx-mysql","libsqlite3-sys","sqlx-sqlite"}
    if name == "chess-server":
        assert {"sqlx-postgres","argon2","rustls","ring"} <= names
    else:
        assert not names & {"sqlx","chess-server","argon2"}
    print("curve25519-dalek reachable", "curve25519-dalek" in names)
    rows = sorted(set(" ".join(row.split()[:2]) for row in tree.splitlines()))
    print(name,target,features,len(names),"packages, rsa absent",hashlib.sha256("\n".join(rows).encode()).hexdigest())
