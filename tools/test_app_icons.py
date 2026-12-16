"""Check the shipped tokapen artwork without requiring a local renderer."""
import hashlib
import json
from pathlib import Path
import struct
import unittest
import xml.etree.ElementTree as ET

ART = Path(__file__).resolve().parents[1] / "assets/app-icon"
MASTER = ART / "photocraft.svg"
THEME = "ai.storyteller.photocraft"


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


class AppIcons(unittest.TestCase):
    def check_png(self, data, size):
        self.assertTrue(data.startswith(b"\x89PNG\r\n\x1a\n"))
        self.assertEqual(struct.unpack_from(">II", data, 16), (size, size))
        self.assertTrue(data.endswith(b"IEND\xaeB\x60\x82"))

    def test_navy_wing_and_sky_wordmark(self):
        for name, source in (("icon", MASTER), ("logo", ART / "logo.svg"), ("mascot", ART / "mascot.svg")):
            with self.subTest(name=name):
                root = ET.parse(source)
                chick = root.find(f".//*[@id='toka-{name}-chick']")
                self.assertIsNotNone(chick)
                self.assertEqual(chick.get("fill"), "#1C3D60")
                for part in ("down", "wing"):
                    shape = chick.find(f"./*[@id='toka-{name}-{part}']")
                    self.assertIsNotNone(shape)
                    self.assertEqual(shape.get("fill", chick.get("fill")), "#1C3D60")
                if name == "logo":
                    for letter in "pen":
                        self.assertEqual(root.find(f".//*[@id='toka-logo-{letter}']").get("fill"), "#4099C8")

    def test_platform_assets(self):
        for path in (ART / "photocraft-small.svg", ART / "hicolor/scalable/apps" / f"{THEME}.svg"):
            self.assertEqual(path.read_bytes(), MASTER.read_bytes())
        for size in (16, 24, 32, 48, 64, 128, 256, 512):
            png = ART / f"hicolor/{size}x{size}/apps/{THEME}.png"
            self.check_png(png.read_bytes(), size)
        self.check_png((ART / "photocraft-nightly.png").read_bytes(), 256)
        for name in ("photocraft", "photocraft-nightly"):
            self.check_png((ART / f"{name}-1024.png").read_bytes(), 1024)
        for suffix in (".ico", ".icns", "-1024.png"):
            self.assertNotEqual(digest(ART / f"photocraft{suffix}"), digest(ART / f"photocraft-nightly{suffix}"))

    def test_windows_icons(self):
        sizes = (16, 20, 24, 32, 40, 48, 64, 128, 256)
        for name in ("photocraft.ico", "photocraft-nightly.ico"):
            data = (ART / name).read_bytes()
            self.assertEqual(data[:6], struct.pack("<HHH", 0, 1, len(sizes)))
            for i, size in enumerate(sizes):
                w, h, length, offset = struct.unpack_from("<BB6xII", data, 6 + 16 * i)
                self.assertEqual((w or 256, h or 256), (size, size))
                self.assertLessEqual(offset + length, len(data))
                self.check_png(data[offset:offset + length], size)

    def test_mac_icons(self):
        for name in ("photocraft.icns", "photocraft-nightly.icns"):
            data = (ART / name).read_bytes()
            self.assertEqual(data[:8], struct.pack(">4sI", b"icns", len(data)))
            offset, slots = 8, set()
            while offset < len(data):
                slot, length = struct.unpack_from(">4sI", data, offset)
                self.assertGreater(length, 8)
                offset += length
                self.assertLessEqual(offset, len(data))
                slots.add(slot)
            for n in (4, 5, 7, 8, 9, 10, 11, 12, 13, 14):
                self.assertIn(f"ic{n:02}".encode(), slots)

    def test_nightly_manifest(self):
        manifest = json.loads((ART / "nightly-provenance.json").read_text(encoding="utf-8"))
        self.assertEqual(manifest["sha256"], digest(MASTER))
        names = ["photocraft-nightly" + ext for ext in (".png", "-1024.png", ".ico", ".icns")]
        self.assertEqual(manifest["outputs"], {name: digest(ART / name) for name in names})


if __name__ == "__main__":
    unittest.main()
