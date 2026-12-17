"""Stage immutable, scoped testing downloads. Publication is a separate authenticated step."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import tomllib
from zipfile import ZipFile, ZipInfo, ZIP_DEFLATED

from production_graph import graph, cargo


def git(*args):
    return subprocess.check_output(["git", *args], text=True).strip()


def digest(data):
    return hashlib.sha256(data).hexdigest()


def version():
    value = tomllib.loads(Path("Cargo.toml").read_text())["workspace"]["package"]["version"]
    assert re.fullmatch(r"0\.\d+\.\d+", value)
    assert tomllib.loads(Path("src-tauri/Cargo.toml").read_text())["package"]["version"] == value
    assert json.loads(Path("src-tauri/tauri.conf.json").read_bytes())["version"] == value
    for name in ("index", "account", "online"):
        assert f'name="application-version" content="{value}"' in Path(name + ".html").read_text()
    return "v" + value


def add(zip_file, name, data):
    assert name not in zip_file.namelist() and ".." not in Path(name).parts
    zip_file.writestr(ZipInfo(name), data, compress_type=ZIP_DEFLATED, compresslevel=9)


def notices():
    # Include upstream copyright and notice material from the actual locked WASM closure.
    packages = set()
    target = "wasm32-unknown-unknown"
    for component in ("web", "account", "multiplayer"):
        packages |= graph("Cargo.toml", target, "chess-ui", component)
    packages |= graph("Cargo.toml", target, "chess-bot", "web-worker")
    return collect_notices(packages, "Cargo.toml")


def native_notices():
    packages = set()
    for target in ("x86_64-pc-windows-msvc", "x86_64-unknown-linux-gnu", "aarch64-linux-android"):
        packages |= graph("src-tauri/Cargo.toml", target, "chessrust-native")
    return collect_notices(packages, "src-tauri/Cargo.toml")


def collect_notices(packages, path):
    result = {}
    manifest = json.loads(cargo("metadata", "--locked", "--format-version", "1", "--all-features",
                                "--manifest-path", path))
    for pkg in manifest["packages"]:
        if not pkg["source"] or (pkg["name"], pkg["version"], pkg["source"]) not in packages:
            continue
        name = pkg["name"] + "-" + pkg["version"]
        directory = Path(pkg["manifest_path"]).parent
        for file in directory.iterdir():
            if file.is_file() and file.name.upper().startswith(("LICENSE", "COPYING", "NOTICE", "COPYRIGHT", "LICENCE")):
                result[f"licenses/{name}/{file.name}"] = file.read_bytes()
        result[f"licenses/{name}/package.json"] = json.dumps(
            {k: pkg[k] for k in ("name", "version", "authors", "license", "repository")}, indent=2).encode()
    assert len([name for name in result if name.endswith("/package.json")]) == len([p for p in packages if p[2]])
    return result


def inventory(directory, tag, commit):
    files = [p for p in sorted(directory.iterdir()) if p.name not in ("SHA256SUMS", "release-manifest.json")]
    assert files and all(p.is_file() and p.stat().st_size > 0 for p in files)
    manifest = dict(version=tag, source=commit, prerelease=True, assets=[
        dict(name=p.name, bytes=p.stat().st_size, sha256=digest(p.read_bytes())) for p in files])
    meta = directory / "release-manifest.json"
    meta.write_text(json.dumps(manifest, indent=2) + "\n", newline="\n")
    with (directory / "SHA256SUMS").open("w", newline="\n") as f:
        for p in [*files, meta]:
            print(digest(p.read_bytes()), p.name, sep="  ", file=f)


def stage(offline, connected, directory, *, preview=False):
    tag = version()
    commit = git("rev-parse", "HEAD")
    if not preview:
        assert not git("status", "--porcelain")
        assert os.environ["GITHUB_REF"] == "refs/tags/" + tag and os.environ["GITHUB_SHA"] == commit
        assert git("rev-parse", "refs/tags/" + tag + "^{commit}") == commit
    directory.mkdir(parents=True, exist_ok=False)
    common = {p.name: p.read_bytes() for p in map(Path, ("LICENSE", "THIRD_PARTY_NOTICES.md", "docs/testing-release.md"))}
    common["SOURCE.txt"] = f"ChessRust {tag} testing series\n{commit}\n".encode()
    licenses = notices()
    prefix = f"ChessRust-{tag}-"
    for profile, folder in [("web-offline", offline), ("web-connected", connected)]:
        subprocess.run(["node", "scripts/task1-bundles.mjs", "--profile=" + profile[4:], folder], check=True)
        pin = "https://127.0.0.1:8443"
        assert ("online.html" in {file.name for file in folder.iterdir()}) == (profile == "web-connected")
        for html in folder.glob("*.html"):
            page = html.read_text(encoding="utf8")
            assert f'name="application-version" content="{tag[1:]}"' in page
            assert (pin in page) == (profile == "web-connected")
        with ZipFile(directory / (prefix + profile + ".zip"), "x") as bundle:
            for name, data in sorted((common | licenses).items()):
                add(bundle, name, data)
            for file in sorted(folder.iterdir()):
                assert not file.is_symlink()
                add(bundle, "site/" + file.name, file.read_bytes())
    # Keep all corresponding source and build inputs. No local files, database or secrets.
    with ZipFile(directory / (prefix + "self-host-source.zip"), "x") as bundle:
        add(bundle, "SOURCE.txt", common["SOURCE.txt"])
        for name, data in sorted(native_notices().items()):
            add(bundle, "native-" + name, data)
        for path in sorted(git("ls-files", "-z").strip("\0").split("\0")):
            if path.startswith(("evidence/", "docs/audits/")):
                continue
            assert not Path(path).is_symlink()
            add(bundle, path, Path(path).read_bytes())
    for zip_path in directory.glob("*.zip"):
        with ZipFile(zip_path) as bundle:
            assert bundle.testzip() is None
    inventory(directory, tag, commit)


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    for name in ("offline", "connected", "directory"):
        parser.add_argument(name, type=Path)
    parser.add_argument("--preview", action="store_true", help="Local rehearsal only")
    stage(**vars(parser.parse_args()))
