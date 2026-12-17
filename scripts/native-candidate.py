"""Bind one native candidate to its tested revision. This never grants release approval."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import tomllib
from zipfile import ZipFile


def run(*args):
    return subprocess.check_output(args, text=True).strip()


def package(platform, file, out):
    head = run("git", "rev-parse", "HEAD")
    config = json.loads(Path("src-tauri/tauri.conf.json").read_bytes())
    version = config["version"]
    if os.getenv("GITHUB_ACTIONS") == "true":
        assert head == os.environ["GITHUB_SHA"]
        if os.environ["GITHUB_REF_TYPE"] == "tag":
            assert os.environ["GITHUB_REF_NAME"] == "v" + version
    assert version == tomllib.loads(Path("Cargo.toml").read_text())["workspace"]["package"]["version"]
    assert version == tomllib.loads(Path("src-tauri/Cargo.toml").read_text())["package"]["version"]
    assert file.is_file() and not file.is_symlink()
    data = file.read_bytes()
    extra = {}
    if platform == "windows":
        assert data[:2] == b"MZ" and file.name.endswith("_x64-setup.exe")
        suffix = "windows-x64-setup.exe"
        scope = "NSIS install, WebView2 journey, reinstall and uninstall on runner"
    elif platform == "linux":
        assert data[:5] == b"\x7fELF\x02" and data[8:11] == b"AI\x02"
        assert int.from_bytes(data[18:20], "little") == 62
        suffix = "linux-x64.AppImage"
        scope = "AppImage cold and reopen under Xvfb"
    else:
        signed = platform == "android"
        suffix = "android-arm64.apk" if signed else "android-arm64-UNSIGNED.apk"
        with ZipFile(file) as apk:
            assert apk.testzip() is None
            libraries = [n for n in apk.namelist() if n.startswith("lib/") and n.endswith(".so")]
            assert "lib/arm64-v8a/libchessrust_shell.so" in libraries
            assert all(n.startswith("lib/arm64-v8a/") for n in libraries)
        sdk = Path(os.environ["ANDROID_HOME"]) / "build-tools"
        build = max((d for d in sdk.iterdir() if d.name.replace(".", "").isdigit()),
                    key=lambda d: tuple(map(int, d.name.split("."))))
        badging = run(build / "aapt", "dump", "badging", file)
        for prop, val in [("name", config["identifier"]), ("versionName", version),
                          ("versionCode", config["bundle"]["android"]["versionCode"])]:
            assert f"{prop}='{val}'" in badging.splitlines()[0], prop
        extra["android"] = [line for line in badging.splitlines()
                            if line.startswith(("package:", "sdkVersion:", "targetSdkVersion:", "native-code:"))]
        assert "sdkVersion:'24'" in badging
        if signed:
            output = run(build / "apksigner", "verify", "--verbose", "--print-certs", file)
            digests = [line.split(": ")[-1] for line in output.splitlines() if "certificate SHA-256 digest:" in line]
            assert digests == [os.environ["TESTING_CERT_SHA256"].lower()]
            extra["certificate_sha256"] = digests[0]
        scope = "ABI, version and " + ("testing signature only" if signed else "ZIP only. Unsigned, cannot install")
    out.mkdir(parents=True, exist_ok=False)
    name = f"ChessRust-v{version}-{suffix}"
    record = dict(platform=platform, version=version, source=head, name=name, bytes=len(data),
                  sha256=hashlib.sha256(data).hexdigest(), automated=scope,
                  qualification="unqualified", **extra)
    shutil.copyfile(file, out / name)
    (out / "candidate.json").write_text(json.dumps(record, indent=2) + "\n", newline="\n")
    print(json.dumps(record))


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("platform", choices=["windows", "linux", "android", "android-unsigned"])
    parser.add_argument("file", type=Path)
    parser.add_argument("out", type=Path)
    package(**vars(parser.parse_args()))
