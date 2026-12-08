"""test_doctor.py - G-4: lib/aiskills/doctor.py (read-only checks, exit codes) and the no-python marker that
hooks/run-hook.sh leaves when it finds no Python 3.8+ (only in an existing .workflow/local, never through a link).

Run: python -I -B tests/test_doctor.py   (or tests/run_tests.py)
"""
import os
import shutil
import subprocess
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from flowtest import HOOKS, LIB, find_bash, make_dir_link  # noqa: E402

DOCTOR = os.path.join(LIB, "aiskills", "doctor.py")


class Doctor(unittest.TestCase):
    def setUp(self):
        self.root = tempfile.mkdtemp(prefix="flowtest-sample-doctor-")
        self.addCleanup(shutil.rmtree, self.root, True)

    def doctor(self, env=None):
        proc = subprocess.run([sys.executable, "-I", "-B", DOCTOR, "--root", self.root], capture_output=True,
                              timeout=60, env=env)
        return proc.returncode, proc.stdout.decode("utf-8")

    def write(self, rel, text):
        path = os.path.join(self.root, *rel.split("/"))
        os.makedirs(os.path.dirname(path), exist_ok=True)
        with open(path, "w", encoding="utf-8") as handle:
            handle.write(text)
        return path

    def test_clean_project_is_ok_and_read_only(self):
        code, out = self.doctor()
        self.assertEqual(code, 0, out)
        self.assertIn("doctor: OK", out)
        self.assertIn("no marker", out)
        self.assertEqual(os.listdir(self.root), [], "read-only")

    def test_marker_is_reported_and_kept(self):
        marker = self.write(".workflow/local/no-python", "flow_context.py\n")
        code, out = self.doctor()
        self.assertEqual(code, 0, out)
        self.assertRegex(out, r"(?m)^WARN no-python .*no Python 3\.8\+")
        self.assertTrue(os.path.isfile(marker), "the doctor deletes nothing")

    def test_result_line_says_warn_when_a_check_warns(self):
        self.write(".workflow/local/no-python", "flow_context.py\n")
        code, out = self.doctor()
        self.assertEqual(code, 0, "a WARN does not fail")
        self.assertEqual(out.strip().splitlines()[-1], "doctor: WARN (1)", "someone reading only the last line sees it")

    def test_bad_config_and_bad_launcher_fail(self):
        self.write(".workflow/workflow.config.json", "{not json")
        env = dict(os.environ, AI_SKILLS_PYTHON=os.path.join(self.root, "missing-python.exe"))
        code, out = self.doctor(env)
        self.assertEqual(code, 1, out)
        self.assertIn("not valid JSON", out)
        self.assertIn("names no file", out)
        self.assertIn("doctor: FAIL (2)", out)


@unittest.skipUnless(find_bash(), "bash not found")
class Marker(unittest.TestCase):
    """run-hook.sh with no Python on PATH and no AI_SKILLS_PYTHON."""

    def setUp(self):
        self.root = tempfile.mkdtemp(prefix="flowtest-sample-marker-")
        self.addCleanup(shutil.rmtree, self.root, True)
        self.empty = tempfile.mkdtemp(prefix="flowtest-sample-nopath-")
        self.addCleanup(shutil.rmtree, self.empty, True)

    def run_hook(self):
        env = {"PATH": self.empty, "CLAUDE_PROJECT_DIR": self.root.replace("\\", "/"),
               "SYSTEMROOT": os.environ.get("SYSTEMROOT", "")}
        script = os.path.join(HOOKS, "run-hook.sh").replace("\\", "/")
        proc = subprocess.run([find_bash(), script, "flow_context.py"], input=b"{}", capture_output=True,
                              timeout=60, env=env)
        return proc.returncode, proc.stdout.decode("utf-8", "replace")

    def test_marker_written_only_in_existing_project_dir(self):
        self.assertEqual(self.run_hook(), (0, ""))
        self.assertFalse(os.path.exists(os.path.join(self.root, ".workflow")), "no folder is created")
        os.makedirs(os.path.join(self.root, ".workflow", "local"))
        self.assertEqual(self.run_hook(), (0, ""), "still silent, still exit 0")
        with open(os.path.join(self.root, ".workflow", "local", "no-python"), encoding="utf-8") as handle:
            self.assertEqual(handle.read().strip(), "flow_context.py")

    def test_marker_not_written_through_a_link(self):
        outside = tempfile.mkdtemp(prefix="flowtest-sample-outside-")
        self.addCleanup(shutil.rmtree, outside, True)
        os.makedirs(os.path.join(self.root, ".workflow"))
        if not make_dir_link(os.path.join(self.root, ".workflow", "local"), outside):
            self.skipTest("cannot make a folder link here")
        self.assertEqual(self.run_hook(), (0, ""))
        self.assertEqual(os.listdir(outside), [], "nothing written through the link")


if __name__ == "__main__":
    unittest.main()
