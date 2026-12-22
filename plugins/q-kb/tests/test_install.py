"""test_install.py - setup/install.py on the shared installer core: dry run, folder install, plugin data install,
team mode, guard hooks, edited files, uninstall, rollback, and the installed engine and scripts really run.

Run: python -I -B tests/test_install.py   (or tests/run_tests.py). Uses the running Python (--python) so no other
interpreter is probed. Every target is a new temporary folder.
"""
import json
import os
import shutil
import subprocess
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from kbtest import PLUGIN, need_lib  # noqa: E402

INSTALL = os.path.join(PLUGIN, "setup", "install.py")


_CONFIG = {"old": None, "dir": ""}


def setUpModule():
    """The installers read which plugins the user has on; the tests must not see the settings of this machine."""
    _CONFIG["old"], _CONFIG["dir"] = os.environ.get("CLAUDE_CONFIG_DIR"), tempfile.mkdtemp(prefix="kbtest-no-config-")
    os.environ["CLAUDE_CONFIG_DIR"] = _CONFIG["dir"]


def tearDownModule():
    if _CONFIG["old"] is None:
        os.environ.pop("CLAUDE_CONFIG_DIR", None)
    else:
        os.environ["CLAUDE_CONFIG_DIR"] = _CONFIG["old"]
    shutil.rmtree(_CONFIG["dir"], ignore_errors=True)


def files_under(folder):
    out = set()
    for base, dirs, names in os.walk(folder):
        dirs[:] = [d for d in dirs if d != "__pycache__"]
        for name in names:
            out.add(os.path.relpath(os.path.join(base, name), folder).replace(os.sep, "/"))
    return out


class Installer(unittest.TestCase):
    def setUp(self):
        need_lib(self)
        if not os.path.isfile(os.path.join(PLUGIN, "setup", "pylauncher.py")):
            self.skipTest("setup/pylauncher.py missing: this plugin folder has no copy of the shared launcher")
        self.target = tempfile.mkdtemp(prefix="kbtest-sample-project-")

    def tearDown(self):
        shutil.rmtree(self.target, ignore_errors=True)

    def run_install(self, *args):
        proc = subprocess.run([sys.executable, "-I", "-B", INSTALL, "--target", self.target, "--python", sys.executable,
                               "--language", "en"] + list(args), capture_output=True, timeout=120)
        return proc.returncode, proc.stdout.decode("utf-8", "replace") + proc.stderr.decode("utf-8", "replace")

    def path(self, rel):
        return os.path.join(self.target, *rel.split("/"))

    def read_json(self, rel):
        with open(self.path(rel), encoding="utf-8") as handle:
            return json.load(handle)

    def test_dry_run_writes_nothing(self):
        code, out = self.run_install()
        self.assertEqual(code, 0, out)
        self.assertIn("Dry run", out)
        self.assertEqual(files_under(self.target), set())

    def test_folder_install_then_nothing_to_do_then_uninstall(self):
        code, out = self.run_install("--apply")
        self.assertEqual(code, 0, out)
        have = files_under(self.target)
        for rel in (".qkb/engine/scripts/qkb.py", ".qkb/engine/scripts/kb_scope.py", ".qkb/engine/hooks/kb_session.py",
                    ".qkb/engine/references/glossary-common.md", ".qkb/engine/lib/aiskills/config.py",
                    ".qkb/engine/i18n/vi.json", ".qkb/engine/templates/pages/INDEX.md", ".qkb/config.json",
                    ".qkb/.gitignore", "kb.config.json", ".claude/skills/kb-search/SKILL.md",
                    ".claude/skills/kb-update/references/publish.md", ".claude/settings.json"):
            self.assertIn(rel, have)
        self.assertFalse(any(p.startswith("kb/") for p in have), "the installer never writes kb/")
        self.assertFalse(any(p.startswith(".claude/skills/kb-request/") for p in have), "kb-request is team only")
        cfg = self.read_json("kb.config.json")
        self.assertEqual(cfg["mode"], "solo")
        self.assertEqual(cfg["language"], "en")
        self.assertTrue(cfg["qkb_command"].endswith("-E -s -B .qkb/engine/scripts/qkb.py"))
        events = set(self.read_json(".claude/settings.json")["hooks"])
        self.assertEqual(events, {"SessionStart", "UserPromptSubmit"})
        code, out = self.run_install("--apply")
        self.assertEqual(code, 0, out)
        self.assertIn("Nothing to do", out)
        os.makedirs(self.path("kb/demo/main"))
        with open(self.path("kb/demo/main/notes.md"), "w", encoding="utf-8") as handle:
            handle.write("SAMPLE-8080\n")
        code, out = self.run_install("--uninstall", "--apply")
        self.assertEqual(code, 0, out)
        left = files_under(self.target)
        self.assertIn("kb/demo/main/notes.md", left)
        self.assertFalse(any(p.startswith(".qkb/engine/") or p.startswith(".claude/skills/") for p in left), left)

    def test_init_data_for_plugin_users(self):
        code, out = self.run_install("--init-data", "--apply")
        self.assertEqual(code, 0, out)
        have = files_under(self.target)
        self.assertIn(".qkb/engine/scripts/qkb.py", have)
        self.assertFalse(any(p.startswith(".claude/") for p in have), "plugin install: skills and hooks stay in the plugin")

    def test_team_mode_and_manager(self):
        code, out = self.run_install("--manager", "--apply")
        self.assertEqual(code, 2, out)
        code, out = self.run_install("--mode", "team", "--apply")
        self.assertEqual(code, 0, out)
        self.assertTrue(os.path.isfile(self.path(".claude/skills/kb-request/SKILL.md")))
        self.assertFalse(os.path.exists(self.path(".qkb/local/kb-manager.json")))
        self.assertEqual(self.read_json("kb.config.json")["mode"], "team")
        code, out = self.run_install("--mode", "team", "--manager", "--apply")
        self.assertEqual(code, 0, out)
        self.assertTrue(os.path.isfile(self.path(".qkb/local/kb-manager.json")))
        code, out = self.run_install("--mode", "team", "--manager", "--init-data", "--apply")
        self.assertEqual(code, 0, out)
        self.assertFalse(os.path.exists(self.path(".claude/skills/kb-request")), "plugin users get it from the plugin")

    def test_guard_adds_tool_hooks(self):
        code, out = self.run_install("--init-data", "--guard", "--apply")
        self.assertEqual(code, 0, out)
        hooks = self.read_json(".claude/settings.json")["hooks"]
        self.assertEqual(set(hooks), {"PreToolUse", "PostToolUse"})
        self.assertIn("kb_guard.py pre", hooks["PreToolUse"][0]["hooks"][0]["command"])

    def test_edited_config_is_kept_and_engine_scope_untouched(self):
        self.assertEqual(self.run_install("--apply")[0], 0)
        cfg = self.read_json("kb.config.json")
        cfg["default_scope"] = "demo/main"
        with open(self.path("kb.config.json"), "w", encoding="utf-8") as handle:
            json.dump(cfg, handle)
        engine = self.read_json(".qkb/config.json")
        engine["source_paths"] = ["src"]
        with open(self.path(".qkb/config.json"), "w", encoding="utf-8") as handle:
            json.dump(engine, handle)
        code, out = self.run_install("--mode", "team", "--apply")
        self.assertEqual(code, 0, out)
        self.assertEqual(self.read_json("kb.config.json")["default_scope"], "demo/main")   # user's edit kept
        self.assertTrue(os.path.isfile(self.path(".qkb/pending/kb.config.json")))          # new version to merge
        self.assertEqual(self.read_json(".qkb/config.json")["source_paths"], ["src"])

    def test_foreign_config_stops_without_adopt(self):
        with open(self.path("kb.config.json"), "w", encoding="utf-8") as handle:
            json.dump({"manager": {"solo": True}, "languages": {"reply": "vi"}}, handle)
        code, out = self.run_install("--apply")
        self.assertEqual(code, 2, out)
        code, out = self.run_install("--adopt", "--apply")
        self.assertEqual(code, 0, out)
        cfg = self.read_json("kb.config.json")
        self.assertEqual(cfg["mode"], "solo")
        self.assertNotIn("manager", cfg)
        self.assertEqual(cfg["language"], "en")                       # --language of this run wins
        self.assertNotIn("reply", cfg.get("languages") or {})

    def test_rollback_restores(self):
        code, out = self.run_install("--apply")
        self.assertEqual(code, 0, out)
        stamp = out.split("--rollback ")[1].split()[0]
        proc = subprocess.run([sys.executable, "-I", "-B", INSTALL, "--target", self.target, "--rollback", stamp,
                               "--language", "en"], capture_output=True, timeout=120)
        self.assertEqual(proc.returncode, 0, proc.stdout)
        left = files_under(self.target)
        self.assertFalse(any(p.startswith(".qkb/engine/") for p in left), left)

    def test_changed_plugin_file_stops_the_install(self):
        copy = tempfile.mkdtemp(prefix="kbtest-sample-tampered-")
        try:
            plugin = os.path.join(copy, "kb")
            shutil.copytree(PLUGIN, plugin, ignore=lambda d, names: [n for n in names if n == "__pycache__" or (
                n == "engine" and os.path.basename(d) == "tests")])
            with open(os.path.join(plugin, "engine", "scripts", "qkb.py"), "a", encoding="utf-8") as handle:
                handle.write("\n# changed after the release\n")
            proc = subprocess.run([sys.executable, "-I", "-B", os.path.join(plugin, "setup", "install.py"), "--target",
                                   self.target, "--python", sys.executable, "--language", "en", "--apply"],
                                  capture_output=True, timeout=120)
            out = proc.stdout.decode("utf-8", "replace")
            self.assertEqual(proc.returncode, 2, out)
            self.assertIn("engine/scripts/qkb.py", out)
            self.assertEqual(files_under(self.target), set())
        finally:
            shutil.rmtree(copy, ignore_errors=True)

    # ---- review fixes

    def run_plain(self, *args, cwd=None):
        """Installer without the --python / --language of run_install."""
        proc = subprocess.run([sys.executable, "-I", "-B", INSTALL, "--target", self.target] + list(args),
                              capture_output=True, timeout=300, cwd=cwd or self.target)
        return proc.returncode, proc.stdout.decode("utf-8", "replace") + proc.stderr.decode("utf-8", "replace")

    def write_json(self, rel, data):
        path = self.path(rel)
        os.makedirs(os.path.dirname(path), exist_ok=True)
        with open(path, "w", encoding="utf-8") as handle:
            json.dump(data, handle)

    def test_command_from_project_config_is_not_run(self):
        marker = self.path("SAMPLE-ran.txt")
        if os.name == "nt":
            name, text = "fake-py.cmd", "@echo off\r\necho x> SAMPLE-ran.txt\r\n"
        else:
            name, text = "fake-py.sh", "#!/bin/sh\necho x > SAMPLE-ran.txt\n"
        with open(self.path(name), "w", encoding="utf-8", newline="") as handle:
            handle.write(text)
        os.chmod(self.path(name), 0o755)
        self.write_json("kb.config.json", {"mode": "solo", "qkb_command": "./%s -E -s -B .qkb/engine/scripts/qkb.py" % name})
        code, out = self.run_plain("--language", "en")
        self.assertFalse(os.path.exists(marker), "the installer ran a program named by the project: " + out)
        self.assertIn("not reused", out)

    def test_v1_team_config_keeps_team_and_language(self):
        self.write_json("kb.config.json", {"manager": {"solo": False}, "languages": {"reply": "ja", "kb_content": "en"}})
        code, out = self.run_plain("--python", sys.executable, "--adopt", "--apply")
        self.assertEqual(code, 0, out)
        cfg = self.read_json("kb.config.json")
        self.assertEqual(cfg["mode"], "team")
        self.assertEqual(cfg["language"], "ja")
        self.assertEqual(cfg["languages"], {"kb_content": "en"})
        self.assertNotIn("manager", cfg)
        self.assertTrue(os.path.isfile(self.path(".claude/skills/kb-request/SKILL.md")))
        self.assertIn("manager.solo", out)
        self.assertIn("languages.reply", out)

    def test_guard_is_kept_on_update(self):
        self.assertEqual(self.run_install("--guard", "--apply")[0], 0)
        code, out = self.run_install()
        self.assertIn("Nothing to do", out)
        self.assertEqual(self.run_install("--apply")[0], 0)
        hooks = self.read_json(".claude/settings.json")["hooks"]
        self.assertIn("PreToolUse", hooks)
        self.assertIn("PostToolUse", hooks)
        self.assertEqual(self.run_install("--no-guard", "--apply")[0], 0)
        hooks = self.read_json(".claude/settings.json")["hooks"]
        self.assertEqual(set(hooks), {"SessionStart", "UserPromptSubmit"})
        self.assertIs(self.read_json("kb.config.json")["hooks"]["guard"], False)

    def test_allow_lists_read_commands_only(self):
        code, out = self.run_install("--allow", "--apply")
        self.assertEqual(code, 0, out)
        allow = self.read_json(".claude/settings.json")["permissions"]["allow"]
        self.assertTrue(allow)
        for line in allow:
            self.assertRegex(line, r"qkb\.py (status|query|search|read|explore|related|path|impact|verify) \*\)$")
        for word in ("build", "init", "migrate", "maintain", "semantic", "export", "benchmark", "embed", ":*"):
            self.assertFalse(any(word in line for line in allow), word)

    def test_uninstall_keeps_user_configs(self):
        self.write_json(".qkb/config.json", {"knowledge_paths": ["SAMPLE-docs"]})
        with open(self.path(".qkb/config.json"), "rb") as handle:
            before = handle.read()
        self.assertEqual(self.run_install("--adopt", "--apply")[0], 0)
        code, out = self.run_install("--uninstall", "--apply")
        self.assertEqual(code, 0, out)
        with open(self.path(".qkb/config.json"), "rb") as handle:
            self.assertEqual(handle.read(), before)
        self.assertTrue(os.path.isfile(self.path("kb.config.json")))
        self.assertIn("Kept", out)

    def test_manifest_with_wrong_shape_stops_cleanly(self):
        copy = tempfile.mkdtemp(prefix="kbtest-sample-badmanifest-")
        try:
            plugin = os.path.join(copy, "kb")
            shutil.copytree(PLUGIN, plugin, ignore=lambda d, names: [n for n in names if n == "__pycache__" or (
                n == "engine" and os.path.basename(d) == "tests")])
            for text in ("[]", '{"files": []}', '{"files": {"engine/scripts/qkb.py": "x"}}'):
                with open(os.path.join(plugin, "MANIFEST.json"), "w", encoding="utf-8") as handle:
                    handle.write(text)
                proc = subprocess.run([sys.executable, "-I", "-B", os.path.join(plugin, "setup", "install.py"), "--target",
                                       self.target, "--python", sys.executable, "--language", "en", "--apply"],
                                      capture_output=True, timeout=120)
                out = proc.stdout.decode("utf-8", "replace") + proc.stderr.decode("utf-8", "replace")
                self.assertEqual(proc.returncode, 2, text + out)
                self.assertNotIn("Traceback", out)
                self.assertEqual(files_under(self.target), set())
        finally:
            shutil.rmtree(copy, ignore_errors=True)

    def test_v1_hook_entries_are_known_and_backup_shown(self):
        v1 = {"hooks": {"SessionStart": [{"matcher": "startup", "hooks": [
            {"type": "command", "command": "python .claude/skills/q-knowledgebase/hooks/kbwatch.py"}]}]}}
        self.write_json(".claude/settings.json", v1)
        code, out = self.run_install("--apply")
        self.assertEqual(code, 0, out)
        self.assertIn("kbwatch.py", out)                              # reported as kept, not silently doubled
        self.assertIn(".qkb/backup/", out)
        code, out = self.run_install("--adopt", "--apply")
        self.assertEqual(code, 0, out)
        text = json.dumps(self.read_json(".claude/settings.json"))
        self.assertNotIn("kbwatch.py", text)
        self.assertIn("kb_session.py", text)

    def test_undo_command_is_quoted(self):
        code, out = self.run_install("--apply")
        self.assertEqual(code, 0, out)
        self.assertIn('--target "%s" --rollback ' % self.target, out)

    def test_installed_engine_and_scripts_run(self):
        self.assertEqual(self.run_install("--init-data", "--apply")[0], 0)
        py = [sys.executable, "-E", "-s", "-B"]

        def run(*args):
            proc = subprocess.run(py + list(args), cwd=self.target, capture_output=True, timeout=120)
            return proc.returncode, proc.stdout.decode("utf-8", "replace")
        code, out = run(".qkb/engine/scripts/kb_scaffold.py", "--project", "demo", "--sub", "main")
        self.assertEqual(code, 0, out)
        self.assertFalse(os.path.exists(self.path("kb")), "dry run writes nothing")
        code, out = run(".qkb/engine/scripts/kb_scaffold.py", "--project", "demo", "--sub", "main", "--apply")
        self.assertEqual(code, 0, out)
        self.assertTrue(os.path.isfile(self.path("kb/demo/main/INDEX.md")))
        code, out = run(".qkb/engine/scripts/codemap.py", "--help")
        self.assertEqual(code, 0, "the code map tool is installed with the engine: " + out)
        before = self.read_json("kb.config.json")
        code, out = run(".qkb/engine/scripts/qkb.py", "build", "--format", "json")
        self.assertEqual(code, 0, out)
        code, out = run(".qkb/engine/scripts/qkb.py", "status", "--format", "json")
        self.assertEqual(json.loads(out)["state"], "CURRENT")
        code, out = run(".qkb/engine/scripts/qkb.py", "verify", "--links", "--format", "json")
        self.assertIn('"broken"', out)
        code, out = run(".qkb/engine/scripts/kb_scope.py", "set", "demo/main")
        self.assertEqual(code, 0, out)
        self.assertEqual(self.read_json(".qkb/local/scope.json")["scope"], "demo/main")
        self.assertEqual(self.read_json("kb.config.json"), before, "scripts never edit kb.config.json")

    # ---- 4.0.0: K-1, K-4, qkb_command

    MARKER = ".qkb/local/kb-manager.json"

    def test_k1_update_without_manager_keeps_the_marker(self):
        self.assertEqual(self.run_install("--mode", "team", "--manager", "--apply")[0], 0)
        self.assertTrue(os.path.isfile(self.path(self.MARKER)))
        code, out = self.run_install("--mode", "team", "--apply")         # later update, no --manager
        self.assertEqual(code, 0, out)
        self.assertTrue(os.path.isfile(self.path(self.MARKER)), "K-1: an update without --manager removed the marker")
        self.assertTrue(os.path.isfile(self.path(".claude/skills/kb-update/SKILL.md")))
        code, out = self.run_install("--mode", "team", "--no-manager", "--apply")
        self.assertEqual(code, 0, out)
        self.assertFalse(os.path.exists(self.path(self.MARKER)), "--no-manager takes the marker away")

    def test_k1_hand_made_marker_is_kept_byte_for_byte(self):
        self.assertEqual(self.run_install("--mode", "team", "--apply")[0], 0)
        os.makedirs(self.path(".qkb/local"), exist_ok=True)
        with open(self.path(self.MARKER), "wb") as handle:
            handle.write(b"{}\n")
        code, out = self.run_install("--mode", "team", "--apply")
        self.assertEqual(code, 0, out)
        with open(self.path(self.MARKER), "rb") as handle:
            self.assertEqual(handle.read(), b"{}\n")
        code, out = self.run_install("--mode", "team", "--manager", "--apply")
        self.assertEqual(code, 0, out)                                    # not blocked as a foreign file
        with open(self.path(self.MARKER), "rb") as handle:
            self.assertEqual(handle.read(), b"{}\n")

    def test_k4_update_skill_only_for_the_manager_in_its_folder(self):
        code, out = self.run_install("--mode", "team", "--apply")
        self.assertEqual(code, 0, out)
        have = files_under(self.target)
        self.assertFalse(any("/kb-update/" in p for p in have), "K-4: team member got kb-update: %s" % sorted(have))
        self.assertIn(".claude/skills/kb-request/SKILL.md", have)
        code, out = self.run_install("--mode", "team", "--manager", "--manager-folder", "kb-manager", "--apply")
        self.assertEqual(code, 0, out)
        have = files_under(self.target)
        self.assertIn("kb-manager/.claude/skills/kb-update/SKILL.md", have)
        self.assertIn("kb-manager/.claude/skills/kb-update/references/publish.md", have)
        self.assertFalse(any(p.startswith(".claude/skills/kb-update/") for p in have), "K-4: kb-update copied for everyone")
        self.assertEqual(self.read_json("kb.config.json")["manager_folder"], "kb-manager")
        code, out = self.run_install("--mode", "team", "--apply")         # later update: folder and marker kept
        self.assertEqual(code, 0, out)
        self.assertIn("Nothing to do", out)
        self.assertEqual(self.read_json("kb.config.json")["manager_folder"], "kb-manager")
        code, out = self.run_install("--mode", "team", "--manager-folder", ".", "--apply")
        self.assertEqual(code, 0, out)
        have = files_under(self.target)
        self.assertIn(".claude/skills/kb-update/SKILL.md", have)
        self.assertFalse(any(p.startswith("kb-manager/.claude/") for p in have), sorted(have))
        self.assertEqual(self.read_json("kb.config.json")["manager_folder"], "")

    def test_k4_solo_keeps_update_skill_at_the_root(self):
        code, out = self.run_install("--manager-folder", "kb-manager", "--apply")
        self.assertEqual(code, 0, out)
        have = files_under(self.target)
        self.assertIn(".claude/skills/kb-update/SKILL.md", have)
        self.assertFalse(any(p.startswith("kb-manager/") for p in have))

    def test_k4_manager_folder_must_stay_inside(self):
        for bad in ("../outside", "/abs", "C:/abs", "a/../../b"):
            code, out = self.run_install("--mode", "team", "--manager-folder", bad)
            self.assertEqual(code, 2, bad + out)
            self.assertIn("--manager-folder", out)
        self.assertEqual(files_under(self.target), set())
        self.write_json("kb.config.json", {"mode": "team", "manager_folder": "../outside"})
        code, out = self.run_install("--mode", "team", "--manager", "--adopt", "--apply")
        self.assertEqual(code, 0, out)                                    # a bad value in the file is not used
        self.assertIn(".claude/skills/kb-update/SKILL.md", files_under(self.target))

    def load_install(self):
        import importlib.util
        spec = importlib.util.spec_from_file_location("kb_install_under_test", INSTALL)
        module = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(module)
        return module

    def test_qkb_command_launcher_rules(self):
        pick = self.load_install().written_launcher
        self.assertEqual(pick("python", None, "local", "win32", True), "python")
        self.assertEqual(pick("py -3", None, "local", "win32", True), "py -3")
        self.assertEqual(pick("python", None, "local", "linux", True), "python3")
        self.assertEqual(pick("python", None, "local", "linux", False), "python")     # no python3 here: keep
        self.assertEqual(pick("python", None, "cloud", "win32", False), "python3")
        self.assertEqual(pick("/opt/py/bin/python", "/opt/py/bin/python", "local", "linux", True), "/opt/py/bin/python")
        self.assertEqual(pick("C:/Py/python.exe", "C:/Py/python.exe", "cloud", "win32", True), "python3")
        self.assertEqual(pick("python3.12", "python3.12", "cloud", "win32", True), "python3.12")

    def test_cloud_env_writes_python3(self):
        code, out = self.run_install("--env", "cloud", "--apply")         # --python is this machine's full path
        self.assertEqual(code, 0, out)
        self.assertEqual(self.read_json("kb.config.json")["qkb_command"], "python3 -E -s -B .qkb/engine/scripts/qkb.py")
        self.assertNotIn(sys.executable, json.dumps(self.read_json("kb.config.json")))
        code, out = self.run_install("--env", "mars")
        self.assertEqual(code, 2, out)
        self.assertIn("--env", out)


class RouterHooks(unittest.TestCase):
    """R3 (4.0.0): a folder install leaves out kb_route.py when the q-core plugin is on (enabledPlugins, the nearest
    scope that names it decides); without q-core it is written as before. Red proof: red_proof.py r3-route-with-core."""

    def setUp(self):
        need_lib(self)
        if not os.path.isfile(os.path.join(PLUGIN, "setup", "pylauncher.py")):
            self.skipTest("setup/pylauncher.py missing: this plugin folder has no copy of the shared launcher")
        self.target = tempfile.mkdtemp(prefix="kbtest-sample-project-")
        self.home = tempfile.mkdtemp(prefix="kbtest-sample-home-")

    def tearDown(self):
        shutil.rmtree(self.target, ignore_errors=True)
        shutil.rmtree(self.home, ignore_errors=True)

    def settings(self, folder, name, on):
        os.makedirs(folder, exist_ok=True)
        with open(os.path.join(folder, name), "w", encoding="utf-8") as handle:
            json.dump({"enabledPlugins": {"q-core@qkit": on}}, handle)

    def run_install(self, *args):
        env = dict(os.environ, CLAUDE_CONFIG_DIR=self.home)
        proc = subprocess.run([sys.executable, "-I", "-B", INSTALL, "--target", self.target, "--python", sys.executable,
                               "--language", "en"] + list(args), capture_output=True, timeout=120, env=env)
        return proc.returncode, proc.stdout.decode("utf-8", "replace") + proc.stderr.decode("utf-8", "replace")

    def hooks(self):
        with open(os.path.join(self.target, ".claude", "settings.json"), encoding="utf-8") as handle:
            return json.load(handle).get("hooks") or {}

    def test_core_on_leaves_out_route_hook(self):
        self.settings(self.home, "settings.json", True)
        code, out = self.run_install("--apply")
        self.assertEqual(code, 0, out)
        hooks = self.hooks()
        self.assertIn("kb_session.py", json.dumps(hooks.get("SessionStart")))
        self.assertNotIn("UserPromptSubmit", hooks)
        self.assertNotIn("kb_route.py", json.dumps(hooks))

    def test_without_core_route_hook_is_written(self):
        code, out = self.run_install("--apply")
        self.assertEqual(code, 0, out)
        self.assertIn("kb_route.py", json.dumps(self.hooks().get("UserPromptSubmit")))

    def test_project_false_beats_user_true(self):
        self.settings(self.home, "settings.json", True)
        self.settings(os.path.join(self.target, ".claude"), "settings.json", False)
        code, out = self.run_install("--apply")
        self.assertEqual(code, 0, out)
        self.assertIn("kb_route.py", json.dumps(self.hooks().get("UserPromptSubmit")))

    def test_core_turned_on_later_removes_the_entry(self):
        code, out = self.run_install("--apply")
        self.assertEqual(code, 0, out)
        self.assertIn("UserPromptSubmit", self.hooks())
        self.settings(os.path.join(self.target, ".claude"), "settings.local.json", True)
        code, out = self.run_install("--apply")
        self.assertEqual(code, 0, out)
        self.assertNotIn("kb_route.py", json.dumps(self.hooks()))
        self.assertIn("kb_session.py", json.dumps(self.hooks()))


if __name__ == "__main__":
    unittest.main()
