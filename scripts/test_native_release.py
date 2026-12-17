"""Negative tests for the manual native qualification boundary."""
import json
from pathlib import Path
import runpy
import struct
import tempfile
import unittest

q = runpy.run_path("scripts/qualify-native.py")


class Qualification(unittest.TestCase):
    def test_android_load_segments(self):
        check = runpy.run_path("scripts/native-candidate.py")["arm64_alignment"]
        elf = bytearray(64 + 2 * 56)
        elf[:6] = b"\x7fELF\x02\x01"
        struct.pack_into("<HH", elf, 16, 3, 183)
        struct.pack_into("<Q", elf, 32, 64)
        struct.pack_into("<HH", elf, 54, 56, 2)
        with self.assertRaises(ValueError):
            check(elf)
        for i in (64, 120):
            struct.pack_into("<II6Q", elf, i, 1, 0, 0, 16384, 0, 0, 0, 16384)
        self.assertEqual(check(elf), [16384, 16384])
        for addr, alignment in ((16384, 4096), (4096, 16384)):
            struct.pack_into("<II6Q", elf, 120, 1, 0, 0, addr, 0, 0, 0, alignment)
            with self.assertRaises(ValueError):
                check(elf)

    def test_staging(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            base = root / "web"
            base.mkdir()
            tag, rev = "v0.0.2", "a" * 64
            for kind in ("web-offline", "web-connected", "self-host-source"):
                (base / f"ChessRust-{tag}-{kind}.zip").write_bytes(b"test")
            q["release"]["inventory"](base, tag, rev)
            name = f"ChessRust-{tag}-windows-x64-setup.exe"
            data = root / name
            data.write_bytes(b"test")
            meta = dict(platform="windows", source=rev, version=tag[1:], name=name,
                        sha256=q["digest"](b"test"), bytes=4)
            candidate = root / "candidate.json"
            candidate.write_text(json.dumps(meta))
            record = root / "qualification.json"
            review = q["record"](root, tag, rev)
            review.update(reviewer="fixture", evidence="test", environment="fixture")
            record.write_text(json.dumps(review))
            with self.assertRaises(ValueError):
                q["verified"](root, tag, rev)
            review["checks"] = dict.fromkeys(review["checks"], "pass")
            record.write_text(json.dumps(review))
            with self.assertRaises(ValueError):
                q["verified"](root, tag, "b" * 64)
            data.write_bytes(b"swap")
            with self.assertRaises(ValueError):
                q["verified"](root, tag, rev)
            data.write_bytes(b"test")
            output = root / "final"
            q["stage"](base, output, [root], tag, rev)
            self.assertEqual((output / name).read_bytes(), data.read_bytes())
            self.assertIn(name, (output / "SHA256SUMS").read_text())
            for platform in ("android-unsigned", "android"):
                candidate.write_text(json.dumps(dict(meta, platform=platform)))
                with self.assertRaises(ValueError):
                    q["verified"](root, tag, rev)


if __name__ == "__main__":
    unittest.main()
