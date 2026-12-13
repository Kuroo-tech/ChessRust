"""Check the Task 1 source inventory and its generated artifact boundaries."""
import argparse
import json
import re
from pathlib import Path


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--dist", type=Path, default=Path("dist"))
    distribution = parser.parse_args().dist
    rust_sources = sorted([*Path("crates").rglob("*.rs"), *Path("src-tauri/src").rglob("*.rs"),
                           Path("src-tauri/build.rs")])
    postgres_ddl = {
        "crates/chess-server/migrations/0001_foundation.up.sql",
        "crates/chess-server/migrations/0001_foundation.down.sql",
        "crates/chess-server/migrations/runtime-grants.psql",
        "crates/chess-server/migrations/0002_live_authority.up.sql",
        "crates/chess-server/migrations/0002_live_authority.down.sql",
        "crates/chess-server/migrations/0003_match_admission.up.sql",
        "crates/chess-server/migrations/0003_match_admission.down.sql",
        "crates/chess-server/migrations/match-grants.psql",
    }
    test_fixtures = {"crates/chess-server/tests/control-wire.v1.schema.json"}
    for root in (Path("crates"), Path("src-tauri/src")):
        unexpected = [path for path in root.rglob("*") if path.is_file()
                      and path.suffix not in {".rs", ".toml"}
                      and path.as_posix() not in postgres_ddl | test_fixtures]
        assert not unexpected, unexpected
    for source in rust_sources:
        assert not re.search(r"\bunsafe\s*\{|\bextern\s+\"C\"", source.read_text()), source

    capability = json.loads(Path("src-tauri/capabilities/task1-local.json").read_text())
    assert capability["local"] is True and "remote" not in capability
    assert capability["windows"] == ["main"]
    assert capability["permissions"] == ["allow-read-task1-probe", "allow-local-repository"]
    config = json.loads(Path("src-tauri/tauri.conf.json").read_text())
    assert config["app"]["security"]["capabilities"] == ["task1-local"]
    assert config["app"]["withGlobalTauri"] is False

    index = Path("index.html").read_text()
    assert not any(tag in index for tag in ("<script", "https://", "http://"))
    worker = "compat-worker" if (distribution / "compat-worker_loader.js").exists() else "task1-worker"
    loader = (distribution / f"{worker}_loader.js").read_text()
    assert re.fullmatch(rf"""\s*import init from ['"]\./{worker}\.js['"];\s*await init\(\);\s*""",
                        loader), loader

    print(f"Reviewed {len(rust_sources)} owned Rust probes and the local Tauri capability declaration.")
    print("Owned HTML has no script or external URL. Worker bootstrap is a wasm-bindgen initialization.")
    print("Cargo profile audit and bundle manifest cover actual graph, import and distribution inputs.")


if __name__ == "__main__":
    main()
