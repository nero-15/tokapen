"""Cross-platform checks. No private data, signing identities or Apple services."""
import plistlib
from pathlib import Path
import tempfile
import unittest

import package_macos as mac


class MacPackageTests(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.root = Path(folder.name)
        self.sha = "ab12" * 10
        self.version = "1.0.0-rc.1"

    def test_checked_in_version_and_current_licenses(self):
        version = (mac.ROOT / "TOKAPEN_VERSION").read_text().strip()
        self.assertEqual(mac.metadata(version, self.sha, "11.0")["TokapenVersion"], version)
        self.assertIn("crates/ui-egui/src/LICENSE-solarized.txt", mac.NOTICES)
        self.assertIn("licenses/jpeg-encoder-0.7.1/LICENSE-IJG", mac.NOTICES)

    def test_cargo_artifact_must_be_unambiguous(self):
        import json
        artifact = {"reason": "compiler-artifact", "target": {"name": "photocraft", "kind": ["bin"]},
                    "executable": "/target/debug/photocraft"}
        line = json.dumps(artifact)
        self.assertEqual(mac.cargo_binary([line]), Path(artifact["executable"]))
        for lines in ([], [line, line], [json.dumps(dict(artifact, executable=None))]):
            with self.assertRaises(ValueError):
                mac.cargo_binary(lines)

    def test_candidate_is_not_the_upstream_version(self):
        info = mac.metadata(self.version, self.sha, "11.0")
        self.assertEqual(info["CFBundleIdentifier"], "io.github.nero15.tokapen")
        self.assertEqual(info["CFBundleExecutable"], "tokapen")
        self.assertEqual(info["CFBundleShortVersionString"], "1.0.0")
        self.assertEqual(info["TokapenVersion"], self.version)
        self.assertEqual(info["TokapenCommit"], self.sha)
        self.assertEqual(info["LSMinimumSystemVersion"], "11.0")
        self.assertNotEqual(info["TokapenVersion"], info["PhotoCraftVersion"])
        self.assertIn("rc.1", info["CFBundleGetInfoString"])
        self.assertEqual(plistlib.loads(plistlib.dumps(info)), info)

    def test_reject_malformed_versions_and_provenance(self):
        for version in ("1.0", "01.0.0", "1.0.0-rc.0", "../1.0.0", "1.0.0\n", "1.0.0-rc.1/foo"):
            with self.subTest(version=version), self.assertRaises(ValueError):
                mac.metadata(version, self.sha, "11.0")
        with self.assertRaises(ValueError):
            mac.metadata(self.version, "unknown", "11.0")
        with self.assertRaises(ValueError):
            mac.metadata(self.version, self.sha, "unknown")

    def test_binary_must_match_name_candidate_and_commit(self):
        banner = f"tokapen {self.version} (dev build, {self.sha[:9]})"
        mac.check_version(banner, self.version, self.sha)
        for invalid in (banner.replace("tokapen", "photocraft"), banner.replace("-rc.1", ""),
                        banner.replace(self.sha[:9], "c" * 9), banner + " extra"):
            with self.assertRaises(ValueError):
                mac.check_version(invalid, self.version, self.sha)

    def test_system_dependencies_only(self):
        report = "binary:\n\t/usr/lib/libc++.1.dylib (compatibility version 1.0.0)\n"
        mac.check_libraries(report + "\t/System/Library/Frameworks/AppKit.framework/Versions/C/AppKit (version)")
        for path in ("/opt/homebrew/lib/missing.dylib", "@rpath/lib.dylib", "/usr/lib/../../tmp/lib.dylib"):
            with self.assertRaises(ValueError):
                mac.check_libraries(report + "\t" + path + " (version)")
        with self.assertRaises(ValueError):
            mac.check_libraries("")

    def test_only_named_resources_are_copied(self):
        resources = self.root / "Resources"
        (self.root / "private.txt").write_text("unrelated")
        mac.copy_resources(mac.ROOT, resources)
        included = {p.relative_to(resources).as_posix() for p in resources.rglob("*") if p.is_file()}
        self.assertEqual(included, {"tokapen.icns", "assets/app-icon/mascot.svg", "docs/manual/mac.md", "docs/manual/README.md", *mac.NOTICES})
        self.assertIn("LICENSE-APACHE", included)
        self.assertIn("docs/brand/LICENSE-brand.txt", included)
        self.assertTrue((resources / "tokapen.icns").read_bytes().startswith(b"icns"))

    def test_refuse_empty_and_linked_inputs(self):
        file = self.root / "image"
        file.touch()
        with self.assertRaises(ValueError):
            mac.checked_file(file)
        file.write_text("synthetic")
        link = self.root / "link"
        link.symlink_to(file)
        with self.assertRaises(ValueError):
            mac.checked_file(link)

    def test_output_cannot_replace_previous_bundle(self):
        dest = self.root / "candidate"
        mac.require_new(dest)
        dest.mkdir()
        with self.assertRaises(FileExistsError):
            mac.require_new(dest)
        link = self.root / "broken"
        link.symlink_to(self.root / "absent")
        with self.assertRaises(FileExistsError):
            mac.require_new(link)
