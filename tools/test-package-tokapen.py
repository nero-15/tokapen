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
            for file in ("crates/ui-egui/src/LICENSE-solarized.txt", "licenses/jpeg-encoder-0.7.1/LICENSE-IJG",
                         "licenses/jpeg-encoder-0.7.1/SIMD-NOTICE.txt", "licenses/jpeg-encoder-0.7.1/IJG-NOTICE.txt"):
                self.assertTrue(archive.read("tokapen/" + file))
            self.assertEqual(archive.read("tokapen/photocraft.exe"), binary())
            guide = archive.read("tokapen/はじめに.txt").decode("utf-8-sig")
            self.assertIn("おとなのかたへ.txt", guide)
            self.assertNotIn("<img", guide)
            self.assertNotIn("](../", guide)
            for name in ("portable.txt", "はじめに.txt", "おとなのかたへ.txt", "LICENSE-MIT", "LICENSE-APACHE", "NOTICE", "ATTRIBUTION.md", "licenses/craft-i18n/LICENSE-MIT"):
                self.assertTrue(archive.read("tokapen/" + name))
            self.assertFalse(any(archive.read(f) == b"private" for f in archive.namelist()))
        checksum = self.out.with_suffix(".zip.sha256").read_text()
        self.assertEqual(checksum, hashlib.sha256(self.out.read_bytes()).hexdigest() + "  check.zip\n")

    def test_candidate_requires_embedded_version_and_rust_notices(self):
        args = ("--candidate",)
        self.assertNotEqual(self.package(*args).returncode, 0)
        self.assertFalse(self.out.exists())

    def test_candidate_checks_actual_exe_and_notices_before_writing(self):
        from importlib import import_module
        from unittest.mock import patch
        module = import_module("package-tokapen")
        version = (module.ROOT / "TOKAPEN_VERSION").read_text().strip()
        output = self.root / f"tokapen-{version}-windows-x64.zip"
        args = self.exe, output, self.root
        with patch("collect_licenses.generate", return_value=("text", [])) as generate:
            with self.assertRaises(ValueError):
                module.candidate_notes(*args)
            valid = binary() + version.encode() + version.encode("utf-16le")
            self.exe.write_bytes(valid)
            self.assertEqual(module.candidate_notes(*args), "text")
            generate.assert_called_once_with("x86_64-pc-windows-gnullvm")
            generate.return_value = ("incomplete", ["crate"])
            with self.assertRaises(ValueError):
                module.candidate_notes(*args)
            generate.return_value = ("text", [])
            self.exe.write_bytes(valid + "/Users/example/".encode("utf-16le"))
            with self.assertRaises(ValueError):
                module.candidate_notes(*args)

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
