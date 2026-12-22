"""test_check_log.py - tools/check.py: the full output goes to a log file, the screen names EVERY failed case.

Before 4.0.0 a failed test step printed its whole output (hundreds of lines) and the run left nothing behind, so a
long run could not be read afterwards. Now: one verdict line per step, one "[FAIL] <step> FAIL: <case>" line per
failed case, the full output in a log file (--log, QKIT_CHECK_LOG, else qkit-check.log in the temporary folder).
Every temporary folder is made with tempfile.TemporaryDirectory (prefix qk-chklog-); tearDownModule checks that none
is left.
Run: python -I -B -m unittest discover -s tools/tests -p "test_check_log.py"
"""
import contextlib
import glob
import io
import os
import sys
import tempfile
import unittest
from unittest import mock

import helpers

sys.path.insert(0, helpers.TOOLS)
import check  # noqa: E402

PREFIX = "qk-chklog-"

TESTS_A = '''import unittest


class A(unittest.TestCase):
    def test_green(self):
        pass

    def test_red_one(self):
        self.assertEqual(1, 2)

    def test_boom(self):
        raise RuntimeError("boom")

    def test_sub(self):
        for n in (1, 2):
            with self.subTest(n=n):
                self.assertEqual(n, 1)
'''
TESTS_P = '''import unittest


class B(unittest.TestCase):
    def test_plugin_red(self):
        self.fail("plugin case")
'''
SAMPLE = """test_green (test_a.A.test_green) ... ok
test_red_one (test_a.A.test_red_one) ... FAIL
======================================================================
FAIL: test_red_one (test_a.A.test_red_one)
----------------------------------------------------------------------
Traceback (most recent call last):
FAIL: this line of a test's own output is not a case name
ERROR: test_boom (test_a.A.test_boom)
ERROR: setUpClass (test_a.C)
FAIL: test_sub (test_a.A.test_sub) (n=2)
FAIL: test_red_one (test_a.A.test_red_one)
"""


def tearDownModule():
    left = glob.glob(os.path.join(tempfile.gettempdir(), PREFIX + "*"))
    assert not left, "temporary folder left behind: %s" % left


class FailedCases(unittest.TestCase):
    def test_every_failed_case_is_read_once_with_its_subtest(self):
        self.assertEqual(check.failed_cases(SAMPLE), [
            "FAIL: test_red_one (test_a.A.test_red_one)",
            "ERROR: test_boom (test_a.A.test_boom)",
            "ERROR: setUpClass (test_a.C)",
            "FAIL: test_sub (test_a.A.test_sub) (n=2)"])

    def test_green_output_has_no_case(self):
        self.assertEqual(check.failed_cases("Ran 3 tests in 0.1s\n\nOK\n"), [])


class Run(unittest.TestCase):
    def setUp(self):
        holder = tempfile.TemporaryDirectory(prefix=PREFIX)
        self.addCleanup(holder.cleanup)
        self.root = holder.name
        self.log = os.path.join(self.root, "out", "check.log")

    def put(self, rel, text):
        helpers.write(os.path.join(self.root, *rel.split("/")), text)

    def red_tree(self):
        self.put("tools/tests/test_a.py", TESTS_A)
        self.put("plugins/p/tests/test_b.py", TESTS_P)

    def run_check(self, *extra, steps=()):
        buf = io.StringIO()
        with mock.patch.object(check, "STEPS", list(steps)), contextlib.redirect_stdout(buf):
            code = check.main(["--root", self.root] + list(extra))
        return code, buf.getvalue()

    def test_screen_names_every_failed_case_and_not_the_traceback(self):
        self.red_tree()
        code, out = self.run_check("--log", self.log)
        self.assertEqual(code, 1, out)
        for case in ("FAIL: test_red_one (test_a.A.test_red_one)", "ERROR: test_boom (test_a.A.test_boom)",
                     "FAIL: test_sub (test_a.A.test_sub) (n=2)"):
            self.assertIn("[FAIL] tests        " + case, out)
        self.assertIn("[FAIL] tests:p      FAIL: test_plugin_red (test_b.B.test_plugin_red)", out)
        self.assertNotIn("Traceback", out)
        self.assertNotIn("AssertionError", out)
        self.assertEqual(out.strip().splitlines()[-1], "check: FAIL (3 step(s), 2 failed)")

    def test_log_holds_the_whole_output_of_every_step_with_lf_only(self):
        self.red_tree()
        self.run_check("--log", self.log)
        with open(self.log, "rb") as handle:
            data = handle.read()
        self.assertNotIn(b"\r", data)
        text = data.decode("utf-8")
        self.assertIn("===== tests [FAIL] =====", text)
        self.assertIn("===== tests:p [FAIL] =====", text)
        self.assertIn("Traceback (most recent call last)", text)
        self.assertIn("RuntimeError: boom", text)
        self.assertIn("plugin case", text)
        self.assertTrue(text.rstrip().endswith("check: FAIL (3 step(s), 2 failed)"))

    def test_log_line_comes_before_the_final_verdict_line(self):
        self.red_tree()
        _code, out = self.run_check("--log", self.log)
        lines = out.strip().splitlines()
        self.assertEqual(lines[-2], "log: " + self.log)

    def test_green_run_writes_the_log_too_and_names_no_case(self):
        self.put("tools/tests/test_ok.py", "import unittest\n\n\nclass T(unittest.TestCase):\n"
                                           "    def test_ok(self):\n        pass\n")
        code, out = self.run_check("--log", self.log)
        self.assertEqual(code, 0, out)
        self.assertNotIn("[FAIL]", out)
        self.assertTrue(os.path.isfile(self.log))

    def test_no_log_writes_nothing_and_prints_no_log_line(self):
        self.red_tree()
        _code, out = self.run_check("--no-log", "--log", self.log)
        self.assertFalse(os.path.exists(self.log))
        self.assertNotIn("log:", out)

    def test_log_that_cannot_be_written_is_said_and_does_not_change_the_verdict(self):
        self.red_tree()
        blocker = os.path.join(self.root, "blocker")
        helpers.write(blocker, "a file, not a folder")
        code, out = self.run_check("--log", os.path.join(blocker, "sub", "check.log"))
        self.assertEqual(code, 1)
        self.assertIn("log: not written (", out)

    def test_default_log_name_comes_from_the_environment_or_the_temporary_folder(self):
        with mock.patch.dict(os.environ, {"QKIT_CHECK_LOG": self.log}):
            self.assertEqual(check.default_log(), self.log)
        with mock.patch.dict(os.environ, {"QKIT_CHECK_LOG": ""}):
            self.assertEqual(check.default_log(), os.path.join(tempfile.gettempdir(), "qkit-check.log"))

    def test_a_failed_test_step_without_a_readable_case_points_to_the_log(self):
        self.put("tools/tests/test_broken.py", "this is not python (\n")
        code, out = self.run_check("--log", self.log)
        self.assertEqual(code, 1, out)
        # an import error is a case too: ERROR: test_broken (unittest.loader._FailedTest.test_broken)
        self.assertIn("[FAIL] tests        ERROR: test_broken (unittest.loader._FailedTest.test_broken)", out)

    def test_a_failed_check_step_still_prints_its_own_output(self):
        code, out = self.run_check("--no-tests", "--log", self.log, steps=[("boom", ["no_such_check.py"])])
        self.assertEqual(code, 1)
        self.assertIn("[FAIL] boom", out)
        self.assertIn("no_such_check.py", out)

    def test_verbose_prints_the_whole_output_of_a_failed_test_step(self):
        self.red_tree()
        _code, out = self.run_check("-v", "--log", self.log)
        self.assertIn("Traceback", out)


if __name__ == "__main__":
    unittest.main()
