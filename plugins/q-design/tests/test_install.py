"""Tests of the folder installer setup/install.py of the design plugin. Standard library only.

Run from the repository root:  python -B plugins/q-design/tests/test_install.py
The installer needs lib/aiskills/ (copied from shared/ by tools/sync_shared.py), so the plugin folder must be
complete, as it is in the repository.
"""
import hashlib
import os
import shutil
import subprocess
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
PLUGIN = os.path.dirname(HERE)
INSTALL = os.path.join(PLUGIN, "setup", "install.py")
SKILL_SRC = os.path.join(PLUGIN, "skills", "web")


def run_install(*args):
    env = dict(os.environ)
    env["PYTHONUTF8"] = "1"
    env["PYTHONIOENCODING"] = "utf-8"
    proc = subprocess.run([sys.executable, "-I", "-B", INSTALL] + list(args), cwd=tempfile.gettempdir(), env=env,
                          stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    return proc.returncode, proc.stdout.decode("utf-8", "replace") + proc.stderr.decode("utf-8", "replace")


def sha(path):
    with open(path, "rb") as handle:
        return hashlib.sha256(handle.read()).hexdigest()


def expected_skill_md():
    """SKILL.md as a folder install writes it: the frontmatter name is the folder name design-web (2.x folder names kept)."""
    with open(os.path.join(SKILL_SRC, "SKILL.md"), "rb") as handle:
        data = handle.read()
    assert data.startswith(b"---\nname: web\n")
    return data.replace(b"---\nname: web\n", b"---\nname: design-web\n", 1)


def source_files():
    out = []
    for current, _dirs, files in os.walk(SKILL_SRC):
        for name in files:
            if not name.endswith(".pyc") and "__pycache__" not in current:
                out.append(os.path.relpath(os.path.join(current, name), SKILL_SRC).replace(os.sep, "/"))
    return sorted(out)


class InstallTests(unittest.TestCase):
    def setUp(self):
        self.project = tempfile.mkdtemp(prefix="design-web-install-")
        self.addCleanup(shutil.rmtree, self.project, True)
        self.skill = os.path.join(self.project, ".claude", "skills", "design-web")

    def test_dry_run_writes_nothing(self):
        code, out = run_install("--target", self.project)
        self.assertEqual(code, 0, out)
        self.assertEqual(os.listdir(self.project), [])
        self.assertIn("--apply", out)

    def test_apply_installs_every_file_byte_for_byte(self):
        code, out = run_install("--target", self.project, "--apply")
        self.assertEqual(code, 0, out)
        names = source_files()
        self.assertGreater(len(names), 50)
        for rel in names:
            installed = os.path.join(self.skill, *rel.split("/"))
            if rel == "SKILL.md":
                with open(installed, "rb") as handle:
                    self.assertEqual(handle.read(), expected_skill_md(), rel)
            else:
                self.assertEqual(sha(installed), sha(os.path.join(SKILL_SRC, *rel.split("/"))), rel)
        self.assertTrue(os.path.isfile(os.path.join(self.project, ".design", "install-record.json")))

    def test_never_touches_claude_md_or_settings(self):
        run_install("--target", self.project, "--apply")
        self.assertFalse(os.path.exists(os.path.join(self.project, "CLAUDE.md")))
        self.assertFalse(os.path.exists(os.path.join(self.project, ".claude", "settings.json")))

    def test_second_run_has_nothing_to_do(self):
        run_install("--target", self.project, "--apply")
        code, out = run_install("--target", self.project, "--apply")
        self.assertEqual(code, 0, out)
        self.assertNotIn("Đã ghi", out)

    def test_uninstall_removes_untouched_files_and_keeps_edited_ones(self):
        run_install("--target", self.project, "--apply")
        edited = os.path.join(self.skill, "references", "typography.md")
        with open(edited, "a", encoding="utf-8") as handle:
            handle.write("\nmy own note\n")
        code, out = run_install("--target", self.project, "--uninstall", "--apply")
        self.assertEqual(code, 0, out)
        self.assertTrue(os.path.isfile(edited), "an edited file must stay")
        self.assertFalse(os.path.exists(os.path.join(self.skill, "SKILL.md")))

    def test_foreign_skill_with_same_name_blocks_until_adopt(self):
        os.makedirs(self.skill)
        foreign = os.path.join(self.skill, "SKILL.md")
        with open(foreign, "w", encoding="utf-8") as handle:
            handle.write("someone else's skill\n")
        code, out = run_install("--target", self.project, "--apply")
        self.assertEqual(code, 2, out)
        with open(foreign, encoding="utf-8") as handle:
            self.assertEqual(handle.read(), "someone else's skill\n")
        code, out = run_install("--target", self.project, "--apply", "--adopt")
        self.assertEqual(code, 0, out)
        with open(foreign, "rb") as handle:
            self.assertEqual(handle.read(), expected_skill_md())

    def test_folder_install_names_the_skill_after_its_folder(self):
        # plugin install: /q-design:web (name: web); folder install: /design-web, so the installed name is design-web
        code, out = run_install("--target", self.project, "--apply")
        self.assertEqual(code, 0, out)
        with open(os.path.join(self.skill, "SKILL.md"), encoding="utf-8") as handle:
            self.assertTrue(handle.read().startswith("---\nname: design-web\n"))
        self.assertFalse(os.path.exists(os.path.join(self.project, ".claude", "skills", "web")))
        with open(os.path.join(SKILL_SRC, "SKILL.md"), encoding="utf-8") as handle:
            self.assertTrue(handle.read().startswith("---\nname: web\n"), "the plugin copy keeps name: web")

    def test_old_state_folder_is_named_and_left_alone(self):
        # version 1 kept its state in .webdesign/; the installer says so, never reads it, uses .design/
        old = os.path.join(self.project, ".webdesign")
        os.makedirs(old)
        with open(os.path.join(old, "install-record.json"), "w", encoding="utf-8") as handle:
            handle.write("{}\n")
        code, out = run_install("--target", self.project, "--apply", "--language", "en")
        self.assertEqual(code, 0, out)
        self.assertIn(".webdesign/", out)
        self.assertTrue(os.path.isfile(os.path.join(self.project, ".design", "install-record.json")))
        self.assertEqual(os.listdir(old), ["install-record.json"])

    def test_undo_command_quotes_the_target(self):
        # the printed rollback command must still work when the project path has a space
        spaced = os.path.join(self.project, "my project")
        os.makedirs(spaced)
        code, out = run_install("--target", spaced, "--apply")
        self.assertEqual(code, 0, out)
        self.assertIn('--target "%s" --rollback ' % spaced, out)

    def test_changed_plugin_file_stops_the_install(self):
        # red proof of the manifest check: a copy of the plugin whose file differs from MANIFEST.json
        if not os.path.isfile(os.path.join(PLUGIN, "MANIFEST.json")):
            self.skipTest("no MANIFEST.json in this checkout")
        copy = os.path.join(tempfile.mkdtemp(prefix="design-web-copy-"), "design")
        self.addCleanup(shutil.rmtree, os.path.dirname(copy), True)
        shutil.copytree(PLUGIN, copy, ignore=shutil.ignore_patterns("__pycache__", "*.pyc"))
        with open(os.path.join(copy, "skills", "web", "SKILL.md"), "a", encoding="utf-8") as handle:
            handle.write("\nchanged after the manifest was built\n")
        env = dict(os.environ, PYTHONUTF8="1", PYTHONIOENCODING="utf-8")
        proc = subprocess.run([sys.executable, "-I", "-B", os.path.join(copy, "setup", "install.py"),
                               "--target", self.project, "--apply"], cwd=tempfile.gettempdir(), env=env,
                              stdout=subprocess.PIPE, stderr=subprocess.PIPE)
        self.assertEqual(proc.returncode, 2, proc.stdout + proc.stderr)
        self.assertIn(b"MANIFEST.json", proc.stderr)
        self.assertEqual(os.listdir(self.project), [])

    def test_missing_target_is_a_usage_error(self):
        code, _out = run_install("--target", os.path.join(self.project, "nope"))
        self.assertEqual(code, 2)


if __name__ == "__main__":
    unittest.main()
