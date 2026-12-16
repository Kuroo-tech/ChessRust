"""Package a locked Trunk release for a dedicated HTTPS origin. No network access."""
import hashlib
import json
from pathlib import Path
import re
import argparse
import tomllib
from urllib.parse import urlsplit

MIME = {".html": "text/html", ".css": "text/css", ".js": "text/javascript",
        ".wasm": "application/wasm", ".webmanifest": "application/manifest+json", ".png": "image/png"}


def sha(data):
    return hashlib.sha256(data).hexdigest()


def package(dist, output, account=None, origin=None, multiplayer=None):
    if multiplayer is not None and account is None:
        raise ValueError("Multiplayer requires the pinned account client")
    if (account is None) != (origin is None):
        raise ValueError("Specify both account and origin, or neither")
    version = tomllib.loads(Path("Cargo.toml").read_text())["workspace"]["package"]["version"]
    files = {}

    def asset(name, extension, data):
        path = f"/{name}-{sha(data)[:20]}.{extension}"
        files[path] = data
        return path

    for pattern in ("chess-ui-*.js", "chess-ui-*.wasm", "opponents-*.css"):
        source, = dist.glob(pattern)
        files["/" + source.name] = source.read_bytes()
    wasm = asset("compat-worker", "wasm", (dist / "compat-worker_bg.wasm").read_bytes())
    glue = (dist / "compat-worker.js").read_bytes()
    assert glue.count(b"'compat-worker_bg.wasm'") == 1
    worker = asset("compat-worker", "js", glue.replace(b"'compat-worker_bg.wasm'", repr(wasm).encode()))
    loader = asset("compat-worker-loader", "js", (dist / "compat-worker_loader.js").read_bytes()
                   .replace(b"./compat-worker.js", worker.encode()))
    brand = Path("assets/branding")
    hashes = json.loads((brand / "manifest.json").read_text())["sha256"]
    icons = []
    for role, purpose in (("app", "any"), ("maskable", "maskable")):
        for size in (192, 512):
            name = f"{role}-{size}.png"
            data = (brand / name).read_bytes()
            if sha(data) != hashes[name]:
                raise ValueError(f"Brand asset mismatch: {name}")
            icons.append(dict(src=asset(role, "png", data), sizes=f"{size}x{size}",
                              type="image/png", purpose=purpose))
    manifest = asset("chessrust", "webmanifest", json.dumps(dict(id="/", name="ChessRust", short_name="ChessRust",
        version=version, start_url="/", scope="/", display="standalone", theme_color="#111214",
        background_color="#111214", icons=icons)).encode())
    index = (dist / "index.html").read_text()
    module, = re.findall('<script type="module">(.*?)</script>', index, re.S)
    start = asset("start", "js", module.encode())
    shell = index.replace(f'<script type="module">{module}</script>', f'<script type="module" src="{start}"></script>')
    if account is not None:
        parsed = urlsplit(origin)
        if (not parsed.hostname or not re.fullmatch(r"[a-z0-9.-]+", parsed.hostname)
                or origin != "https://" + parsed.hostname + (f":{parsed.port}" if parsed.port else "")
                or parsed.port == 443):
            raise ValueError("Expected a canonical HTTPS origin")
        pin = f'<meta id="account-origin" content="{origin}">'
        if multiplayer is not None:
            pin += '<meta id="online-play" content="enabled">'
        shell = shell.replace("</head>", pin + "</head>")
        for name, folder, route in [("account", account, "account"), ("multiplayer", multiplayer, "online")]:
            if folder is None:
                continue
            for pattern in (f"{name}-*.js", f"{name}-*.wasm", f"{name}-*.css", "opponents-*.css"):
                source, = folder.glob(pattern)
                path = "/" + source.name
                data = source.read_bytes()
                if pattern.startswith("opponents") and files.get(path) != data:
                    raise ValueError("Connected and offline clients must share the same design system")
                files[path] = data
            page = (folder / "index.html").read_text()
            boot, = re.findall('<script type="module">(.*?)</script>', page, re.S)
            path = asset(name + "-start", "js", boot.encode())
            page = page.replace(f'<script type="module">{boot}</script>',
                                f'<script type="module" src="{path}"></script>')
            files[f"/{route}.html"] = page.replace("</head>", pin + "</head>").encode()
    files["/index.html"] = shell.replace("</head>",
        f'<link rel="manifest" href="{manifest}">'
        f'<meta id="offline-preview" content="{loader}"></head>').encode()
    protocol = Path("crates/chess-core/src/worker.rs").read_text(encoding="utf8")
    pins = dict(re.findall(r'pub const (VERSION|ENGINE_VERSION|EVAL_VERSION): .*? = "?([^";]+)', protocol))
    assert len(pins) == 3
    template = Path("pwa/sw.js").read_bytes()
    release = dict(compat=pins, files=[dict(path=path, bytes=len(data), sha256=sha(data),
                   mime=MIME[Path(path).suffix]) for path, data in sorted(files.items())])
    release["id"] = sha(json.dumps(release).encode() + template)
    files["/sw.js"] = b"const RELEASE = " + json.dumps(release).encode() + b";\n" + template
    output.mkdir(exist_ok=True, parents=True)
    if any(p.is_symlink() or not p.is_file() or "/" + p.name not in files for p in output.iterdir()):
        raise ValueError("Use an empty destination or rebuild the same release")
    for path, data in files.items():
        (output / path[1:]).write_bytes(data)
    assert {"/" + p.name for p in output.iterdir()} == set(files), "Use an empty destination"
    return release


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("dist", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--account", type=Path)
    parser.add_argument("--multiplayer", type=Path)
    parser.add_argument("--origin")
    print(json.dumps(package(**vars(parser.parse_args()))))
