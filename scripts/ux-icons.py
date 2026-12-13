"""Check master provenance, packaged icon bytes and mask geometry. Development only."""
from hashlib import sha256
from io import BytesIO
import json
from pathlib import Path
import sys
import xml.etree.ElementTree as ET

from PIL import Image
import resvg_py

root = Path("assets/branding")
site = Path(sys.argv[1])
inventory = json.loads((root / "manifest.json").read_text())["sha256"]
assert set(inventory) == {p.relative_to(root).as_posix() for p in root.rglob("*")
                          if p.is_file() and p.name != "manifest.json"}
for name, digest in inventory.items():
    asset = root / name
    assert sha256(asset.read_bytes()).hexdigest() == digest
    if asset.suffix == ".svg":
        for node in ET.parse(asset).iter():
            assert node.tag.split("}")[-1] in {"svg", "title", "metadata", "g", "path", "rect", "use"}
            for attr, value in node.attrib.items():
                assert not attr.startswith("on") and "url(" not in value
                if attr.endswith("href"):
                    assert value == "#s"
    elif asset.suffix == ".xml":
        ET.parse(asset)
    elif asset.suffix == ".png":
        size = int(asset.stem.split("-")[-1])
        img = Image.open(asset).convert("RGB")
        assert img.size == (size, size)
        if name.startswith("maskable"):
            for y in range(size):
                for x in range(size):
                    if (x+.5-size/2)**2 + (y+.5-size/2)**2 > (.4*size)**2:
                        assert img.getpixel((x,y)) == (17,18,20)
ico = Image.open(root / "chessrust.ico").ico
assert ico.sizes() == {(s,s) for s in (16,24,32,48,64,128,256)}
manifest, = site.glob("*.webmanifest")
icons = json.loads(manifest.read_text())["icons"]
assert len(icons) == 4
for purpose, role in [("any","app"), ("maskable","maskable")]:
    for size in (192,512):
        icon, = [i for i in icons if i["purpose"] == purpose and i["sizes"] == f"{size}x{size}"]
        assert (site / icon["src"][1:]).read_bytes() == (root / f"{role}-{size}.png").read_bytes()
sheet = Image.new("RGB", (620, 440), "#FAF7F0")
for i, variant in enumerate(["dark", "light", "mono-ink", "mono-ivory"]):
    bg = "#111214" if i in (0,3) else "#FAF7F0"
    sheet.paste(bg, (0,i*110,620,(i+1)*110))
    for x, part, width in [(12,"mark",16),(40,"mark",24),(76,"mark",32),(136,"lockup",456)]:
        data = resvg_py.svg_to_bytes(svg_path=str(root / f"{part}-{variant}.svg"), width=width, background=bg)
        im = Image.open(BytesIO(data))
        sheet.paste(im,(x,i*110+(110-im.height)//2))
sheet.save(site.parent / "proof.png")
sheet.convert("L").save(site.parent / "gray.png")
print("Hashes, SVG allowlist, XML, sizes, ICO directory, circle masks and packaged PNGs passed")
