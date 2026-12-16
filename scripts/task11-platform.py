"""Cross-check all roster worker styles on the locked Windows and Android binaries."""
import json
import os
from pathlib import Path
import runpy
import subprocess
import sys

legacy = runpy.run_path("scripts/task10-platform.py")
wire = legacy["WIRE"]
styles = ("aggressive", "defensive", "tactical", "positional", "endgame", "unorthodox")
jobs = [
    wire["request"](variant, fen=fen, style=style, counter=index + 1)
    for variant, fen in (("standard", wire["WIRE"]["START"]),
                         ("chess960", "bqnnrkrb/pppppppp/8/8/8/8/PPPPPPPP/BQNNRKRB w GEge - 0 1"))
    for index, style in enumerate(styles)
]
for job in jobs:
    wire["SCHEMA"].validate(job)

mode, linux, target = sys.argv[1:]
remote = "/data/local/tmp/chessrust-task11-policy"
if mode == "wasm":
    from playwright.sync_api import sync_playwright

    lab = wire["browser_lab"]()
    with lab["serve"](Path(target)) as url, sync_playwright() as p, wire["NativeWire"](linux, "fixed-node") as native:
        browser = p.chromium.launch(executable_path="/usr/bin/chromium" if Path("/usr/bin/chromium").exists() else None)
        page = browser.new_page()
        page.goto(url)
        wire["open_worker"](page, lab)
        for job in jobs:
            reference = native(job)
            response = wire["browser_job"](page, job)
            wire["SCHEMA"].validate(response)
            assert response["kind"] == reference["kind"] == "bot_decision"
            for field in ("action", "policy_version", "nodes", "completed_depth", "partial_fallback", "losing_streak"):
                assert response["payload"][field] == reference["payload"][field]
            print(json.dumps({"variant": job["payload"]["search"]["variant"],
                              "style": job["payload"]["options"]["style"], "decision": response["payload"]["action"]}))
        browser.close()
    sys.exit(0)
if mode == "adb":
    subprocess.run(["adb", "push", target, remote], check=True)
    subprocess.run(["adb", "shell", "chmod", "700", remote], check=True)
    subprocess.run(["adb", "shell", "getprop", "ro.build.version.release"], check=True)
    subprocess.run(["adb", "shell", "getprop", "ro.product.cpu.abi"], check=True)
    command = ["adb", "shell", "-T", remote]
    env = None
else:
    subprocess.run(["wine", "--version"], check=True)
    command = ["wine", target]
    env = {**os.environ, "WINEDEBUG": "-all",
           "WINEPREFIX": str(Path("target/task10/wine-prefix").resolve())}
try:
    expected = legacy["outputs"]([linux], jobs)
    actual = legacy["outputs"](command, jobs, env)
    assert actual == expected and len(actual) == len(jobs)
    for job, response in zip(jobs, actual):
        wire["SCHEMA"].validate(response)
        assert response["kind"] == "bot_decision"
        print(json.dumps({"variant": job["payload"]["search"]["variant"],
                          "style": job["payload"]["options"]["style"], "decision": response["payload"]["action"]}))
finally:
    if mode == "adb":
        subprocess.run(["adb", "shell", "rm", "-f", remote], check=True)
