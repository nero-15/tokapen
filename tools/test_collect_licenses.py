"""Synthetic dependency graph and cache tests. No network, Cargo or user data."""
import hashlib
import io
from pathlib import Path
import tarfile
import tempfile
import unittest
from unittest.mock import patch

import collect_licenses as collect


class LicenseTests(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name).resolve()
        self.out = self.root / "notices.txt"
        self.home = self.root / "cargo"
        self.prefix = "demo-1.0.0"
        self.pkg = {
            "name": "demo", "version": "1.0.0", "license": "MIT", "source": collect.REGISTRY,
            "manifest_path": str(self.home / "registry/src/index" / self.prefix / "Cargo.toml"),
        }

    def archive(self, files):
        path = self.home / "registry/cache/index" / (self.prefix + ".crate")
        path.parent.mkdir(parents=True, exist_ok=True)
        with tarfile.open(path, "w:gz") as bundle:
            for file, content in files.items():
                info = tarfile.TarInfo(self.prefix + "/" + file)
                info.size = len(content)
                bundle.addfile(info, io.BytesIO(content))
        return {self.prefix: hashlib.sha256(path.read_bytes()).hexdigest()}

    def test_exact_platform_graph_only(self):
        unused = dict(self.pkg, version="1.0.1")
        tree = "demo v1.0.0 (proc-macro)|MIT\ndemo v1.0.0 (proc-macro)|MIT (*)"
        self.assertEqual(collect.select(tree, [unused, self.pkg]), [self.pkg])
        for packets in ([unused], [self.pkg, self.pkg]):
            with self.assertRaises(ValueError):
                collect.select(tree, packets)

    def test_locked_documents_only(self):
        checksums = self.archive({"LICENSE-MIT": b"document", "NOTICE": b"notice",
                                  "LICENSES/Apache-2.0.txt": b"apache", "tests/LICENSE": b"unrelated",
                                  "LICENSE.backup": b"hidden", "README.md": b"private"})
        text, missing = collect.render("test-target", [self.pkg], self.home, self.root, checksums)
        self.assertEqual(missing, [])
        for required in ("document", "notice", "apache", "demo-1.0.0"):
            self.assertIn(required, text)
        for forbidden in ("private", "unrelated", "hidden", str(self.root)):
            self.assertNotIn(forbidden, text)
        with self.assertRaises(ValueError):
            collect.render("test-target", [self.pkg], self.home, self.root, {self.prefix: "0" * 64})

    def test_notices_and_embedded_assets_do_not_count_as_the_crate_license(self):
        for name in ["NOTICE", "LICENSE.chromium", "THIRDPARTYNOTICES", "LICENSE-NOTICE-1.txt",
                     "fonts/OFL.txt", "LICENSE.spdx", "LICENSE.private"]:
            with self.subTest(name=name):
                self.assertFalse(collect.primary(name))
        for name in ["license-apache-2.0", "LICENSE-MIT", "LICENSES/Apache-2.0.txt", "LICENCE"]:
            self.assertTrue(collect.primary(name))

    def test_missing_and_supplement_only_for_the_selected_version(self):
        checksums = self.archive({"NOTICE": b"attribution alone"})
        supplements = self.root / "licenses/rust"
        for version in ["demo-1.0.1", self.prefix]:
            base = supplements / version
            base.mkdir(parents=True)
            (base / "LICENSE").write_text(version)
            (base / "LICENSE.secrets").write_text("private")
            (base / "LICENSE.chromium").write_text("extra attribution")
            (base / "LICENSE-NOTICE-1.txt").write_text("numbered notice")
            text, missing = collect.render("test-target", [self.pkg], self.home, self.root, checksums)
            self.assertEqual(missing, [] if version == self.prefix else [self.prefix])
            self.assertNotIn("demo-1.0.1", text)
            self.assertNotIn("private", text)
            self.assertEqual("MISSING" in text, version != self.prefix)
            self.assertEqual("numbered notice" in text, version == self.prefix)
            self.assertEqual("extra attribution" in text, version == self.prefix)

    def test_unsafe_inputs_fail_closed(self):
        with self.assertRaises(ValueError):
            collect.select("demo v1.0.0|MIT", [dict(self.pkg, license="MIT\ninjection")])
        for content in [b"\x00bad", b"/Users/example/private", b"token = sample", b"\xff"]:
            with self.subTest(content=content), self.assertRaises(ValueError):
                collect.decode(content)
        checksums = self.archive({})
        base = self.root / "licenses/rust" / self.prefix
        base.mkdir(parents=True)
        (base / "LICENSE").symlink_to(self.out)
        with self.assertRaises(ValueError):
            collect.render("test-target", [self.pkg], self.home, self.root, checksums)

    def test_mismatched_git_revision_rejected(self):
        manifest = self.home / "git/checkouts/demo-hash/0123456/Cargo.toml"
        pkg = dict(self.pkg, manifest_path=str(manifest),
                   source="git+https://example.invalid/demo?rev=old#" + "a" * 40)
        with self.assertRaises(ValueError):
            collect.render("test-target", [pkg], self.home, self.root, {})

    def test_strict_refuses_partial_output(self):
        with patch.object(collect, "generate", return_value=("partial", [self.prefix])):
            with patch("sys.stderr", new_callable=io.StringIO) as err:
                self.assertEqual(collect.main(["--target", "test-target", "--output", str(self.out), "--strict"]), 1)
                self.assertIn(self.prefix, err.getvalue())
                self.assertFalse(self.out.exists())


if __name__ == "__main__":
    unittest.main()
