"""test_hook_counts.py - 4.0.0 hooks: how many hook processes each event starts, and what the
q-core router does with each tool name.

Static part: the hooks.json of the 7 plugins with hooks, all enabled the plugin way, as Claude Code would run them
(a matcher is a regular expression over the tool name; no matcher = every tool). The counts are DESIGN Table 6.
Router part: the matcher of PostToolUse / PostToolUseFailure must cover every tool name the router code looks at,
and a tool the matcher leaves out must give no line and change no state (so skipping the process loses nothing).
Run: python -I -B -m unittest discover -s tools/tests -p "test_hook_counts.py"
"""
import glob
import json
import os
import re
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from helpers import ROOT, read, temp_dir, write  # noqa: E402

SHARED = os.path.join(ROOT, "shared")
if SHARED not in sys.path:
    sys.path.insert(0, SHARED)
from aiskills import auto  # noqa: E402

ROUTER = "q-core"
PLUGINS = ("q-code", "q-core", "q-design", "q-flow", "q-kb", "q-review", "q-write")
EVENTS_WITH_TOOL = ("PreToolUse", "PostToolUse", "PostToolUseFailure")
ROUTED = ("Skill", "Read", "Bash", "PowerShell", "Write", "Edit", "MultiEdit", "NotebookEdit")
NOT_ROUTED = ("Grep", "Glob", "WebFetch", "WebSearch", "Agent", "TodoWrite", "mcp__desktop__list_sessions")


def load_hooks():
    """{plugin: hooks dict} of every plugin that has hooks/hooks.json."""
    out = {}
    for path in sorted(glob.glob(os.path.join(ROOT, "plugins", "*", "hooks", "hooks.json"))):
        out[os.path.basename(os.path.dirname(os.path.dirname(path)))] = json.loads(read(path))["hooks"]
    return out


def processes(hooks, event, tool=None, source=None):
    """Commands started for one event (all plugins). tool: tool name for the three tool events; source: SessionStart
    source (startup, resume, clear, compact). A matcher matches the whole name or the source."""
    found = []
    for plugin, events in hooks.items():
        for group in events.get(event, []):
            matcher = group.get("matcher")
            subject = tool if event in EVENTS_WITH_TOOL else source
            if matcher not in (None, "", "*") and subject is not None and not re.fullmatch(matcher, subject):
                continue
            for hook in group["hooks"]:
                found.append((plugin, hook["command"]))
    return found


class Table6(unittest.TestCase):
    """DESIGN Table 6, column 4.0.0: processes per event with every package on."""

    @classmethod
    def setUpClass(cls):
        cls.hooks = load_hooks()

    def count(self, event, **kw):
        return len(processes(self.hooks, event, **kw))

    def test_all_seven_plugins_are_read(self):
        self.assertEqual(tuple(sorted(self.hooks)), PLUGINS)

    def test_session_start_two_processes_one_on_resume(self):           # R1: no --register lines
        for source in ("startup", "clear", "compact"):
            self.assertEqual(sorted(p for p, _c in processes(self.hooks, "SessionStart", source=source)),
                             ["q-core", "q-kb"], source)
        self.assertEqual([p for p, _c in processes(self.hooks, "SessionStart", source="resume")], ["q-core"])
        for _plugin, command in processes(self.hooks, "SessionStart", source="startup"):
            self.assertNotIn("--register", command)

    def test_user_prompt_submit_one_process(self):                       # R3 side of the plugin way: only the router
        self.assertEqual(self.count("UserPromptSubmit"), 1)
        self.assertEqual([p for p, _c in processes(self.hooks, "UserPromptSubmit")], [ROUTER])

    def test_post_tool_use_one_process_only_for_routed_tools(self):     # R2
        for tool in ROUTED:
            self.assertEqual(self.count("PostToolUse", tool=tool), 1, tool)
        for tool in NOT_ROUTED:
            self.assertEqual(self.count("PostToolUse", tool=tool), 0, tool)

    def test_post_tool_use_failure_shell_tools_only(self):
        for tool in ("Bash", "PowerShell"):
            self.assertEqual(self.count("PostToolUseFailure", tool=tool), 1, tool)
        for tool in ("Read", "Write", "Skill", "BashOutput") + NOT_ROUTED:
            self.assertEqual(self.count("PostToolUseFailure", tool=tool), 0, tool)

    def test_pre_tool_use_only_the_clear_tool(self):
        self.assertEqual(self.count("PreToolUse", tool="mcp__desktop_session__clear_session"), 1)
        for tool in ROUTED + NOT_ROUTED:
            self.assertEqual(self.count("PreToolUse", tool=tool), 0, tool)

    def test_stop_events_have_no_hook_in_the_plugin_way(self):
        for event in ("Stop", "SubagentStop"):
            self.assertEqual(self.count(event), 0, event)

    def test_every_hook_is_one_bash_run_hook_command_with_timeout(self):
        for plugin, events in self.hooks.items():
            for event, groups in events.items():
                for group in groups:
                    for hook in group["hooks"]:
                        self.assertEqual(hook["type"], "command", (plugin, event))
                        self.assertTrue(hook["command"].startswith('bash "${CLAUDE_PLUGIN_ROOT}/hooks/run-hook.sh" '),
                                        (plugin, event, hook["command"]))
                        self.assertEqual(hook["timeout"], 10, (plugin, event))

    def test_no_event_name_outside_the_known_list(self):
        known = {"SessionStart", "UserPromptSubmit", "PreToolUse", "PostToolUse", "PostToolUseFailure", "Stop",
                 "SubagentStop"}
        for plugin, events in self.hooks.items():
            self.assertLessEqual(set(events), known, plugin)


class MatcherCoversRouter(unittest.TestCase):
    """The tool names the router code compares must all be in the PostToolUse matcher (else a hook would be lost)."""

    @classmethod
    def setUpClass(cls):
        cls.hooks = load_hooks()
        cls.matcher = [g.get("matcher") for g in cls.hooks[ROUTER]["PostToolUse"]][0]

    @staticmethod
    def names_in(path):
        text = read(path)
        names = set(re.findall(r'\btool\s*(?:==|!=)\s*"([A-Za-z_]+)"', text))
        for found in re.findall(r"\bEDIT_TOOLS\s*=\s*\(([^)]*)\)|\bSHELL_TOOLS\s*=\s*\(([^)]*)\)", text):
            names.update(re.findall(r'"([A-Za-z_]+)"', "".join(found)))
        return names

    def test_every_literal_tool_name_of_the_router_is_matched(self):
        names = set()
        for rel in ("aiskills/auto.py", "aiskills/auto_chain.py"):
            names |= self.names_in(os.path.join(SHARED, *rel.split("/")))
        self.assertTrue({"Skill", "Read", "Bash", "PowerShell", "Write", "Edit", "MultiEdit", "NotebookEdit"} <= names,
                        names)                                            # the scan really found the names
        for name in sorted(names):
            self.assertRegex(name, "^(?:%s)$" % self.matcher, "the router handles %s, the matcher does not" % name)

    def test_go_router_tool_names_are_matched(self):
        text = read(os.path.join(ROOT, "plugins", "q-core", "go", "decide.go")) + \
            read(os.path.join(ROOT, "plugins", "q-core", "go", "chain.go"))
        names = set(re.findall(r'\btool\s*==\s*"([A-Za-z_]+)"', text))
        for line in re.findall(r"(?:editTools|shellTools)\s*=\s*\[\]string\{([^}]*)\}", text):
            names.update(re.findall(r'"([A-Za-z_]+)"', line))
        self.assertIn("Skill", names)
        for name in sorted(names):
            self.assertRegex(name, "^(?:%s)$" % self.matcher, "the Go router handles %s, the matcher does not" % name)


class RouterBase(unittest.TestCase):
    """The router in-process (auto.handle) with a temporary Claude home, project and state folder."""

    def setUp(self):
        base = temp_dir(self)
        self.home = os.path.join(base, "home")
        self.project = os.path.join(base, "project")
        self.state = os.path.join(self.home, "qkit", "state")
        os.makedirs(self.home)
        os.makedirs(self.project)
        for name, value in (("CLAUDE_CONFIG_DIR", self.home), ("AI_SKILLS_STATE_DIR", self.state)):
            old = os.environ.get(name)
            os.environ[name] = value
            self.addCleanup(self.restore, name, old)
        os.environ.pop("CLAUDE_PROJECT_DIR", None)
        self.sid = "hook-counts-1"
        self.turn = 0
        auto.ensure_folder(self.state)

    @staticmethod
    def restore(name, old):
        if old is None:
            os.environ.pop(name, None)
        else:
            os.environ[name] = old

    def new_turn(self):
        """The router says one line per item and turn: a new turn (as UserPromptSubmit does) re-arms it."""
        def bump(e):
            e["turn"] = int(e.get("turn") or 0) + 1
            e.setdefault("fired", {}).clear()
        auto.Store(self.project, self.state).update(self.sid, bump)

    def store(self):
        return auto.Store(self.project, self.state)

    def run_tool(self, event, tool, **tool_input):
        self.turn += 1
        data = {"hook_event_name": event, "session_id": self.sid, "cwd": self.project, "tool_name": tool,
                "tool_use_id": "t%d" % self.turn, "tool_input": tool_input}
        if event == "PostToolUseFailure":
            data["error"] = "Exit code 1\nFAILED"
        return auto.handle(data, ROUTER, self.project, False, self.state)[1]

    def state_text(self):
        return json.dumps(auto.Store(self.project, self.state).read(), sort_keys=True)

    def path(self, rel):
        full = os.path.join(self.project, *rel.split("/"))
        write(full, "x\n")
        return full



class RouterPerTool(RouterBase):
    """One PostToolUse / PostToolUseFailure per tool name."""

    def setUp(self):
        RouterBase.setUp(self)
        self.store().update(self.sid, lambda e: e.update({"plugins": dict((p, "x") for p in PLUGINS), "turn": 1}))

    def test_routed_tools_still_get_their_lines(self):
        cases = (("PostToolUseFailure", "Bash", "/q-code:debug", dict(command="python -m pytest -q")),
                 ("PostToolUseFailure", "PowerShell", "/q-code:debug", dict(command="pytest -q")),
                 ("PostToolUse", "Write", "/q-write:", dict(file_path=self.path("out/a.md"))),
                 ("PostToolUse", "Edit", "/q-write:", dict(file_path=self.path("out/b.md"))),
                 ("PostToolUse", "MultiEdit", "/q-write:", dict(file_path=self.path("out/c.md"))),
                 ("PostToolUse", "NotebookEdit", "/q-write:", dict(file_path=self.path("out/e.md"))))
        for event, tool, wanted, tool_input in cases:
            self.new_turn()
            self.assertIn(wanted, self.run_tool(event, tool, **tool_input), (event, tool))

    def test_skill_changes_state_it_clears_a_pending_reminder(self):
        """K-7 (4.0.0): a write leaves no re-reminder slot any more; a 3.1.0 state file may still hold one
        ("pending"), and the Skill call that does the work drops it."""
        self.run_tool("PostToolUse", "Write", file_path=self.path("out/f.md"))
        self.assertNotIn("pending", self.store().session(self.sid))
        self.store().update(self.sid, lambda e: e.update({"pending": {"writing-file": 1}}))
        self.run_tool("PostToolUse", "Skill", skill="q-write:edit")
        self.assertEqual(self.store().session(self.sid).get("pending"), {}, "a Skill call must reach the router")

    def test_unrouted_tools_give_no_line_and_change_nothing(self):
        """Inputs that would speak or write state for a routed tool (a .md path, a failing test command)."""
        self.path("out/g.md")
        before = self.state_text()
        for tool in NOT_ROUTED:
            for event in ("PostToolUse", "PostToolUseFailure"):
                line = self.run_tool(event, tool, file_path=os.path.join(self.project, "out", "g.md"),
                                     command="python -m pytest -q", pattern="x", url="https://example.invalid/")
                self.assertEqual(line, "", (tool, event))
        self.assertEqual(self.state_text(), before)


class RouterPresence(RouterBase):
    """R1 (4.0.0): the router reads the plugins that are on; no plugin records itself with --register."""
    ASK = "Theo KB, quy tắc đặt tên là gì?"

    def settings(self, where, plugins):
        path = {"user": os.path.join(self.home, "settings.json"),
                "project": os.path.join(self.project, ".claude", "settings.json"),
                "local": os.path.join(self.project, ".claude", "settings.local.json")}[where]
        write(path, plugins if isinstance(plugins, str) else json.dumps({"enabledPlugins": plugins}))

    def start(self, source="startup", caller=ROUTER, register_only=False):
        data = {"hook_event_name": "SessionStart", "session_id": self.sid, "cwd": self.project, "source": source}
        return auto.handle(data, caller, self.project, register_only, self.state)[1]

    def ask(self, prompt=None):
        data = {"hook_event_name": "UserPromptSubmit", "session_id": self.sid, "cwd": self.project,
                "prompt": prompt or self.ASK}
        return auto.handle(data, ROUTER, self.project, False, self.state)[1]

    def seen(self):
        return set(self.store().session(self.sid).get("from_settings") or [])

    def test_user_and_project_scopes_add_up(self):
        self.settings("user", {"q-kb@qkit": True})
        self.settings("project", {"q-write@qkit": True, "other@x": True})
        self.assertEqual(self.start(), "")
        self.assertEqual(self.seen(), {"q-kb", "q-write"})

    def test_nearest_scope_decides(self):
        self.settings("user", {"q-kb@qkit": True, "q-code@qkit": True})
        self.settings("project", {"q-kb@qkit": False})
        self.settings("local", {"q-write@qkit": True})
        self.start()
        self.assertEqual(self.seen(), {"q-code", "q-write"})
        self.settings("project", {"q-write@qkit": False})
        self.settings("local", {"q-write@qkit": True, "q-kb@qkit": True})
        self.sid += "-2"
        self.start()
        self.assertEqual(self.seen(), {"q-code", "q-write", "q-kb"}, "local true beats project false")

    def test_only_q_plugins_and_only_booleans_count(self):
        self.settings("project", {"q-kb@qkit": "yes", "q-code@qkit": 1, "q-write@qkit": True, "design@x": True})
        self.start()
        self.assertEqual(self.seen(), {"q-write"})

    def test_broken_or_missing_settings_count_as_nothing(self):
        self.settings("user", "{broken")
        self.settings("project", "[1, 2]")
        self.assertEqual(self.start(), "")
        self.assertEqual(self.seen(), set())
        self.assertEqual(auto.enabled_plugins(self.project), set())

    def test_folder_install_record_counts(self):
        write(os.path.join(self.project, ".qkb", auto.INSTALL_RECORD), "{}")
        write(os.path.join(self.project, ".writing-style", auto.INSTALL_RECORD), "{}")
        write(os.path.join(self.project, ".design", "other.json"), "{}")
        self.start()
        self.assertEqual(self.seen(), {"q-kb", "q-write"})

    def test_line_without_any_plugin_recording_itself(self):
        write(os.path.join(self.project, "kb.config.json"), json.dumps({"kb_root": "kb"}))
        self.assertEqual(self.start(), "")
        self.assertEqual(self.ask(), "", "q-kb is not on: no kb line")
        self.sid += "-2"
        self.settings("project", {"q-kb@qkit": True})
        self.start()
        self.assertIn("/q-kb:search", self.ask())

    def test_session_the_start_hook_never_saw_reads_the_files_now(self):
        write(os.path.join(self.project, "kb.config.json"), json.dumps({"kb_root": "kb"}))
        self.settings("project", {"q-kb@qkit": True})
        self.assertIn("/q-kb:search", self.ask())

    def test_clear_reads_the_files_again(self):
        self.settings("project", {"q-kb@qkit": True, "q-code@qkit": True})
        self.start()
        self.settings("project", {"q-kb@qkit": True, "q-code@qkit": False})
        self.start(source="clear")
        self.assertEqual(self.seen(), {"q-kb"})

    def test_register_stays_valid_for_3x_plugins(self):
        self.assertEqual(self.start(caller="q-kb", register_only=True), "")
        entry = self.store().session(self.sid)
        self.assertIn("q-kb", entry["plugins"])
        self.assertNotIn("from_settings", entry, "--register records only the caller")
        write(os.path.join(self.project, "kb.config.json"), json.dumps({"kb_root": "kb"}))
        self.assertIn("/q-kb:search", self.ask(), "a 3.x plugin that registered is present")

    def test_session_start_does_not_wait_for_other_plugins(self):
        self.assertFalse(hasattr(auto, "SETTLE"), "the 0.2 s wait for --register is gone")


if __name__ == "__main__":
    unittest.main()
