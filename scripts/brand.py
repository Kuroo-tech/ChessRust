"""Offline export. Python 3.12, resvg-py==0.5.0. Run from the repository root."""
import argparse
import base64
import hashlib
import json
from pathlib import Path
import re
import struct

import resvg_py

ROOT = Path("assets/branding")
ORANGE, INK, IVORY, DEEP = "#FF7600", "#111214", "#FAF7F0", "#A63D00"
master = (ROOT / "chessrust-mark.svg").read_text().strip()
letters = (ROOT / "lettering.svg").read_text().strip()
path = re.search(' d="([^"]+)"', master)[1]
mark = master[master.index("<path"):master.index("</svg>")].strip()
word = letters[letters.index("<g"):letters.index("</svg>")].strip()
out = {}


def svg(body, width=64):
    return (master[:master.index("<path")].replace("64 64", f"{width} 64") + body + "\n</svg>\n")


def png(data, size):
    result = resvg_py.svg_to_bytes(svg_string=data, width=size, height=size, skip_system_fonts=True)
    assert struct.unpack(">II", result[16:24]) == (size, size)
    return result


def export():
    for name, color, text in [("dark", ORANGE, IVORY), ("light", DEEP, INK),
                              ("mono-ink", INK, INK), ("mono-ivory", IVORY, IVORY)]:
        symbol = mark.replace(ORANGE, color)
        label = word.replace(IVORY, text).replace(ORANGE, color)
        out[f"mark-{name}.svg"] = svg(symbol)
        out[f"lockup-{name}.svg"] = svg(symbol + '\n  <g transform="translate(78 12)">' + label + '</g>', 310)
    bg = f'<rect width="64" height="64" fill="{INK}"/>'
    for role, scale, sizes in [("favicon", .9375, [16, 32, 48]),
                               ("app", .71875, [16, 24, 32, 48, 64, 128, 192, 256, 512]),
                               ("maskable", .59375, [192, 512])]:
        offset = 32 * (1 - scale)
        art = svg(bg + f'<g transform="translate({offset} {offset}) scale({scale})">{mark}</g>')
        out[role + ".svg"] = art
        for size in sizes:
            out[f"{role}-{size}.png"] = png(art, size)
    sizes = [16, 24, 32, 48, 64, 128, 256]
    directory = struct.pack("<HHH", 0, 1, len(sizes))
    payload = b""
    for size in sizes:
        data = out[f"app-{size}.png"]
        directory += struct.pack("<BBBBHHII", size % 256, size % 256, 0, 0, 1, 32,
                                 len(data), 6 + 16 * len(sizes) + len(payload))
        payload += data
    out["chessrust.ico"] = directory + payload
    out["android/drawable/chessrust.xml"] = f"""<vector xmlns:android="http://schemas.android.com/apk/res/android"
    android:width="108dp" android:height="108dp" android:viewportWidth="144" android:viewportHeight="144">
    <group android:translateX="40" android:translateY="40">
        <path android:fillColor="{ORANGE}" android:pathData="{path}"/>
    </group>
</vector>
"""
    out["android/values/colors.xml"] = f'<resources><color name="chessrust_ink">{INK}</color></resources>\n'
    out["android/mipmap-anydpi-v26/ic_launcher.xml"] = """<adaptive-icon xmlns:android="http://schemas.android.com/apk/res/android">
    <background android:drawable="@color/chessrust_ink"/>
    <foreground android:drawable="@drawable/chessrust"/>
</adaptive-icon>
"""


def embed(file, pattern, data):
    source = Path(file).read_text()
    url = "data:image/svg+xml;base64," + base64.b64encode(data.encode()).decode()
    result, count = re.subn(pattern, lambda m: m[1] + url + m[2], source)
    assert count == 1, file
    return result.encode()


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true")
    check = parser.parse_args().check
    export()
    files = {ROOT / name: data.encode() if isinstance(data, str) else data for name, data in out.items()}
    files.update({ROOT / f: (ROOT / f).read_bytes() for f in ("chessrust-mark.svg", "lettering.svg")})
    inventory = dict(author="ChessRust contributors", license="GPL-3.0-or-later",
                     reference="docs/design/references", clearance="Owner review before public use",
                     sha256={p.relative_to(ROOT).as_posix(): hashlib.sha256(b).hexdigest()
                             for p, b in sorted(files.items())})
    files[ROOT / "manifest.json"] = (json.dumps(inventory, indent=2) + "\n").encode()
    files[Path("index.html")] = embed("index.html", r'(<link rel="icon" href=")[^"]*(">)', out["favicon.svg"])
    files[Path("assets/opponents.css")] = embed("assets/opponents.css", r'(--brand-mark: url\(")[^"]*("\))', master)
    for file, data in files.items():
        if check:
            assert file.read_bytes() == data, file
        elif not file.exists() or file.read_bytes() != data:
            file.parent.mkdir(parents=True, exist_ok=True)
            file.write_bytes(data)
    print(len(files), "files verified" if check else "inputs and outputs")
