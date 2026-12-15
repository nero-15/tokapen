"""Build synthetic archives only. No binary is executed."""
import hashlib
from pathlib import Path
import struct
import subprocess
import sys
import tempfile
import unittest
import zipfile


SCRIPT = Path(__file__).with_name("package-tokapen.py")


def binary(machine=0x8664, dll=False):
    image = bytearray(512)
    image[:2] = b"MZ"
    struct.pack_into("<I", image, 60, 128)
    struct.pack_into("<4sH16xHH", image, 128, b"PE\0\0", machine, 0x2002 if dll else 2, 0x20B)
    return image


class PackageTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.exe = self.root / "photocraft.exe"
        self.exe.write_bytes(binary())
        self.out = self.root / "check.zip"

    def package(self, *args):
        return subprocess.run([sys.executable, str(SCRIPT), "--exe", str(self.exe), "--output",
                               str(self.out), *args], capture_output=True)

    def test_only_named_files_and_matching_digest(self):
        for file in (".env", "photo.pcraft", "bad.dll", "test.pdb"):
            (self.root / file).write_text("private")
        self.assertEqual(self.package().returncode, 0)
        with zipfile.ZipFile(self.out) as archive:
            self.assertIsNone(archive.testzip())
            self.assertEqual(archive.read("tokapen/photocraft.exe"), binary())
            for name in ("portable.txt", "はじめに.txt", "おとなのかたへ.txt", "LICENSE-MIT", "LICENSE-APACHE", "NOTICE", "ATTRIBUTION.md", "licenses/craft-i18n/LICENSE-MIT"):
                self.assertTrue(archive.read("tokapen/" + name))
            self.assertFalse(any(archive.read(f) == b"private" for f in archive.namelist()))
        checksum = self.out.with_suffix(".zip.sha256").read_text()
        self.assertEqual(checksum, hashlib.sha256(self.out.read_bytes()).hexdigest() + "  check.zip\n")

    def test_rejects_non_windows_wrong_machine_or_dll_as_app(self):
        for image in (b"text", binary(0x14C), binary(dll=True)):
            self.exe.write_bytes(image)
            self.assertNotEqual(self.package().returncode, 0)
            self.assertFalse(self.out.exists())

    def test_dll_whitelist_and_runtime_notices(self):
        dll = self.root / "llvm/x86_64-w64-mingw32/bin"
        dll.mkdir(parents=True)
        for name in ("libc++.dll", "libunwind.dll", "libwinpthread-1.dll", "unknown.dll"):
            (dll / name).write_bytes(binary(dll=True))
        self.assertNotEqual(self.package("--dll-dir", str(dll)).returncode, 0)
        (dll.parents[1] / "LICENSE.TXT").write_text("compiler")
        notices = dll.parent / "share/mingw32"
        notices.mkdir(parents=True)
        for name in ("COPYING.MinGW-w64-runtime.txt", "COPYING.winpthreads.txt"):
            (notices / name).write_text("runtime")
        self.assertEqual(self.package("--dll-dir", str(dll)).returncode, 0)
        with zipfile.ZipFile(self.out) as archive:
            self.assertIn("tokapen/libwinpthread-1.dll", archive.namelist())
            self.assertNotIn("tokapen/unknown.dll", archive.namelist())
            self.assertIn("tokapen/licenses/llvm/LICENSE.TXT", archive.namelist())


if __name__ == "__main__":
    unittest.main()
