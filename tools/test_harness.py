import io
import json
import subprocess
import os
from pathlib import Path
import sys
import unittest
from contextlib import redirect_stdout
from unittest.mock import Mock, patch

import check_suite
import tokapen_harness as h


class HarnessTests(unittest.TestCase):
    def setUp(self):
        self.rows = [
            dict(id="BASE-01", requires=[], check="guard", feature="foundation"),
            dict(id="BASE-02", requires=["BASE-01"], check="graph", feature="foundation"),
            dict(id="WIN-01", requires=["BASE-02"], check="manual", feature="drawing"),
            dict(id="KID-01", requires=["WIN-01"], check="graph", feature="drawing"),
        ]

    def test_invalid_graph(self):
        for index, key, value in [
            (2, "requires", ["KID-01"]), (3, "requires", ["Z-99"]),
            (3, "requires", ["WIN-01", "WIN-01"]), (3, "id", "WIN-01"),
            (3, "check", "sh"), (3, "feature", "../x"), (1, "requires", []),
            (0, "check", "manual"), (0, "requires", ["WIN-01"]),
        ]:
            rows = self.rows.copy()
            rows[index] = {**rows[index], key: value}
            with self.subTest(key=key, value=value), self.assertRaises(ValueError):
                h.order(rows)

    def test_transitive_impact(self):
        jobs = h.order(self.rows[::-1])
        self.assertEqual(h.impact(jobs, "BASE-01"), ["BASE-02", "WIN-01", "KID-01"])

    def test_manual_blocks_downstream(self):
        self.assertEqual(h.ready(h.order(self.rows)), ["BASE-01", "BASE-02"])

    def test_bounded_and_fail_fast(self):
        for limit, code, count in [(1, 0, 1), (4, 0, 2), (4, 1, 1)]:
            runner = Mock(return_value=code)
            output = io.StringIO()
            with redirect_stdout(output):
                self.assertEqual(h.loop(h.order(self.rows), limit, runner), code == 0)
            self.assertEqual(runner.call_count, count)
            self.assertIn("failed" if code else "review_pending", output.getvalue())
            self.assertNotIn("WIN-01 review_pending", output.getvalue())

    def simulate_app(self, fail=None, empty=None, catalog_ok=True, baseline=True, timeout=None, unavailable=False):
        calls = []
        summaries = (
            "test tokapen::tests::paints ... ok\ntest theme::tests::every_palette_holds_text_contrast ... ok\n",
            "test gallery_to_photo_and_back ... ok\n",
            "test stable_controls ... ok\n",
            "test tests::tokapen_launch ... ok\n",
            "test cmd::print_cmds::tokapen_macos::tests::a4_media ... ok\n",
        )

        def fake_run(args, timeout_seconds, env=None):
            self.assertEqual(timeout_seconds, 60)
            if args[0] == sys.executable:
                self.assertEqual(args[-1], "verify")
                return Mock(returncode=0 if baseline else 1, stdout="private fixture")
            if args[0] == "git":
                sha = (h.ROOT / "craft-i18n.rev").read_text() if catalog_ok else "different"
                return Mock(returncode=0, stdout=sha)
            idx = len(calls)
            profile = Path(env["TOKAPEN_CONFIG_DIR"])
            self.assertTrue(profile.is_absolute() and profile.is_dir())
            self.assertFalse(any(profile.iterdir()))
            self.assertEqual(env["PHOTOCRAFT_NO_PRINT"], "1")
            self.assertEqual(env["CRAFT_I18N_REQUIRED"], "1")
            self.assertEqual(env["RUSTUP_TOOLCHAIN"], "1.99.1")
            self.assertNotIn("TOKAPEN_WORKFLOW_CHILD", env)
            calls.append((args, profile))
            if unavailable:
                raise FileNotFoundError("private fixture")
            if timeout == idx:
                raise subprocess.TimeoutExpired(args, timeout_seconds, output="private fixture")
            output = ("test result: ok. 0 passed" if idx == empty else
                      summaries[idx] + "test result: ok. 1 passed; 0 failed")
            return Mock(returncode=1 if idx == fail else 0, stdout=output)

        output = io.StringIO()
        overrides = dict(RUSTUP_TOOLCHAIN="1.99.1", TOKAPEN_CONFIG_DIR="existing",
                         TOKAPEN_WORKFLOW_CHILD="1", PHOTOCRAFT_NO_PRINT="0")
        with patch.dict(os.environ, overrides), patch.object(sys, "argv", ["tool", "verify-app", "--timeout", "60"]), \
                patch.object(h, "validate", return_value=h.order(self.rows)), \
                patch.object(h.shutil, "which", return_value="installed"), \
                patch.object(h, "bounded", side_effect=fake_run), redirect_stdout(output):
            code = h.main()
            self.assertEqual(os.environ["TOKAPEN_CONFIG_DIR"], "existing")
        self.assertTrue(all(not profile.exists() for _, profile in calls))
        self.assertNotIn("private fixture", output.getvalue())
        records = [json.loads(line) for line in output.getvalue().splitlines()]
        self.assertEqual(records[-1]["check"], "verify-app")
        self.assertEqual(records[-1]["exit_code"], code)
        return code, [command for command, _ in calls], {r["check"]: r["status"] for r in records}

    def test_app_command_uses_isolated_profiles_and_reports_manual_checks(self):
        code, commands, output = self.simulate_app()
        self.assertEqual(code, 0)
        expected_mac = [["cargo", "test", "--locked", "-p", "photocraft-engine-core", "--lib",
                         "--", "tokapen_macos", "--test-threads=1"]]
        self.assertEqual(commands, [
            ["cargo", "test", "--locked", "-p", "photocraft-ui-egui", "--lib", "--", "tokapen",
             "theme::tests::every_palette_holds_text_contrast", "--test-threads=1"],
            ["cargo", "test", "--locked", "-p", "photocraft-ui-egui", "--test", "tokapen_workflow"],
            ["cargo", "test", "--locked", "-p", "photocraft-ui-egui", "--test", "tokapen_ids"],
            ["cargo", "test", "--locked", "-p", "photocraft", "--bin", "photocraft", "tokapen"],
        ] + (expected_mac if sys.platform == "darwin" else []))
        if sys.platform == "darwin":
            self.assertEqual(output["mac_print"], "review_pending")
        else:
            self.assertNotIn("mac_print", output)
        self.assertEqual(output["WIN-01"], "manual_pending")
        self.assertEqual(output["KID-01"], "not_run")
        for check in ("verify", "catalog", "drawing", "workflow", "controls", "launch", "verify-app"):
            self.assertEqual(output[check], "review_pending")

    def test_drawing_requires_both_filters_to_match_passing_tests(self):
        summary = "test result: ok. 1 passed; 0 failed"
        drawing = "test tokapen::tests::paints ... ok\n"
        contrast = "test theme::tests::every_palette_holds_text_contrast ... ok\n"
        for lines in ("", drawing, contrast, drawing + contrast.replace("... ok", "... ignored")):
            self.assertFalse(h.app_result("drawing", lines + summary))
        self.assertTrue(h.app_result("drawing", drawing + contrast + summary))
        self.assertFalse(h.app_result("launch", "build finished"))
        self.assertFalse(h.app_result("workflow", "test result: ok. 0 passed; 1 ignored"))

    def test_app_reports_stop_reason_exit_code_and_remaining_checks(self):
        scenarios = [
            ({"baseline": False}, 0, "verify", "failed", 1),
            ({"catalog_ok": False}, 0, "catalog", "environment_missing", 2),
            ({"fail": 0}, 1, "drawing", "failed", 1),
            ({"empty": 1}, 2, "workflow", "not_run", 1),
            ({"fail": 2}, 3, "controls", "failed", 1),
            ({"fail": 3}, 4, "launch", "failed", 1),
            ({"timeout": 1}, 2, "workflow", "timeout", 124),
            ({"unavailable": True}, 1, "drawing", "environment_missing", 2),
        ]
        if sys.platform == "darwin":
            scenarios.append(({"empty": 4}, 5, "mac_print", "not_run", 1))
        for options, count, check, status, expected in scenarios:
            with self.subTest(options=options):
                code, commands, output = self.simulate_app(**options)
                self.assertEqual(code, expected)
                self.assertEqual(len(commands), count)
                self.assertEqual(output[check], status)
                self.assertEqual(output["verify-app"], status)
                self.assertEqual(output["WIN-01"], "manual_pending")
                for skipped, _ in h.APP_TESTS[count:]:
                    self.assertEqual(output[skipped], "not_run")

    def test_bounded_stops_a_real_python_process_and_does_not_print_logs(self):
        output = io.StringIO()
        with redirect_stdout(output):
            with self.assertRaises(subprocess.TimeoutExpired):
                h.bounded([sys.executable, "-B", "-c", "import time; time.sleep(30)"], 0.1)
            result = h.bounded([sys.executable, "-B", "-c", "print('local only')"], 10)
        self.assertEqual(output.getvalue(), "")
        self.assertEqual(result.stdout.strip(), "local only")
        self.assertEqual(result.returncode, 0)

    def test_invalid_graph_yields_structured_failure_without_starting_any_check(self):
        output = io.StringIO()
        with patch.object(sys, "argv", ["tool", "verify-app"]), \
                patch.object(h, "validate", side_effect=ValueError("private fixture")), \
                patch.object(h, "bounded") as run, redirect_stdout(output):
            self.assertEqual(h.main(), 1)
            run.assert_not_called()
        self.assertEqual(json.loads(output.getvalue()), dict(check="verify-app", status="failed", exit_code=1))

    def test_sections(self):
        h.sections("## BASE-01\na\n## BASE-02\nb", ["BASE-01", "BASE-02"])
        for text in ("## BASE-01\na", "## BASE-01\na\n## BASE-02\n ",
                     "## BASE-01\na\n## BASE-01\nb\n## BASE-02\nc"):
            with self.assertRaises(ValueError):
                h.sections(text, ["BASE-01", "BASE-02"])

    def test_empty_suite_is_failure(self):
        self.assertFalse(check_suite.run(unittest.TestSuite()))


class ResumeTests(unittest.TestCase):
    def test_limit_and_invalidation(self):
        import tempfile
        with tempfile.TemporaryDirectory() as d:
            path = Path(d) / 'state'
            jobs = h.order([dict(id='BASE-01',requires=[],check='guard',feature='foundation'),
                            dict(id='BASE-02',requires=['BASE-01'],check='graph',feature='foundation'),
                            dict(id='DOC-01',requires=['BASE-02'],check='handbook',feature='foundation')])
            stamps = {'guard':'a','graph':'b','handbook':'c'}
            calls = []
            def step(fail=False):
                calls.clear()
                with redirect_stdout(io.StringIO()):
                    return h.resume_loop(jobs,1,path,lambda check: calls.append(check) or int(fail),lambda j: stamps[j['check']])
            self.assertTrue(step())
            self.assertEqual(calls,['guard'])
            self.assertFalse(step(True))
            self.assertEqual(calls,['graph'])
            self.assertTrue(step())
            self.assertEqual(calls,['graph'])
            self.assertTrue(step())
            self.assertEqual(calls,['handbook'])
            stamps['graph']='d'
            step()
            self.assertEqual(calls,['graph'])
            step()
            self.assertEqual(calls,['handbook'])
            jobs['DOC-01']['requires']=['BASE-01']
            step()
            self.assertEqual(calls,['handbook'])
            path.write_text('{')
            step()
            self.assertEqual(calls,['guard'])
            stamps['guard']='branch'
            step()
            self.assertEqual(calls,['guard'])


if __name__ == "__main__":
    unittest.main()
