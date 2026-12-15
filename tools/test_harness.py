import io
import unittest
from contextlib import redirect_stdout
from unittest.mock import Mock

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

    def test_sections(self):
        h.sections("## BASE-01\na\n## BASE-02\nb", ["BASE-01", "BASE-02"])
        for text in ("## BASE-01\na", "## BASE-01\na\n## BASE-02\n ",
                     "## BASE-01\na\n## BASE-01\nb\n## BASE-02\nc"):
            with self.assertRaises(ValueError):
                h.sections(text, ["BASE-01", "BASE-02"])

    def test_empty_suite_is_failure(self):
        self.assertFalse(check_suite.run(unittest.TestSuite()))


if __name__ == "__main__":
    unittest.main()
