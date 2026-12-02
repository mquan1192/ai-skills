"""Tests of shared/pylauncher.py: choice of the Python command and its messages in the user's language."""
import json
import os
import re
import unittest
from unittest import mock

import helpers
import pylauncher
from aiskills import i18n, installer_core

VIETNAMESE = re.compile("[àáảãạăằắẳẵặâầấẩẫậđèéẻẽẹêềếểễệìíỉĩịòóỏõọôồốổỗộơờớởỡợùúủũụưừứửữựỳýỷỹỵ]", re.I)
GOOD = {"version": [3, 12, 0], "fts5": True, "executable": "/usr/bin/python3"}
OLD = {"version": [3, 6, 9], "fts5": True, "executable": "/usr/bin/python3.6"}


def fake_probe(table):
    return lambda command: table.get(command)


def without_env(case):
    # tests must not depend on $AI_SKILLS_PYTHON of the machine that runs them
    patcher = mock.patch.dict(os.environ)
    patcher.start()
    case.addCleanup(patcher.stop)
    os.environ.pop(pylauncher.ENV, None)


class Choose(unittest.TestCase):
    def setUp(self):
        without_env(self)

    def test_env_python_comes_after_project_command(self):
        exe = os.path.abspath(__file__)          # any existing file stands for python.exe of a -portable zip
        env = pylauncher.normalize(exe)
        os.environ[pylauncher.ENV] = exe
        launcher, _info, tried = pylauncher.choose((3, 10), probe_fn=fake_probe({env: GOOD}))
        self.assertEqual((launcher, tried), (env, []))
        launcher, _info, _tried = pylauncher.choose((3, 10), existing=["python3"],
                                                    probe_fn=fake_probe({env: GOOD, "python3": GOOD}))
        self.assertEqual(launcher, "python3")

    def test_env_python_must_be_an_existing_absolute_path(self):
        for value in ("python.exe", "venv/Scripts/python.exe", os.path.abspath(__file__) + ".missing"):
            with self.subTest(value=value):
                os.environ[pylauncher.ENV] = value
                self.assertIsNone(pylauncher.from_env())
                launcher, _info, _tried = pylauncher.choose((3, 8), probe_fn=fake_probe({"python": GOOD}))
                self.assertEqual(launcher, "python")

    def test_first_usable_wins_and_refused_are_listed(self):
        launcher, info, tried = pylauncher.choose((3, 8), probe_fn=fake_probe({"python3": GOOD, "python": OLD}))
        self.assertEqual(launcher, "python3")
        self.assertEqual(info, GOOD)
        self.assertEqual(tried, [("python", "is Python 3.6, needs 3.8 or later")])

    def test_explicit_command_is_used_alone(self):
        launcher, _info, _tried = pylauncher.choose((3, 8), explicit="venv\\Scripts\\python.exe",
                                                    probe_fn=fake_probe({"venv/Scripts/python.exe": GOOD}))
        self.assertEqual(launcher, "venv/Scripts/python.exe")

    def test_unsafe_command_refused(self):
        with self.assertRaises(pylauncher.LauncherError) as caught:
            pylauncher.normalize("python; rm x")
        self.assertEqual(caught.exception.key, "launcher.unsafe")


class Messages(unittest.TestCase):
    def setUp(self):
        without_env(self)

    def strings(self, code):
        return i18n.Strings([installer_core.strings_folder()], code)

    def test_english_is_default_and_has_no_vietnamese(self):
        with self.assertRaises(pylauncher.LauncherError) as caught:
            pylauncher.choose((3, 8), probe_fn=fake_probe({}))
        text = str(caught.exception)
        self.assertTrue(text.startswith("no usable Python: "), text)
        self.assertIsNone(VIETNAMESE.search(text))
        self.assertEqual(caught.exception.message(self.strings("en")), text)

    def test_vietnamese_when_asked(self):
        with self.assertRaises(pylauncher.LauncherError) as caught:
            pylauncher.choose((3, 8), probe_fn=fake_probe({"python": OLD}), candidates=["python"],
                              strings=self.strings("vi"))
        self.assertEqual(str(caught.exception), "không có Python dùng được: `python` là Python 3.6, cần 3.8 trở lên")
        self.assertEqual(pylauncher.reason(None, (3, 8), False, self.strings("vi")), "không chạy được")
        self.assertEqual(pylauncher.reason(GOOD, (3, 8), False, self.strings("ja")), None)

    def test_every_message_is_in_the_tables(self):
        en = json.loads(helpers.read(os.path.join(installer_core.strings_folder(), "en.json")))
        vi = json.loads(helpers.read(os.path.join(installer_core.strings_folder(), "vi.json")))
        for key, text in pylauncher.MESSAGES.items():
            with self.subTest(key=key):
                self.assertEqual(en.get(key), text)
                self.assertIn(key, vi)
                self.assertIsNone(VIETNAMESE.search(text))
        self.assertEqual(sorted(k for k in en if k.startswith("launcher.")), sorted(pylauncher.MESSAGES))

    def test_source_has_no_vietnamese(self):
        self.assertIsNone(VIETNAMESE.search(helpers.read(os.path.join(helpers.SHARED, "pylauncher.py"))))


class ReviewFixes(unittest.TestCase):
    """Launcher: what probe may run, characters a hook command may not hold, quoted paths."""

    def calls_of_probe(self, command, which=None, path_env=None, **kw):
        calls = []

        def fake_run(argv, **_kw):
            calls.append(argv)
            raise OSError("not run in this test")

        env = dict(os.environ)
        if path_env is not None:
            env["PATH"] = path_env
        with mock.patch.object(pylauncher.subprocess, "run", fake_run), \
                mock.patch.dict(os.environ, env, clear=True):
            if which is not None:
                with mock.patch.object(pylauncher.shutil, "which", lambda name: which):
                    result = pylauncher.probe(command, **kw)
            else:
                result = pylauncher.probe(command, **kw)
        return result, calls

    def test_relative_path_from_a_project_file_is_never_run(self):
        folder = helpers.temp_dir(self)
        helpers.write(os.path.join(folder, "bin", "python"), "#!/bin/sh\n")
        old = os.getcwd()
        os.chdir(folder)
        self.addCleanup(os.chdir, old)
        for command in ("bin/python", "bin\\python", "./bin/python"):
            with self.subTest(command=command):
                result, calls = self.calls_of_probe(command)
                self.assertIsNone(result)
                self.assertEqual(calls, [])

    def test_relative_path_typed_by_the_user_is_tried(self):
        folder = helpers.temp_dir(self)
        helpers.write(os.path.join(folder, "bin", "python"), "#!/bin/sh\n")
        old = os.getcwd()
        os.chdir(folder)
        self.addCleanup(os.chdir, old)
        _result, calls = self.calls_of_probe("bin/python", user_path=True)
        self.assertEqual(len(calls), 1)
        self.assertTrue(os.path.isabs(calls[0][0]))

    def test_bare_name_found_only_in_the_current_folder_is_not_run(self):
        folder = helpers.temp_dir(self)
        other = helpers.temp_dir(self)
        result, calls = self.calls_of_probe("python", which=os.path.join(folder, "python.exe"), path_env=other)
        self.assertIsNone(result)
        self.assertEqual(calls, [])
        _result, calls = self.calls_of_probe("python", which=os.path.join(folder, "python.exe"), path_env=folder)
        self.assertEqual(len(calls), 1, "a folder that PATH names is fine")

    def test_more_shell_characters_are_refused(self):
        for command in ('python "x"', "C:/Py(3)/python.exe", "py %VAR%", "python!"):
            with self.subTest(command=command):
                with self.assertRaises(pylauncher.LauncherError) as caught:
                    pylauncher.normalize(command)
                self.assertEqual(caught.exception.key, "launcher.unsafe")
        self.assertEqual(pylauncher.normalize("py -3"), "py -3")

    def test_existing_path_with_parentheses_is_quoted(self):
        # "Program Files (x86)" must install: the path exists, so it is written inside quotes
        folder = os.path.join(helpers.temp_dir(self), "Program Files (x86)", "Python")
        exe = os.path.join(folder, "python.exe")
        helpers.write(exe, "")
        self.assertEqual(pylauncher.normalize(exe), '"%s"' % exe.replace("\\", "/"))
        with self.assertRaises(pylauncher.LauncherError):
            pylauncher.normalize(exe + " (x)")    # parentheses outside an existing file path

    def test_quoted_path_written_by_the_installer_is_used_again(self):
        # install with --python "<path with spaces / (x86)>", then run again without --python: same command
        for parts in (("Program Files (x86)", "Python"), ("dir with space", "py")):
            with self.subTest(folder=parts[0]):
                exe = os.path.join(helpers.temp_dir(self), *parts, "python.exe")
                helpers.write(exe, "")
                written = pylauncher.normalize(exe)
                settings = {"hooks": {"SessionStart": [{"hooks": [
                    {"type": "command", "command": written + " -I -S hooks/run.py"}]}]}}
                existing = pylauncher.used_in(settings, ["run.py"])
                self.assertEqual(existing, [written])
                launcher, _info, tried = pylauncher.choose((3, 8), existing=existing,
                                                           probe_fn=fake_probe({written: GOOD}))
                self.assertEqual(launcher, written)
                self.assertEqual(tried, [])

    def test_quoted_value_not_written_by_the_installer_is_refused(self):
        folder = helpers.temp_dir(self)
        exe = os.path.join(folder, "python.exe")
        helpers.write(exe, "")
        exe = exe.replace("\\", "/")
        for value in ('"bin/python.exe"', '"%s"' % os.path.join(folder, "missing.exe").replace("\\", "/"),
                      '"%s%%x%%"' % exe, '"%s" -X' % exe, '"py" "-3"'):
            with self.subTest(value=value):
                self.assertIsNone(pylauncher.recorded(value))
        self.assertEqual(pylauncher.recorded("python3"), "python3")
        self.assertIsNone(pylauncher.recorded("C:/Py(3)/python.exe"))


if __name__ == "__main__":
    unittest.main()
