"""test_doctor_shared.py - shared/aiskills/doctor.py: folder install against MANIFEST.json, scripts copied from an
older version, soft links between plugins in effect, --json; always read-only.

A fake marketplace folder (two plugins with MANIFEST.json) and a fake project with install records are built in a
temporary folder; the user's own Claude settings are never read (CLAUDE_CONFIG_DIR points to an empty folder).
Run: python -I -B -m unittest discover -s tools/tests -p "test_*.py"
"""
import hashlib
import json
import os
import shutil
import subprocess
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from helpers import ROOT, temp_dir, write  # noqa: E402

DOCTOR = os.path.join(ROOT, "shared", "aiskills", "doctor.py")
SCRIPT_V1 = "print('flow 2.1')\n"
SCRIPT_V2 = "print('flow 2.2')\n"


def sha(text):
    return hashlib.sha256(text.encode("utf-8")).hexdigest()


class Doctor(unittest.TestCase):
    def setUp(self):
        base = temp_dir(self)
        self.market = os.path.join(base, "plugins")
        self.project = os.path.join(base, "project")
        self.home = os.path.join(base, "home")
        os.makedirs(self.project)
        os.makedirs(self.home)
        # plugin flow 2.2.0 whose doctor runs, plugin kb 2.2.0 next to it
        self.flow = os.path.join(self.market, "flow")
        self.manifest(self.flow, "flow", "2.2.0", {"scripts/flow.py": SCRIPT_V2})
        self.manifest(os.path.join(self.market, "kb"), "kb", "2.2.0", {"scripts/kb.py": "print('kb')\n"})

    def manifest(self, folder, name, version, files):
        listed = {}
        for rel, text in files.items():
            write(os.path.join(folder, *rel.split("/")), text)
            listed[rel] = {"sha256": sha(text), "bytes": len(text)}
        write(os.path.join(folder, "MANIFEST.json"), json.dumps({"plugin": name, "version": version, "files": listed}))

    def install(self, state, package, version, files, written=None):
        """An install record in the project; files {dest: text on disk}; written {dest: text the installer wrote}."""
        written = written or files
        entries = []
        for dest, text in files.items():
            if text is not None:
                write(os.path.join(self.project, *dest.split("/")), text)
            entries.append({"dest": dest, "sha256": sha(written[dest])})
        write(os.path.join(self.project, state, "install-record.json"),
              json.dumps({"schema": 1, "package": package, "version": version, "files": entries}))

    def doctor(self, *extra):
        env = dict(os.environ, CLAUDE_CONFIG_DIR=self.home, PYTHONUTF8="1")
        env.pop("AI_SKILLS_PYTHON", None)
        proc = subprocess.run([sys.executable, "-I", "-B", DOCTOR, "--root", self.project, "--plugin", self.flow]
                              + list(extra), capture_output=True, timeout=60, env=env)
        return proc.returncode, proc.stdout.decode("utf-8")

    def snapshot(self):
        out = []
        for current, _dirs, files in os.walk(self.project):
            for name in files:
                path = os.path.join(current, name)
                with open(path, "rb") as handle:
                    out.append((path, handle.read()))
        return sorted(out)

    def test_no_folder_install_is_ok(self):
        code, out = self.doctor()
        self.assertEqual(code, 0, out)
        self.assertIn("OK   install   no folder install", out)
        self.assertEqual(out.strip().splitlines()[-1], "doctor: OK")

    def test_current_install_is_ok(self):
        self.install(".workflow", "flow", "2.2.0", {".workflow/scripts/flow.py": SCRIPT_V2})
        code, out = self.doctor()
        self.assertEqual(code, 0, out)
        self.assertIn("OK   install   flow 2.2.0 in .workflow/ = plugin 2.2.0", out)
        self.assertIn("OK   copies    flow: installed scripts match the plugin", out)
        self.assertEqual(out.strip().splitlines()[-1], "doctor: OK")

    def test_red_older_install_and_stale_copy_warn(self):
        self.install(".workflow", "flow", "2.1.0", {".workflow/scripts/flow.py": SCRIPT_V1})
        before = self.snapshot()
        code, out = self.doctor()
        self.assertEqual(code, 0, "a WARN does not fail")
        self.assertIn("WARN install   flow 2.1.0 in .workflow/ is older than the plugin 2.2.0", out)
        self.assertIn("WARN copies    flow: 1 script(s) copied from an older plugin version: .workflow/scripts/flow.py",
                      out)
        self.assertEqual(out.strip().splitlines()[-1], "doctor: WARN (2)")
        self.assertEqual(self.snapshot(), before, "read-only")

    def test_red_missing_installed_file_warns(self):
        self.install(".workflow", "flow", "2.2.0", {".workflow/scripts/flow.py": None},
                     written={".workflow/scripts/flow.py": SCRIPT_V2})
        code, out = self.doctor()
        self.assertIn("1 installed file(s) missing: .workflow/scripts/flow.py", out)
        self.assertRegex(out, r"(?m)^WARN install ")

    def test_script_changed_by_the_user_is_info_not_stale(self):
        self.install(".workflow", "flow", "2.2.0", {".workflow/scripts/flow.py": "print('mine')\n"},
                     written={".workflow/scripts/flow.py": SCRIPT_V2})
        code, out = self.doctor()
        self.assertIn("INFO copies    flow: 1 script(s) changed in the project since the install", out)
        self.assertNotIn("older plugin version", out)
        self.assertEqual(out.strip().splitlines()[-1], "doctor: OK", "INFO never changes the result")

    def test_crlf_copy_is_not_stale(self):
        self.install(".workflow", "flow", "2.2.0", {".workflow/scripts/flow.py": SCRIPT_V2})
        path = os.path.join(self.project, ".workflow", "scripts", "flow.py")
        with open(path, "wb") as handle:
            handle.write(SCRIPT_V2.replace("\n", "\r\n").encode("utf-8"))
        code, out = self.doctor()
        self.assertIn("installed scripts match the plugin", out)

    def test_other_install_is_compared_with_the_plugin_next_to_it(self):
        self.install(".qkb", "kb", "2.0.0", {".qkb/engine/scripts/kb.py": "print('kb')\n"})
        code, out = self.doctor()
        self.assertIn("kb 2.0.0 in .qkb/ is older than the plugin 2.2.0", out)
        self.assertIn("OK   copies    kb: installed scripts match the plugin", out)

    def test_bad_record_fails(self):
        write(os.path.join(self.project, ".design", "install-record.json"), "{not json")
        code, out = self.doctor()
        self.assertEqual(code, 1, out)
        self.assertIn("FAIL install   .design/install-record.json: not valid JSON", out)

    def test_without_manifest_install_check_says_so(self):
        self.install(".workflow", "flow", "2.1.0", {".workflow/scripts/flow.py": SCRIPT_V1})
        env = dict(os.environ, CLAUDE_CONFIG_DIR=self.home)
        empty = temp_dir(self)
        proc = subprocess.run([sys.executable, "-I", "-B", DOCTOR, "--root", self.project, "--plugin", empty],
                              capture_output=True, timeout=60, env=env)
        out = proc.stdout.decode("utf-8")
        self.assertIn("no MANIFEST.json at hand", out)

    def test_couplings_in_effect_from_settings_and_folder_install(self):
        write(os.path.join(self.project, ".claude", "settings.json"),
              json.dumps({"enabledPlugins": {"flow@ai-skills": True, "kb@ai-skills": False}}))
        write(os.path.join(self.home, "settings.json"), json.dumps({"enabledPlugins": {"writing-style@ai-skills": True}}))
        code, out = self.doctor()
        self.assertIn("INFO couple    flow:flow-card -> writing-style: in effect (plugin enabled", out)
        self.assertIn("INFO couple    flow:flow-card -> kb:kb-search: not in effect, flow-card reads the project "
                      "files directly", out)
        self.assertNotIn("design:report", out, "a coupling of a plugin not in the project is not listed")
        write(os.path.join(self.project, ".claude", "skills", "kb-search", "SKILL.md"), "---\nname: kb-search\n---\n")
        code, out = self.doctor()
        self.assertIn("flow:flow-card -> kb:kb-search: in effect (folder install .claude/skills/kb-search/", out)

    def test_json_output(self):
        self.install(".workflow", "flow", "2.1.0", {".workflow/scripts/flow.py": SCRIPT_V1})
        code, out = self.doctor("--json")
        data = json.loads(out)
        self.assertEqual(data["result"], "WARN (2)")
        self.assertIn({"state": "WARN", "check": "copies"}, [{"state": r["state"], "check": r["check"]}
                                                             for r in data["rows"]])

    def test_copies_match_shared(self):
        """Every plugin copy of doctor.py and couplings.json is the shared one (tools/sync_shared.py --only aiskills)."""
        for name in ("doctor.py", "couplings.json"):
            with open(os.path.join(ROOT, "shared", "aiskills", name), "rb") as handle:
                want = handle.read()
            for plugin in ("kb", "flow", "writing-style", "design"):
                path = os.path.join(ROOT, "plugins", plugin, "lib", "aiskills", name)
                with open(path, "rb") as handle:
                    self.assertEqual(handle.read(), want, path)


if __name__ == "__main__":
    unittest.main()
