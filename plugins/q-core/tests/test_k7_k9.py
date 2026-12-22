"""test_k7_k9.py - the router (shared/aiskills/auto.py) after K-7 and K-9 (4.0.0).

K-7: the line after a written file (items writing-file, code-check) is said once per write; the next prompt does not
     repeat it.
K-9: the router reads <project>/.writing-style/style.config.json: enabled, skill_name, prompt_reminder (enabled,
     keywords), file_reminder (enabled, extensions, output_dirs). No file or a broken file: the 3.1.0 behaviour.

Run from the repository root:  python -I -B plugins/q-core/tests/test_k7_k9.py
The router runs in this process (auto.handle) with a temporary Claude home, project and state folder; nothing of the
user is read. QKIT_AUTO points to another auto.py (red proof). Standard library only.
"""
import importlib.util
import json
import os
import shutil
import sys
import tempfile
import time
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
REPO = os.path.dirname(os.path.dirname(os.path.dirname(HERE)))
AUTO = os.environ.get("QKIT_AUTO") or os.path.join(REPO, "shared", "aiskills", "auto.py")
PREFIX = "qk-k79-"
STYLE = ".writing-style/style.config.json"


def load_auto():
    sys.path.insert(0, os.path.dirname(os.path.dirname(AUTO)))
    try:
        spec = importlib.util.spec_from_file_location("auto_under_test", AUTO)
        module = importlib.util.module_from_spec(spec)
        sys.modules[spec.name] = module          # auto.py passes sys.modules[__name__] to auto_chain
        spec.loader.exec_module(module)
    finally:
        sys.path.pop(0)
    return module


auto = load_auto()


class Router(unittest.TestCase):
    PLUGINS = ("q-write", "q-code", "q-review")

    def setUp(self):
        self.tmp = tempfile.mkdtemp(prefix=PREFIX)
        self.home = os.path.join(self.tmp, "home")
        self.project = os.path.join(self.tmp, "project")
        self.state = os.path.join(self.tmp, "state")
        os.makedirs(self.home)
        os.makedirs(self.project)
        self.env = {k: os.environ.get(k) for k in ("CLAUDE_CONFIG_DIR", "AI_SKILLS_STATE_DIR", "CLAUDE_PROJECT_DIR",
                                                   "CLAUDE_PLUGIN_ROOT")}
        os.environ["CLAUDE_CONFIG_DIR"] = self.home
        os.environ["AI_SKILLS_STATE_DIR"] = self.state
        os.environ.pop("CLAUDE_PROJECT_DIR", None)
        os.environ.pop("CLAUDE_PLUGIN_ROOT", None)
        self.sid = "k79-%s" % self._testMethodName
        self.n = 0

    def tearDown(self):
        for key, value in self.env.items():
            if value is None:
                os.environ.pop(key, None)
            else:
                os.environ[key] = value
        shutil.rmtree(self.tmp, ignore_errors=True)

    # ------------------------------------------------------------ helpers
    def write(self, rel, text="x\n"):
        path = os.path.join(self.project, *rel.split("/"))
        os.makedirs(os.path.dirname(path), exist_ok=True)
        with open(path, "w", encoding="utf-8", newline="\n") as handle:
            handle.write(text)
        return path

    def style(self, data):
        self.write(STYLE, data if isinstance(data, str) else json.dumps(data))

    def event(self, name, caller="q-core", register=False, **fields):
        self.n += 1
        data = dict(fields, hook_event_name=name, session_id=self.sid, cwd=self.project, tool_use_id="t%d" % self.n)
        return auto.handle(data, caller, self.project, register, self.state)[1]

    def start(self):
        for plugin in self.PLUGINS:
            self.event("SessionStart", plugin, True, source="startup")
        self.event("SessionStart", source="startup")

    def prompt(self, text):
        return self.event("UserPromptSubmit", prompt="%s (%d)" % (text, self.n))

    def tool(self, name, **tool_input):
        return self.event("PostToolUse", tool_name=name, tool_input=tool_input)

    def written(self, rel, name="Write"):
        self.write(rel)
        return self.tool(name, file_path=os.path.join(self.project, *rel.split("/")))

    def entry(self):
        return auto.Store(self.project, self.state).session(self.sid)


class K7(Router):
    def test_write_reminds_once(self):
        self.start()
        self.prompt("làm tiếp nhé")
        self.assertIn("/q-write:edit", self.written("out/a.md"))
        self.assertEqual(self.prompt("làm tiếp nhé, lượt hai"), "")       # 3.1.0 said it again here
        self.assertEqual(self.prompt("làm tiếp nhé, lượt ba"), "")

    def test_code_reminds_once(self):
        self.start()
        self.prompt("làm tiếp nhé")
        self.assertIn("/q-code:change", self.written("src/a.py", "Edit"))
        self.assertEqual(self.prompt("tiếp, lượt hai"), "")
        self.assertEqual(self.prompt("tiếp, lượt ba"), "")

    def test_each_new_write_reminds_again(self):
        self.start()
        self.prompt("lượt một")
        self.assertIn("/q-write:edit", self.written("out/a.md"))
        self.assertEqual(self.written("out/b.md"), "")                     # same turn: once
        self.prompt("lượt hai")
        self.assertIn("/q-write:edit", self.written("out/c.md"))           # a new write in a new turn

    def test_shell_written_file_reminds_once(self):
        self.start()
        self.prompt("lượt một")
        self.write("out/r.md")
        self.assertIn("/q-write:edit", self.tool("Bash", command="python make.py > out/r.md"))
        self.assertEqual(self.prompt("lượt hai"), "")

    def test_no_repeat_slot_in_state(self):
        self.start()
        self.prompt("lượt một")
        self.written("out/a.md")
        self.written("src/a.py", "Edit")
        self.assertEqual(self.entry().get("pending") or {}, {})


class K9(Router):
    def test_no_file_keeps_3_1_0(self):
        self.start()
        self.assertIn("/q-write:edit", self.prompt("viết báo cáo tuần"))
        self.assertIn("/q-write:edit", self.written("notes/a.md"))         # no folder rule without the file

    def test_broken_file_keeps_3_1_0(self):
        self.style("{not json")
        self.start()
        self.assertIn("/q-write:edit", self.prompt("viết báo cáo tuần"))
        self.assertIn("/q-write:edit", self.written("notes/a.md"))

    def test_enabled_false(self):
        self.style({"enabled": False})
        self.start()
        self.assertEqual(self.prompt("viết báo cáo tuần"), "")
        self.assertEqual(self.written("out/a.md"), "")
        self.assertIn("/q-code:change", self.written("src/a.py", "Edit"))  # other items stay

    def test_prompt_reminder_off(self):
        self.style({"prompt_reminder": {"enabled": False}})
        self.start()
        self.assertEqual(self.prompt("viết báo cáo tuần"), "")
        self.assertIn("/q-write:edit", self.written("out/a.md"))

    def test_file_reminder_off(self):
        self.style({"file_reminder": {"enabled": False}})
        self.start()
        self.assertIn("/q-write:edit", self.prompt("viết báo cáo tuần"))
        self.assertEqual(self.written("out/a.md"), "")

    def test_project_keywords(self):
        self.style({"prompt_reminder": {"keywords": ["zorbex", "  ", 5]}})
        self.start()
        self.assertIn("/q-write:edit", self.prompt("soạn zorbex số 5"))
        self.assertIn("/q-write:translate", self.prompt("dịch đoạn này sang tiếng Nhật"))   # built-in groups stay
        self.assertEqual(self.prompt("zorbexes"), "")                                       # whole word only

    def test_extensions(self):
        self.style({"file_reminder": {"extensions": [".TXT"]}})
        self.start()
        self.prompt("lượt một")
        self.assertIn(".txt", self.written("out/a.txt"))
        self.prompt("lượt hai")
        self.assertEqual(self.written("out/b.md"), "")

    def test_output_dirs(self):
        self.style({"file_reminder": {"output_dirs": ["deliver/", "Reports"]}})
        self.start()
        self.prompt("lượt một")
        self.assertEqual(self.written("notes/a.md"), "")
        self.assertIn("/q-write:edit", self.written("deliver/a.md"))
        self.prompt("lượt hai")
        self.assertIn("/q-write:edit", self.written("sub/reports/b.md"))     # a folder anywhere in the path, any case
        self.prompt("lượt ba")
        self.write("notes/c.md")
        self.assertEqual(self.tool("Bash", command="cat notes/c.md"), "")
        self.write("deliver/d.md")
        self.assertIn("/q-write:edit", self.tool("Bash", command="cat deliver/d.md"))

    def test_skill_name(self):
        self.style({"skill_name": "team-style"})
        self.start()
        line = self.prompt("viết báo cáo tuần")
        self.assertIn("/team-style", line)
        self.assertNotIn("/q-write:edit", line)
        self.assertIn("/q-write:translate", self.prompt("dịch đoạn này sang tiếng Nhật"))
        self.prompt("lượt ba")
        line = self.written("out/a.md")
        self.assertIn("/team-style", line)
        self.assertNotIn("/q-write:edit", line)

    def test_old_or_bad_skill_names_are_ignored(self):
        for name in ("writing-style", "q-writing-style", "q-doc-edit", "bad name; rm", "x" * 61, ""):
            self.style({"skill_name": name})
            self.sid = "k79-skill-%d" % self.n
            self.start()
            self.assertIn("/q-write:edit", self.prompt("viết báo cáo tuần"), name)

    def test_off_switch_still_wins(self):
        self.style({"enabled": True})
        self.write(".claude/qkit.auto.json", json.dumps({"items": {"writing-file": False}}))
        self.start()
        self.assertEqual(self.written("out/a.md"), "")


class Tidy(unittest.TestCase):
    def test_zz_no_temp_folder_left(self):
        left = [n for n in os.listdir(tempfile.gettempdir()) if n.startswith(PREFIX)]
        self.assertEqual(left, [])


if __name__ == "__main__":
    unittest.main()
