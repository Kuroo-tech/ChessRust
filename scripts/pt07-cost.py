"""Local isolated WASM dependency probes. These are not estimates of inlining into chess-ui."""
import hashlib
import json
import subprocess
import sys
import tomllib
from pathlib import Path

lock = tomllib.loads(Path("Cargo.lock").read_text())
root = Path("target/pt07-measure")
(root / "src").mkdir(exist_ok=True, parents=True)
versions = {p["name"]: p["version"] for p in lock["package"]}
(root / "Cargo.toml").write_text(f"""
[workspace]
[package]
name="measure"
version="0.0.0"
edition="2024"
[lib]
crate-type=["cdylib"]
[dependencies]
wasm-bindgen="={versions['wasm-bindgen']}"
serde={{version="={versions['serde']}",features=["derive"]}}
serde_json="={versions['serde_json']}"
web-sys={{version="={versions['web-sys']}",features=["Request","RequestInit","RequestMode","RequestRedirect","Headers"]}}
[profile.release]
lto="fat"
codegen-units=1
opt-level="z"
strip="symbols"
""")
base = """use wasm_bindgen::prelude::*;
#[wasm_bindgen]
pub fn length(value: &str) -> usize {value.len()}
"""
transport = """
#[wasm_bindgen]
pub fn prepare() -> Result<web_sys::Request, JsValue> {
    let init = web_sys::RequestInit::new();
    init.set_mode(web_sys::RequestMode::SameOrigin);
    init.set_redirect(web_sys::RequestRedirect::Error);
    let req = web_sys::Request::new_with_str_and_init("/ready", &init)?;
    req.headers().set("accept", "application/json")?;
    Ok(req)
}
"""
codec = """
#[derive(serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
struct Wire { version: u32, label: String }
#[wasm_bindgen]
pub fn roundtrip(value: &str) -> Option<String> {
    let wire: Wire = serde_json::from_str(value).ok()?;
    serde_json::to_string(&wire).ok()
}
"""
for name, extra in [("base",""), ("request",transport), ("request+json",transport+codec)]:
    (root / "src/lib.rs").write_text(base + extra)
    subprocess.run(["cargo","build","--offline","--release","--target","wasm32-unknown-unknown"], cwd=root, check=True)
    subprocess.run([sys.argv[1],"--target","web","--out-dir","out","target/wasm32-unknown-unknown/release/measure.wasm"], cwd=root, check=True)
    path = root / "out/measure_bg.wasm"
    compressed = subprocess.check_output(["node","-e",
        "process.stdout.write(require('node:zlib').brotliCompressSync(require('node:fs').readFileSync(process.argv[1])))",str(path)])
    print(json.dumps(dict(probe=name, raw=path.stat().st_size, brotli=len(compressed),
                          sha256=hashlib.sha256(path.read_bytes()).hexdigest())))
