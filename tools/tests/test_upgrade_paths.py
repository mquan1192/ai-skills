"""test_upgrade_paths.py - every upgrade path of UPGRADING.md ends with one copy of each skill and hook (U1-U6).

  U1 version 1 -> now         the code of migrate.py (3.1.0 itself refuses a version 1 install, test_migrate.Retired;
                              the code goes away in 3.2.0): one copy, no old name left, doctor: no dup line
  U2 3.0.1 folder -> now      install.py --apply over a 3.0.1 install: the record carries the new version, an
                              unchanged file the new version no longer ships is removed, an old file is updated,
                              doctor: install and dup OK
  U3 3.0.1 -> now             only the changed file is written; --rollback gives back every byte
  U4 both ways at once        the U2 tree with the same plugin enabled as a plugin: doctor --json has WARN dup D2
  U5 red -> green             a version 1 tree before migrate: doctor warns D1 and D3; after U1 it does not
  U6 2.0.x, 3.0.0 -> now      refused (exit code not 0) with "3.0.1 first", every file as before; the doctor still
                              warns about a 2.2 folder name
  U7 2.1.0 ... 2.4.0 -> now   installed over directly; --rollback gives back every byte
The older installs are made here from the current plugin (an install record with an older version, an older file,
a file the new version no longer ships), so the test needs no old release zip; the real old zips are tried once
outside the repository and the result goes into the release receipt. Temporary folders only; the user's Claude
settings are never read (CLAUDE_CONFIG_DIR points to an empty folder).
Run: python -I -B -m unittest discover -s tools/tests -p "test_upgrade_paths.py"
"""
import hashlib
import json
import os
import shutil
import subprocess
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import helpers  # noqa: E402
from test_migrate import can_run, make_v1, migrate_record, plugins as migrate_plugins, run as migrate, snapshot  # noqa: E402

PLUGINS_DIR = os.path.join(helpers.ROOT, "plugins")
DOCTOR = os.path.join(helpers.ROOT, "shared", "aiskills", "doctor.py")
RENAME_MAP = os.path.join(helpers.ROOT, "shared", "rename-map.json")
# SHA-256 of the 45 rows rename-map.json had before 2.3 (json.dumps(rows, sort_keys=True, ensure_ascii=False)):
# rows are only ever added, never changed or removed
ROWS_BEFORE_23 = (45, "a3957435c60664d07fb0bf8e11024970a81240089dbafd7d2eab3367f5d7b286")
OLD_TEXT = "# SAMPLE file as an older version installed it\n"


def installer_plugins():
    return sorted(n for n in os.listdir(PLUGINS_DIR)
                  if os.path.isfile(os.path.join(PLUGINS_DIR, n, "setup", "install.py")))


def version(plugin):
    with open(os.path.join(PLUGINS_DIR, plugin, ".claude-plugin", "plugin.json"), encoding="utf-8") as handle:
        return json.load(handle)["version"]


def sha_text(text):
    return hashlib.sha256(text.encode("utf-8")).hexdigest()


class Paths(unittest.TestCase):
    def setUp(self):
        base = helpers.temp_dir(self)
        self.project = os.path.join(base, "project")
        self.home = os.path.join(base, "home")
        os.makedirs(self.project)
        os.makedirs(self.home)

    # ---------------------------------------------------------------- tools

    def install(self, plugin, *args):
        cmd = [sys.executable, "-I", "-B", os.path.join(PLUGINS_DIR, plugin, "setup", "install.py"),
               "--target", self.project, "--language", "en"] + list(args)
        proc = subprocess.run(cmd, capture_output=True, timeout=300)
        return proc.returncode, proc.stdout.decode("utf-8", "replace") + proc.stderr.decode("utf-8", "replace")

    def doctor(self, plugin, *extra):
        env = dict(os.environ, CLAUDE_CONFIG_DIR=self.home)
        env.pop("AI_SKILLS_PYTHON", None)
        proc = subprocess.run([sys.executable, "-I", "-B", DOCTOR, "--root", self.project, "--plugin",
                               os.path.join(PLUGINS_DIR, plugin)] + list(extra), capture_output=True, timeout=60,
                              env=env)
        return proc.returncode, proc.stdout.decode("utf-8", "replace")

    def rows(self, plugin, check):
        code, out = self.doctor(plugin, "--json")
        return [r for r in json.loads(out)["rows"] if r["check"] == check]

    def path(self, rel):
        return os.path.join(self.project, *rel.split("/"))

    def record_path(self, plugin):
        for state in (".workflow", ".design", ".qkb"):
            path = self.path(state + "/install-record.json")
            if os.path.isfile(path):
                with open(path, encoding="utf-8") as handle:
                    if json.load(handle).get("package") == plugin:
                        return path
        self.fail("no install record of %s" % plugin)

    def older_install(self, plugin, old_version):
        """Install the current plugin, then make the project look like an install of old_version: the record says
        old_version, one installed script has older content, one more script (that the new version no longer
        ships) is listed in the record. Returns (changed dest, retired dest)."""
        code, out = self.install(plugin, "--apply")
        self.assertEqual(code, 0, out)
        path = self.record_path(plugin)
        with open(path, encoding="utf-8") as handle:
            record = json.load(handle)
        scripts = [e for e in record["files"] if e["dest"].endswith(".py")]
        self.assertTrue(scripts, "%s installs no script" % plugin)
        changed = scripts[0]
        helpers.write(self.path(changed["dest"]), OLD_TEXT)
        changed["sha256"] = sha_text(OLD_TEXT)
        retired = os.path.dirname(changed["dest"]) + "/SAMPLE_retired_tool.py"
        helpers.write(self.path(retired), "print('SAMPLE retired')\n")
        record["files"].append({"dest": retired, "sha256": sha_text("print('SAMPLE retired')\n")})
        record["version"] = old_version
        helpers.write(path, json.dumps(record, indent=1) + "\n")
        return changed["dest"], retired

    def each_installer(self):
        found = [p for p in installer_plugins() if not can_run(p)]
        if not found:
            self.skipTest("no plugin installer can run here")
        return found

    # ---------------------------------------------------------------- U1 / U5

    def test_u1_u5_version_1_to_now_leaves_one_copy(self):
        tried = 0
        for plugin in migrate_plugins():
            reason = can_run(plugin)
            if reason:
                print("[SKIP] U1 %s: %s" % (plugin, reason))
                continue
            tried += 1
            with self.subTest(plugin=plugin):
                project = os.path.join(helpers.temp_dir(self), "project")
                self.project = project
                facts, skills, hooks = make_v1(project, plugin)
                # U5 red: before migrate the doctor sees the old skills (D1) and the old hook files (D3)
                warn = [r["text"] for r in self.rows(plugin, "dup") if r["state"] == "WARN"]
                self.assertTrue(any(t.startswith("D1 ") for t in warn) or not skills, (plugin, warn))
                self.assertTrue(any(t.startswith("D3 ") for t in warn) or not facts.old_scripts, (plugin, warn))
                code, out = migrate(plugin, project, "--apply")
                self.assertEqual(code, 0, out)
                code, out = migrate(plugin, project, "--drop-redirects", "--apply")
                self.assertEqual(code, 0, out)
                for old in skills:
                    self.assertFalse(os.path.exists(os.path.join(project, ".claude", "skills", old)), (plugin, old))
                for name in facts.old_scripts:
                    self.assertFalse(os.path.exists(os.path.join(project, ".claude", "hooks", name)), (plugin, name))
                dup = self.rows(plugin, "dup")
                self.assertEqual([(r["state"], r["text"]) for r in dup],
                                 [("OK", "no skill or hook installed twice")], plugin)
                self.assertTrue(migrate_record(project, facts))
        self.assertGreater(tried, 0, "no plugin could run U1 here")

    # ---------------------------------------------------------------- U2 / U4

    def test_u2_u4_older_folder_install_to_now(self):
        for plugin in self.each_installer():
            with self.subTest(plugin=plugin):
                self.project = os.path.join(helpers.temp_dir(self), "project")
                os.makedirs(self.project)
                changed, retired = self.older_install(plugin, "3.0.1")
                self.assertEqual([r["state"] for r in self.rows(plugin, "install")], ["WARN"], "older install warns")
                code, out = self.install(plugin, "--apply")
                self.assertEqual(code, 0, out)
                with open(self.record_path(plugin), encoding="utf-8") as handle:
                    self.assertEqual(json.load(handle)["version"], version(plugin))
                self.assertFalse(os.path.exists(self.path(retired)), "a file the new version no longer ships")
                with open(self.path(changed), encoding="utf-8") as handle:
                    self.assertNotEqual(handle.read(), OLD_TEXT, "the older file is updated")
                self.assertEqual([r["state"] for r in self.rows(plugin, "install")], ["OK"])
                self.assertEqual([r["state"] for r in self.rows(plugin, "dup")], ["OK"])
                # U4: the same plugin enabled as a plugin as well -> D2 (only plugins with skill folders)
                helpers.write(os.path.join(self.project, ".claude", "settings.local.json"),
                              json.dumps({"enabledPlugins": {"%s@ai-skills" % plugin: True}}))
                folders = os.path.join(self.project, ".claude", "skills")
                if os.path.isdir(folders) and os.listdir(folders):
                    dup = [r["text"] for r in self.rows(plugin, "dup") if r["state"] == "WARN"]
                    self.assertEqual(len([t for t in dup if t.startswith("D2 %s is enabled as a plugin" % plugin)]),
                                     1, dup)
                    # hooks the folder install put into settings.json run twice as well (D4), nothing else
                    self.assertEqual([t for t in dup if not t.startswith(("D2 ", "D4 "))], [], dup)

    # ---------------------------------------------------------------- U3

    def test_u3_previous_release_to_now_writes_only_the_change_and_rolls_back(self):
        for plugin in self.each_installer():
            with self.subTest(plugin=plugin):
                self.project = os.path.join(helpers.temp_dir(self), "project")
                os.makedirs(self.project)
                changed, retired = self.older_install(plugin, "3.0.1")
                os.remove(self.path(retired))           # nothing is retired in this sample
                with open(self.record_path(plugin), encoding="utf-8") as handle:
                    record = json.load(handle)
                record["files"] = [e for e in record["files"] if e["dest"] != retired]
                helpers.write(self.record_path(plugin), json.dumps(record, indent=1) + "\n")
                before = snapshot(self.project)
                code, out = self.install(plugin, "--apply")
                self.assertEqual(code, 0, out)
                after = snapshot(self.project)
                differ = sorted(k for k in set(before) | set(after) if before.get(k) != after.get(k))
                record_rel = os.path.relpath(self.record_path(plugin), self.project).replace(os.sep, "/")
                self.assertEqual([d for d in differ if d != record_rel], [changed], plugin)
                stamp = out.split("--rollback ")[1].split()[0]
                code, out = self.install(plugin, "--rollback", stamp)
                self.assertEqual(code, 0, out)
                self.assertEqual(snapshot(self.project), before, "rollback gives back every byte")

    # ---------------------------------------------------------------- U6

    def test_u6_2_0_x_and_3_0_0_are_refused_and_nothing_is_written(self):
        for plugin in self.each_installer():
            for old in ("2.0.3", "3.0.0"):
                with self.subTest(plugin=plugin, old=old):
                    self.project = os.path.join(helpers.temp_dir(self), "project")
                    os.makedirs(self.project)
                    helpers.write(self.path(".qkit.json"), '{"language": "en"}\n')
                    self.older_install(plugin, old)
                    before = snapshot(self.project, skip_backups=False)
                    code, out = self.install(plugin, "--apply")
                    self.assertNotEqual(code, 0, out)
                    self.assertIn("upgrade to Q Kit 3.0.1 first", out)
                    self.assertEqual(snapshot(self.project, skip_backups=False), before)

    def test_u7_2_x_folder_install_goes_straight_to_now_and_rolls_back(self):
        for plugin in self.each_installer():
            for old in ("2.1.0", "2.4.0"):
                with self.subTest(plugin=plugin, old=old):
                    self.project = os.path.join(helpers.temp_dir(self), "project")
                    os.makedirs(self.project)
                    self.older_install(plugin, old)
                    before = snapshot(self.project)
                    code, out = self.install(plugin, "--apply")
                    self.assertEqual(code, 0, out)
                    with open(self.record_path(plugin), encoding="utf-8") as handle:
                        self.assertEqual(json.load(handle)["version"], version(plugin))
                    self.assertEqual([r["state"] for r in self.rows(plugin, "dup")], ["OK"])
                    stamp = out.split("--rollback ")[1].split()[0]
                    code, out = self.install(plugin, "--rollback", stamp)
                    self.assertEqual(code, 0, out)
                    self.assertEqual(snapshot(self.project), before, "rollback gives back every byte")

    def test_u6_rename_rows_before_3_0_and_doctor(self):
        with open(RENAME_MAP, encoding="utf-8") as handle:
            entries = json.load(handle)["entries"]
        old_rows = [r for r in entries if not r.get("since")]
        digest = hashlib.sha256(json.dumps(old_rows, sort_keys=True, ensure_ascii=False).encode("utf-8")).hexdigest()
        self.assertEqual((len(old_rows), digest), ROWS_BEFORE_23, "rows before 2.3 unchanged")
        self.assertEqual(len([r for r in entries if r.get("since") == "2.3.0"]), 9)
        helpers.write(self.path(".claude/skills/kb-engine/SKILL.md"), "---\nname: kb-engine\ndescription: x\n---\n")
        rows = self.rows("q-kb", "rename")
        self.assertEqual([r["state"] for r in rows][:1], ["WARN"], rows)
        self.assertIn(".claude/skills/kb-engine/", rows[0]["text"])


if __name__ == "__main__":
    unittest.main()
