"""Run the same Task 10 fixtures on Linux and a native target adapter."""
import argparse
import json
import os
from pathlib import Path
import runpy
import subprocess

WIRE = runpy.run_path("scripts/task10-wire.py")
ANDROID_PATH = "/data/local/tmp/chessrust-task10-policy"


def outputs(command, cases, env=None):
    child = subprocess.run([*command, "fixed-node"], input="".join(
        json.dumps(job) + "\n" for job in cases), text=True, capture_output=True, check=True, env=env)
    return [json.loads(line) for line in child.stdout.splitlines()]


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("mode", choices=["adb", "wine"])
    parser.add_argument("linux", type=Path)
    parser.add_argument("target", type=Path)
    args = parser.parse_args()
    env = dict(os.environ)
    if args.mode == "adb":
        subprocess.run(["adb", "push", args.target, ANDROID_PATH], check=True)
        subprocess.run(["adb", "shell", "chmod", "700", ANDROID_PATH], check=True)
        subprocess.run(["adb", "shell", "getprop", "ro.build.version.release"], check=True)
        subprocess.run(["adb", "shell", "getprop", "ro.product.cpu.abi"], check=True)
        command = ["adb", "shell", "-T", ANDROID_PATH]
    else:
        env.update(WINEDEBUG="-all", WINEPREFIX=str(Path("target/task10/wine-prefix").resolve()))
        subprocess.run(["wine", "--version"], check=True)
        command = ["wine", str(args.target)]
    cases = WIRE["cases"]()
    try:
        reference = outputs([str(args.linux)], cases)
        actual = outputs(command, cases, env)
        assert len(actual) == len(cases)
        assert all(result["kind"] == "bot_decision" for result in actual)
        assert actual == reference
    finally:
        if args.mode == "adb":
            subprocess.run(["adb", "shell", "rm", "-f", ANDROID_PATH], check=True)
    print(f"{args.mode}: {len(actual)} exact policy decisions matched the Linux reference.")


if __name__ == "__main__":
    main()
