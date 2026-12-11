"""Check Git diffs and whitespace in new implementation files before a first commit."""
import subprocess
from pathlib import Path


def main():
    for flags in ((), ("--cached",)):
        subprocess.run(["git", "diff", *flags, "--check"], check=True)
    result = subprocess.check_output(["git", "ls-files", "-z", "--others", "--exclude-standard"])
    preexisting = {"AGENTS.md", "README.md", "docs.md"}
    for path in sorted(Path(p.decode()) for p in result.split(b"\0") if p):
        if path.name in preexisting or path.parts[0] in {"CONTRACTS", "SCHEMAS", "TASKS", "tools", "evidence"}:
            continue
        checked = subprocess.run(["git", "diff", "--no-index", "--check", "/dev/null", path],
                                 capture_output=True)
        if checked.returncode not in (0, 1) or checked.stdout or checked.stderr:
            raise SystemExit((checked.stdout + checked.stderr).decode())
    print("Working tree, staged diff and new implementation whitespace checks passed.")


if __name__ == "__main__":
    main()
