#!/usr/bin/env python3
"""Exercise tokapen hooks against disposable repositories, without network access."""

import gzip
import hashlib
import runpy
from unittest.mock import patch
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import unittest


ROOT = Path(__file__).resolve().parents[1]
TOKEN = "gh" + "p_" + hashlib.sha256(b"tokapen synthetic marker").hexdigest()[:36]
ZERO = "0" * 40


class SecretGuardTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        home = Path(temp.name)
        self.repo = home / "working"
        self.repo.mkdir()
        self.remote = home / "remote.git"
        self.env = {**os.environ, "HOME": str(home), "XDG_CONFIG_HOME": str(home),
                    "GIT_CONFIG_NOSYSTEM": "1", "GIT_CONFIG_GLOBAL": os.devnull,
                    "GIT_AUTHOR_NAME": "Tester", "GIT_AUTHOR_EMAIL": "test@example.invalid",
                    "GIT_COMMITTER_NAME":"Tester", "GIT_COMMITTER_EMAIL":"test@example.invalid"}
        for key in ("GIT_DIR","GIT_INDEX_FILE","GIT_COMMON_DIR","GIT_WORK_TREE"):
            self.env.pop(key, None)
        self.git("init", "-q", "-b", "main")
        self.git("init", "-q", "--bare", str(self.remote))
        self.git("commit", "-q", "--allow-empty", "-m", "Initial")
        self.first = self.git("rev-parse", "HEAD").strip()

    def execute(self, args, data=None):
        return subprocess.run(args, cwd=self.repo, env=self.env, input=data, text=True,
                              capture_output=True)

    def git(self, *args):
        proc = self.execute(["git", *args])
        self.assertEqual(proc.returncode,0,"Git fixture setup failed")
        return proc.stdout

    def write(self, path, data):
        p = self.repo/path
        p.parent.mkdir(parents=True,exist_ok=True)
        p.write_bytes(data if isinstance(data,bytes) else data.encode())

    def guard(self, *args, data=None, ok):
        proc = self.execute([str(ROOT/"tools/secret-guard"), *args], data)
        self.assertNotIn(TOKEN, proc.stdout+proc.stderr)
        self.assertEqual(proc.returncode == 0, ok, "Unexpected guard result: "+proc.stderr)

    def push_guard(self, ok, ref="HEAD", remote_old=ZERO):
        oid=self.git("rev-parse",ref).strip()
        line=f"{ref} {oid} refs/heads/test {remote_old}\n"
        self.guard("pre-push","origin",str(self.remote),data=line,ok=ok)

    def test_upstream_sonar_ids_only_in_history(self):
        reviewed = runpy.run_path(str(ROOT/"tools/secret-guard"))["reviewed"]
        finding = dict(File="044fbcac24d11616ac6f18f051a4b0e6f858e72a.txt",
                       RuleID="generic-api-key", StartLine=175, EndLine=175)
        self.assertFalse(reviewed(finding))
        for line in range(175, 280, 8):
            self.assertTrue(reviewed(dict(finding, StartLine=line, EndLine=line), history=True))
        for fields in [dict(StartLine=176, EndLine=176), dict(EndLine=176),
                       dict(RuleID="private-key"), dict(File="other.txt")]:
            self.assertFalse(reviewed({**finding, **fields}, history=True))

    def test_updated_signing_references(self):
        reviewed = runpy.run_path(str(ROOT/"tools/secret-guard"))["reviewed"]
        policy = "a06c8aa5a18f6b52259f2520ae0a5b95f7926c2f.txt"
        for line in range(174, 282):
            finding = dict(File=policy, RuleID="generic-api-key", StartLine=line, EndLine=line)
            self.assertFalse(reviewed(finding))
            self.assertEqual(reviewed(finding, history=True), line in range(175, 280, 8))
            self.assertFalse(reviewed(dict(finding, EndLine=line+1), history=True))
        current = dict(File="b40594243c99f967b43b25f37040e1f09c25aba7.txt",
                       RuleID="generic-api-key", StartLine=117, EndLine=118)
        for history in (False, True):
            self.assertTrue(reviewed(current, history=history))
            for change in (dict(File="other.txt"), dict(RuleID="private-key"), dict(StartLine=118), dict(EndLine=119)):
                self.assertFalse(reviewed(dict(current, **change), history=history))

    def test_signing_policy_98015d4d96_history_boundaries(self):
        reviewed = runpy.run_path(str(ROOT/"tools/secret-guard"))["reviewed"]
        policies = {
            "11eec9ab5f4e2638fbab15ffc61d7faeaa39b0d0": range(174, 287, 8),
            "3df46ffacca38a12214ecb5aa1ff2447a4e972f3": range(175, 280, 8),
            "555de95a9417f5061a5b277381f213878c3dc1ec": range(174, 279, 8),
            "79d593bd8746242c5d4f22904f297a897182e2a4": range(175, 280, 8),
            "ee196d0fbe6520e3c771c9d5c1c62b66f2e74604": range(174, 279, 8),
        }
        for blob, lines in policies.items():
            for n in range(166, 295):
                item = dict(File=blob+".txt", RuleID="generic-api-key", StartLine=n, EndLine=n)
                self.assertEqual(reviewed(item, history=True), n in lines)
                self.assertFalse(reviewed(item))
                for change in (dict(File="0"+blob[1:]+".txt"), dict(RuleID="private-key"), dict(EndLine=n+1)):
                    self.assertFalse(reviewed(dict(item, **change), history=True))

    def test_previously_published_merge_parents_only_in_history(self):
        reviewed = runpy.run_path(str(ROOT/"tools/secret-guard"))["reviewed"]
        cases = [
            ("1c4e9a434c5dd05d145615ce0ff73440c9e4e403", line, line) for line in range(174, 287, 8)
        ] + [
            ("481ff3d1c0125a073211b51b18d5e5cd6309ec7a", 684, 684),
            ("8f2136af45d88c0d5207c33f93d4ba2e562236ab", 716, 716),
            ("76e0a4de690d5f7e74723010fde5391beece758f", 117, 118),
            ("de484324430d009e61215c355b73da531923634b", 41, 42),
            ("e6bbb8d342514e054dda7f9d69793d2bf3c48f28", 111, 112),
            ("2088900c8ab2a556d996ece5d3e30f49fdda235d", 117, 118),
            ("9e05fbdfed65122d6f26b6a5f3b3f84284518124", 80, 80),
            ("447291acaf721d96b8983b38e9d67883244ca964", 80, 80),
        ]
        for blob, start, end in cases:
            with self.subTest(blob=blob, line=start):
                finding = dict(File=blob+".txt", RuleID="generic-api-key", StartLine=start, EndLine=end)
                self.assertTrue(reviewed(finding, history=True))
                self.assertFalse(reviewed(finding))
                for change in (dict(StartLine=start+1), dict(EndLine=end+1),
                               dict(File="0"+blob[1:]+".txt"), dict(RuleID="private-key")):
                    self.assertFalse(reviewed({**finding, **change}, history=True))
        for line in [166, 175, 294]:
            self.assertFalse(reviewed(dict(File=cases[0][0]+".txt", RuleID="generic-api-key",
                                           StartLine=line, EndLine=line), history=True))

    def test_exact_index_and_binary(self):
        self.write("sample.txt","clean")
        self.git("add","sample.txt")
        self.write("sample.txt",TOKEN)
        self.guard("staged",ok=True)
        self.git("add","sample.txt")
        self.write("sample.txt","clean")
        self.guard("staged",ok=False)
        self.git("add","sample.txt")
        self.write("picture.bin",b"\x00header\x00"+TOKEN.encode()+b"\x00trailer")
        self.git("add","picture.bin")
        self.guard("staged",ok=False)

        for encoding in ("utf-16-le","utf-16-be"):
            self.write("picture.bin",b"\x80\xff"+TOKEN.encode(encoding))
            self.git("add","picture.bin")
            self.guard("staged",ok=False)

    def test_denied_names_and_bypass_settings(self):
        self.write("nested/.env.production","plain")
        shutil.copy2(ROOT/".gitignore",self.repo/".gitignore")
        self.assertEqual(self.execute(["git","add","nested/.env.production"]).returncode,1)
        self.git("add","-f","nested/.env.production")
        self.guard("staged",ok=False)
        self.git("reset","-q")
        for filename in (".git-credentials", ".pgpass", ".mcp.json", "art.pcraft", "service-account-dev.json", "firebase-adminsdk-dev.json"):
            self.write(filename, "dummy")
            self.assertEqual(self.execute(["git","add",filename]).returncode,1)
            self.git("add","-f",filename)
            self.guard("staged",ok=False)
            self.git("reset","-q")
        self.write("example.txt",TOKEN+" # gitleaks:allow")
        self.write(".gitleaks.toml",'title = "do not trust"\n')
        self.env["GITLEAKS_CONFIG"] = str(self.repo/".gitleaks.toml")
        self.git("add","example.txt")
        self.guard("staged",ok=False)

    def test_private_profiles_are_ignored_and_forced_additions_are_rejected(self):
        shutil.copy2(ROOT/".gitignore", self.repo/".gitignore")
        for path in ("local/tokapenData/ui.ron", "art/1850000000000-012/thumb.png",
                     "local/art/1850000000000-012/meta.json", "exports/tokapen-20260801-100000-001.png",
                     "test/exports/tokapen-demo.jpg", "exports/tokapen-demo.pdf",
                     "exports/PC123ABC.TM1", "exports/PCFF0001.TM2",
                     "album/1850000000000000000/photo.png", "draft/album/42/thumb.png",
                     "art/1850000000000-012/colors.json", "local/art/colors.json",
                     "stickers/42/photo.png", "local/photo-stickers/42/thumb.png",
                     "exports/作品.pdf", "dev/token.txt", "dev/.agents/profile.json",
                     "local/.ssh/identity", "signing/login.keychain-db"):
            with self.subTest(path=path):
                self.write(path, b"synthetic")
                self.assertEqual(self.execute(["git", "add", path]).returncode, 1)
                self.git("add", "-f", path)
                self.guard("staged", ok=False)
                self.guard("tracked", ok=False)
                self.git("reset", "-q")

    def test_local_credentials_and_named_exports(self):
        shutil.copy2(ROOT/".gitignore", self.repo/".gitignore")
        denied = runpy.run_path(str(ROOT/"tools/secret-guard"))["denied"]
        paths = (".ssh/config", "dev/.ssh/keys/test", ".agents/local.json",
                 "dev/.agents/cache/state.json", "auth.token", "dev/token.txt",
                 "signing/AuthKey_test.p8", "signing/local.p12", "local.pfx",
                 "dev/signing.pkcs12", "login.keychain", "dev/login.keychain-db",
                 "dev/login.keychain-db-wal", "signing/profile.mobileprovision",
                 "signing/local.provisionprofile",
                 "exports/旅の絵.png", "dev/exports/車 1.jpg", "exports/copy.jpeg",
                 "dev/exports/book/1.PDF", "exports/sheet.webp",
                 "exports/slides.tif", "dev/exports/preview.tiff")
        for path in paths:
            with self.subTest(path=path):
                self.assertTrue(denied(os.fsencode(path)))
                self.assertTrue(denied(os.fsencode(path.upper())))
                self.assertEqual(self.execute(["git", "check-ignore", "-q", "--", path]).returncode, 0)

    def test_private_album_in_deleted_history_still_blocks_push(self):
        path = "draft/ALBUM/42/photo.png"
        self.write(path, b"synthetic")
        self.git("add", "-f", path)
        self.git("commit", "-qm", "Simulate contributor without local hooks")
        self.git("rm", "-q", path)
        self.git("commit", "-qm", "Delete album fixture")
        self.guard("tracked", ok=True)
        self.push_guard(False)
        self.push_guard(False, remote_old=self.first)

    def test_private_stickers_and_colors_in_history_block_push(self):
        for path in ("local/STICKERS/42/photo.png", "Photo-Stickers/42/thumb.png",
                     "draft/ART/colors.json", "exports/作品.png", "dev/session.token",
                     "dev/.ssh/config", "private/login.keychain-db"):
            with self.subTest(path=path):
                base = self.git("rev-parse", "HEAD").strip()
                self.write(path, b"synthetic")
                self.git("add", "-f", path)
                self.git("commit", "-qm", "Add synthetic data")
                self.git("rm", "-q", path)
                self.git("commit", "-qm", "Remove synthetic data")
                self.guard("tracked", ok=True)
                self.push_guard(False, remote_old=base)

    def test_source_and_examples_are_not_private_profiles(self):
        shutil.copy2(ROOT/".gitignore", self.repo/".gitignore")
        for path in ("crates/ui-egui/src/tokapen/album/files.rs", "art/icons/thumb.png",
                     "docs/exports/README.md", "tokapenData-model/tests.rs",
                     "src/exports/image.rs", "assets/exports-demo/photo.png",
                     "src/token.rs", "docs/token.txt.md", "AGENTS.md"):
            self.write(path, "example")
            self.git("add", path)
        self.guard("staged", ok=True)
        self.guard("tracked", ok=True)

    def test_disguised_archive_is_opaque(self):
        self.write("opaque.asset",b"PK\x03\x04"+bytes(20))
        self.git("add","opaque.asset")
        self.guard("staged",ok=False)

    def test_lfs_pointer_cannot_certify_external_payload(self):
        self.write("clip.dat","version https://git-lfs.github.com/spec/v1\noid sha256:"+"a"*64+"\nsize 12\n")
        self.git("add","clip.dat")
        self.guard("staged",ok=False)

    def test_removed_secret_on_new_and_existing_branches(self):
        self.git("push","-q",str(self.remote),"main")
        self.write("sample.txt",TOKEN)
        self.git("add","sample.txt")
        self.git("commit","-qm","Add sample")
        self.git("rm","-q","sample.txt")
        self.git("commit","-qm","Delete sample")
        self.push_guard(False)
        self.push_guard(False,remote_old=self.first)
        self.git("update-ref","refs/remotes/origin/stale",self.git("rev-parse","HEAD").strip())
        self.push_guard(False)

    def test_new_safe_branch_and_tag_message(self):
        self.git("push","-q",str(self.remote),"main")
        self.git("commit","--allow-empty","-qm","Good change")
        self.push_guard(True)
        self.git("tag","-a","test-pilot","-m",TOKEN)
        self.push_guard(False,"refs/tags/test-pilot")

    def test_merge_result_and_commit_message(self):
        self.git("switch","-qc","second")
        self.write("second","second")
        self.git("add","second")
        self.git("commit","-qm","Second")
        self.git("switch","-q","main")
        self.write("first","first")
        self.git("add","first")
        self.git("commit","-qm","First")
        self.git("merge","--no-ff","--no-commit","second")
        self.write("merge-only",TOKEN)
        self.git("add","merge-only")
        self.git("commit","-qm","Merge")
        self.push_guard(False)
        self.git("switch","--detach",self.first)
        self.git("commit","--allow-empty","-qm",TOKEN)
        self.push_guard(False)

    def public_merge(self):
        """Merge a published upstream whose history matches a credential rule."""
        public = self.repo.parent / "public.git"
        self.git("init", "-q", "--bare", str(public))
        self.git("push", "-q", str(self.remote), "main")
        self.git("switch", "-qc", "upstream")
        self.write("upstream.txt", TOKEN)
        self.git("add", "upstream.txt")
        self.git("commit", "-qm", "Upstream content")
        self.git("push", "-q", str(public), "upstream:main")
        self.git("switch", "-q", "main")
        self.write("fork.txt", "fork")
        self.git("add", "fork.txt")
        self.git("commit", "-qm", "Fork change")
        self.git("merge", "-q", "--no-ff", "--no-commit", "upstream")
        return public

    def test_public_sources_cannot_exempt_content(self):
        public = self.public_merge()
        self.write("tools/public-sources.txt", f"{public}\n")
        self.git("add", "tools/public-sources.txt")
        self.guard("staged", ok=False)
        self.git("commit", "-qm", "Merge upstream")
        self.push_guard(False, remote_old=self.first)

    def test_tracked_scans_index_including_unchanged_paths_and_content(self):
        self.write("safe", "safe")
        self.git("add", "safe")
        self.guard("tracked", ok=True)
        for path, data in (("bad", TOKEN), (TOKEN, "safe"), ("nested/.env", "safe")):
            self.write(path, data)
            self.git("add", "-f", path)
            self.git("commit", "-qm", "Simulate previously committed file")
            self.write(path, "safe")
            self.guard("staged", ok=True)
            self.guard("tracked", ok=False)
            self.git("rm", "-q", "-f", path)
            self.git("commit", "-qm", "Remove file")

    def test_missing_scanner_stops_check(self):
        bin_dir = self.repo.parent / "bin"
        bin_dir.mkdir()
        for binary in ("git", "python3"):
            (bin_dir / binary).symlink_to(shutil.which(binary))
        self.env["PATH"] = str(bin_dir)
        self.guard("tracked", ok=False)
        self.guard("staged", ok=False)

    def test_review_requires_exact_blob_rule_and_line(self):
        reviewed = runpy.run_path(str(ROOT/"tools/secret-guard"))["reviewed"]
        finding = {"RuleID": "generic-api-key", "File": "3d87eeb304d25214147e58ddd6204eebf3dd1a45.txt",
                   "StartLine": 81, "EndLine": 81}
        self.assertTrue(reviewed(finding))
        for field, changed in (("RuleID", "other"), ("File", "metadata.txt"),
                               ("StartLine", 80), ("EndLine", 82)):
            self.assertFalse(reviewed({**finding, field: changed}))
        self.assertFalse(reviewed(None))

    def test_only_pinned_dictionaries_can_be_decompressed(self):
        guard = runpy.run_path(str(ROOT/"tools/secret-guard"))
        decode = guard["dictionary"]
        data = (ROOT/"assets/dict/en_US-scowl-50.txt.gz").read_bytes()
        self.assertEqual(decode(data), gzip.decompress(data))
        with self.assertRaises(guard["Blocked"]):
            decode(data + gzip.compress(TOKEN.encode()))
        self.write("other.gz", gzip.compress(b"safe"))
        self.git("add", "other.gz")
        self.guard("tracked", ok=False)

    def test_new_branch_uses_only_fixed_destination_main(self):
        lookup = runpy.run_path(str(ROOT/"tools/secret-guard"))["destination_main"]
        tip = b"a" * 40
        with patch.dict(lookup.__globals__) as env:
            calls = []
            def fake_git(*args, **kwargs):
                calls.append(args)
                return tip+b"\trefs/heads/main\n"
            env["git"] = fake_git
            self.assertIsNone(lookup("git@github.com:other/tokapen.git"))
            self.assertEqual(calls, [])
            self.assertEqual(lookup("git@github.com:nero-15/tokapen.git"), tip)
            self.assertEqual(calls, [("ls-remote", "--refs", "--",
                                     "https://github.com/nero-15/tokapen.git", "refs/heads/main")])

    def test_remote_lookup_isolated_from_local_config(self):
        lookup = runpy.run_path(str(ROOT/"tools/secret-guard"))["destination_main"]
        with patch.dict(os.environ, GIT_DIR="untrusted", GIT_CONFIG_COUNT="1"), patch("subprocess.run") as run:
            run.return_value.returncode = 1
            self.assertIsNone(lookup("https://github.com/nero-15/tokapen.git"))
            opts = run.call_args.kwargs
            self.assertTrue("GIT_DIR" not in opts["env"])
            self.assertTrue("GIT_CONFIG_COUNT" not in opts["env"])
            self.assertEqual(opts["env"]["GIT_CONFIG_GLOBAL"], os.devnull)
            self.assertEqual(opts["env"]["GIT_CEILING_DIRECTORIES"], str(Path(opts["cwd"]).parent))

    def test_readme_https_destination(self):
        lookup = runpy.run_path(str(ROOT/"tools/secret-guard"))["destination_main"]
        tip = b"b" * 40
        with patch.dict(lookup.__globals__, git=lambda *a, **kw: tip+b"\trefs/heads/main\n"):
            self.assertIsNone(lookup("https://github.com/other/tokapen.git"))
            self.assertEqual(lookup("https://github.com/nero-15/tokapen.git"), tip)

    def test_installer_preserves_active_hooks(self):
        for file in (".githooks/pre-commit",".githooks/pre-push","tools/secret-guard","tools/install-hooks"):
            path=self.repo/file
            path.parent.mkdir(parents=True,exist_ok=True)
            shutil.copy2(ROOT/file,path)
        installer=[str(self.repo/"tools/install-hooks")]
        self.git("config","--local","core.hooksPath","other")
        self.assertNotEqual(self.execute(installer).returncode,0)
        self.assertEqual(self.git("config","--get","core.hooksPath").strip(),"other")
        self.git("config","--unset","core.hooksPath")
        hook=self.repo/".git/hooks/commit-msg"
        hook.write_text("#!/bin/sh\nexit 0\n")
        hook.chmod(0o755)
        self.assertNotEqual(self.execute(installer).returncode,0)
        self.assertTrue(hook.exists())
        hook.unlink()
        self.assertEqual(self.execute(installer).returncode,0)
        self.assertEqual(self.execute(installer).returncode,0)
        installed=Path(self.git("config","--get","core.hooksPath").strip())
        self.assertTrue(installed.is_absolute() and installed.is_dir())
        self.git("add",".githooks","tools")
        self.git("commit","-qm","Add hook source")
        self.git("switch","--detach",self.first)
        self.assertFalse((self.repo/"tools/secret-guard").exists())
        self.write("secret",TOKEN)
        self.git("add","secret")
        attempted=self.execute(["git","commit","-qm","Should block"])
        self.assertNotEqual(attempted.returncode,0)
        self.assertNotIn(TOKEN,attempted.stdout+attempted.stderr)
        # Simulate a commit received from a contributor whose local hooks were absent.
        self.git("-c", "core.hooksPath=/dev/null", "commit", "-qm", "Imported change")
        sent = self.execute(["git","push",str(self.remote),"HEAD:refs/heads/share"])
        self.assertNotEqual(sent.returncode,0)
        self.assertNotIn(TOKEN,sent.stdout+sent.stderr)
        self.assertEqual(self.git("ls-remote","--heads",str(self.remote)),"")


if __name__ == "__main__":
    unittest.main()
