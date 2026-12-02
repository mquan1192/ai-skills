"""Tests of shared/run-hook.sh, the bash wrapper that starts the Python hook scripts.

The wrapper calls Python with -I, which makes Python ignore PYTHONUTF8 / PYTHONIOENCODING. Without UTF-8 mode,
stdout through a pipe uses the system code page (1252 or 932 on most Windows machines) and a hook that prints
Vietnamese or Japanese text fails. The probe below stands in for such a machine: when UTF-8 mode is off it
encodes with cp1252, as Python would there, so the test fails on any machine if the wrapper loses -X utf8.
"""
import json
import os
import shutil
import subprocess
import sys
import unittest
from unittest import mock

import helpers

TEXT = "Tiếng Việt · 日本語"
PROBE = '''import json, sys
text = sys.stdin.read().strip()
# stand-in for a Windows machine on code page 1252: that is the encoding Python uses there without UTF-8 mode
encoding = "utf-8" if sys.flags.utf8_mode else "cp1252"
line = json.dumps({"utf8_mode": sys.flags.utf8_mode, "isolated": sys.flags.isolated, "text": text,
                   "args": sys.argv[1:]}, ensure_ascii=False)
sys.stdout.buffer.write((line + "\\n").encode(encoding))
'''
CRASH = 'raise SystemExit("boom")\n'


def find_bash():
    """Git Bash on Windows (never the WSL launcher in System32 or the Store alias), bash elsewhere."""
    override = os.environ.get("AI_SKILLS_BASH")
    if override:
        return override
    if os.name != "nt":
        return shutil.which("bash")
    found = []
    git = shutil.which("git")
    if git:
        base = os.path.dirname(os.path.dirname(os.path.realpath(git)))
        found += [os.path.join(base, "bin", "bash.exe"), os.path.join(base, "usr", "bin", "bash.exe")]
    for folder in (os.environ.get("ProgramFiles", ""), os.environ.get("ProgramW6432", "")):
        if folder:
            found.append(os.path.join(folder, "Git", "bin", "bash.exe"))
    for path in found:
        if os.path.isfile(path):
            return path
    return None


class RequireBash(unittest.TestCase):
    def run_first_hook_test(self, env):
        name = unittest.TestLoader().getTestCaseNames(RunHook)[0]
        result = unittest.TestResult()
        with mock.patch.dict(os.environ, env), mock.patch.object(sys.modules[__name__], "find_bash", lambda: None):
            RunHook(name).run(result)
        return result

    def test_missing_bash_fails_when_ci_requires_bash_and_is_skipped_otherwise(self):
        result = self.run_first_hook_test({"AI_SKILLS_REQUIRE_BASH": "1"})
        self.assertEqual((len(result.failures), len(result.skipped)), (1, 0))
        result = self.run_first_hook_test({"AI_SKILLS_REQUIRE_BASH": "0"})
        self.assertEqual((len(result.failures), len(result.skipped)), (0, 1))


class RunHook(unittest.TestCase):
    def setUp(self):
        self.bash = find_bash()
        if not self.bash:
            if os.environ.get("AI_SKILLS_REQUIRE_BASH") == "1":
                self.fail("bash not found and AI_SKILLS_REQUIRE_BASH=1 (CI must run the hook tests)")
            self.skipTest("bash not found (Windows: install Git for Windows or set AI_SKILLS_BASH)")
        self.hooks = os.path.join(helpers.temp_dir(self), "hooks")
        os.makedirs(self.hooks)
        shutil.copyfile(os.path.join(helpers.SHARED, "run-hook.sh"), os.path.join(self.hooks, "run-hook.sh"))
        helpers.write(os.path.join(self.hooks, "probe.py"), PROBE)
        helpers.write(os.path.join(self.hooks, "crash.py"), CRASH)

    def run_hook(self, *args, stdin=TEXT, python=None, path=None):
        env = dict(os.environ)
        env["AI_SKILLS_PYTHON"] = sys.executable.replace("\\", "/") if python is None else python
        if not env["AI_SKILLS_PYTHON"]:
            del env["AI_SKILLS_PYTHON"]
        if path is not None:
            env["PATH"] = path
        proc = subprocess.run([self.bash, os.path.join(self.hooks, "run-hook.sh")] + list(args),
                              input=stdin.encode("utf-8"), stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                              env=env, timeout=60)
        return proc.returncode, proc.stdout, proc.stderr

    def test_utf8_output_on_code_page_1252(self):
        code, out, _err = self.run_hook("probe.py", "a b")
        self.assertEqual(code, 0)
        self.assertTrue(out, "no output: the probe failed to encode under code page 1252 (no UTF-8 mode)")
        data = json.loads(out.decode("utf-8"))
        self.assertEqual(data["utf8_mode"], 1)
        self.assertEqual(data["isolated"], 1)
        self.assertEqual(data["text"], TEXT)
        self.assertEqual(data["args"], ["a b"])

    def test_bad_names_are_refused_silently(self):
        for name in ("../probe.py", "sub/probe.py", "-c", "missing.py", ""):
            with self.subTest(name=name):
                code, out, err = self.run_hook(name)
                self.assertEqual((code, out, err), (0, b"", b""))

    def windows_only_path(self):
        # PATH with only the folder of bash: no python, python3 or py there (Git for Windows)
        if os.name != "nt":
            self.skipTest("Windows path form; elsewhere bash and python share /usr/bin")
        return os.path.dirname(self.bash)

    def test_ai_skills_python_as_windows_path(self):
        # setx AI_SKILLS_PYTHON "<folder>\python\python.exe" (the -portable zip): backslashes, no python in PATH
        path = self.windows_only_path()
        code, out, _err = self.run_hook("probe.py", python=sys.executable.replace("/", "\\"), path=path)
        self.assertEqual(code, 0)
        self.assertEqual(json.loads(out.decode("utf-8"))["text"], TEXT)

    def test_no_python_stays_silent(self):
        path = self.windows_only_path()
        self.assertEqual(self.run_hook("probe.py", python="", path=path), (0, b"", b""))

    def test_crash_stays_exit_0(self):
        code, _out, _err = self.run_hook("crash.py")
        self.assertEqual(code, 0)


if __name__ == "__main__":
    unittest.main()
