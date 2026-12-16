"""Resolve deployable Cargo profiles. Missing or ambiguous package IDs fail closed."""
import hashlib
import json
from pathlib import Path
import subprocess


def cargo(*args):
    return subprocess.check_output(["cargo", *args], text=True, encoding="utf8")


def graph(manifest, target, package, features=""):
    common = ["--locked", "--manifest-path", manifest]
    if features:
        common.extend(["--features", package + "/" + features])
    metadata = json.loads(cargo("metadata", "--format-version", "1", *common))
    ids = {}
    for pkg in metadata["packages"]:
        if pkg["source"] and not (pkg["license"] or pkg["license_file"]):
            raise ValueError("Missing license for " + pkg["id"])
        ids.setdefault((pkg["name"], pkg["version"]), set()).add(pkg["source"])

    def tree(edges):
        output = cargo("tree", *common, "-p", package, "--target", target, "--edges", edges,
                       "--prefix", "none", "--format", "{p}")
        result = set()
        for line in output.splitlines():
            name, version, *_ = line.split()
            version = version.removeprefix("v")
            sources = ids[name, version]
            if len(sources) != 1:
                raise ValueError(f"Ambiguous source for {name} {version}")
            result.add((name, version, next(iter(sources))))
        if not result:
            raise ValueError("Missing graph for " + target)
        return result
    runtime = tree("normal")
    full = tree("normal,build")
    if not runtime <= full:
        raise ValueError("Incomplete graph for " + target)
    print(package, target, "metadata", len(ids), "normal", len(runtime), "additional build", len(full-runtime))
    directory = Path("target/security-ci")
    directory.mkdir(parents=True, exist_ok=True)
    (directory / f"{package}-{target}-{features or 'default'}.json").write_text(json.dumps({
        "normal": sorted(runtime), "build_only": sorted(full-runtime),
        "metadata": sorted(p["id"] for p in metadata["packages"])
    }, indent=2))
    return full


def production():
    shell = set()
    for target in ("x86_64-pc-windows-msvc", "x86_64-unknown-linux-gnu", "aarch64-linux-android", "x86_64-linux-android"):
        shell |= graph("src-tauri/Cargo.toml", target, "chessrust-native")
    ui = graph("Cargo.toml", "wasm32-unknown-unknown", "chess-ui", "web")
    account = graph("Cargo.toml", "wasm32-unknown-unknown", "chess-ui", "account")
    assert "chess-connect" in {p[0] for p in account}
    assert not {p[0] for p in account} & {"chess-store", "chess-bot"}
    assert "chess-connect" not in {p[0] for p in ui}
    multiplayer = graph("Cargo.toml", "wasm32-unknown-unknown", "chess-ui", "multiplayer")
    assert "chess-connect" in {p[0] for p in multiplayer} and "chess-bot" not in {p[0] for p in multiplayer}
    worker = graph("Cargo.toml", "wasm32-unknown-unknown", "chess-bot", "web-worker")
    server = graph("Cargo.toml", "x86_64-unknown-linux-gnu", "chess-server")
    server |= graph("Cargo.toml", "x86_64-pc-windows-msvc", "chess-server")
    assert not {p[0] for p in ui | account | multiplayer | worker} & {"chess-server", "sqlx", "sqlx-postgres", "argon2", "redb", "tauri", "ring"}
    assert not {p[0] for p in server} & {"leptos", "tauri", "sqlx-sqlite", "libsqlite3-sys", "sqlx-mysql", "rsa", "aws-lc-rs"}
    return shell | ui | account | multiplayer | worker | server


def in_production(package, reachable):
    name, version = package["name"], package["version"]
    source = package.get("source")
    if not source or not source.startswith("registry+"):
        raise ValueError(f"Unverified advisory source for {name} {version}")
    candidates = {s for n,v,s in reachable if n == name and v == version}
    if candidates and source not in candidates:
        raise ValueError(f"Source mismatch for {name} {version}")
    return source in candidates


def assets():
    path = Path("assets/branding")
    hashes = json.loads((path / "manifest.json").read_text())["sha256"]
    expected = {f"{role}-{size}.png" for role in ("app","maskable") for size in (192,512)}
    assert expected <= {icon.name for icon in path.glob("*.png")}
    for icon in path.glob("*.png"):
        assert hashlib.sha256(icon.read_bytes()).hexdigest() == hashes[icon.name], icon
    capability = json.loads(Path("src-tauri/capabilities/offline.json").read_text())
    assert capability["windows"] == ["main"] and capability["local"]
    assert capability["permissions"] == ["allow-local-repository"]
    assert '.commands(&["local_repository"])' in Path("src-tauri/build.rs").read_text()


if __name__ == "__main__":
    assets()
    print("Production union", len(production()))
