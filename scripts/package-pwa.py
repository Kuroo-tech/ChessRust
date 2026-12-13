"""Package a locked Trunk release for a dedicated HTTPS origin. No network access."""
import hashlib
import json
from pathlib import Path
import re
import struct
import sys
import zlib

MIME = {".html": "text/html", ".css": "text/css", ".js": "text/javascript",
        ".wasm": "application/wasm", ".webmanifest": "application/manifest+json", ".png": "image/png"}


def sha(data):
    return hashlib.sha256(data).hexdigest()


def icon(size):
    # Original two-tone rook on a dark square.
    def chunk(tag, data):
        return struct.pack(">I", len(data)) + tag + data + struct.pack(">I", zlib.crc32(tag + data))

    def pixel(x, y):
        rook = (4 <= x < 12 and (5 <= y < 7 or 3 <= y < 5 and x % 3 != 0)
                or 6 <= x < 10 and 7 <= y < 11 or 4 <= x < 12 and 11 <= y < 13)
        return bytes.fromhex("ffd799" if rook else "162638")

    data = b"".join(b"\0" + b"".join(pixel(x * 16 // size, y * 16 // size)
                                   for x in range(size)) for y in range(size))
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", size, size, 8, 2, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(data, 9)) + chunk(b"IEND", b""))


def package(dist, output):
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
    icons = [{"src": asset("rook", "png", icon(n)), "sizes": f"{n}x{n}", "type": "image/png"} for n in (192, 512)]
    manifest = asset("chessrust", "webmanifest", json.dumps(dict(id="/", name="ChessRust", short_name="ChessRust",
        start_url="/", scope="/", display="standalone", theme_color="#162638",
        background_color="#162638", icons=icons)).encode())
    index = (dist / "index.html").read_text()
    module, = re.findall('<script type="module">(.*?)</script>', index, re.S)
    start = asset("start", "js", module.encode())
    shell = index.replace(f'<script type="module">{module}</script>', f'<script type="module" src="{start}"></script>')
    files["/index.html"] = shell.replace('<link rel="icon" href="data:,">',
        f'<link rel="icon" href="{icons[0]["src"]}"><link rel="manifest" href="{manifest}">'
        f'<meta id="offline-preview" content="{loader}">').encode()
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
    print(json.dumps(package(*map(Path, sys.argv[1:]))))
