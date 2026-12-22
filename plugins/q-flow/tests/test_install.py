"""test_install.py - setup/install.py on the shared installer core: dry run, plugin and folder installs, solo and
multi mode (no team / lead skills, schema 3 config without team keys; 4.0.0), turn log, AGENTS.md, init data never overwritten, config merge with
old keys, MANIFEST check, CLAUDE.md block, old install record, uninstall (state removed, user config kept) and
rollback.

Run: python -I -B tests/test_install.py   (or tests/run_tests.py). The installer runs from a complete copy of the
plugin (flowtest.plugin_copy); every target is a new temporary folder.
"""
import json
import os
import shutil
import subprocess
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from flowtest import SAMPLE_CONFIG, need_lib, plugin_copy, rehash, write_file  # noqa: E402

BEGIN = "<!-- BEGIN qkit:q-flow -->"


_CONFIG = {"old": None, "dir": ""}


def setUpModule():
    """The installers read which plugins the user has on; the tests must not see the settings of this machine."""
    _CONFIG["old"], _CONFIG["dir"] = os.environ.get("CLAUDE_CONFIG_DIR"), tempfile.mkdtemp(prefix="flowtest-no-config-")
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
    @classmethod
    def setUpClass(cls):
        need_lib()
        cls._plugin_tmp = tempfile.mkdtemp(prefix="flowtest-sample-plugin-")
        cls.plugin = plugin_copy(cls._plugin_tmp)

    @classmethod
    def tearDownClass(cls):
        shutil.rmtree(cls._plugin_tmp, ignore_errors=True)

    def setUp(self):
        self.target = tempfile.mkdtemp(prefix="flowtest-sample-project-")

    def tearDown(self):
        shutil.rmtree(self.target, ignore_errors=True)

    def run_install(self, *args, plugin=None, env=None, language="en"):
        cmd = [sys.executable, "-I", "-B", os.path.join(plugin or self.plugin, "setup", "install.py"),
               "--target", self.target] + (["--language", language] if language else []) + list(args)
        proc = subprocess.run(cmd, capture_output=True, timeout=120, env=env)
        return proc.returncode, proc.stdout.decode("utf-8", "replace") + proc.stderr.decode("utf-8", "replace")

    def path(self, rel):
        return os.path.join(self.target, *rel.split("/"))

    def read(self, rel):
        with open(self.path(rel), encoding="utf-8") as handle:
            return handle.read()

    def read_json(self, rel):
        return json.loads(self.read(rel))

    def write(self, rel, text):
        write_file(self.path(rel), text)

    def own_copy(self):
        tmp = tempfile.mkdtemp(prefix="flowtest-sample-plugin-")
        self.addCleanup(shutil.rmtree, tmp, True)
        return plugin_copy(tmp)

    # ---- basics

    def test_dry_run_writes_nothing(self):
        code, out = self.run_install("--folder", "--turnlog", "--agents-md", "--init-data")
        self.assertEqual(code, 0, out)
        self.assertIn("Dry run", out)
        self.assertEqual(files_under(self.target), set())

    def test_plugin_install_then_nothing_to_do_then_uninstall(self):
        code, out = self.run_install("--apply")
        self.assertEqual(code, 0, out)
        have = files_under(self.target)
        self.assertIn(".workflow/workflow.config.json", have)
        self.assertIn(".workflow/.gitignore", have)
        with open(os.path.join(self.target, ".workflow", ".gitignore"), encoding="utf-8") as handle:
            self.assertIn("log/turns/", handle.read().split("\n"), "the turn log (session ids) stays out of git")
        self.assertIn(".workflow/scripts/flow.py", have)
        self.assertIn(".workflow/scripts/cardflow/__init__.py", have)
        self.assertFalse(any(p.endswith((".ps1", ".psm1")) for p in have), "no PowerShell script")
        self.assertFalse(any("/tests/" in p for p in have), "script tests are not installed")
        self.assertFalse(any(p.startswith(".claude/") for p in have), "plugin install: skills and hooks stay in the plugin")
        self.assertFalse(any(p.startswith(".workflow/hooks/") for p in have))
        self.assertNotIn("AGENTS.md", have)
        claude = self.read("CLAUDE.md")
        self.assertIn(BEGIN, claude)
        self.assertIn("flow-card", claude)
        self.assertNotIn("AGENTS.md", claude)
        cfg = self.read_json(".workflow/workflow.config.json")
        self.assertEqual((cfg["schema"], cfg["mode"], cfg["language"]), (3, "solo", "en"))
        self.assertIs(cfg["turnlog"]["enabled"], False)
        self.assertEqual(cfg["paths"]["scripts"], ".workflow/scripts")
        code, out = self.run_install("--apply")
        self.assertEqual(code, 0, out)
        self.assertIn("Nothing to do", out)
        code, out = self.run_install("--uninstall", "--apply")
        self.assertEqual(code, 0, out)
        left = files_under(self.target)
        self.assertIn(".workflow/workflow.config.json", left)
        self.assertIn("Kept", out)
        self.assertFalse(any(p.startswith(".workflow/scripts/") for p in left), left)
        self.assertNotIn(BEGIN, self.read("CLAUDE.md") if os.path.isfile(self.path("CLAUDE.md")) else "")

    def test_folder_solo_has_no_multi_skills(self):
        code, out = self.run_install("--folder", "--apply")
        self.assertEqual(code, 0, out)
        have = files_under(self.target)
        self.assertIn(".claude/skills/flow-card/SKILL.md", have)
        self.assertFalse(any(p.startswith((".claude/skills/flow-tasks/", ".claude/skills/flow-team/",
                                           ".claude/skills/flow-lead/")) for p in have),
                         "the tasks skill is copied only in multi mode")
        for rel in (".workflow/hooks/flow_context.py", ".workflow/hooks/flow_common.py", ".workflow/hooks/run-hook.sh",
                    ".workflow/hooks/lib/aiskills/config.py", ".workflow/hooks/i18n/en.json"):
            self.assertIn(rel, have)
        self.assertNotIn(".workflow/hooks/flow_turnlog.py", have)
        hooks = self.read_json(".claude/settings.json")["hooks"]
        self.assertEqual(set(hooks), {"UserPromptSubmit", "PreToolUse"})
        self.assertIn(".workflow/hooks/run-hook.sh\" flow_context.py", hooks["UserPromptSubmit"][0]["hooks"][0]["command"])
        code, out = self.run_install("--apply")
        self.assertIn("Nothing to do", out, "the folder install is kept on a later run")
        code, out = self.run_install("--no-folder", "--apply")
        self.assertEqual(code, 0, out)
        self.assertFalse(os.path.exists(self.path(".claude/skills/flow-card")))

    def test_folder_multi_copies_tasks_skill(self):
        # 4.0.0: multi mode copies the tasks skill (/flow-tasks); the team / lead skills are gone;
        # "--mode team" is the old name of multi
        code, out = self.run_install("--folder", "--mode", "team", "--apply")
        self.assertEqual(code, 0, out)
        self.assertTrue(os.path.isfile(self.path(".claude/skills/flow-card/SKILL.md")))
        for name in ("flow-team", "flow-lead"):
            self.assertFalse(os.path.exists(self.path(".claude/skills/%s" % name)), name)
        tasks = self.path(".claude/skills/flow-tasks/SKILL.md")
        self.assertTrue(os.path.isfile(tasks))
        for rel in ("protocol.md", "coordination.md", "api-managed-agents.md"):
            self.assertTrue(os.path.isfile(self.path(".claude/skills/flow-tasks/references/" + rel)), rel)
        with open(tasks, encoding="utf-8") as handle:
            self.assertRegex(handle.read(), r"(?m)^name: flow-tasks\s*$")
        self.assertEqual(self.read_json(".workflow/workflow.config.json")["mode"], "multi")
        code, out = self.run_install("--no-folder", "--apply")
        self.assertEqual(code, 0, out)
        self.assertFalse(os.path.exists(self.path(".claude/skills/flow-tasks")), "removed with the folder install")

    def test_turnlog_hooks_run_and_are_kept(self):
        code, out = self.run_install("--turnlog", "--apply")
        self.assertEqual(code, 0, out)
        hooks = self.read_json(".claude/settings.json")["hooks"]
        self.assertEqual(set(hooks), {"UserPromptSubmit", "Stop", "SubagentStop"})
        for event in hooks:
            self.assertIn("flow_turnlog.py", hooks[event][0]["hooks"][0]["command"])
        self.assertIs(self.read_json(".workflow/workflow.config.json")["turnlog"]["enabled"], True)
        self.assertFalse(os.path.exists(self.path(".workflow/hooks/flow_context.py")))
        proc = subprocess.run([sys.executable, "-I", "-S", "-B", self.path(".workflow/hooks/flow_turnlog.py"),
                               "--root", self.target], input=b'{"hook_event_name": "Stop", "session_id": "i1"}',
                              capture_output=True, timeout=60)
        self.assertEqual((proc.returncode, proc.stdout), (0, b""))
        turns = self.path(".workflow/log/turns")
        self.assertEqual(len(os.listdir(turns)), 1)
        code, out = self.run_install("--apply")
        self.assertIn("Nothing to do", out, "the turn log is kept on a later run")
        code, out = self.run_install("--no-turnlog", "--apply")
        self.assertEqual(code, 0, out)
        self.assertFalse(os.path.exists(self.path(".claude/settings.json")) and
                         "flow_turnlog" in self.read(".claude/settings.json"))
        self.assertIs(self.read_json(".workflow/workflow.config.json")["turnlog"]["enabled"], False)

    def test_agents_md_optional(self):
        code, out = self.run_install("--agents-md", "--apply")
        self.assertEqual(code, 0, out)
        self.assertIn("card", self.read("AGENTS.md").lower())
        self.assertNotIn("AGENTS.md", self.read("CLAUDE.md"))
        self.assertIn("Nothing to do", self.run_install("--apply")[1])
        self.assertEqual(self.run_install("--no-agents-md", "--apply")[0], 0)
        self.assertFalse(os.path.exists(self.path("AGENTS.md")))

    def test_users_agents_md_stops_without_adopt(self):
        self.write("AGENTS.md", "SAMPLE-USER rules\n")
        code, out = self.run_install("--agents-md", "--apply")
        self.assertEqual(code, 2, out)
        self.assertEqual(self.read("AGENTS.md"), "SAMPLE-USER rules\n")

    def test_solo_config_has_no_team_keys(self):
        code, out = self.run_install("--apply")
        self.assertEqual(code, 0, out)
        cfg = self.read_json(".workflow/workflow.config.json")
        self.assertEqual(cfg["mode"], "solo")
        self.assertNotIn("team", cfg, "team keys are added only in team mode")
        self.assertIn("Nothing to do", self.run_install()[1])

    def test_multi_config_has_no_team_keys_and_roles_move(self):
        code, out = self.run_install("--mode", "multi", "--apply")
        self.assertEqual(code, 0, out)
        cfg = self.read_json(".workflow/workflow.config.json")
        self.assertEqual((cfg["schema"], cfg["mode"]), (3, "multi"))
        self.assertNotIn("team", cfg, "schema 3 has no team keys")
        cfg["schema"], cfg["mode"] = 2, "team"                     # back to a 3.1.0 style config
        cfg["team"] = {"roles": {"LEAD": {"session_title": "SAMPLE-USER lead", "writes": ["lead/"]}}}
        self.write(".workflow/workflow.config.json", json.dumps(cfg, indent=2) + "\n")
        code, out = self.run_install("--apply")                    # mode team (= multi) kept from the project config
        self.assertEqual(code, 0, out)
        cfg = self.read_json(".workflow/workflow.config.json")
        self.assertEqual((cfg["schema"], cfg["mode"]), (3, "multi"))
        self.assertNotIn("team", cfg)
        self.assertEqual(cfg["write_set_templates"], {"lead": ["lead/"]}, "the user's write sets are kept")
        self.assertIn("dropped team.roles.LEAD.session_title", out)
        self.assertIn("Nothing to do", self.run_install()[1])

    def test_uninstall_removes_hook_state_keeps_config(self):
        code, out = self.run_install("--folder", "--apply")
        self.assertEqual(code, 0, out)
        tmp = tempfile.mkdtemp(prefix="flowtest-sample-transcript-")
        self.addCleanup(shutil.rmtree, tmp, True)
        transcript = os.path.join(tmp, "t.jsonl")
        usage = {"input_tokens": 10, "cache_read_input_tokens": 300000, "cache_creation_input_tokens": 0}
        write_file(transcript, json.dumps({"type": "user", "message": {"content": "SAMPLE"}}) + "\n" +
                   json.dumps({"type": "assistant", "message": {"usage": usage}}) + "\n")
        payload = {"hook_event_name": "UserPromptSubmit", "session_id": "SAMPLE-4242", "transcript_path": transcript,
                   "prompt": "SAMPLE question"}
        proc = subprocess.run([sys.executable, "-I", "-S", "-B", self.path(".workflow/hooks/flow_context.py"),
                               "--root", self.target], input=json.dumps(payload).encode("utf-8"),
                              capture_output=True, timeout=60)
        self.assertEqual(proc.returncode, 0, proc.stderr)
        state = ".workflow/local/hook-state.json"
        self.assertTrue(os.path.isfile(self.path(state)), "the context hook wrote its state")
        os.makedirs(self.path(".workflow/local/cache"))                # an empty folder the package state left
        code, out = self.run_install("--uninstall")
        self.assertEqual(code, 0, out)
        self.assertIn(state, out, "the dry run lists the state file")
        code, out = self.run_install("--uninstall", "--apply")
        self.assertEqual(code, 0, out)
        self.assertFalse(os.path.exists(self.path(".workflow/local")), "hook state removed")
        self.assertTrue(os.path.isfile(self.path(".workflow/workflow.config.json")), "user config kept")
        self.assertIn("Kept (your settings): .workflow/workflow.config.json", out)
        self.assertIn("Kept (backups", out)
        left = files_under(self.target)
        self.assertEqual(set(p for p in left if not p.startswith(".workflow/backup/")),
                         {".workflow/workflow.config.json"},
                         "only the user's config (and the backups for --rollback) stay; CLAUDE.md and "
                         ".claude/settings.json made by the install are not left empty")
        self.assertEqual(sorted(os.listdir(self.target)), [".workflow"])
        stamp = out.split("--rollback ")[1].split()[0]
        code, out = self.run_install("--rollback", stamp)
        self.assertEqual(code, 0, out)
        self.assertTrue(os.path.isfile(self.path(state)), "undo of the uninstall brings the state back")

    # ---- init data

    def test_init_data_solo_and_never_overwrite(self):
        self.write("docs/cards/README.md", "SAMPLE-USER cards readme\n")
        code, out = self.run_install("--init-data", "--adopt", "--apply")
        self.assertEqual(code, 0, out)
        self.assertEqual(self.read("docs/cards/README.md"), "SAMPLE-USER cards readme\n", "never overwritten")
        self.assertIn("never overwritten", out)
        have = files_under(self.target)
        self.assertTrue(any(p.startswith("docs/cards/_TEMPLATE/") for p in have), have)
        self.assertFalse(any(p.startswith(("lead/", "docs/process/")) for p in have), "team files only in team mode")
        card = [p for p in have if p.startswith("docs/cards/_TEMPLATE/")][0]
        self.write(card, "SAMPLE-USER edited template\n")
        code, out = self.run_install("--init-data", "--apply")
        self.assertEqual(code, 0, out)
        self.assertEqual(self.read(card), "SAMPLE-USER edited template\n")
        code, out = self.run_install("--uninstall", "--apply")
        self.assertEqual(code, 0, out)
        self.assertTrue(os.path.isfile(self.path(card)), "init data is the user's: kept on uninstall")

    def test_init_data_team(self):
        code, out = self.run_install("--init-data", "--mode", "team", "--apply")
        self.assertEqual(code, 0, out)
        have = files_under(self.target)
        for rel in ("docs/process/ROLES.md", "docs/process/NAMES.md", "docs/process/POLICY.md"):
            self.assertIn(rel, have)
        self.assertTrue(any(p.startswith("lead/") for p in have))
        self.assertTrue(any(p.startswith("docs/process/roles/") for p in have))

    def test_init_data_bad_path_stops(self):
        cfg = dict(SAMPLE_CONFIG, paths=dict(SAMPLE_CONFIG["paths"], cards="../SAMPLE-outside"))
        self.write(".workflow/workflow.config.json", json.dumps(cfg))
        code, out = self.run_install("--init-data", "--adopt", "--apply")
        self.assertEqual(code, 2, out)
        self.assertFalse(os.path.exists(os.path.join(os.path.dirname(self.target), "SAMPLE-outside")))

    # ---- config

    def test_user_values_kept_and_missing_keys_added(self):
        self.assertEqual(self.run_install("--apply")[0], 0)
        cfg = self.read_json(".workflow/workflow.config.json")
        cfg["context"]["warn_tokens"] = 4242
        cfg["gate"]["tests"] = [{"name": "unit", "run": "SAMPLE-run"}]
        del cfg["integrations"]
        self.write(".workflow/workflow.config.json", json.dumps(cfg, indent=2) + "\n")
        code, out = self.run_install("--mode", "team", "--apply")
        self.assertEqual(code, 0, out)
        merged = self.read_json(".workflow/workflow.config.json")
        self.assertEqual(merged["context"]["warn_tokens"], 4242, "the user's values are kept")
        self.assertEqual(merged["gate"]["tests"], [{"name": "unit", "run": "SAMPLE-run"}])
        self.assertEqual(merged["mode"], "multi", "team = old name of multi")
        self.assertIn("integrations", merged)
        self.assertIn("Nothing to do", self.run_install("--mode", "team")[1])

    def test_old_config_keys_are_mapped_and_listed(self):
        old = {"schema": 1, "project_name": "demo", "owner_name": "SAMPLE owner", "approval_name": "SAMPLE-APPROVER",
               "writing_style_skill": "q-doc-edit", "roles": {"LEAD": {"session_title": "SAMPLE"}},
               "report": {"batch_minute": 30}, "steplog": {"purge_days": 90},
               "paths": {"cards": "docs/cards", "scripts": "scripts/process", "process_log": "process-log"},
               "protected_paths": ["AGENTS.md", "scripts/process/"]}
        self.write(".workflow/workflow.config.json", json.dumps(old))
        code, out = self.run_install("--apply")
        self.assertEqual(code, 0, out)                    # merged in place (values kept, backed up)
        backups = os.listdir(self.path(".workflow/backup"))
        self.assertEqual(len(backups), 1)
        self.assertTrue(os.path.isfile(self.path(".workflow/backup/%s/files/.workflow/workflow.config.json" % backups[0])))
        cfg = self.read_json(".workflow/workflow.config.json")
        self.assertEqual(cfg["schema"], 3)
        self.assertEqual(cfg["mode"], "multi", "the old bundle was for teams")
        self.assertEqual(cfg["approver"], "SAMPLE-APPROVER")
        self.assertNotIn("owner_name", cfg)
        self.assertEqual(cfg["integrations"]["writing_style_skill"], "writing-style")
        self.assertNotIn("team", cfg, "schema 1 team keys go 1 -> 2 -> 3; the dropped ones leave no trace")
        self.assertNotIn("roles", cfg)
        self.assertEqual(cfg["steplog"]["purge_days"], 90)
        self.assertEqual(cfg["paths"]["scripts"], ".workflow/scripts")
        self.assertEqual(cfg["paths"]["process_log"], "process-log")
        self.assertIn(".workflow/scripts/", cfg["protected_paths"])
        for word in ("approval_name", "writing_style_skill", "team.roles", "team.report", "paths.scripts", "schema 1",
                     "dropped team.roles.LEAD.session_title", "dropped team.report.batch_minute"):
            self.assertIn(word, out)

    def test_model_table_copied_to_tiers_table(self):
        code, out = self.run_install("--apply")
        self.assertEqual(code, 0, out)
        with open(os.path.join(self.plugin, "config", "models.json"), "rb") as handle:
            shipped = handle.read()
        with open(self.path(".workflow/models.json"), "rb") as handle:
            self.assertEqual(handle.read(), shipped, "the release's model table, byte for byte")
        self.assertEqual(self.read_json(".workflow/workflow.config.json")["tiers"]["table"], ".workflow/models.json")
        self.assertIn("Nothing to do", self.run_install("--apply")[1])
        cfg = self.read_json(".workflow/workflow.config.json")
        cfg["tiers"]["table"] = "docs/SAMPLE-models.json"
        self.write(".workflow/workflow.config.json", json.dumps(cfg, indent=2) + "\n")
        code, out = self.run_install("--apply")
        self.assertEqual(code, 0, out)
        self.assertTrue(os.path.isfile(self.path("docs/SAMPLE-models.json")), "tiers.table is followed")
        self.assertFalse(os.path.exists(self.path(".workflow/models.json")), "the old place is removed")
        code, out = self.run_install("--uninstall", "--apply")
        self.assertEqual(code, 0, out)
        self.assertFalse(os.path.exists(self.path("docs/SAMPLE-models.json")), "package file, removed on uninstall")

    def test_price_table_and_agent_template_copied(self):
        code, out = self.run_install("--apply")
        self.assertEqual(code, 0, out)
        for shipped, dest in (("config/prices.json", ".workflow/prices.json"),
                              ("templates/agents/agent.example.json", ".workflow/agents/agent.json")):
            with open(os.path.join(self.plugin, *shipped.split("/")), "rb") as handle:
                data = handle.read()
            with open(self.path(dest), "rb") as handle:
                self.assertEqual(handle.read(), data, "%s byte for byte" % dest)
        self.assertIn("Nothing to do", self.run_install("--apply")[1])
        # the project edits its agent: a later run keeps the edit (the new file waits in .workflow/pending/)
        edited = '{"_note": "SAMPLE edited agent"}\n'
        self.write(".workflow/agents/agent.json", edited)
        plugin = self.own_copy()
        path = os.path.join(plugin, "templates", "agents", "agent.example.json")
        with open(path, "a", encoding="utf-8", newline="\n") as handle:
            handle.write("\n")
        rehash(plugin)
        code, out = self.run_install("--apply", plugin=plugin)
        self.assertEqual(code, 0, out)
        with open(self.path(".workflow/agents/agent.json"), encoding="utf-8") as handle:
            self.assertEqual(handle.read(), edited, "the user's edit is kept")
        self.assertIn("keep your edited file: .workflow/agents/agent.json", out)
        pending = [n for _b, _d, names in os.walk(self.path(".workflow/pending")) for n in names]
        self.assertIn("agent.json", pending, "the new template waits in .workflow/pending/")
        code, out = self.run_install("--uninstall", "--apply", plugin=plugin)
        self.assertEqual(code, 0, out)
        self.assertFalse(os.path.exists(self.path(".workflow/prices.json")), "package file, removed on uninstall")

    def test_model_table_outside_the_project_is_refused(self):
        cfg = dict(SAMPLE_CONFIG, tiers={"table": "../SAMPLE-outside/models.json"})
        self.write(".workflow/workflow.config.json", json.dumps(cfg))
        code, out = self.run_install("--apply")
        self.assertEqual(code, 2, out)
        self.assertIn("tiers.table", out)
        self.assertFalse(os.path.exists(os.path.join(os.path.dirname(self.target), "SAMPLE-outside")))

    # ---- safety

    def test_changed_plugin_file_stops_the_install(self):
        plugin = self.own_copy()
        with open(os.path.join(plugin, "scripts", "flow.py"), "a", encoding="utf-8") as handle:
            handle.write("\n# SAMPLE change after the release\n")
        code, out = self.run_install("--apply", plugin=plugin)
        self.assertEqual(code, 2, out)
        self.assertIn("scripts/flow.py", out)
        self.assertEqual(files_under(self.target), set())

    def test_missing_or_broken_manifest_stops(self):
        plugin = self.own_copy()
        for text in (None, "[]", '{"files": []}', '{"files": {"scripts/flow.py": "x"}}'):
            path = os.path.join(plugin, "MANIFEST.json")
            if text is None:
                os.remove(path)
            else:
                with open(path, "w", encoding="utf-8") as handle:
                    handle.write(text)
            code, out = self.run_install("--apply", plugin=plugin)
            self.assertEqual(code, 2, "%s %s" % (text, out))
            self.assertNotIn("Traceback", out)
            self.assertEqual(files_under(self.target), set())

    def test_long_claude_fragment_is_refused(self):
        plugin = self.own_copy()
        with open(os.path.join(plugin, "templates", "CLAUDE-fragment.md"), "w", encoding="utf-8") as handle:
            handle.write("SAMPLE " * 70 + "\n")
        rehash(plugin)
        code, out = self.run_install("--apply", plugin=plugin)
        self.assertEqual(code, 2, out)
        self.assertIn("400", out)
        self.assertEqual(files_under(self.target), set())

    def test_with_compact_adds_and_no_compact_removes_keeping_the_rest(self):
        self.write("CLAUDE.md", "# SAMPLE project rules\n\nSAMPLE line kept\n")
        code, out = self.run_install("--apply", "--with-compact")
        self.assertEqual(code, 0, out)
        text = self.read("CLAUDE.md")
        self.assertIn("## Compact instructions", text)
        self.assertIn("the card or task being worked on", text, "solo part")
        self.assertNotIn("PART-NN", text, "no team part in a solo project")
        self.assertNotIn("<!-- solo -->", text)
        self.assertTrue(text.startswith("# SAMPLE project rules\n\nSAMPLE line kept\n"))
        self.assertIs(self.read_json(".workflow/workflow.config.json")["context"]["compact_instructions"], True)
        code, out = self.run_install("--apply")
        self.assertEqual(code, 0, out)
        self.assertIn("Nothing to do", out, "the earlier choice is kept without the flag")
        code, out = self.run_install("--apply", "--no-compact")
        self.assertEqual(code, 0, out)
        text = self.read("CLAUDE.md")
        self.assertNotIn("Compact instructions", text)
        self.assertIn("flow-card", text)
        self.assertTrue(text.startswith("# SAMPLE project rules\n\nSAMPLE line kept\n"))
        code, out = self.run_install("--uninstall", "--apply")
        self.assertEqual(code, 0, out)
        self.assertEqual(self.read("CLAUDE.md").strip(), "# SAMPLE project rules\n\nSAMPLE line kept")

    def test_uninstall_gives_back_claude_md_byte_for_byte(self):
        """Install then uninstall leaves CLAUDE.md exactly as it was, with no blank line
        left at the end; text after the block is untouched too."""
        for name, before in (("one newline", "# SAMPLE project rules\n\nSAMPLE line kept\n"),
                             ("blank line at the end", "# SAMPLE project rules\n\nSAMPLE line kept\n\n"),
                             ("no final newline", "# SAMPLE project rules\n\nSAMPLE line kept")):
            with self.subTest(name):
                shutil.rmtree(self.target, ignore_errors=True)
                os.makedirs(self.target)
                self.write("CLAUDE.md", before)
                code, out = self.run_install("--apply")
                self.assertEqual(code, 0, out)
                self.assertIn(BEGIN, self.read("CLAUDE.md"))
                code, out = self.run_install("--uninstall", "--apply")
                self.assertEqual(code, 0, out)
                with open(self.path("CLAUDE.md"), "rb") as handle:
                    after = handle.read()
                if not before.endswith("\n"):
                    before += "\n"          # the installer adds the missing final newline when it writes the block
                self.assertEqual(after, before.encode("utf-8"))
        # text that follows the block stays as it is
        shutil.rmtree(self.target, ignore_errors=True)
        os.makedirs(self.target)
        self.write("CLAUDE.md", "# SAMPLE head\n")
        self.assertEqual(self.run_install("--apply")[0], 0)
        self.write("CLAUDE.md", self.read("CLAUDE.md") + "\nSAMPLE tail after the block\n")
        self.assertEqual(self.run_install("--uninstall", "--apply")[0], 0)
        self.assertEqual(self.read("CLAUDE.md"), "# SAMPLE head\n\nSAMPLE tail after the block\n")

    def test_with_compact_team_part(self):
        code, out = self.run_install("--apply", "--with-compact", "--mode", "team")
        self.assertEqual(code, 0, out)
        text = self.read("CLAUDE.md")
        self.assertIn("PART-NN", text)
        self.assertIn("claim token", text)
        self.assertNotIn("the card or task being worked on", text)

    def test_folder_install_registers_clearguard_silent_by_default(self):
        code, out = self.run_install("--apply", "--folder")
        self.assertEqual(code, 0, out)
        self.assertTrue(os.path.isfile(self.path(".workflow/hooks/flow_clearguard.py")))
        settings = self.read_json(".claude/settings.json")
        groups = settings["hooks"]["PreToolUse"]
        self.assertTrue(any(g.get("matcher") == "mcp__.*clear_session" and "flow_clearguard.py" in json.dumps(g)
                            for g in groups), groups)
        self.assertIs(self.read_json(".workflow/workflow.config.json")["clearguard"]["enabled"], False)

    def test_edited_claude_block_is_kept(self):
        self.write("CLAUDE.md", "# SAMPLE project rules\n")
        self.assertEqual(self.run_install("--apply")[0], 0)
        text = self.read("CLAUDE.md").replace("flow-card", "flow-card SAMPLE-EDIT")
        self.write("CLAUDE.md", text)
        plugin = self.own_copy()
        with open(os.path.join(plugin, "templates", "CLAUDE-fragment.md"), "a", encoding="utf-8") as handle:
            handle.write("SAMPLE new line\n")
        rehash(plugin)
        code, out = self.run_install("--apply", plugin=plugin)
        self.assertEqual(code, 0, out)
        self.assertIn("SAMPLE-EDIT", self.read("CLAUDE.md"))
        self.assertTrue(self.read("CLAUDE.md").startswith("# SAMPLE project rules"))

    def test_old_install_record_stops(self):
        self.write(".workflow/install-record.json", json.dumps({"bundle": "workflow-skill-bundle", "files": {}}))
        code, out = self.run_install("--apply")
        self.assertEqual(code, 2, out)
        self.assertIn(".workflow/install-record.json", out)
        self.assertNotIn("Traceback", out)
        self.assertEqual(files_under(self.target), {".workflow/install-record.json"})

    def test_old_hook_entries_are_known(self):
        v1 = {"hooks": {"UserPromptSubmit": [{"hooks": [{"type": "command", "command":
              "python -I -S -c \"import runpy;runpy.run_path('.claude/hooks/ctxwatch.py')\""}]}]}}
        self.write(".claude/settings.json", json.dumps(v1))
        self.write("CLAUDE.md", "<!-- BEGIN workflow-skill-bundle -->\nSAMPLE\n<!-- END workflow-skill-bundle -->\n")
        code, out = self.run_install("--folder", "--apply")
        self.assertEqual(code, 0, out)
        self.assertIn("ctxwatch.py", out)                                 # reported as kept, not silently doubled
        self.assertIn("old workflow bundle", out)
        code, out = self.run_install("--folder", "--adopt", "--apply")
        self.assertEqual(code, 0, out)
        text = self.read(".claude/settings.json")
        self.assertNotIn("ctxwatch.py", text)
        self.assertIn("flow_context.py", text)

    def test_no_powershell_needed(self):
        empty = tempfile.mkdtemp(prefix="flowtest-sample-path-")
        self.addCleanup(shutil.rmtree, empty, True)
        env = dict(os.environ, PATH=empty)
        code, out = self.run_install(env=env)
        self.assertEqual(code, 0, out)
        self.assertNotIn("PowerShell", out)
        self.assertNotIn("pwsh", out)

    def test_update_from_2_0_removes_the_old_powershell_scripts(self):
        old = self.own_copy()
        for name in ("CardFlow.psm1", "board.ps1", "gate.ps1"):
            write_file(os.path.join(old, "scripts", name), "# SAMPLE 2.0 script %s\n" % name)
        rehash(old)
        code, out = self.run_install("--apply", plugin=old)
        self.assertEqual(code, 0, out)
        self.assertTrue(os.path.isfile(self.path(".workflow/scripts/board.ps1")))
        self.write(".workflow/scripts/gate.ps1", "# SAMPLE edited by the user\n")
        code, out = self.run_install("--apply")
        self.assertEqual(code, 0, out)
        have = files_under(self.target)
        self.assertNotIn(".workflow/scripts/board.ps1", have, "an unchanged 2.0 script is removed")
        self.assertNotIn(".workflow/scripts/CardFlow.psm1", have)
        self.assertIn(".workflow/scripts/gate.ps1", have, "an edited 2.0 script is kept")
        self.assertIn(".workflow/scripts/gate.ps1", out, "and listed")
        self.assertIn(".workflow/scripts/flow.py", have)
        code, out = self.run_install("--rollback", out.split("--rollback ")[1].split()[0])
        self.assertEqual(code, 0, out)
        self.assertTrue(os.path.isfile(self.path(".workflow/scripts/board.ps1")), "the update can be undone")

    def test_rollback_restores(self):
        code, out = self.run_install("--folder", "--apply")
        self.assertEqual(code, 0, out)
        self.assertIn('--target "%s" --rollback ' % self.target, out)
        stamp = out.split("--rollback ")[1].split()[0]
        code, out = self.run_install("--list-backups")
        self.assertIn(stamp, out)
        code, out = self.run_install("--rollback", stamp)
        self.assertEqual(code, 0, out)
        left = files_under(self.target)
        self.assertFalse(any(p.startswith((".workflow/scripts/", ".claude/")) for p in left), left)

    def test_vietnamese_output(self):
        code, out = self.run_install(language="vi")
        self.assertEqual(code, 0, out)
        self.assertIn("Gói flow", out)


class RouterHooks(unittest.TestCase):
    """R3 (4.0.0): --folder leaves out flow_context.py when the q-core plugin is on (enabledPlugins, the nearest scope
    that names it decides); the clear guard stays. Without q-core it is written as before. Red proof:
    red_proof.py r3-context-with-core."""

    @classmethod
    def setUpClass(cls):
        need_lib()
        cls._plugin_tmp = tempfile.mkdtemp(prefix="flowtest-sample-plugin-")
        cls.plugin = plugin_copy(cls._plugin_tmp)

    @classmethod
    def tearDownClass(cls):
        shutil.rmtree(cls._plugin_tmp, ignore_errors=True)

    def setUp(self):
        self.target = tempfile.mkdtemp(prefix="flowtest-sample-project-")
        self.home = tempfile.mkdtemp(prefix="flowtest-sample-home-")

    def tearDown(self):
        shutil.rmtree(self.target, ignore_errors=True)
        shutil.rmtree(self.home, ignore_errors=True)

    def settings(self, folder, name, on):
        os.makedirs(folder, exist_ok=True)
        with open(os.path.join(folder, name), "w", encoding="utf-8") as handle:
            json.dump({"enabledPlugins": {"q-core@qkit": on}}, handle)

    def run_install(self, *args):
        cmd = [sys.executable, "-I", "-B", os.path.join(self.plugin, "setup", "install.py"), "--target", self.target,
               "--language", "en", "--env", "local"] + list(args)
        proc = subprocess.run(cmd, capture_output=True, timeout=120, env=dict(os.environ, CLAUDE_CONFIG_DIR=self.home))
        return proc.returncode, proc.stdout.decode("utf-8", "replace") + proc.stderr.decode("utf-8", "replace")

    def hooks(self):
        with open(os.path.join(self.target, ".claude", "settings.json"), encoding="utf-8") as handle:
            return json.load(handle).get("hooks") or {}

    def test_core_on_leaves_out_context_hook(self):
        self.settings(self.home, "settings.json", True)
        code, out = self.run_install("--folder", "--apply")
        self.assertEqual(code, 0, out)
        hooks = self.hooks()
        self.assertEqual(set(hooks), {"PreToolUse"})
        self.assertIn("flow_clearguard.py", json.dumps(hooks["PreToolUse"]))
        self.assertNotIn("flow_context.py", json.dumps(hooks))

    def test_without_core_context_hook_is_written(self):
        code, out = self.run_install("--folder", "--apply")
        self.assertEqual(code, 0, out)
        self.assertIn("flow_context.py", json.dumps(self.hooks().get("UserPromptSubmit")))

    def test_project_false_beats_user_true(self):
        self.settings(self.home, "settings.json", True)
        self.settings(os.path.join(self.target, ".claude"), "settings.json", False)
        code, out = self.run_install("--folder", "--apply")
        self.assertEqual(code, 0, out)
        self.assertIn("flow_context.py", json.dumps(self.hooks().get("UserPromptSubmit")))

    def test_core_turned_on_later_removes_the_entry(self):
        code, out = self.run_install("--folder", "--apply")
        self.assertEqual(code, 0, out)
        self.settings(os.path.join(self.target, ".claude"), "settings.local.json", True)
        code, out = self.run_install("--apply")
        self.assertEqual(code, 0, out)
        hooks = self.hooks()
        self.assertNotIn("flow_context.py", json.dumps(hooks))
        self.assertIn("flow_clearguard.py", json.dumps(hooks))

    def test_turnlog_keeps_its_prompt_hook_with_core(self):
        self.settings(self.home, "settings.json", True)
        code, out = self.run_install("--folder", "--turnlog", "--apply")
        self.assertEqual(code, 0, out)
        self.assertIn("flow_turnlog.py", json.dumps(self.hooks().get("UserPromptSubmit")))


if __name__ == "__main__":
    unittest.main()
