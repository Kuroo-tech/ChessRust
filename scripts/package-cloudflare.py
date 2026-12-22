"""Package a locked Trunk build (cloudflare.html) for Cloudflare Pages with strict CSP."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import shutil
import tomllib

CSP = (
    "default-src 'none'; "
    "script-src 'self' 'wasm-unsafe-eval'; "
    "worker-src 'self'; "
    "style-src 'self' 'unsafe-inline'; "
    "img-src 'self' data:; "
    "connect-src 'self' https://api.chess.com; "
    "manifest-src 'self'; "
    "frame-ancestors 'none'; "
    "base-uri 'none'; "
    "form-action 'none'"
)

HEADERS = f"""/*
  Content-Security-Policy: {CSP}
  X-Content-Type-Options: nosniff
  Referrer-Policy: no-referrer
  X-Frame-Options: DENY
  Permissions-Policy: camera=(), microphone=(), geolocation=(), payment=()
  Cross-Origin-Opener-Policy: same-origin
  Cross-Origin-Embedder-Policy: credentialless

/index.html
  Cache-Control: no-cache

/*.wasm
  Content-Type: application/wasm
  Cache-Control: public, max-age=31536000, immutable

/*.js
  Cache-Control: public, max-age=31536000, immutable

/*.css
  Cache-Control: public, max-age=31536000, immutable

/compat-worker_loader.js
  ! Cache-Control
  Cache-Control: no-cache

/compat-worker.js
  ! Cache-Control
  Cache-Control: no-cache

/compat-worker_bg.wasm
  ! Cache-Control
  Cache-Control: no-cache
"""

REDIRECTS = "/opponents/* /index.html 200\n"


def sha256(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def package(dist: Path, output: Path, verify: bool) -> dict:
    version = tomllib.loads(Path("Cargo.toml").read_text(encoding="utf8"))["workspace"]["package"]["version"]
    if output.exists():
        shutil.rmtree(output)
    output.mkdir(parents=True, exist_ok=True)

    files: dict[str, bytes] = {}

    for pattern in ("chess-ui-*.js", "chess-ui-*.wasm", "opponents-*.css"):
        source, = dist.glob(pattern)
        files[source.name] = source.read_bytes()

    for name in ("compat-worker.js", "compat-worker_bg.wasm", "compat-worker_loader.js"):
        source = dist / name
        if not source.is_file():
            raise FileNotFoundError(f"Missing Trunk worker output: {source}")
        files[name] = source.read_bytes()

    brand = Path("assets/branding")
    hashes = json.loads((brand / "manifest.json").read_text(encoding="utf8"))["sha256"]
    icons = []
    for role, purpose in (("app", "any"), ("maskable", "maskable")):
        for size in (192, 512):
            name = f"{role}-{size}.png"
            data = (brand / name).read_bytes()
            if sha256(data) != hashes[name]:
                raise ValueError(f"Brand asset SHA-256 mismatch: {name}")
            hashed = f"{role}-{size}-{sha256(data)[:20]}.png"
            files[hashed] = data
            icons.append(
                {
                    "src": f"/{hashed}",
                    "sizes": f"{size}x{size}",
                    "type": "image/png",
                    "purpose": purpose,
                }
            )

    manifest_bytes = json.dumps(
        {
            "id": "/",
            "name": "ChessRust",
            "short_name": "ChessRust",
            "version": version,
            "start_url": "/",
            "scope": "/",
            "display": "standalone",
            "theme_color": "#111214",
            "background_color": "#111214",
            "icons": icons,
        }
    ).encode("utf8")
    files["chessrust.webmanifest"] = manifest_bytes

    index = (dist / "index.html").read_text(encoding="utf8")
    modules = re.findall(r'<script type="module">(.*?)</script>', index, re.S)
    if len(modules) != 1:
        raise ValueError(f"Expected exactly 1 inline module script in index.html, found {len(modules)}")
    start_data = modules[0].encode("utf8")
    start_name = f"start-{sha256(start_data)[:20]}.js"
    files[start_name] = start_data

    shell = index.replace(
        f'<script type="module">{modules[0]}</script>',
        f'<script type="module" src="/{start_name}"></script>',
    )
    shell = shell.replace("</head>", '<link rel="manifest" href="/chessrust.webmanifest"></head>')
    # Explicitly avoid sw.js / offline-preview because Cloudflare adds Vary: Accept-Encoding.
    files["index.html"] = shell.encode("utf8")
    files["_headers"] = HEADERS.encode("utf8")
    files["_redirects"] = REDIRECTS.encode("utf8")

    for name, data in files.items():
        (output / name).write_bytes(data)

    if verify:
        verify_site(output, start_name)

    return {
        "files": {name: len(data) for name, data in sorted(files.items())},
        "total_bytes": sum(len(data) for data in files.values()),
    }


def verify_site(output: Path, start_name: str) -> None:
    html = (output / "index.html").read_text(encoding="utf8")
    if "http://" in html or "https://" in html:
        raise ValueError("Packaged index.html must not contain external URLs")
    scripts = re.findall(r"<script\b[^>]*>.*?</script>", html, re.S | re.I)
    expected_tag = f'<script type="module" src="/{start_name}"></script>'
    if scripts != [expected_tag]:
        raise ValueError(f"Unexpected script tags in index.html: {scripts}")

    headers_text = (output / "_headers").read_text(encoding="utf8")
    for required in (
        "connect-src 'self' https://api.chess.com",
        "img-src 'self' data:",
        "Content-Type: application/wasm",
    ):
        if required not in headers_text:
            raise ValueError(f"Missing required header directive: {required}")

    refs = re.findall(r'(?:src|href)="/([^"]+)"', html)
    for ref in refs:
        if not (output / ref).is_file():
            raise ValueError(f"Missing asset referenced by index.html: {ref}")

    loader = (output / "compat-worker_loader.js").read_text(encoding="utf8")
    if "./compat-worker.js" not in loader or not (output / "compat-worker.js").is_file():
        raise ValueError("Worker loader reference mismatch")
    if not (output / "compat-worker_bg.wasm").is_file():
        raise ValueError("Missing compat-worker_bg.wasm")


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("dist", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--verify", action="store_true")
    args = parser.parse_args()
    print(json.dumps(package(args.dist, args.output, args.verify), indent=2))


if __name__ == "__main__":
    main()
