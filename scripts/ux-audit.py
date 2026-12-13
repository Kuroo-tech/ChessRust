"""Validate supplemental design links, task IDs and immutable local receipts."""
import hashlib
import json
from pathlib import Path
import re
import subprocess

design = Path("docs/design")
roadmap = (design / "implementation-roadmap.md").read_text(encoding="utf8")
canonical = json.loads(Path("TASKS/tasks_manifest.json").read_text(encoding="utf8"))
assert [task["id"] for task in canonical["tasks"]] == list(range(1, 31))
for i in range(1, 11):
    key = f"UX-{i:02}"
    path = design / (key + ".md")
    assert f"({path.name})" in roadmap
    expected = [f"{key}-{letter}" for letter in "ABCD"]
    task = path.read_text(encoding="utf8")
    assert re.findall(r"^- \[ \] (UX-\d\d-[A-D])", task, re.MULTILINE) == expected
    assert "Blockers, performance and recovery" in task
    receipt = Path(f"evidence/ux_{i:02}/result.json")
    if not receipt.exists():
        continue
    result = json.loads(receipt.read_text(encoding="utf8"))
    assert result["id"] == key and result["spec_id"] == "chessrust"
    assert [a["id"] for a in result["acceptance"]] == expected
    assert (receipt.parent / "report.md").is_file()
    if result["status"] == "verified-local":
        assert all(a["status"] == "pass" for a in result["acceptance"])
    for base, group in ((Path("."), "prerequisites"), (receipt.parent, "artifacts")):
        for name, digest in result[group].items():
            path = base / name
            assert path.resolve().is_relative_to(base.resolve()) and not path.is_symlink()
            assert hashlib.sha256(path.read_bytes()).hexdigest() == digest, path
    tree = subprocess.check_output(["git", "rev-parse", result["commit"] + "^{tree}"]).decode().strip()
    assert tree == result["tree"]
    print(key, result["status"], len(result["artifacts"]), "artifact digests verified")
print("30 canonical IDs, 10 supplementary UX tasks and 40 criteria checked")
