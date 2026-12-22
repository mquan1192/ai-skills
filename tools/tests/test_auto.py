"""test_auto.py - shared/aiskills/auto.py: the quiet auto-reminder core.

Every hook run is a real child process (python -I -B auto.py hook ...) with a fake Claude home and a fake project
in a temporary folder, so the user's own files are never read. Cases: no switch file, a broken file, off in one
scope (off wins), sub-agent, two processes racing for one event, two items matching, over time, status --json,
and each silence rule (control run that speaks first, then the run that must stay silent). RedProof copies
auto.py, breaks one rule in the copy and shows the same scenario then speaks (red), so each test really guards it.
Run: python -I -B -m unittest discover -s tools/tests -p "test_auto.py"
"""
import itertools
import json
import os
import sqlite3
import subprocess
import sys
import time
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from helpers import ROOT, read, temp_dir, write  # noqa: E402

AUTO = os.path.join(ROOT, "shared", "aiskills", "auto.py")
COUNTER = itertools.count(1)
ALL = ("q-kb", "q-code", "q-write", "q-design", "q-review", "q-flow")
ROUTER = "q-core"


class Base(unittest.TestCase):
    auto = AUTO

    def setUp(self):
        base = temp_dir(self)
        self.home = os.path.join(base, "home")
        self.project = os.path.join(base, "project")
        os.makedirs(self.home)
        os.makedirs(self.project)
        self.sid = "sess-%d" % next(COUNTER)
        self.env = dict(os.environ, CLAUDE_CONFIG_DIR=self.home, PYTHONUTF8="1")
        self.env.pop("CLAUDE_PROJECT_DIR", None)
        self.env.pop("AI_SKILLS_AUTO_TIMEOUT", None)
        self.env.pop("AI_SKILLS_STATE_DIR", None)

    # -- helpers
    def payload(self, event, **fields):
        data = {"hook_event_name": event, "session_id": self.sid, "cwd": self.project,
                "tool_use_id": "t%d" % next(COUNTER)}
        data.update(fields)
        return data

    def command(self, plugin, register=False):
        return [sys.executable, "-I", "-B", self.auto, "hook", "--plugin", plugin, "--root", self.project] + \
            (["--register"] if register else [])

    def run_hook(self, plugin, event, **fields):
        return self.run_raw(plugin, self.payload(event, **fields))

    def run_raw(self, plugin, data, env=None, register=False):
        proc = subprocess.run(self.command(plugin, register), input=json.dumps(data).encode("utf-8"),
                              env=env or self.env, stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=20)
        self.assertEqual(proc.returncode, 0, proc.stderr.decode("utf-8", "replace"))
        return self.line_of(proc.stdout)

    @staticmethod
    def line_of(out):
        text = out.decode("utf-8").strip()
        if not text:
            return ""
        data = json.loads(text)
        return data["hookSpecificOutput"]["additionalContext"]

    def start(self, plugins=ALL, source="startup"):
        """SessionStart as in 3.0: every plugin registers itself (--register), then the q-core router decides;
        returns the lines printed (the plugins' first, the router's last)."""
        data = self.payload("SessionStart", source=source)      # one event: every plugin gets the same input
        return [self.run_raw(p, data, register=True) for p in plugins] + [self.run_raw(ROUTER, data)]

    def prompt(self, text, plugin=ROUTER):
        return self.run_hook(plugin, "UserPromptSubmit", prompt=text)

    def kb_project(self):
        write(os.path.join(self.project, "kb.config.json"), json.dumps({"kb_root": "kb"}))

    def stale_kb_index(self):
        """kb.config.json, one KB page and a .qkb/ index whose last run (01/01/2026) is older than the page."""
        self.kb_project()
        write(os.path.join(self.project, "kb", "page.md"), "# page\n")
        cache = os.path.join(self.project, ".qkb", "cache")
        os.makedirs(cache)
        con = sqlite3.connect(os.path.join(cache, "index.sqlite3"))
        try:
            con.execute("CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT)")
            con.execute("INSERT INTO meta VALUES ('last_indexed', '2026-01-01T00:00:00')")
            con.commit()
        finally:
            con.close()

    def switch(self, scope, data):
        path = os.path.join(self.home, "qkit.auto.json") if scope == "user" else \
            os.path.join(self.project, ".claude", "qkit.auto.json")
        write(path, data if isinstance(data, str) else json.dumps(data))

    def tool(self, name, plugin="q-write", event="PostToolUse", **tool_input):
        return self.run_hook(plugin, event, tool_name=name, tool_input=tool_input)

    def doc(self, name="out/a.md"):
        path = os.path.join(self.project, *name.split("/"))
        write(path, "x\n")
        return path

    def cli(self, *args):
        proc = subprocess.run([sys.executable, "-I", "-B", self.auto] + list(args) + ["--root", self.project],
                              env=self.env, stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=20)
        return proc.returncode, proc.stdout.decode("utf-8"), proc.stderr.decode("utf-8")


class Items(Base):
    def test_default_on_without_any_file(self):
        self.kb_project()
        self.start()
        line = self.prompt("Theo KB, quy tắc đặt tên là gì?")
        self.assertIn("/q-kb:search", line)
        self.assertNotIn("\n", line)

    def test_broken_file_counts_as_on_and_status_warns(self):
        self.kb_project()
        self.switch("user", "{not json")
        self.start()
        self.assertIn("/q-kb:search", self.prompt("Theo KB, quy tắc đặt tên là gì?"))
        code, out, _ = self.cli("status", "--json")
        self.assertEqual(code, 0)
        info = json.loads(out)
        self.assertTrue(info["warnings"])
        self.assertTrue(all(row["on"] for row in info["items"]))

    def test_off_in_one_scope_wins(self):
        self.kb_project()
        self.switch("user", {"items": {"kb-first": True}})
        self.switch("project", {"items": {"kb-first": False}})
        self.start()
        self.assertEqual(self.prompt("Theo KB, quy tắc đặt tên là gì?"), "")
        info = json.loads(self.cli("status", "--json")[1])
        row = [r for r in info["items"] if r["key"] == "kb-first"][0]
        self.assertFalse(row["on"])
        self.assertEqual(row["decided_by"], "project")

    def test_two_items_match_smaller_number_wins(self):
        self.start()
        line = self.prompt("Dịch báo cáo này và vẽ biểu đồ cột", plugin="q-write")
        self.assertIn("/q-write:translate", line)
        self.assertNotIn("/design:", line)

    def test_report_in_bug_prompt_stays_silent(self):
        # skill-choice eval: a bare "report" / "báo cáo" in a bug hunt sent the model to /q-write:edit, not /q-code:debug
        self.start()
        for text in ("The month-end order report shows a total that does not match the database. Please investigate.",
                     "Báo cáo đơn hàng cuối tháng cộng ra tổng tiền sai so với database, hãy điều tra nguyên nhân."):
            self.assertEqual(self.prompt(text, plugin="q-write"), "", text)
        self.assertIn("/q-write:edit", self.prompt("Write a report on the Q3 release", plugin="q-write"))

    def test_state_dir_variable(self):
        state = os.path.join(temp_dir(self), "state")
        self.env["AI_SKILLS_STATE_DIR"] = state
        self.start()
        self.prompt("Vẽ biểu đồ cột từ file csv", plugin="q-design")
        self.assertTrue(os.listdir(state))
        self.assertFalse(os.path.isdir(os.path.join(self.home, "qkit", "state")))

    def test_figure_alone(self):
        self.start()
        line = self.prompt("Vẽ biểu đồ cột từ file csv", plugin="q-design")
        self.assertIn("/q-design:chart", line)

    def test_review_outbound(self):
        self.start()
        self.assertIn("/q-review:design", self.prompt("Soát xong rồi, gửi khách hôm nay", plugin="q-review"))

    def test_debug_on_failed_test_command(self):
        self.start()
        self.assertEqual(self.tool("Bash", "q-code", command="pytest -q"), "")           # success: silent
        line = self.run_hook("q-code", "PostToolUseFailure", tool_name="Bash",
                             tool_input={"command": "python -m pytest -q"}, error="Exit code 1\nFAILED")
        self.assertIn("/q-code:debug", line)

    def test_context_level(self):
        self.start()
        transcript = os.path.join(self.project, "t.jsonl")
        entry = {"type": "assistant", "message": {"usage": {"input_tokens": 250000}}}
        write(transcript, json.dumps(entry) + "\n")
        line = self.run_hook("q-flow", "UserPromptSubmit", prompt="tiếp tục nhé", transcript_path=transcript)
        self.assertIn("/compact", line)
        # once per session and level
        again = self.run_hook("q-flow", "UserPromptSubmit", prompt="tiếp tục nữa", transcript_path=transcript)
        self.assertEqual(again, "")

    def test_kb_fresh_after_unzip(self):
        self.kb_project()
        self.start()
        line = self.tool("Bash", "q-kb", command="unzip src.zip -d projects/x")
        self.assertIn("/q-kb:update", line)

    def test_kb_fresh_not_at_start_when_kb_present(self):
        # with a stale index the kb plugin's kb_session.py gives the KB line; auto.py adds none
        self.stale_kb_index()
        self.assertEqual([x for x in self.start() if x], [])
        session = os.path.join(ROOT, "plugins", "q-kb", "hooks", "kb_session.py")
        proc = subprocess.run([sys.executable, "-I", "-B", session, "--root", self.project],
                              input=json.dumps(self.payload("SessionStart", source="startup")).encode("utf-8"),
                              env=self.env, stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=20)
        self.assertEqual(proc.returncode, 0, proc.stderr.decode("utf-8", "replace"))
        self.assertIn("KB", self.line_of(proc.stdout))                 # one KB line in all at session start
        self.assertIn("/q-kb:update", self.tool("Bash", "q-kb", command="unzip src.zip -d projects/x"))   # kept

    def test_session_line(self):
        self.switch("user", {"items": {"debug": False}})
        lines = [x for x in self.start() if x]
        self.assertEqual(len(lines), 1)                       # one line for the 6 plugins
        self.assertLessEqual(len(lines[0]), 200)
        self.assertIn("8 / 9", lines[0])
        self.assertIn("debug", lines[0])
        self.assertEqual([x for x in self.start(source="resume")], [""] * 7)
        self.switch("user", {"session_line": False})
        self.sid += "b"
        self.assertEqual([x for x in self.start() if x], [])

    def test_session_line_silent_when_all_on(self):
        # with every item on (the default) SessionStart prints nothing
        self.assertEqual([x for x in self.start() if x], [])
        self.assertEqual([x for x in self.start(source="clear") if x], [])

    def test_chat_command_line(self):
        self.start()
        line = self.prompt("cho tôi xem trạng thái tự động")
        self.assertIn("auto.py", line)
        self.assertIn("status --json", line)
        self.switch("user", {"enabled": False})
        self.assertIn("auto.py", self.prompt("bật tự động lại đi"))        # explicit request still answered


class Silence(Base):
    """Control run speaks, the run under test stays silent."""

    def control(self):
        self.kb_project()
        self.start()
        self.assertIn("/q-kb:search", self.prompt("Theo KB, quy tắc đặt tên là gì?"))
        self.sid += "-x"
        self.start()

    ASK = "Theo KB, quy tắc đặt tên là gì?"

    def test_rule1_enabled_false(self):
        self.control()
        self.switch("project", {"enabled": False})
        self.assertEqual(self.prompt(self.ASK), "")

    def test_rule1_item_off(self):
        self.control()
        self.switch("user", {"items": {"kb-first": False}})
        self.assertEqual(self.prompt(self.ASK), "")

    def test_rule2_subagent(self):
        self.control()
        self.assertEqual(self.run_hook("q-kb", "UserPromptSubmit", prompt=self.ASK, agent_type="Explore"), "")
        self.assertIn("/q-kb:search", self.prompt(self.ASK))             # the main session still hears it

    def test_rule3_needs(self):
        self.control()
        os.unlink(os.path.join(self.project, "kb.config.json"))
        self.assertEqual(self.prompt(self.ASK), "")                    # no kb.config.json
        self.kb_project()
        self.sid += "-y"
        self.start(plugins=("q-flow",))
        self.assertEqual(self.prompt(self.ASK, plugin="q-flow"), "")     # kb plugin not present

    def test_rule4_no_match(self):
        self.control()
        self.assertEqual(self.prompt("hôm nay trời đẹp quá phải không nhỉ"), "")

    def test_rule5_once_per_turn_no_repeat(self):                      # K-7 (4.0.0): no re-reminder next turn
        self.start()
        self.prompt("làm tiếp nhé")                                    # turn 1
        first = self.tool("Write", file_path=self.doc("out/a.md"))
        self.assertIn("/q-write:edit", first)
        self.assertEqual(self.tool("Write", file_path=self.doc("out/b.md")), "")        # same turn: silent
        self.assertEqual(self.prompt("làm tiếp nhé, lượt hai", plugin="q-write"), "")  # 3.1.0 said it again here
        self.assertEqual(self.prompt("làm tiếp nhé, lượt ba", plugin="q-write"), "")

    def test_rule5_skill_call_clears_repeat(self):
        self.start()
        self.prompt("làm tiếp nhé")
        self.assertIn("/q-write:edit", self.tool("Write", file_path=self.doc("out/a.md")))
        self.tool("Skill", skill="q-write:edit")
        self.assertEqual(self.prompt("làm tiếp nhé, lượt hai", plugin="q-write"), "")

    def test_code_check_once_per_edit_no_repeat(self):                 # K-7 (4.0.0): no re-reminder next turn
        self.start()
        self.prompt("làm tiếp nhé")
        self.assertIn("/q-code:change", self.tool("Edit", "q-code", file_path=self.doc("src/a.py"),
                                                old_string="x", new_string="y"))
        self.assertEqual(self.prompt("tiếp, lượt hai", plugin="q-code"), "")              # 3.1.0 said it again here
        self.assertEqual(self.prompt("tiếp, lượt ba", plugin="q-code"), "")
        self.assertIn("/q-code:change", self.tool("Edit", "q-code", file_path=self.doc("src/b.py")))
        self.tool("Bash", "q-code", command="python -m unittest")                         # tests ran and passed
        self.assertEqual(self.prompt("tiếp, lượt bốn", plugin="q-code"), "")

    def test_rule6_error_stays_silent(self):
        self.control()
        bad = os.path.join(os.path.dirname(self.home), "home2")
        write(os.path.join(bad, "qkit"), "a file where the state folder should be")
        env = dict(self.env, CLAUDE_CONFIG_DIR=bad)
        self.assertEqual(self.run_raw("q-kb", self.payload("UserPromptSubmit", prompt=self.ASK), env), "")

    def test_rule6_too_slow(self):
        self.control()
        env = dict(self.env, AI_SKILLS_AUTO_TIMEOUT="0.4")
        proc = subprocess.Popen(self.command("q-kb"), env=env, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                stderr=subprocess.PIPE)
        try:
            started = time.time()
            proc.wait(timeout=10)                                      # stdin stays open: the hook would hang
            self.assertLess(time.time() - started, 5)
            self.assertEqual(proc.returncode, 0)
            self.assertEqual(proc.stdout.read(), b"")
        finally:
            proc.stdin.close()
            proc.stdout.close()
            proc.stderr.close()


class Race(Base):
    def test_two_processes_one_line(self):
        self.kb_project()
        self.start()
        data = json.dumps(self.payload("UserPromptSubmit", prompt="Theo KB, quy tắc đặt tên là gì?")).encode()
        procs = [subprocess.Popen(self.command(p), env=self.env, stdin=subprocess.PIPE, stdout=subprocess.PIPE)
                 for p in ("q-kb", "q-flow", "q-code")]
        outs = []
        for proc in procs:
            out, _ = proc.communicate(data, timeout=20)
            outs.append(self.line_of(out))
        self.assertEqual(len([o for o in outs if o]), 1, outs)

    def test_claim_is_exclusive(self):
        sys.path.insert(0, os.path.dirname(AUTO))
        sys.path.insert(0, os.path.dirname(os.path.dirname(AUTO)))
        from aiskills import auto
        folder = os.path.join(self.home, "claims")
        self.assertTrue(auto.claim(folder, "s", "abc"))
        self.assertFalse(auto.claim(folder, "s", "abc"))
        self.assertTrue(auto.claim(folder, "s", "other"))


class Commands(Base):
    def test_status_json_shape_and_last_run(self):
        self.kb_project()
        self.start()
        self.prompt("Theo KB, quy tắc đặt tên là gì?")
        code, out, _ = self.cli("status", "--json")
        self.assertEqual(code, 0)
        info = json.loads(out)
        self.assertEqual([r["key"] for r in info["items"]],
                         ["kb-first", "debug", "writing-prompt", "figure", "review", "writing-file",
                          "code-check", "kb-fresh", "context"])
        row = info["items"][0]
        self.assertEqual(set(row), {"key", "n", "on", "decided_by", "last_run"})
        self.assertTrue(row["last_run"])
        self.assertIsNone(info["items"][1]["last_run"])

    def test_off_on_scopes(self):
        code, out, _ = self.cli("off", "figure")
        self.assertEqual(code, 0)
        saved = json.loads(read(os.path.join(self.home, "qkit.auto.json")))
        self.assertFalse(saved["items"]["figure"])
        code, out, _ = self.cli("off", "debug", "--scope", "project", "--json")
        self.assertIn(json.loads(out)["items"][1]["decided_by"], ("project",))
        # off wins: turning on in the user scope does not beat the project scope
        code, out, _ = self.cli("on", "debug", "--scope", "user", "--json")
        self.assertFalse(json.loads(out)["items"][1]["on"])
        code, out, _ = self.cli("off", "all")
        self.assertFalse(json.loads(self.cli("status", "--json")[1])["enabled"])
        code, out, _ = self.cli("on", "all")
        self.assertTrue(json.loads(self.cli("status", "--json")[1])["enabled"])

    def test_refuses_bad_key_and_broken_file(self):
        self.assertEqual(self.cli("off", "nonsense")[0], 2)
        self.switch("user", "{broken")
        self.assertEqual(self.cli("off", "figure")[0], 2)
        self.assertEqual(read(os.path.join(self.home, "qkit.auto.json")), "{broken")


class Registration(Base):
    """3.0 layout: q-core registers auto.py once per event (the router); the 6 plugins register only
    auto.py --register at SessionStart."""

    EVENTS = ("SessionStart", "UserPromptSubmit", "PostToolUse", "PostToolUseFailure")
    PREFIX = 'bash "${CLAUDE_PLUGIN_ROOT}/hooks/run-hook.sh" auto.py hook --plugin '

    def hooks(self, plugin):
        return json.loads(read(os.path.join(ROOT, "plugins", plugin, "hooks", "hooks.json")))["hooks"]

    def commands(self, plugin, event):
        return [h["command"] for g in self.hooks(plugin).get(event, []) for h in g["hooks"]
                if h["command"].startswith(self.PREFIX)]

    def files_present(self, plugin):
        for rel in (("hooks", "run-hook.sh"), ("hooks", "auto.py"), ("lib", "aiskills", "auto.py")):
            self.assertTrue(os.path.isfile(os.path.join(ROOT, "plugins", plugin, *rel)), (plugin, rel))

    def effective(self):
        rows = json.loads(self.cli("status", "--json")[1])["items"]
        return dict((r["key"], (r["on"], r["decided_by"])) for r in rows)

    def test_old_switch_file_is_read_until_the_new_one_exists(self):
        # 3.1.0: ai-skills.auto.json -> qkit.auto.json; both scopes; on / off write only the new file
        old = os.path.join(self.home, "ai-skills.auto.json")
        text = json.dumps({"items": {"figure": False}})
        write(old, text)
        self.assertFalse(self.effective()["figure"][0])
        write(os.path.join(self.project, ".claude", "ai-skills.auto.json"), json.dumps({"items": {"debug": False}}))
        self.assertEqual(self.effective()["debug"], (False, "project"))
        self.cli("off", "review")
        saved = json.loads(read(os.path.join(self.home, "qkit.auto.json")))
        self.assertEqual((saved["items"]["figure"], saved["items"]["review"]), (False, False))   # old choice kept
        self.assertEqual(read(old), text)                                                       # old file untouched
        write(os.path.join(self.home, "qkit.auto.json"), "{}")
        self.assertTrue(self.effective()["figure"][0])                             # the new file wins

    def test_router_registers_four_events_with_one_command(self):
        for event in self.EVENTS:
            self.assertEqual(self.commands(ROUTER, event), [self.PREFIX + ROUTER], event)
        self.assertEqual([g.get("matcher") for g in self.hooks(ROUTER)["PostToolUseFailure"]], ["Bash|PowerShell"])
        self.assertEqual([g.get("matcher") for g in self.hooks(ROUTER)["PostToolUse"]],       # 4.0.0
                         ["Skill|Read|Bash|PowerShell|Write|Edit|MultiEdit|NotebookEdit"])
        self.files_present(ROUTER)

    def test_plugins_run_no_auto_py_in_4_0(self):
        """4.0.0 (R1): the six plugins no longer record themselves; the router reads the plugins that are on."""
        for plugin in ALL:
            for event in self.EVENTS:
                self.assertEqual(self.commands(plugin, event), [], (plugin, event))
            self.assertNotIn("auto.py", read(os.path.join(ROOT, "plugins", plugin, "hooks", "hooks.json")), plugin)

    def test_old_reminder_hooks_are_not_registered(self):
        for plugin in ALL + (ROUTER,):
            text = read(os.path.join(ROOT, "plugins", plugin, "hooks", "hooks.json"))
            for old in ("flow_context.py", "kb_route.py", "style_remind.py"):
                self.assertNotIn(old, text, plugin)

    def test_one_line_through_registered_commands(self):
        """The router command as Claude Code runs it (hooks/auto.py of q-core): it reads the plugins that are on from
        the project settings, so no plugin has to record itself; a 3.x plugin command with --register stays silent."""
        self.kb_project()
        write(os.path.join(self.project, ".claude", "settings.json"),
              json.dumps({"enabledPlugins": dict(("%s@qkit" % p, True) for p in ALL + (ROUTER,))}))

        def run(plugin, event, data, extra=()):
            args = self.commands(plugin, event)[0].split(" auto.py ", 1)[1].split()
            lib = os.path.join(ROOT, "plugins", plugin, "hooks", "auto.py")
            proc = subprocess.run([sys.executable, "-I", "-B", lib] + args + list(extra) + ["--root", self.project],
                                  env=self.env, input=json.dumps(data).encode(), stdout=subprocess.PIPE, timeout=20)
            return self.line_of(proc.stdout)
        start = self.payload("SessionStart", source="startup")
        self.assertEqual(run(ROUTER, "SessionStart", start), "")
        state = os.path.join(self.home, "qkit", "state")
        files = [f for f in os.listdir(state) if f.endswith(".json")]
        self.assertEqual(len(files), 1, files)
        entry = json.loads(read(os.path.join(state, files[0])))["sessions"][self.sid]
        self.assertEqual(set(entry["from_settings"]), set(ALL) | {ROUTER})
        self.assertEqual(set(entry["plugins"]), {ROUTER})
        ask = self.payload("UserPromptSubmit", prompt="Theo KB, quy tắc đặt tên là gì?")
        self.assertIn("/q-kb:search", run(ROUTER, "UserPromptSubmit", ask))
        data = json.dumps(ask).encode()
        lib = os.path.join(ROOT, "plugins", "q-core", "hooks", "auto.py")
        proc = subprocess.run([sys.executable, "-I", "-B", lib, "hook", "--plugin", "q-kb", "--register", "--root",
                               self.project], env=self.env, input=data, stdout=subprocess.PIPE, timeout=20)
        self.assertEqual(proc.stdout, b"")


class Router(Base):
    """auto.py --register, the router decision, the writing groups of 3.0 and selftest."""

    def test_register_is_silent_and_records(self):
        self.switch("user", {"items": {"debug": False}})        # the router would print a session line
        data = self.payload("SessionStart", source="startup")
        self.assertEqual(self.run_raw("q-kb", data, register=True), "")
        self.assertIn("8 / 9", self.run_raw(ROUTER, data))
        info = json.loads(self.cli("status", "--json")[1])
        self.assertTrue(info["enabled"])

    def test_register_ignores_other_events(self):
        self.kb_project()
        self.start()
        self.assertEqual(self.run_raw("q-kb", self.payload("UserPromptSubmit", prompt=Silence.ASK), register=True), "")
        self.assertIn("/q-kb:search", self.prompt(Silence.ASK))        # the turn was not used up by --register

    def test_router_needs_the_registered_plugin(self):
        self.kb_project()
        self.start(plugins=("q-flow", "q-code"))
        self.assertEqual(self.prompt(Silence.ASK), "")                 # kb did not register: no kb line
        self.sid += "-k"
        self.start(plugins=("q-kb",))
        self.assertIn("/q-kb:search", self.prompt(Silence.ASK))

    def test_router_twice_one_line(self):
        # q-core enabled in two scopes (user and project): two router processes, one line
        self.kb_project()
        self.start()
        data = json.dumps(self.payload("UserPromptSubmit", prompt=Silence.ASK)).encode()
        procs = [subprocess.Popen(self.command(ROUTER), env=self.env, stdin=subprocess.PIPE, stdout=subprocess.PIPE)
                 for _ in range(2)]
        lines = [self.line_of(p.communicate(data, timeout=20)[0]) for p in procs]
        self.assertEqual(len([x for x in lines if x]), 1, lines)

    def test_writing_groups(self):
        self.start()
        cases = [("Dịch mail này sang tiếng Nhật giúp tôi", "/q-write:translate"),
                 ("Viết email trả lời khách về lịch giao hàng", "/q-write:mail"),
                 ("取引先へのメール返信を作成してください", "/q-write:mail"),
                 ("Cập nhật glossary cho dự án từ tài liệu mới", "/q-write:glossary"),
                 ("用語集を更新してください", "/q-write:glossary"),
                 ("Tóm tắt biên bản họp hôm qua", "/q-write:digest"),
                 ("Write a report on the Q3 release", "/q-write:edit")]
        for text, skill in cases:
            self.sid += "-w"
            self.start()
            line = self.prompt(text)
            self.assertIn(skill, line, text)

    def test_glossary_is_not_kb_first_any_more(self):
        self.kb_project()
        self.start()
        line = self.prompt("Cập nhật glossary cho dự án từ tài liệu mới")
        self.assertIn("/q-write:glossary", line)
        self.assertNotIn("/q-kb:search", line)

    def test_selftest(self):
        proc = subprocess.run([sys.executable, "-I", "-B", self.auto, "selftest", "--json"], env=self.env,
                              stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=20)
        self.assertEqual(proc.returncode, 0, proc.stderr)
        info = json.loads(proc.stdout.decode())
        self.assertTrue(info["ok"], info)
        self.assertEqual(info["detail"], "register ok, line ok, once ok, turn ok")
        self.assertFalse(os.path.isdir(os.path.join(self.home, "qkit")))     # temporary state only


class RedProof(Base):
    """Break one rule in a copy of auto.py: the scenario that must stay silent then speaks."""

    def broken(self, old, new):
        source = read(AUTO)
        self.assertIn(old, source)
        dest = os.path.join(temp_dir(self), "aiskills")
        os.makedirs(dest)
        for name in os.listdir(os.path.dirname(AUTO)):
            full = os.path.join(os.path.dirname(AUTO), name)
            if name in ("auto.py",) or not os.path.isfile(full) or name.endswith(".pyc"):
                continue
            write(os.path.join(dest, name), read(full))
        write(os.path.join(dest, "auto.py"), source.replace(old, new, 1))
        self.auto = os.path.join(dest, "auto.py")

    def test_red_bare_report_keyword(self):
        self.broken("or agent_session(data)", "or agent_session(data)")        # plain copy, then widen the rules
        rules = os.path.join(os.path.dirname(self.auto), "auto.rules.json")
        write(rules, read(rules).replace('"write a report", ', '"report", ', 1))
        self.start()
        line = self.prompt("The month-end order report shows a total that does not match the database. Please "
                           "investigate.", plugin="q-write")
        self.assertIn("/q-write:edit", line)

    def test_red_session_line_all_on(self):
        self.broken('("startup", "clear", "compact") and offs:', '("startup", "clear", "compact"):')
        self.assertEqual(len([x for x in self.start() if x]), 1)

    def test_red_subagent(self):
        self.broken("or agent_session(data)", "")
        self.kb_project()
        self.start()
        self.assertIn("/q-kb:search", self.run_hook("q-kb", "UserPromptSubmit", prompt="Theo KB, quy tắc?",
                                                  agent_type="Explore"))

    def test_red_enabled_false(self):
        self.switch("user", {"enabled": False})
        self.broken('        if not eff["enabled"]:\n            return "", None\n        if not store.update',
                    '        if not store.update')
        self.kb_project()
        self.start()
        self.assertIn("/q-kb:search", self.prompt("Theo KB, quy tắc đặt tên là gì?"))

    def test_red_once_per_turn(self):
        self.broken("fired.get(key) != turn", "True")
        self.start()
        self.prompt("làm tiếp nhé")
        self.tool("Write", file_path=self.doc("out/a.md"))
        self.assertIn("/q-write:edit", self.tool("Write", file_path=self.doc("out/b.md")))

    def test_red_lock(self):
        self.broken("                if time.time() - os.path.getmtime(path) <= ttl:\n                    return False",
                    "                return True")
        self.kb_project()
        self.start()
        data = json.dumps(self.payload("UserPromptSubmit", prompt="Theo KB, quy tắc đặt tên là gì?")).encode()
        outs = [self.line_of(subprocess.run(self.command(p), input=data, env=self.env,
                                            stdout=subprocess.PIPE, timeout=20).stdout) for p in ("q-kb", "q-flow")]
        self.assertEqual(len([o for o in outs if o]), 2)

    def test_red_kb_fresh_at_start(self):
        # without the "kb present" condition auto.py repeats the KB line of kb_session.py at session start
        self.broken('    if "q-kb" in present:', '    if False:')
        self.stale_kb_index()
        lines = [x for x in self.start() if x]
        self.assertEqual(len(lines), 1, lines)
        self.assertIn("/q-kb:index", lines[0])

    def test_red_item_off(self):
        # silence rule 1, item off (Silence.test_rule1_item_off)
        self.switch("user", {"items": {"kb-first": False}})
        self.broken("    if not on:\n        return False", "    if False:\n        return False")
        self.kb_project()
        self.start()
        self.assertIn("/q-kb:search", self.prompt(Silence.ASK))

    def test_red_no_match(self):
        # silence rule 4 (Silence.test_rule4_no_match)
        self.broken('    if has_word(text, rules()["keywords"]["kb-first"] + kb_words(project, cfg)):', "    if True:")
        self.kb_project()
        self.start()
        self.assertIn("/q-kb:search", self.prompt("hôm nay trời đẹp quá phải không nhỉ"))

    GUARD = ("        try:                                       # a hook never breaks the turn\n"
             "            main()\n"
             "        except BaseException:  # noqa: B036\n"
             "            pass\n")

    def test_red_error(self):
        # silence rule 6, an error inside the hook (broken auto.rules.json): exit 0 and no output; without the guard it
        # shows a traceback and fails the hook
        def run(broken_guard):
            self.broken(self.GUARD, "        main()\n" if broken_guard else self.GUARD)
            write(os.path.join(os.path.dirname(self.auto), "auto.rules.json"), "{broken")
            data = json.dumps(self.payload("UserPromptSubmit", prompt=Silence.ASK)).encode("utf-8")
            return subprocess.run(self.command("q-kb"), input=data, env=self.env, stdout=subprocess.PIPE,
                                  stderr=subprocess.PIPE, timeout=20)
        self.kb_project()
        self.start()
        quiet = run(False)
        self.assertEqual((quiet.returncode, quiet.stdout, quiet.stderr), (0, b"", b""))
        loud = run(True)
        self.assertNotEqual(loud.returncode, 0)
        self.assertIn(b"Traceback", loud.stderr)

    def test_red_too_slow(self):
        # silence rule 6, too slow: the input comes after AI_SKILLS_AUTO_TIMEOUT -> exit 0 without a word; without the
        # watchdog the hook speaks late
        env = dict(self.env, AI_SKILLS_AUTO_TIMEOUT="0.5")

        def late():
            proc = subprocess.Popen(self.command("q-kb"), env=env, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                    stderr=subprocess.PIPE)
            time.sleep(1.5)
            data = json.dumps(self.payload("UserPromptSubmit", prompt=Silence.ASK)).encode("utf-8")
            out, _ = proc.communicate(data, timeout=20)
            return proc.returncode, self.line_of(out)
        self.kb_project()
        self.start()
        self.assertEqual(late(), (0, ""))
        self.broken("threading.Timer(timeout, lambda: os._exit(0))", "threading.Timer(timeout, lambda: None)")
        code, line = late()
        self.assertEqual(code, 0)
        self.assertIn("/q-kb:search", line)

    def test_red_register_decides(self):
        # without the early return, --register also decides: every plugin prints the session line
        self.broken('        if register_only:\n            return event, ""\n', "")
        self.switch("user", {"items": {"debug": False}})
        data = self.payload("SessionStart", source="startup")
        self.assertIn("8 / 9", self.run_raw("q-kb", data, register=True))

    def test_red_router_claim(self):
        # without the lock two router processes (q-core in two scopes) both speak
        self.broken("    if not claim(store.folder, sid, event_key(data)):\n        return event, \"\"",
                    "    if False:\n        return event, \"\"")
        self.kb_project()
        self.start()
        data = json.dumps(self.payload("UserPromptSubmit", prompt=Silence.ASK)).encode()
        lines = [self.line_of(subprocess.run(self.command(ROUTER), input=data, env=self.env, stdout=subprocess.PIPE,
                                             timeout=20).stdout) for _ in range(2)]
        self.assertEqual(len([x for x in lines if x]), 2, lines)

    def test_red_selftest_sees_a_broken_lock(self):
        self.broken("    if not claim(store.folder, sid, event_key(data)):\n        return event, \"\"",
                    "    if False:\n        return event, \"\"")
        proc = subprocess.run([sys.executable, "-I", "-B", self.auto, "selftest"], env=self.env,
                              stdout=subprocess.PIPE, timeout=20)
        self.assertEqual(proc.returncode, 1)
        self.assertIn(b"once FAIL", proc.stdout)

    def test_red_translate_group(self):
        # without the translate group first, a mail to translate is sent to /q-write:mail
        self.broken('    ("translate", "/q-write:translate"),\n', "")
        self.start()
        self.assertIn("/q-write:mail", self.prompt("Dịch mail này sang tiếng Nhật, viết email trả lời luôn"))

    def test_red_need(self):
        self.broken("if need[2] and need[2] not in present:\n        return False", "pass")
        self.kb_project()
        self.start(plugins=("q-flow",))
        self.assertIn("/q-kb:search", self.prompt("Theo KB, quy tắc đặt tên là gì?", plugin="q-flow"))


if __name__ == "__main__":
    unittest.main()
