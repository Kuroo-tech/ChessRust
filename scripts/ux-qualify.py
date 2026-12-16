"""Check a packaged Web build against Task 27 measurements and the UX-01 baseline."""
from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys

site, measurements, bundles = map(Path, sys.argv[1:])
baseline = json.loads(Path("evidence/ux_01/result.json").read_text(encoding="utf8"))["baseline_metrics"]
lines = measurements.read_text(encoding="utf8").splitlines()
p95 = json.loads(next(line.removeprefix("Summary ms ") for line in lines if line.startswith("Summary ms ")))
samples = json.loads(next(line[3:] for line in lines if line.startswith("ms {")))
full = json.loads(bundles.read_text(encoding="utf8"))["full"]
for asset in full["files"]:
    path = site / asset["name"]
    assert path.is_file() and sha256(path.read_bytes()).hexdigest() == asset["sha256"], path
budget = full["budget"]
print("Packaged files checked", len(full["files"]))
print("WASM baseline", budget["baseline"])
for name, row in budget["rows"].items():
    print(name, row["status"], row["brotli"], "Brotli bytes,", row["utilizationPercent"], "%",
          "headroom", row["headroom"], "delta", row["delta"]["brotli"])
assert budget["passed"]
for key, limit in [("offline",1000),("paint",100),("ack",150)]:
    count = len(samples[key])
    value = p95[key]["p95"]
    print(key, count, "samples, p95 ms", baseline["p95_ms"][key], "->", round(value,3), "limit", limit)
    assert count >= 30 and value <= limit
for pattern, paths in [
    (r"BEGIN (RSA |EC |OPENSSH )?PRIVATE KEY|ghp_[A-Za-z0-9]{20,}|AKIA[0-9A-Z]{16}",
     [":(exclude)evidence", ":(exclude)scripts", ":(exclude).github/workflows/security.yml"]),
    (r'\bunsafe\s*\{|\bextern\s+"C"', ["crates","src-tauri/src"]),
]:
    assert subprocess.run(["git","grep","-lE",pattern,"--",*paths]).returncode == 1
print("Local security workflow hygiene checks passed. No native or staging claim.")
