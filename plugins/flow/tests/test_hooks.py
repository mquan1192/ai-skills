"""test_hooks.py - flow_context.py and flow_turnlog.py: silent unless needed, once per session, line limits,
language, solo text without roles, links and junctions never followed, missing core, the run-hook.sh wrapper,
string tables complete.

Run: python -I -B tests/test_hooks.py   (or tests/run_tests.py)
"""
import datetime
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from flowtest import HOOK_FLAGS, HOOKS, LIB, PLUGIN, SampleProject, context, find_bash, make_dir_link  # noqa: E402

CORE_PREFIXES = ("what.", "blocked.", "undo.", "error.", "launcher.", "op.", "plan.", "apply.", "rollback.")
VI = re.compile("[ăâđêôơưẠ-ỹ]", re.IGNORECASE)


class Context(SampleProject):
    def test_silent_without_config(self):
        os.remove(self.path(".workflow/workflow.config.json"))
        code, out, _data = self.context_hook(900000)
        self.assertEqual((code, out), (0, ""))

    def test_silent_below_warn(self):
        code, out, _data = self.context_hook(120000)
        self.assertEqual((code, out), (0, ""))
        self.assertFalse(os.path.exists(self.path(".workflow/local/hook-state.json")), "nothing to say -> no state")

    def test_warn_once_then_strong_once(self):
        code, _out, data = self.context_hook(260000, sid="a1")
        self.assertEqual(code, 0)
        line = context(data)
        self.assertIn("260k", line)
        self.assertNotIn("very large", line)
        self.assertEqual(self.context_hook(270000, sid="a1")[1], "", "same level, same session -> silent")
        line = context(self.context_hook(510000, sid="a1")[2])
        self.assertIn("very large", line)
        self.assertEqual(self.context_hook(520000, sid="a1")[1], "")
        self.assertTrue(context(self.context_hook(260000, sid="a2")[2]), "a new session gets the line again")

    def test_disabled(self):
        self.config_with(context={"enabled": False})
        self.assertEqual(self.context_hook(900000)[1], "")

    def test_thresholds_from_config(self):
        self.config_with(context={"warn_tokens": 1000, "strong_tokens": 2000})
        self.assertIn("1k", context(self.context_hook(1500, sid="c1")[2]))
        self.config_with(context={"warn_tokens": "x", "strong_tokens": -5})
        self.assertEqual(self.context_hook(1500, sid="c2")[1], "", "bad values fall back to the defaults")

    def test_solo_names_no_roles_team_names_queue(self):
        solo = context(self.context_hook(300000, sid="r1")[2])
        self.assertNotIn("QUEUE", solo)
        self.assertNotRegex(solo, r"\b(LEAD|BUILD|REVIEW|DOCS|OPS|ROLE)\b")
        self.config_with(mode="team")
        self.assertIn("QUEUE_<ROLE>.md", context(self.context_hook(300000, sid="r2")[2]))

    def test_schema_1_without_mode_is_team_as_in_the_scripts(self):
        data = json.loads(json.dumps(self.config))
        data["schema"] = 1
        del data["mode"]
        self.write_config(data)
        self.assertIn("QUEUE_<ROLE>.md", context(self.context_hook(300000, sid="s1")[2]),
                      "schema 1 without mode = team (cardflow core.Project.mode reads it the same way)")
        self.write(".ai-skills.json", json.dumps({"mode": "solo"}))
        self.assertNotIn("QUEUE", context(self.context_hook(300000, sid="s2")[2]), "the common file still decides")
        data["schema"] = 2
        self.write_config(data)
        os.remove(self.path(".ai-skills.json"))
        self.assertNotIn("QUEUE", context(self.context_hook(300000, sid="s3")[2]), "schema 2 without mode = solo")

    def test_language(self):
        self.config_with(language="vi")
        self.assertIn("nghìn", context(self.context_hook(300000, sid="l1")[2]))
        self.config_with(language="ja")
        self.assertIn("トークン", context(self.context_hook(300000, sid="l2")[2]))
        self.config_with(language="auto")
        self.assertIn("nghìn", context(self.context_hook(300000, sid="l3", prompt="Tiếng Việt: việc tiếp theo?")[2]))
        self.assertIn("tokens", context(self.context_hook(300000, sid="l4", prompt="What is next for the demo?")[2]))

    def test_compacted_or_sidechain_is_ignored(self):
        path = self.transcript(300000, extra=[{"type": "system", "subtype": "compact_boundary"}])
        payload = {"hook_event_name": "UserPromptSubmit", "session_id": "k1", "transcript_path": path}
        self.assertEqual(self.hook("flow_context.py", payload)[1], "")
        path = self.transcript(120000, name="s.jsonl", extra=[{"type": "assistant", "isSidechain": True, "message": {
            "usage": {"input_tokens": 900000}}}])
        payload = {"hook_event_name": "UserPromptSubmit", "session_id": "k2", "transcript_path": path}
        self.assertEqual(self.hook("flow_context.py", payload)[1], "")

    def test_bad_input_is_silent(self):
        for raw in (b"", b"not json", b"[]", b'{"transcript_path": 5}'):
            proc = subprocess.run([sys.executable] + HOOK_FLAGS + [os.path.join(HOOKS, "flow_context.py"), "--root",
                                   self.root], input=raw, capture_output=True, timeout=60)
            self.assertEqual((proc.returncode, proc.stdout, proc.stderr), (0, b"", b""), raw)
        payload = {"hook_event_name": "UserPromptSubmit", "session_id": "b1", "transcript_path": self.path("none.txt")}
        self.assertEqual(self.hook("flow_context.py", payload)[1], "")

    def test_no_session_id_is_silent(self):
        self.assertEqual(self.context_hook(300000, sid="")[1], "", "cannot tell the session -> never every turn")
        self.assertEqual(self.context_hook(300000, sid="../x")[1], "")

    def test_state_keeps_50_sessions_and_is_written_whole(self):
        self.write(".workflow/local/hook-state.json", json.dumps({"sessions": [
            {"id": "old%d" % n, "kinds": ["context.warn"]} for n in range(60)]}))
        self.assertTrue(context(self.context_hook(300000, sid="new1")[2]))
        with open(self.path(".workflow/local/hook-state.json"), encoding="utf-8") as handle:
            sessions = json.load(handle)["sessions"]
        self.assertEqual(len(sessions), 50)
        self.assertEqual(sessions[-1]["id"], "new1")
        self.assertEqual([n for n in os.listdir(self.path(".workflow/local")) if n.startswith(".tmp-")], [])

    def test_long_line_is_cut_at_160(self):
        copy = tempfile.mkdtemp(prefix="flowtest-sample-longline-")
        self.addCleanup(shutil.rmtree, copy, True)
        shutil.copytree(HOOKS, os.path.join(copy, "hooks"), ignore=shutil.ignore_patterns("__pycache__"))
        shutil.copytree(LIB, os.path.join(copy, "lib"), ignore=shutil.ignore_patterns("__pycache__"))
        os.makedirs(os.path.join(copy, "i18n"))
        for code in ("vi", "en", "ja"):
            with open(os.path.join(copy, "i18n", code + ".json"), "w", encoding="utf-8") as handle:
                json.dump({"flow.context.warn": "SAMPLE {tokens} " + "x" * 400}, handle)
        line = context(self.hook("flow_context.py", {"hook_event_name": "UserPromptSubmit", "session_id": "z1",
                                                     "transcript_path": self.transcript(300000)},
                                 hooks=os.path.join(copy, "hooks"))[2])
        self.assertTrue(line.startswith("SAMPLE 300"))
        self.assertEqual(len(line), 160)

    def test_line_fits_in_every_language(self):
        sys.path.insert(0, LIB)
        from aiskills import i18n
        folder = os.path.join(PLUGIN, "i18n")
        for code in ("vi", "en", "ja"):
            strings = i18n.Strings([folder], code)
            for key in ("flow.context.warn", "flow.context.strong", "flow.context.warn_team",
                        "flow.context.strong_team"):
                self.assertLessEqual(len(strings.t(key, tokens=999999, limit=999999)), 160, (code, key))

    def test_limits_from_window_percent(self):
        self.config_with(context={"window_tokens": 400000, "warn_percent": 50, "strong_percent": 80})
        self.assertEqual(self.context_hook(199000, sid="p1")[1], "", "below 50 % of 400k")
        line = context(self.context_hook(201000, sid="p2")[2])
        self.assertIn("limit 200k", line)
        line = context(self.context_hook(330000, sid="p3")[2])
        self.assertIn("very large", line)
        self.assertIn("limit 320k", line)
        self.config_with(context={"window_tokens": 0, "warn_percent": 50, "warn_tokens": 1000, "strong_tokens": 2000})
        self.assertIn("limit 1k", context(self.context_hook(1500, sid="p4")[2]), "no window -> *_tokens")
        self.config_with(context={"window_tokens": 400000, "warn_percent": 150, "warn_tokens": 1000})
        self.assertIn("limit 1k", context(self.context_hook(1500, sid="p5")[2]), "percent above 100 is ignored")

    def test_line_says_what_to_do(self):
        """Nothing open -> clear; work open -> compact (solo: card log; team: queue file)."""
        solo = context(self.context_hook(300000, sid="w1", prompt="the SAMPLE question")[2])
        self.assertRegex(solo, r"nothing open .*?/clear.*?work open .*?/compact")
        self.config_with(mode="team")
        team = context(self.context_hook(300000, sid="w2", prompt="the SAMPLE question")[2])
        self.assertRegex(team, r"nothing doing / waiting .*?QUEUE_<ROLE>\.md.*?/clear.*?/compact")


class ClearGuard(SampleProject):
    """flow_clearguard.py: off by default; when on, the clear tool may clear only "self"; fail closed when on."""
    TOOL = "mcp__desktop_session__clear_session"

    def guard(self, payload=None, raw=None):
        if raw is None:
            return self.hook("flow_clearguard.py", payload)
        proc = subprocess.run([sys.executable] + HOOK_FLAGS + [os.path.join(HOOKS, "flow_clearguard.py"),
                                                                "--root", self.root],
                              input=raw, capture_output=True, timeout=60)
        out = proc.stdout.decode("utf-8")
        return proc.returncode, out, json.loads(out) if out.strip() else None

    def call(self, session_id, tool=None):
        tool_input = {} if session_id is None else {"session_id": session_id}
        return self.guard({"hook_event_name": "PreToolUse", "tool_name": tool or self.TOOL, "tool_input": tool_input})

    def denied(self, result):
        code, _out, data = result
        self.assertEqual(code, 0)
        out = (data or {}).get("hookSpecificOutput") or {}
        return out.get("permissionDecision") == "deny"

    def test_off_by_default(self):
        for sid in ("self", "other-SAMPLE", "", None):
            self.assertEqual(self.call(sid)[1], "", "no clearguard key -> silent pass")
        self.config_with(clearguard={"enabled": "yes"})
        self.assertEqual(self.call("other-SAMPLE")[1], "", "only the boolean true turns it on")

    def test_on_self_passes_others_denied(self):
        self.config_with(clearguard={"enabled": True})
        self.assertEqual(self.call("self")[1], "")
        for sid in ("other-SAMPLE", "", " self", "SELF", None, 7):
            self.assertTrue(self.denied(self.call(sid)), repr(sid))

    def test_on_other_tools_pass(self):
        self.config_with(clearguard={"enabled": True})
        self.assertEqual(self.call("other-SAMPLE", tool="Bash")[1], "")
        self.assertEqual(self.call("other-SAMPLE", tool="mcp__x__list_sessions")[1], "")

    def test_on_bad_input_is_denied(self):
        self.config_with(clearguard={"enabled": True})
        for raw in (b"not json", b"[1, 2]", b"{}", json.dumps({"tool_name": self.TOOL}).encode("utf-8"),
                    json.dumps({"tool_name": self.TOOL, "tool_input": "self"}).encode("utf-8")):
            self.assertTrue(self.denied(self.guard(raw=raw)), raw)

    def test_reason_never_shows_the_id_and_follows_language(self):
        self.config_with(clearguard={"enabled": True}, language="vi")
        code, out, data = self.call("other-SAMPLE-ID-123")
        self.assertNotIn("SAMPLE-ID-123", out)
        reason = data["hookSpecificOutput"]["permissionDecisionReason"]
        self.assertTrue(VI.search(reason), reason)
        self.assertIn('"self"', reason)
        self.config_with(clearguard={"enabled": True}, language="en")
        self.assertIn("clearguard", self.call("x")[2]["hookSpecificOutput"]["permissionDecisionReason"])

    def broken_config(self, content):
        path = os.path.join(self.root, ".workflow", "workflow.config.json")
        with open(path, "wb") as handle:
            handle.write(content)

    def test_unreadable_config_fails_closed(self):
        for content in (b'{"clearguard": {"enabled": true},}', b"{broken", b"[1, 2]", b'"text"', b"\xff\xfe\x00{",
                        b""):
            self.broken_config(content)
            self.assertTrue(self.denied(self.call("other-SAMPLE")), content)
            self.assertEqual(self.call("self")[1], "", content)
            self.assertEqual(self.call("other-SAMPLE", tool="Bash")[1], "", content)

    def test_no_config_file_stays_off(self):
        os.remove(os.path.join(self.root, ".workflow", "workflow.config.json"))
        self.assertEqual(self.call("other-SAMPLE")[1], "")

    def test_missing_lib_still_denies_with_fallback(self):
        copy = tempfile.mkdtemp(prefix="flowtest-sample-guard-")
        self.addCleanup(shutil.rmtree, copy, True)
        os.makedirs(os.path.join(copy, "hooks"))
        shutil.copy(os.path.join(HOOKS, "flow_clearguard.py"), os.path.join(copy, "hooks"))
        self.config_with(clearguard={"enabled": True})
        code, out, data = self.hook("flow_clearguard.py", {"tool_name": self.TOOL, "tool_input": {"session_id": "x"}},
                                    hooks=os.path.join(copy, "hooks"))
        self.assertEqual(code, 0)
        self.assertEqual(data["hookSpecificOutput"]["permissionDecision"], "deny")
        self.assertIn("clearguard", data["hookSpecificOutput"]["permissionDecisionReason"])


class Links(SampleProject):
    """.workflow/local or the log folder is a link to a folder outside the project: nothing is written there."""

    def setUp(self):
        SampleProject.setUp(self)
        self.outside = tempfile.mkdtemp(prefix="flowtest-sample-outside-")

    def tearDown(self):
        shutil.rmtree(self.outside, ignore_errors=True)
        SampleProject.tearDown(self)

    def link(self, rel):
        os.makedirs(os.path.dirname(self.path(rel)), exist_ok=True)
        if not make_dir_link(self.path(rel), self.outside):
            self.skipTest("cannot create a folder link or junction on this machine")

    def test_state_is_not_written_through_a_link(self):
        with open(os.path.join(self.outside, "hook-state.json"), "w", encoding="utf-8") as handle:
            handle.write("SAMPLE-USER-FILE keep me\n")
        self.link(".workflow/local")
        code, out, _data = self.context_hook(300000, sid="j1")
        self.assertEqual((code, out), (0, ""), "no safe place for the session state -> no line")
        self.assertEqual(sorted(os.listdir(self.outside)), ["hook-state.json"])
        with open(os.path.join(self.outside, "hook-state.json"), encoding="utf-8") as handle:
            self.assertEqual(handle.read(), "SAMPLE-USER-FILE keep me\n")

    def test_state_is_not_written_when_the_workflow_folder_is_a_link(self):
        shutil.move(self.path(".workflow/workflow.config.json"), os.path.join(self.outside, "workflow.config.json"))
        os.rmdir(self.path(".workflow"))
        if not make_dir_link(self.path(".workflow"), self.outside):
            self.skipTest("cannot create a folder link or junction on this machine")
        code, out, _data = self.context_hook(300000, sid="j3")
        self.assertEqual((code, out), (0, ""))
        self.assertEqual(sorted(os.listdir(self.outside)), ["workflow.config.json"])

    def test_turn_log_is_not_written_through_a_link(self):
        self.config_with(turnlog={"enabled": True})
        self.link(".workflow/log")
        self.hook("flow_turnlog.py", {"hook_event_name": "Stop", "session_id": "j2"})
        self.assertEqual(os.listdir(self.outside), [])


class TurnLog(SampleProject):
    def day_file(self, rel=".workflow/log"):
        return self.path("%s/turns/%s.jsonl" % (rel, datetime.date.today().isoformat()))

    def test_off_by_default(self):
        code, out, _data = self.hook("flow_turnlog.py", {"hook_event_name": "Stop", "session_id": "t0"})
        self.assertEqual((code, out), (0, ""))
        self.assertFalse(os.path.exists(self.path(".workflow/log")))

    def test_one_line_per_event_no_prompt(self):
        self.config_with(turnlog={"enabled": True})
        for event in ("UserPromptSubmit", "Stop", "SubagentStop", "PreToolUse"):
            code, out, _data = self.hook("flow_turnlog.py", {"hook_event_name": event, "session_id": "t1",
                                                             "prompt": "SAMPLE-SECRET-PROMPT 4242",
                                                             "transcript_path": "SAMPLE-PATH.jsonl"})
            self.assertEqual((code, out), (0, ""), event)
        with open(self.day_file(), encoding="utf-8") as handle:
            text = handle.read()
        rows = [json.loads(l) for l in text.splitlines()]
        self.assertEqual([r["event"] for r in rows], ["UserPromptSubmit", "Stop", "SubagentStop"])
        self.assertEqual(set(rows[0]), {"at", "event", "session_id"})
        self.assertNotIn("SAMPLE-SECRET-PROMPT", text)
        self.assertNotIn("SAMPLE-PATH", text)

    def test_custom_and_bad_log_paths(self):
        self.config_with(turnlog={"enabled": True}, paths=dict(self.config["paths"], process_log="logs/process"))
        self.hook("flow_turnlog.py", {"hook_event_name": "Stop", "session_id": "t2"})
        self.assertTrue(os.path.isfile(self.day_file("logs/process")))
        name = os.path.basename(self.root) + "-outside"
        outside = os.path.join(os.path.dirname(self.root), name)
        self.addCleanup(shutil.rmtree, outside, True)
        for bad in ("../" + name, outside.replace(os.sep, "/")):
            self.config_with(turnlog={"enabled": True}, paths=dict(self.config["paths"], process_log=bad))
            self.hook("flow_turnlog.py", {"hook_event_name": "Stop", "session_id": "t3"})
            self.assertFalse(os.path.exists(outside), bad)

    def test_bad_session_id_is_not_written(self):
        self.config_with(turnlog={"enabled": True})
        self.hook("flow_turnlog.py", {"hook_event_name": "Stop", "session_id": "x\n{\"event\": \"forged\"}"})
        with open(self.day_file(), encoding="utf-8") as handle:
            rows = [json.loads(l) for l in handle.read().splitlines()]
        self.assertEqual(rows, [dict(rows[0], session_id=None)])


class MissingCore(SampleProject):
    def test_missing_lib_is_silent(self):
        copy = tempfile.mkdtemp(prefix="flowtest-sample-nolib-")
        try:
            shutil.copytree(HOOKS, os.path.join(copy, "hooks"), ignore=shutil.ignore_patterns("__pycache__"))
            shutil.copytree(os.path.join(PLUGIN, "i18n"), os.path.join(copy, "i18n"))
            self.config_with(turnlog={"enabled": True})
            path = self.transcript(900000)
            for script in ("flow_context.py", "flow_turnlog.py"):
                payload = {"hook_event_name": "UserPromptSubmit", "session_id": "n1", "transcript_path": path}
                proc = subprocess.run([sys.executable] + HOOK_FLAGS + [os.path.join(copy, "hooks", script), "--root",
                                       self.root], input=json.dumps(payload).encode("utf-8"), capture_output=True,
                                      timeout=60)
                self.assertEqual((proc.returncode, proc.stdout, proc.stderr), (0, b"", b""), script)
        finally:
            shutil.rmtree(copy, ignore_errors=True)


class Wrapper(SampleProject):
    def test_through_run_hook_sh(self):
        bash = find_bash()
        if not bash:
            self.skipTest("bash not found (Windows: install Git for Windows or set AI_SKILLS_BASH): "
                          "the hooks run through hooks/run-hook.sh")
        wrapper = os.path.join(HOOKS, "run-hook.sh")
        if not os.path.isfile(wrapper):
            self.skipTest("hooks/run-hook.sh missing: this plugin folder has no copy of the shared wrapper")
        path = self.transcript(300000)
        env = dict(os.environ, CLAUDE_PROJECT_DIR=self.root)
        payload = {"hook_event_name": "UserPromptSubmit", "session_id": "w1", "transcript_path": path}
        proc = subprocess.run([bash, wrapper, "flow_context.py"], input=json.dumps(payload).encode("utf-8"),
                              capture_output=True, timeout=60, env=env)
        self.assertEqual(proc.returncode, 0)
        self.assertIn("300k", context(json.loads(proc.stdout.decode("utf-8"))))


class Tables(unittest.TestCase):
    folder = os.path.join(PLUGIN, "i18n")

    def tables(self):
        out = {}
        for code in ("vi", "en", "ja"):
            with open(os.path.join(self.folder, code + ".json"), encoding="utf-8") as handle:
                out[code] = json.load(handle)
        return out

    def test_vi_en_ja_complete_same_fields(self):
        tables = self.tables()
        keys = set(tables["vi"])
        for code, table in tables.items():
            self.assertEqual(set(table), keys, code)
            for key, text in table.items():
                self.assertEqual(set(re.findall(r"{(\w+)}", text)), set(re.findall(r"{(\w+)}", tables["vi"][key])),
                                 (code, key))
        self.assertFalse(any(VI.search(t) for t in tables["en"].values()), "en table has Vietnamese text")

    def test_no_clash_with_core_prefixes(self):
        for key in self.tables()["en"]:
            self.assertTrue(key.startswith("flow."), key)
            self.assertFalse(key.startswith(CORE_PREFIXES), key)

    def test_keys_used_in_code_exist(self):
        keys = set(self.tables()["en"])
        used = set()
        for rel in ("setup/install.py", "hooks/flow_context.py", "hooks/flow_clearguard.py"):
            with open(os.path.join(PLUGIN, *rel.split("/")), encoding="utf-8") as handle:
                used.update(re.findall(r'"(flow\.[a-z_]+\.[a-z_]+)"', handle.read()))
        used.update("flow.context.%s%s" % (lvl, team) for lvl in ("warn", "strong") for team in ("", "_team"))
        self.assertTrue(used)
        self.assertEqual(sorted(used - keys), [])

    def test_hooks_json(self):
        with open(os.path.join(HOOKS, "hooks.json"), encoding="utf-8") as handle:
            data = json.load(handle)
        # flow_context.py is no longer registered: the shared auto.py gives the context line
        self.assertEqual(set(data["hooks"]), {"SessionStart", "UserPromptSubmit", "PostToolUse", "PostToolUseFailure",
                                              "PreToolUse"})
        auto = {"type": "command", "timeout": 10,
                "command": 'bash "${CLAUDE_PLUGIN_ROOT}/hooks/run-hook.sh" auto.py hook --plugin flow'}
        entries = [e for g in data["hooks"]["UserPromptSubmit"] for e in g["hooks"]]
        self.assertEqual(entries, [auto])
        groups = data["hooks"]["PreToolUse"]
        self.assertEqual([g.get("matcher") for g in groups], ["mcp__.*clear_session"])
        self.assertEqual([e for g in groups for e in g["hooks"]],
                         [{"type": "command", "timeout": 10,
                           "command": 'bash "${CLAUDE_PLUGIN_ROOT}/hooks/run-hook.sh" flow_clearguard.py'}])
        self.assertNotIn("\n", data["description"])
        self.assertFalse(VI.search(data["description"]))


if __name__ == "__main__":
    unittest.main()
