"""Review a hash-bound native test record and stage a fresh inventory. Never uploads."""
from pathlib import Path
import argparse
import json
import runpy
import shutil
import tempfile

release = runpy.run_path("scripts/testing-release.py")
git, digest = release["git"], release["digest"]
SUFFIX = dict(windows="windows-x64-setup.exe", linux="linux-x64.AppImage", android="android-arm64.apk")
COMMON = "launch reopen offline gameplay library backup picker recovery security performance"
CHECKS = dict(windows="nsis upgrade reinstall uninstall webview2 keyboard mouse disk_full",
              linux="desktop webkitgtk permissions upgrade uninstall keyboard mouse disk_full",
              android="physical_arm64 signature touch rotate back keyboard resume process_death upgrade saf")
CERT = "2b2797c6e62a77bd42b0d6e61ea94051e3cfebab54200a19f1e922aef5dc5400"


def record(directory, tag, source):
    meta = json.loads((directory / "candidate.json").read_bytes())
    platform = meta["platform"]
    if platform not in SUFFIX or platform == "android" and meta.get("certificate_sha256") != CERT:
        raise ValueError("Unknown platform or unapproved Android certificate")
    name = f"ChessRust-{tag}-{SUFFIX[platform]}"
    path = directory / name
    if path.is_symlink() or not path.is_file() or not path.stat().st_size:
        raise ValueError("Invalid native candidate")
    identity = dict(platform=platform, source=source, name=name, version=tag[1:],
                    bytes=path.stat().st_size, sha256=digest(path.read_bytes()))
    if any(meta[key] != value for key, value in identity.items()):
        raise ValueError("Candidate identity or bytes changed")
    gates = (COMMON + " " + CHECKS[platform]).split()
    return dict(**identity, environment="", reviewer="", evidence="", checks=dict.fromkeys(gates, "not-run"))


def verified(directory, tag, source):
    expected = record(directory, tag, source)
    actual = json.loads((directory / "qualification.json").read_bytes())
    for key in ("environment", "reviewer", "evidence"):
        if not isinstance(actual[key], str) or not actual[key].strip():
            raise ValueError("Missing device or test evidence")
        expected[key] = actual[key]
    expected["checks"] = dict.fromkeys(expected["checks"], "pass")
    if actual != expected:
        raise ValueError("Wrong test subject or incomplete native gates")
    return directory / expected["name"]


def stage(base, output, candidates, tag, source):
    # The three ZIPs and original inventory must first match the tag workflow.
    with tempfile.TemporaryDirectory(dir=output.parent) as tmp:
        folder = Path(tmp)
        for suffix in ("web-connected", "web-offline", "self-host-source"):
            archive = base / f"ChessRust-{tag}-{suffix}.zip"
            if archive.is_symlink():
                raise ValueError("Unexpected link")
            shutil.copyfile(archive, folder / archive.name)
        release["inventory"](folder, tag, source)
        for name in ("release-manifest.json", "SHA256SUMS"):
            if (folder / name).read_bytes() != (base / name).read_bytes():
                raise ValueError("Original download inventory mismatch")
        for directory in candidates:
            path = verified(directory, tag, source)
            if (folder / path.name).exists():
                raise ValueError("Duplicate platform")
            shutil.copyfile(path, folder / path.name)
            if digest((folder / path.name).read_bytes()) != record(directory, tag, source)["sha256"]:
                raise ValueError("Candidate changed during staging")
        release["inventory"](folder, tag, source)
        shutil.copytree(folder, output)


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--template", type=Path)
    parser.add_argument("--base", type=Path)
    parser.add_argument("--output", type=Path)
    parser.add_argument("candidates", nargs="*", type=Path)
    args = parser.parse_args()
    tag = release["version"]()
    source = git("rev-parse", "HEAD")
    if git("rev-parse", tag + "^{commit}") != source or git("status", "--porcelain"):
        parser.error("Requires clean tagged checkout")
    if args.template:
        template = record(args.template, tag, source)
        with (args.template / "qualification.json").open("x", encoding="utf8") as f:
            json.dump(template, f, indent=2)
    elif args.base and args.output and args.candidates:
        stage(args.base, args.output, args.candidates, tag, source)
    else:
        parser.error("Use --template DIR or --base DIR --output NEW_DIR CANDIDATE_DIR ...")
