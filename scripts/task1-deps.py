"""Record actual locked per-target/profile Cargo dependency and license graphs."""
import json
import re
import subprocess
from collections import Counter
from pathlib import Path

CLIENT = "wasm32-unknown-unknown"
HOST = "x86_64-unknown-linux-gnu"
TAURI = ["--manifest-path", "src-tauri/Cargo.toml"]
PROFILES = {
    "wasm-ui": (CLIENT, [], "chess-ui", "web"),
    "wasm-worker": (CLIENT, [], "chess-bot", "web-worker,pgn-spike"),
    "native-rules": (HOST, [], "chess-core", "pgn-spike"),
    "native-redb": (HOST, [], "chess-store", "native"),
    "server-tls": (HOST, [], "chess-server", ""),
    "server-postgres": (HOST, [], "chess-server", "postgres-spike"),
    "shell-linux": (HOST, TAURI, "chessrust-native", ""),
    "shell-windows": ("x86_64-pc-windows-msvc", TAURI, "chessrust-native", ""),
    "shell-android-arm": ("aarch64-linux-android", TAURI, "chessrust-native", ""),
    "shell-android-emulator": ("x86_64-linux-android", TAURI, "chessrust-native", ""),
}
NATIVE_OR_SERVER = {"redb", "ring", "rustls", "sqlx", "sqlx-postgres", "chess-server",
                    "chessrust-native", "tauri", "webkit2gtk"}
DEP_PATTERN = re.compile(r"^([\w-]+) v(\S+)")


def cargo(args):
    return subprocess.run(["cargo", *args], check=True, capture_output=True, text=True).stdout


def main():
    destination = Path("evidence/task_1/deps")
    destination.mkdir(exist_ok=True, parents=True)
    inventories = {}
    for profile, (target, manifest, root, features) in PROFILES.items():
        # Qualified feature names select that package in workspace metadata.
        qualified = ",".join(f"{root}/{feature}" for feature in features.split(",") if feature)
        flags = ["--no-default-features", *(["--features", qualified] if qualified else [])]
        metadata = json.loads(cargo(["metadata", "--format-version", "1", "--locked",
                                     *manifest, *flags]))
        index = {(p["name"], p["version"]): p for p in metadata["packages"]}
        tree_args = ["tree", "-p", root, "--target", target, "--locked", *manifest, *flags]
        dev = profile in {"native-redb", "server-postgres"}
        tree = cargo([*tree_args, "-e", "features" if dev else "features,no-dev"])
        (destination / f"{profile}.txt").write_text(tree)
        deps = cargo([*tree_args, "-e", "normal,build,dev" if dev else "normal,build", "--prefix", "none"])
        normal = cargo([*tree_args, "-e", "normal", "--prefix", "none"])
        normal_names = {m.group(1) for line in normal.splitlines() if (m := DEP_PATTERN.match(line))}
        if profile.startswith("wasm-"):
            assert not normal_names & NATIVE_OR_SERVER, (profile, normal_names & NATIVE_OR_SERVER)
        if profile.startswith("server"):
            assert "ring" in normal_names
            assert "sqlx" not in normal_names
            assert not normal_names & {"aws-lc-rs", "openssl", "leptos", "webkit2gtk", "sqlx-sqlite"}
        packages = []
        for name, version in sorted({m.groups() for line in deps.splitlines()
                                     if (m := DEP_PATTERN.match(line))}):
            p = index[name, version]
            assert p["license"] or p["license_file"] or p["source"] is None, (profile, name)
            packages.append({
                "name": name, "version": version, "license": p["license"],
                "license_file": p["license_file"], "rust_version": p["rust_version"],
                "source": p["source"], "links": p["links"],
                "build_script": any("custom-build" in t["kind"] for t in p["targets"]),
                "normal_graph": name in normal_names,
            })
        declared_normal_links = sorted(p["name"] for p in packages if p["links"] and p["normal_graph"])
        counts = Counter(p["name"] for p in packages)
        inventories[profile] = {"target": target, "features": features, "packages": packages,
                                "declared_normal_links": declared_normal_links,
                                "duplicate_names": sorted(n for n, total in counts.items() if total > 1)}
        print(profile, len(packages), "packages;", "declared normal-graph links:", declared_normal_links)

    (destination / "inventory.json").write_text(json.dumps(inventories, indent=2) + "\n")


if __name__ == "__main__":
    main()
