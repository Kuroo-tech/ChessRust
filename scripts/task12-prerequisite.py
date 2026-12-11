import runpy
import sys
from pathlib import Path
a = runpy.run_path("scripts/task10-prerequisite.py")
git, read, digest, inventory, fingerprint, is_spec = (a[k] for k in ("git","read","digest","inventory","fingerprint","is_spec"))
def verify_direct_reports():
    for number in a["manifest"][12]["dependencies"]:
        path = Path(f"evidence/task_{number}/report.md")
        receipts = []
        for task in (number, number + 1):
            result = Path(f"evidence/task_{task}/result.json")
            if result.exists():
                receipts.extend(entry for entry in read(result)["artifacts"] if entry["path"] == str(path))
        assert receipts and all(a["shared"]["artifact"](path) == entry for entry in receipts)
        print(f"Task {number} report: {receipts[0]['sha256']}")

if "--reports-only" in sys.argv:
    verify_direct_reports()
    sys.exit(0)

head = git("rev-parse","HEAD").stdout.decode().strip()
assert git("branch","--show-current").stdout.strip() == b"work"
assert not git("status","--porcelain").stdout
git("merge-base","--is-ancestor","e389290",head)
print("Clean work",head)
revisions = a["snapshots"] | {10:"c918648",11:"e389290"}
pending = set(a["manifest"][12]["dependencies"])
seen = set()
while pending:
    n = min(pending)
    pending.remove(n)
    seen.add(n)
    r = read(f"evidence/task_{n}/result.json")
    a["validator"].validate(r)
    assert r["task_id"] == n and r["spec_id"] == "chessrust"
    assert r["status"] in {"verified-local","accepted-with-disabled-capabilities"}
    assert [x["id"] for x in r["acceptance"]] == a["manifest"][n]["acceptance_ids"]
    assert all(x["status"] == "pass" for x in r["acceptance"])
    assert [x["task_id"] for x in r["prerequisite_evidence"]] == a["manifest"][n]["dependencies"]
    for dep in r["prerequisite_evidence"]:
        t = dep["task_id"]
        assert dep["path"] == f"evidence/task_{t}/result.json"
        assert digest(Path(dep["path"]).read_bytes()) == dep["sha256"]
        if t not in seen:
            pending.add(t)
    report = f"evidence/task_{n}/report.md"
    assert Path(report).read_text().startswith(f"# Task {n}")
    retained = 0
    for art in r["artifacts"]:
        p = Path(art["path"])
        if p.is_file() and a["shared"]["artifact"](p) == art:
            retained += 1
        else:
            assert str(p).startswith(("target/","dist/")), p
    s = r["source_identity"]
    if n in revisions:
        rev = revisions[n]
        historical = {p:digest(git("show",f"{rev}:{p}").stdout) for p in inventory(rev)}
    elif n in (2,3,4):
        historical = read(f"evidence/task_{n+1}/logs/prerequisite-paths.json")
    else:
        print(n, "schema, closure and", retained, "retained hashes pass; Task 1 identity verified by retained prerequisite receipt")
        continue
    assert set(historical)==set(s["scope_paths"]) <= inventory(head)
    entries = [{"path":p,"mode":"0664" if n>=7 else ("0644" if is_spec(p) or p.startswith("tools/") else "0600"),"sha256":sha} for p,sha in sorted(historical.items())]
    assert fingerprint(entries)==s["scope_sha256"], n
    assert fingerprint([x for x in entries if is_spec(x["path"])])==s["spec_sha256"], n
    changed = sorted(p for p,sha in historical.items() if digest(Path(p).read_bytes()) != sha)
    print(n,"scope",s["scope_sha256"],"spec",s["spec_sha256"],"retained",retained)
    print("  Changed inputs:",changed)
    if n==11:
        assert not changed and set(historical)==inventory(head)
