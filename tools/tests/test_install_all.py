"""tools/portable/install_all.py (the installer of the portable bundle): built by package.py --portable from a copy of
the repository with a small fake embeddable zip, then run with this Python (install_all.py starts the installers with
the Python that runs it, so this works on every OS; the real bundle on a machine without Python is tried by hand)."""
import contextlib
import hashlib
import importlib.util
import io
import os
import subprocess
import sys
import unittest
import zipfile

import helpers

GOOD = {"python.exe": b"MZ exe", "python312.dll": b"MZ dll", "python312._pth": b"python312.zip\r\n.\r\n",
        "python312.zip": b"PK stdlib", "sqlite3.dll": b"MZ sqlite", "_sqlite3.pyd": b"MZ pyd",
        "LICENSE.txt": b"license"}


class InstallAll(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        holder = unittest.TestCase()
        cls._cleanups_holder = holder
        cls.root = helpers.copy_repo(holder)
        for name in ("design", "writing-style", "code"):
            code, out = helpers.run_tool("build_manifest.py", "--write", "--root", cls.root, "--plugin", name, "-q")
            assert code == 0, out
        cls.tmp = helpers.temp_dir(holder)
        embed = os.path.join(cls.tmp, "python-3.12.10-embed-amd64.zip")
        with zipfile.ZipFile(embed, "w") as archive:
            for n, data in sorted(GOOD.items()):
                archive.writestr(n, data)
        with open(embed, "rb") as handle:
            sha = hashlib.sha256(handle.read()).hexdigest()
        spec = importlib.util.spec_from_file_location("package_tool_bundle", os.path.join(helpers.TOOLS, "package.py"))
        tool = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(tool)
        tool.probe_embed = lambda entries: {"python": "3.12.10", "sqlite": "3.49.1"}
        out = os.path.join(cls.tmp, "dist")
        with contextlib.redirect_stdout(io.StringIO()):
            code = tool.main(["--root", cls.root, "--out", out, "--plugin", "design", "--plugin", "writing-style",
                              "--plugin", "code", "--portable", embed, "--portable-sha256", sha])
        assert code == 0
        cls.bundle_zip = [os.path.join(out, n) for n in os.listdir(out) if n.endswith("-portable.zip")][0]
        cls.n = 0

    @classmethod
    def tearDownClass(cls):
        cls._cleanups_holder.doCleanups()

    def setUp(self):
        type(self).n += 1
        self.base = os.path.join(self.tmp, "b%d" % self.n)
        with zipfile.ZipFile(self.bundle_zip) as archive:
            archive.extractall(self.base)
        self.base = os.path.join(self.base, os.path.basename(self.bundle_zip)[:-4])
        self.project = os.path.join(self.tmp, "p%d" % self.n)
        os.makedirs(self.project)
        helpers.write(os.path.join(self.project, "app.txt"), "user file\n")

    def run_all(self, *args):
        env = dict(os.environ, PYTHONIOENCODING="utf-8")
        env.pop("AI_SKILLS_PYTHON", None)
        proc = subprocess.run([sys.executable, "-I", "-B", os.path.join(self.base, "install_all.py")] + list(args),
                              cwd=self.tmp, env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
        return proc.returncode, proc.stdout.decode("utf-8", "replace")

    def files(self):
        found = set()
        for cur, dirs, names in os.walk(self.project):
            dirs[:] = [d for d in dirs if d != "backup"]
            for n in names:
                found.add(os.path.relpath(os.path.join(cur, n), self.project).replace(os.sep, "/"))
        return found

    def test_list(self):
        code, out = self.run_all("--list")
        self.assertEqual(code, 0, out)
        self.assertIn("design", out)
        self.assertIn("writing-style", out)

    def test_dry_run_writes_nothing_then_apply_then_uninstall(self):
        code, out = self.run_all("--target", self.project)
        self.assertEqual(code, 0, out)
        self.assertEqual(self.files(), {"app.txt"})
        self.assertIn("would copy .claude/skills/digest/", out)
        code, out = self.run_all("--target", self.project, "--apply")
        self.assertEqual(code, 0, out)
        have = self.files()
        for rel in (".claude/skills/design-web/SKILL.md", ".claude/skills/writing-style-check/SKILL.md",
                    ".claude/skills/digest/SKILL.md"):
            self.assertIn(rel, have)
        code, out = self.run_all("--target", self.project, "--apply")
        self.assertEqual(code, 0, "a second run changes nothing: " + out)
        self.assertIn("already installed, same files", out)
        code, out = self.run_all("--target", self.project, "--uninstall")
        self.assertEqual(code, 0, out)
        self.assertIn(".claude/skills/digest/SKILL.md", self.files(), "--uninstall without --apply is a dry run")
        code, out = self.run_all("--target", self.project, "--uninstall", "--apply")
        self.assertEqual(code, 0, out)
        self.assertFalse(any(p.startswith(".claude/skills/") for p in self.files()), out)
        self.assertIn("app.txt", self.files())

    def test_one_plugin_only(self):
        code, out = self.run_all("--target", self.project, "writing-style", "--apply")
        self.assertEqual(code, 0, out)
        self.assertFalse(any(p.startswith(".claude/skills/design") for p in self.files()))
        self.assertNotIn("== design", out)

    def test_user_changed_skill_is_kept_on_uninstall(self):
        self.assertEqual(self.run_all("--target", self.project, "writing-style", "--apply")[0], 0)
        helpers.write(os.path.join(self.project, ".claude", "skills", "digest", "mine.md"), "mine\n")
        code, out = self.run_all("--target", self.project, "writing-style", "--uninstall", "--apply")
        self.assertEqual(code, 0, out)
        self.assertIn("KEPT .claude/skills/digest/", out)
        self.assertIn(".claude/skills/digest/mine.md", self.files())
        self.assertNotIn(".claude/skills/writing-style-check/SKILL.md", self.files())

    def test_red_existing_other_folder_stops(self):
        helpers.write(os.path.join(self.project, ".claude", "skills", "digest", "SKILL.md"), "someone else's\n")
        code, out = self.run_all("--target", self.project, "writing-style", "--apply")
        self.assertEqual(code, 2, out)
        self.assertEqual(helpers.read(os.path.join(self.project, ".claude", "skills", "digest", "SKILL.md")),
                         "someone else's\n", "never overwritten")

    def test_red_changed_zip_stops_before_anything(self):
        name = [n for n in os.listdir(self.base) if n.startswith("writing-style-") and n.endswith(".zip")][0]
        with open(os.path.join(self.base, name), "ab") as handle:
            handle.write(b"x")
        code, out = self.run_all("--target", self.project, "--apply")
        self.assertEqual(code, 2, out)
        self.assertIn("SHA-256", out)
        self.assertEqual(self.files(), {"app.txt"})
        self.assertFalse(os.path.exists(os.path.join(self.base, "plugins")), "nothing unpacked")

    def test_red_unsafe_name_in_zip_stops(self):
        name = [n for n in os.listdir(self.base) if n.startswith("design-") and n.endswith(".zip")][0]
        path = os.path.join(self.base, name)
        with zipfile.ZipFile(path, "a") as archive:
            archive.writestr("../evil.txt", "x")
        with open(path, "rb") as handle:
            sha = hashlib.sha256(handle.read()).hexdigest()
        sums = os.path.join(self.base, "SHA256SUMS.txt")
        lines = [("%s  %s" % (sha, name)) if line.endswith(name) else line
                 for line in helpers.read(sums).splitlines()]
        helpers.write(sums, "\n".join(lines) + "\n")
        code, out = self.run_all("--target", self.project, "--apply")
        self.assertEqual(code, 2, out)
        self.assertIn("unsafe name", out)
        self.assertFalse(os.path.exists(os.path.join(self.tmp, "evil.txt")))

    def test_options_need_one_plugin(self):
        code, out = self.run_all("--target", self.project, "--language", "en")
        self.assertEqual(code, 2, out)
        self.assertIn("exactly one plugin", out)
        code, out = self.run_all("--target", self.project, "design", "--language", "en")
        self.assertEqual(code, 0, out)

    def test_writing_style_takes_no_options(self):
        code, out = self.run_all("--target", self.project, "writing-style", "--language", "en")
        self.assertEqual(code, 2, out)

    def test_missing_target_is_a_usage_error(self):
        code, out = self.run_all("design")
        self.assertEqual(code, 2, out)
        self.assertIn("--target", out)
        self.assertIn("Usage", out)
        self.assertNotIn("copies this file into the bundle", out)

    def test_plugin_without_folder_installer_is_left_out_of_all(self):
        # code has no setup/install.py: "all plugins" skips it with a note instead of stopping at it
        code, out = self.run_all("--target", self.project)
        self.assertEqual(code, 0, out)
        self.assertIn("Not here: code", out)
        self.assertNotIn("== code", out)
        code, out = self.run_all("--target", self.project, "all")
        self.assertEqual(code, 0, out)
        self.assertNotIn("== code", out)

    def test_plugin_without_folder_installer_named_is_refused(self):
        code, out = self.run_all("--target", self.project, "code")
        self.assertEqual(code, 2, out)
        self.assertIn("code: no folder installer", out)
        self.assertEqual(self.files(), {"app.txt"})

    def test_unknown_plugin_name_is_named(self):
        for args in (("--target", self.project, "flwo"), ("--target", self.project, "design", "flwo")):
            code, out = self.run_all(*args)
            self.assertEqual(code, 2, out)
            self.assertIn("no plugin named flwo", out)
            self.assertIn("design", out)
        self.assertEqual(self.files(), {"app.txt"})

    def test_changed_unpacked_folder_says_how_to_fix(self):
        code, out = self.run_all("--target", self.project, "writing-style", "--apply")
        self.assertEqual(code, 0, out)
        folder = [n for n in os.listdir(os.path.join(self.base, "plugins")) if n.startswith("writing-style-")][0]
        helpers.write(os.path.join(self.base, "plugins", folder, "skills", "digest", "SKILL.md"), "changed\n")
        code, out = self.run_all("--target", self.project, "writing-style", "--uninstall")
        self.assertEqual(code, 2, out)
        self.assertIn("Delete the folder plugins/" + folder, out)


if __name__ == "__main__":
    unittest.main()
