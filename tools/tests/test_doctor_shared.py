"""test_doctor_shared.py - shared/aiskills/doctor.py: folder install against MANIFEST.json, scripts copied from an
older version, soft links between plugins in effect, --json, duplicates D1-D6 (dup), the auto reminders (switch files,
presence marks); always read-only.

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
              json.dumps({"enabledPlugins": {"q-flow@qkit": True, "q-kb@qkit": False}}))
        write(os.path.join(self.home, "settings.json"), json.dumps({"enabledPlugins": {"q-write@qkit": True}}))
        code, out = self.doctor()
        self.assertIn("INFO couple    q-flow:card -> q-write: in effect (plugin enabled", out)
        self.assertIn("INFO couple    q-flow:card -> q-kb:search: not in effect, flow-card reads the project "
                      "files directly", out)
        self.assertNotIn("design:report", out, "a coupling of a plugin not in the project is not listed")
        write(os.path.join(self.project, ".claude", "skills", "kb-search", "SKILL.md"), "---\nname: kb-search\n---\n")
        code, out = self.doctor()
        self.assertIn("q-flow:card -> q-kb:search: in effect (folder install .claude/skills/kb-search/", out)

    def test_couplings_nearest_scope_decides(self):
        # P3-5b: false in the project wins over true for the user; true in local wins over false in the project
        write(os.path.join(self.home, "settings.json"),
              json.dumps({"enabledPlugins": {"q-flow@qkit": True, "q-write@qkit": True}}))
        write(os.path.join(self.project, ".claude", "settings.json"), json.dumps({"enabledPlugins": {"q-write@qkit": False}}))
        code, out = self.doctor()
        self.assertIn("INFO couple    q-flow:card -> q-write: not in effect", out)
        self.assertNotIn("q-flow:card -> q-write: in effect", out)
        write(os.path.join(self.project, ".claude", "settings.local.json"),
              json.dumps({"enabledPlugins": {"q-write@qkit": True}}))
        code, out = self.doctor()
        self.assertIn("INFO couple    q-flow:card -> q-write: in effect (plugin enabled", out)

    def test_json_output(self):
        self.install(".workflow", "flow", "2.1.0", {".workflow/scripts/flow.py": SCRIPT_V1})
        code, out = self.doctor("--json")
        data = json.loads(out)
        self.assertEqual(data["result"], "WARN (2)")
        self.assertIn({"state": "WARN", "check": "copies"}, [{"state": r["state"], "check": r["check"]}
                                                             for r in data["rows"]])

    def skill(self, folder, redirect=False):
        front = "---\nname: %s\n%s---\n" % (folder, "disable-model-invocation: true\n" if redirect else "")
        write(os.path.join(self.project, ".claude", "skills", folder, "SKILL.md"), front + "body\n")

    def settings(self, data, home=False):
        write(os.path.join(self.home if home else os.path.join(self.project, ".claude"), "settings.json"),
              json.dumps(data))

    def dup_lines(self):
        code, out = self.doctor()
        return code, [l for l in out.splitlines() if l.split()[1:2] == ["dup"]]

    def test_dup_clean_project_is_ok(self):
        self.skill("kb-search")
        self.settings({"enabledPlugins": {"flow@ai-skills": True},
                       "hooks": {"Stop": [{"hooks": [{"type": "command", "command": "python .x/flow_turnlog.py"}]}]}})
        code, lines = self.dup_lines()
        self.assertEqual(lines, ["OK   dup       no skill or hook installed twice"])
        self.assertEqual(code, 0)

    def test_red_d1_old_skill_and_redirect_info(self):
        self.skill("q-wf-card")
        self.skill("q-kb-search", redirect=True)
        code, lines = self.dup_lines()
        self.assertEqual(code, 0, "dup only warns")
        self.assertTrue(any(l.startswith("WARN dup       D1 .claude/skills/q-wf-card/") and "migrate.py" in l
                            for l in lines), lines)
        self.assertTrue(any(l.startswith("INFO dup       1 redirect skill(s)") and "q-kb-search" in l
                            and "--drop-redirects" in l for l in lines), lines)
        self.assertFalse(any("D1" in l and "q-kb-search" in l for l in lines))

    def test_red_d7_both_marketplaces_enabled(self):
        # 3.1.0: a key of the old marketplace next to a Q Kit key warns once; either one alone is fine
        self.settings({"enabledPlugins": {"q-kb@qkit": True, "q-core@qkit": True}})
        self.assertFalse(any(" D7 " in l for l in self.dup_lines()[1]), "only qkit keys")
        self.settings({"enabledPlugins": {"kb@ai-skills": True, "q-kb@qkit": True, "flow@ai-skills": False}})
        code, lines = self.dup_lines()
        d7 = [l for l in lines if " D7 " in l]
        self.assertEqual(len(d7), 1, lines)
        self.assertTrue(d7[0].startswith("WARN dup       D7 ") and "kb@ai-skills" in d7[0] and "flow@ai-skills" not in d7[0]
                        and ".claude/settings.json" in d7[0], d7)
        self.assertEqual(code, 0, "dup only warns")

    def test_red_d7_advice_is_safe_and_clears_the_line(self):
        # removing a marketplace deletes the options and data of its plugins: the line names qkit_setup.py and a switch
        self.settings({"enabledPlugins": {"kb@ai-skills": True, "q-kb@qkit": True}})
        line = [l for l in self.dup_lines()[1] if " D7 " in l][0]
        self.assertIn("python3 tools/install/qkit_setup.py plan --target <project>", line)
        self.assertIn("set the @ai-skills key(s) above to false", line)
        self.assertIn("Do not remove a marketplace by hand", line)
        self.assertNotIn("Remove the", line)
        self.assertNotIn("3.0.1", line, "the advice holds for every old version")

    def test_red_d7_names_each_key_with_its_file_and_switching_off_keeps_qkit(self):
        new = {"q-flow@qkit": True, "q-kb@qkit": True}
        self.settings({"enabledPlugins": dict(new, **{"kb@ai-skills": True, "design@ai-skills": False})})
        self.settings({"enabledPlugins": {"writing-style@ai-skills": True}}, home=True)
        line = [l for l in self.dup_lines()[1] if " D7 " in l][0]
        home = os.path.join(self.home, "settings.json")
        self.assertIn("are enabled: kb@ai-skills (.claude/settings.json), writing-style@ai-skills (%s) next to 2 @qkit "
                      "key(s);" % home, line.replace(os.path.realpath(home), home))
        self.assertNotIn("design@ai-skills", line, "a key that is already off is not named")
        # the advice, followed to the letter: each named key to false in the named file, nothing else
        self.settings({"enabledPlugins": dict(new, **{"kb@ai-skills": False, "design@ai-skills": False})})
        self.assertTrue(any(" D7 " in l for l in self.dup_lines()[1]), "one named key still on: the line stays")
        self.settings({"enabledPlugins": {"writing-style@ai-skills": False}}, home=True)
        code, out = self.doctor()
        self.assertNotIn(" D7 ", out)
        self.assertIn("q-flow:card -> q-kb:search: in effect (plugin enabled", out, "the @qkit plugins stay on")

    def rename_lines(self):
        code, out = self.doctor()
        return code, [l for l in out.splitlines() if l.split()[1:2] == ["rename"]]

    def test_rename_clean_project_is_ok(self):
        """U6: 2.3 names in use, folder kb-search kept -> one OK line, no table."""
        self.skill("kb-search")
        self.skill("kb-index")
        write(os.path.join(self.project, "CLAUDE.md"), "Look it up with /kb:search first, then /flow:card.\n")
        code, lines = self.rename_lines()
        self.assertEqual(lines, ["OK   rename    no skill name that 2.3 changed is still in use"])
        self.assertEqual(code, 0)

    def test_red_rename_old_names_print_the_table(self):
        """U6: an old folder (kb-engine) and old names in CLAUDE.md -> WARN with the places, then old -> new."""
        self.skill("kb-engine")
        self.skill("q-kb-search", redirect=True)        # a version 1 redirect is not a 2.3 old name
        write(os.path.join(self.project, "CLAUDE.md"), "Use /kb:kb-search, then /flow:flow-card.\n")
        code, lines = self.rename_lines()
        self.assertEqual(code, 0, "rename only warns")
        warn = [l for l in lines if l.startswith("WARN")]
        self.assertEqual(len(warn), 1, lines)
        self.assertIn(".claude/skills/kb-engine/", warn[0])
        self.assertIn("CLAUDE.md", warn[0])
        self.assertNotIn("q-kb-search", warn[0])
        table = [l for l in lines if l.startswith("INFO")]
        self.assertEqual(len(table), 9, lines)
        for pair in ("kb:kb-engine -> kb:index", "kb:kb-search -> kb:search", "flow:flow-card -> flow:card",
                     "writing-style:writing-style -> writing-style:check", "code:tool -> code:script"):
            self.assertIn("INFO rename    " + pair, lines)
        dup = [l for l in self.dup_lines()[1] if " D1 " in l]
        self.assertEqual(dup, [], "a 2.3 old name is reported by rename, not as D1")

    def test_red_d2_plugin_and_folder_install(self):
        self.skill("writing-style-check")
        self.skill("digest")
        self.settings({"enabledPlugins": {"q-write@qkit": True}}, home=True)
        code, lines = self.dup_lines()
        d2 = [l for l in lines if " D2 " in l]
        self.assertEqual(len(d2), 1, lines)
        self.assertIn("q-write is enabled as a plugin", d2[0])
        self.assertIn("digest, writing-style-check", d2[0])
        self.settings({"enabledPlugins": {"q-write@qkit": False}}, home=True)
        self.assertFalse(any(" D2 " in l for l in self.dup_lines()[1]), "a plugin switched off is no duplicate")

    def test_red_d3_old_hook_file_and_line(self):
        write(os.path.join(self.project, ".claude", "hooks", "stylewatch.py"), "print()\n")
        self.settings({"hooks": {"PostToolUse": [{"matcher": "Write", "hooks": [
            {"type": "command", "command": "python \"$CLAUDE_PROJECT_DIR/.claude/hooks/stylewatch.py\""}]}],
            "SessionStart": [{"hooks": [{"type": "command", "command": "python .claude/hooks/turnlog.py"}]}]}})
        code, lines = self.dup_lines()
        d3 = [l for l in lines if " D3 " in l]
        self.assertEqual(len(d3), 2, lines)
        style = [l for l in d3 if "stylewatch.py" in l][0]
        self.assertIn(".claude/hooks/stylewatch.py", style)
        self.assertIn(".claude/settings.json (PostToolUse)", style)
        self.assertNotIn("runs twice", style)
        self.settings({"enabledPlugins": {"writing-style@ai-skills": True}}, home=True)
        self.assertIn("the same step runs twice", [l for l in self.dup_lines()[1] if "stylewatch" in l][0])

    def test_red_d4_plugin_hook_also_in_settings(self):
        self.settings({"enabledPlugins": {"q-write@qkit": True}, "hooks": {"UserPromptSubmit": [
            {"hooks": [{"type": "command", "command": "bash run-hook.sh style_remind.py"}]}]}})
        code, lines = self.dup_lines()
        d4 = [l for l in lines if " D4 " in l]
        self.assertEqual(len(d4), 1, lines)
        self.assertIn("style_remind.py runs twice: plugin q-write", d4[0])
        self.settings({"hooks": {"UserPromptSubmit": [
            {"hooks": [{"type": "command", "command": "bash run-hook.sh style_remind.py"}]}]}})
        self.assertFalse(any(" D4 " in l for l in self.dup_lines()[1]), "plugin off: the settings line is the only one")

    def test_dup_is_read_only_and_survives_bad_settings(self):
        write(os.path.join(self.project, ".claude", "settings.json"), "{broken")
        write(os.path.join(self.project, ".claude", "settings.local.json"),
              json.dumps({"hooks": {"Stop": "x", "SessionStart": [1, {"hooks": [None, {"command": 7}]}]}}))
        self.skill("q-writing-style")
        before = self.snapshot()
        code, lines = self.dup_lines()
        self.assertTrue(any(" D1 " in l for l in lines), lines)
        self.assertEqual(self.snapshot(), before)

    # ------------------------------------------------------------ D5, D6 and the auto group
    def plugin_hooks(self, folder, hooks):
        write(os.path.join(self.market, folder, "hooks", "hooks.json"), json.dumps({"hooks": hooks}))

    @staticmethod
    def hook(command, matcher=None):
        group = {"hooks": [{"type": "command", "command": command}]}
        if matcher:
            group["matcher"] = matcher
        return group

    def lines_of(self, check):
        code, out = self.doctor()
        return code, [l for l in out.splitlines() if l.split()[1:2] == [check]]

    def test_red_d5_same_hook_twice(self):
        auto_kb = 'bash "${CLAUDE_PLUGIN_ROOT}/hooks/run-hook.sh" auto.py hook --plugin kb'
        self.plugin_hooks("kb", {"UserPromptSubmit": [self.hook(auto_kb)]})
        self.plugin_hooks("flow", {"UserPromptSubmit": [self.hook(
            'bash "${CLAUDE_PLUGIN_ROOT}/hooks/run-hook.sh" auto.py hook --plugin flow')]})
        self.settings({"enabledPlugins": {"kb@ai-skills": True, "flow@ai-skills": True}})
        self.assertFalse(any(" D5 " in l for l in self.dup_lines()[1]), "one auto.py line per plugin is no duplicate")
        self.settings({"enabledPlugins": {"kb@ai-skills": True, "flow@ai-skills": True}, "hooks": {
            "UserPromptSubmit": [self.hook("python C:" "\\x\\kb\\hooks\\auto.py hook --plugin kb")]}})
        code, lines = self.dup_lines()
        d5 = [l for l in lines if " D5 " in l]
        self.assertEqual(code, 0, "dup only warns")
        self.assertEqual(len(d5), 1, lines)
        self.assertIn("auto.py hook --plugin kb runs twice on UserPromptSubmit", d5[0])
        self.assertIn(".claude/settings.json", d5[0])
        self.assertIn("plugin kb hooks.json", d5[0])
        self.settings({"enabledPlugins": {"flow@ai-skills": True}, "hooks": {
            "UserPromptSubmit": [self.hook("python C:" "\\x\\kb\\hooks\\auto.py hook --plugin kb")]}})
        self.assertFalse(any(" D5 " in l for l in self.dup_lines()[1]), "plugin kb off: its hooks.json does not run")

    def test_red_d5_same_settings_line_twice(self):
        line = self.hook("python .claude/hooks/check.py")
        self.settings({"hooks": {"Stop": [line, line]}})
        d5 = [l for l in self.dup_lines()[1] if " D5 " in l]
        self.assertEqual(len(d5), 1)
        self.assertIn("check.py runs twice on Stop: registered in .claude/settings.json (2 times)", d5[0])

    def test_red_d6_old_reminder_next_to_auto(self):
        self.plugin_hooks("q-flow", {"UserPromptSubmit": [self.hook("bash run-hook.sh auto.py hook --plugin q-flow")]})
        self.settings({"hooks": {"UserPromptSubmit": [self.hook("bash run-hook.sh kb_route.py")]}})
        self.assertFalse(any(" D6 " in l for l in self.dup_lines()[1]), "flow not enabled: no auto.py at work")
        self.settings({"enabledPlugins": {"q-flow@qkit": True}, "hooks": {"UserPromptSubmit": [
            self.hook("bash run-hook.sh kb_route.py"), self.hook("bash run-hook.sh flow_context.py")]}})
        lines = self.dup_lines()[1]
        d6 = [l for l in lines if " D6 " in l]
        self.assertEqual(len(d6), 1, lines)
        self.assertTrue(d6[0].startswith("WARN dup       D6 reminder hook kb_route.py is registered next to "
                                         "auto.py (.claude/settings.json)"), d6)
        self.assertNotIn("2.2.0", d6[0], "K-6: a folder-install hook is not called a 2.2.0 hook")
        flow = [l for l in lines if "flow_context.py" in l]
        self.assertEqual(len(flow), 1, "flow is enabled: flow_context.py has its D4 line, no D6 and no D5")
        self.assertIn(" D4 flow_context.py runs twice", flow[0])

    def auto_switch(self, text, home=False):
        write(os.path.join(self.home if home else os.path.join(self.project, ".claude"), "qkit.auto.json"), text)

    def test_auto_clean_is_ok(self):
        code, lines = self.lines_of("auto")
        self.assertEqual(lines, ["OK   auto      switch files absent (all items on), presence marks point to "
                                 "existing folders"])
        self.auto_switch(json.dumps({"schema": 1, "enabled": True, "session_line": False,
                                     "items": {"kb-first": False, "context": True}, "chains": {"design": True}}))
        self.assertEqual(self.lines_of("auto")[1], ["OK   auto      switch files readable (project), presence "
                                                    "marks point to existing folders"])

    def test_red_auto_broken_switch_file(self):
        self.auto_switch("{not json", home=True)
        code, lines = self.lines_of("auto")
        self.assertEqual(code, 0, "auto only warns")
        self.assertEqual(len(lines), 1, lines)
        self.assertTrue(lines[0].startswith("WARN auto"), lines)
        self.assertIn("(user) is not a valid JSON object: every item counts as on", lines[0])

    def test_red_auto_unknown_keys(self):
        self.auto_switch(json.dumps({"schema": 1, "enable": False, "items": {"kb-first": False, "kbfirst": False}}))
        lines = self.lines_of("auto")[1]
        self.assertEqual(len(lines), 1, lines)
        self.assertIn(".claude/qkit.auto.json (project) has keys auto.py does not know: enable, items.kbfirst",
                      lines[0])

    def test_red_auto_presence_mark_folder_gone(self):
        sys.path.insert(0, os.path.join(ROOT, "shared"))
        try:
            os.environ["CLAUDE_CONFIG_DIR"] = self.home
            from aiskills import auto
            store = auto.Store(self.project)
        finally:
            os.environ.pop("CLAUDE_CONFIG_DIR", None)
            sys.path.pop(0)
        gone = os.path.join(self.market, "old-kb")
        write(store.path, json.dumps({"sessions": {"s1": {"plugins": {"kb": gone, "flow": self.flow}}}}))
        lines = self.lines_of("auto")[1]
        self.assertEqual(len(lines), 1, lines)
        self.assertIn("presence marks name plugin folders that are gone: kb (%s)" % gone, lines[0])
        self.assertNotIn("flow (", lines[0])
        os.makedirs(gone)
        self.assertTrue(self.lines_of("auto")[1][0].startswith("OK   auto"))

    def test_copies_match_shared(self):
        """Every plugin copy of doctor.py and couplings.json is the shared one (tools/sync_shared.py --only aiskills)."""
        for name in ("doctor.py", "couplings.json"):
            with open(os.path.join(ROOT, "shared", "aiskills", name), "rb") as handle:
                want = handle.read()
            for plugin in ("q-code", "q-core", "q-design", "q-flow", "q-kb", "q-review", "q-write"):
                path = os.path.join(ROOT, "plugins", plugin, "lib", "aiskills", name)
                with open(path, "rb") as handle:
                    self.assertEqual(handle.read(), want, path)


if __name__ == "__main__":
    unittest.main()
