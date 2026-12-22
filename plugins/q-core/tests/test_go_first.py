"""Tests of the Go-first router path of q-core (3.0.1, experimental): hooks/run-hook.sh + lib/aiskills/gorouter.py.

Run from the repository root:  python -I -B plugins/q-core/tests/test_go_first.py
The q.exe build is not in the repository (go/bin is not committed). The cases that need it take QKIT_TEST_QEXE, else
plugins/q-core/go/bin/q.exe; without one they are skipped, and with QKIT_REQUIRE_GO=1 (the release gate) they fail.
Each case copies q-core into a temporary folder (with a fake project and Claude home), runs the real hook command
through Git Bash and checks who answered:
  go runs       known q.exe: the first hook checks it (q.exe.ok), the next one is answered with no Python on PATH
  missing       no q.exe: Python answers, no check file
  broken        bytes that are no known build: q.exe.bad (SHA-256), Python answers; the check is not repeated
  run fails     q.exe.ok but q.exe cannot run: Python answers the same input, q.exe.bad (exit code)
  switches      QKIT_ROUTER=python and go/bin/q.exe.off: q.exe never runs, no check
  selftest      known SHA-256 but a failing selftest: q.exe.bad, no q.exe.ok (in-process, gorouter.verify)
Standard library only. Windows only (q.exe is a Windows build); elsewhere the cases are skipped.
"""
import json
import os
import shutil
import subprocess
import sys
import tempfile
import time
import unittest
import uuid

HERE = os.path.dirname(os.path.abspath(__file__))
PLUGIN = os.path.dirname(HERE)
sys.path.insert(0, os.path.join(PLUGIN, "lib"))
from aiskills import gorouter  # noqa: E402 - the module under test

PROMPT = "trạng thái tự động"  # a request about the auto switches: the router always answers it with one line


def find_bash():
    """Git Bash on Windows (never the WSL launcher in System32), bash elsewhere; AI_SKILLS_BASH overrides."""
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


def real_qexe():
    path = os.environ.get("QKIT_TEST_QEXE") or os.path.join(PLUGIN, "go", "bin", "q.exe")
    return path if os.path.isfile(path) else None


class GoFirst(unittest.TestCase):
    def setUp(self):
        if os.name != "nt":
            self.skipTest("q.exe is a Windows build; elsewhere Python always answers")
        self.bash = find_bash()
        if not self.bash:
            self.skipTest("Git Bash not found (set AI_SKILLS_BASH)")
        self.tmp = tempfile.mkdtemp(prefix="qcore-go-")
        self.addCleanup(shutil.rmtree, self.tmp, True)
        self.root = os.path.join(self.tmp, "q-core")
        shutil.copytree(PLUGIN, self.root, ignore=shutil.ignore_patterns("__pycache__", "*.pyc", "tests", "bin"))
        self.bin = os.path.join(self.root, "go", "bin")
        os.makedirs(self.bin)
        self.home = os.path.join(self.tmp, "home")
        self.project = os.path.join(self.tmp, "project")
        os.makedirs(self.home)
        os.makedirs(self.project)

    def need_qexe(self):
        exe = real_qexe()
        if not exe:
            if os.environ.get("QKIT_REQUIRE_GO") == "1":
                self.fail("QKIT_REQUIRE_GO=1 but no q.exe (QKIT_TEST_QEXE or plugins/q-core/go/bin/q.exe)")
            self.skipTest("no q.exe build at hand (QKIT_TEST_QEXE)")
        shutil.copyfile(exe, os.path.join(self.bin, "q.exe"))
        return exe

    def junk_qexe(self):
        with open(os.path.join(self.bin, "q.exe"), "wb") as handle:
            handle.write(b"not a program\n")

    def hook(self, python=True, **env_extra):
        """(stdout, stderr) of one UserPromptSubmit through the real hook command; python=False: none on PATH."""
        env = dict(os.environ, CLAUDE_CONFIG_DIR=self.home, CLAUDE_PLUGIN_ROOT=self.root)
        for name in ("CLAUDE_PROJECT_DIR", "AI_SKILLS_STATE_DIR", "AI_SKILLS_PYTHON", "QKIT_ROUTER"):
            env.pop(name, None)
        if python:
            env["AI_SKILLS_PYTHON"] = sys.executable.replace("\\", "/")
        else:
            env["AI_SKILLS_PYTHON"] = "/no/such/python"
            env["PATH"] = os.path.dirname(self.bash)  # Git for Windows: no python, python3 or py next to bash
        env.update(env_extra)
        data = {"hook_event_name": "UserPromptSubmit", "session_id": "s-%s" % uuid.uuid4().hex[:8],
                "prompt": PROMPT, "cwd": self.project}
        proc = subprocess.run([self.bash, os.path.join(self.root, "hooks", "run-hook.sh"), "auto.py", "hook",
                               "--plugin", "q-core", "--root", self.project],
                              input=json.dumps(data, ensure_ascii=False).encode("utf-8"),
                              stdout=subprocess.PIPE, stderr=subprocess.PIPE, env=env, timeout=60)
        self.assertEqual(proc.returncode, 0)
        return proc.stdout.decode("utf-8", "replace"), proc.stderr.decode("utf-8", "replace")

    def line(self, out):
        self.assertTrue(out.strip(), "no answer")
        return json.loads(out)["hookSpecificOutput"]["additionalContext"]

    def marks(self):
        return sorted(n for n in os.listdir(self.bin) if n.startswith("q.exe."))

    def bad_text(self):
        with open(os.path.join(self.bin, "q.exe.bad"), encoding="utf-8") as handle:
            return handle.read()

    # ------------------------------------------------------------------ cases
    def test_go_runs_after_its_check(self):
        self.need_qexe()
        python_line = None
        out, _ = self.hook()                       # first hook: go-verify (SHA-256 + selftest), then q.exe answers
        self.assertEqual(self.marks(), ["q.exe.ok"])
        first = self.line(out)
        out, _ = self.hook(python=False)            # no Python anywhere: only q.exe can answer
        self.assertEqual(self.line(out), first)
        self.assertEqual(self.marks(), ["q.exe.ok"])
        out, _ = self.hook(QKIT_ROUTER="python")    # the same request answered by Python: the same line
        python_line = self.line(out)
        self.assertEqual(python_line, first)

    def test_missing_qexe_python_answers(self):
        out, _ = self.hook()
        self.line(out)
        self.assertEqual(self.marks(), [])
        out, _ = self.hook(python=False)
        self.assertEqual(out, "")

    def test_broken_qexe_python_answers_and_check_runs_once(self):
        self.junk_qexe()
        out, _ = self.hook()
        self.line(out)
        self.assertEqual(self.marks(), ["q.exe.bad"])
        self.assertIn("SHA-256", self.bad_text())
        before = os.stat(os.path.join(self.bin, "q.exe.bad")).st_mtime_ns
        out, _ = self.hook()
        self.line(out)
        self.assertEqual(os.stat(os.path.join(self.bin, "q.exe.bad")).st_mtime_ns, before, "checked again")
        out, _ = self.hook(python=False)            # q.exe.bad: q.exe is not tried, and there is no Python
        self.assertEqual(out, "")

    def test_failing_run_falls_back_to_python(self):
        self.junk_qexe()
        time.sleep(0.05)
        with open(os.path.join(self.bin, "q.exe.ok"), "w", encoding="utf-8") as handle:
            handle.write("stale check\n")           # newer than q.exe: run-hook.sh tries it
        out, _ = self.hook()
        self.line(out)                              # Python answered the same input
        self.assertEqual(self.marks(), ["q.exe.bad"])
        self.assertIn("exited", self.bad_text())

    def test_switches_keep_python(self):
        self.need_qexe()
        out, _ = self.hook(QKIT_ROUTER="python")
        self.line(out)
        self.assertEqual(self.marks(), [])
        out, _ = self.hook(python=False, QKIT_ROUTER="python")
        self.assertEqual(out, "")
        with open(os.path.join(self.bin, "q.exe.off"), "w", encoding="utf-8") as handle:
            handle.write("off\n")
        out, _ = self.hook()
        self.line(out)
        self.assertEqual(self.marks(), ["q.exe.off"])
        out, _ = self.hook(python=False)
        self.assertEqual(out, "")


class Verify(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.mkdtemp(prefix="qcore-gov-")
        self.addCleanup(shutil.rmtree, self.tmp, True)
        self.bin = os.path.join(self.tmp, "go", "bin")
        os.makedirs(self.bin)

    def test_known_sha_but_failing_selftest_is_bad(self):
        exe = os.path.join(self.bin, "q.exe")
        with open(exe, "wb") as handle:
            handle.write(b"no program")
        digest = gorouter.sha256(exe)
        saved = dict(gorouter.QEXE_SHA256)
        gorouter.QEXE_SHA256[digest] = "test"       # in this process only; no switch outside the code
        try:
            state, reason = gorouter.verify(self.tmp)
        finally:
            gorouter.QEXE_SHA256.clear()
            gorouter.QEXE_SHA256.update(saved)
        self.assertEqual(state, "bad")
        self.assertIn("selftest", reason)
        self.assertFalse(os.path.exists(os.path.join(self.bin, "q.exe.ok")))
        self.assertTrue(os.path.exists(os.path.join(self.bin, "q.exe.bad")))

    def test_unknown_sha_is_bad_without_running(self):
        exe = os.path.join(self.bin, "q.exe")
        with open(exe, "wb") as handle:
            handle.write(b"other build")
        with open(os.path.join(self.bin, "q.exe.ok"), "w", encoding="utf-8") as handle:
            handle.write("old\n")
        state, reason = gorouter.verify(self.tmp)
        self.assertEqual(state, "bad")
        self.assertIn("SHA-256", reason)
        self.assertFalse(os.path.exists(os.path.join(self.bin, "q.exe.ok")))

    def test_missing_writes_nothing(self):
        self.assertEqual(gorouter.verify(self.tmp)[0], "missing")
        self.assertEqual(os.listdir(self.bin), [])

    def test_status_names_the_switch(self):
        exe = os.path.join(self.bin, "q.exe")
        with open(exe, "wb") as handle:
            handle.write(b"x")
        level, text = gorouter.status(self.tmp, env={"QKIT_ROUTER": "python"})
        if os.name == "nt":
            self.assertEqual(level, "OK")
            self.assertIn("QKIT_ROUTER=python", text)

    def test_release_sha_is_listed(self):
        self.assertIn("ff48678178bbe3f9d54aac997d93b97089d995d4aeb4738bf619c7bbd4ad9ad4", gorouter.QEXE_SHA256)
        exe = real_qexe()
        if exe:
            self.assertIn(gorouter.sha256(exe), gorouter.QEXE_SHA256)


if __name__ == "__main__":
    unittest.main()
