"""test_go_router.py - the Go router (q.exe) gives the same answers as the Python router (lib/aiskills/auto.py).

Run from the repository root:  python -I -B plugins/q-core/go/tests/test_go_router.py
Every case is a short session (a list of hook events). The same events run twice from an empty state, once through
the Python router and once through q.exe, in the same throw-away folders; after each event the printed text, the exit
code and the state file (times left out) must be equal. A third run lets Python do the --register steps and q.exe
the rest (a mixed install must read the same state file). Bad input (empty, broken JSON, an unknown event, a
sub-agent) is part of the set. Also: the embedded rule files equal lib/aiskills, NFC + casefold of the Go tables
equal Python on many strings, and q.exe --selftest.
q.exe is looked for in Q_EXE, then go/bin/q.exe, then built with the Go toolchain of QKIT_GO (full path of go.exe).
Standard library only; everything lives in system TEMP and is deleted. RedProof: tests/red_proof_go.py.
"""
import hashlib
import importlib.util
import io
import json
import os
import random
import shutil
import subprocess
import sys
import tempfile
import time
import unicodedata
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
GO_DIR = os.path.dirname(HERE)
PLUGIN = os.path.dirname(GO_DIR)
# Q_AUTO: another copy of lib/aiskills/auto.py as the Python side (the red proof breaks the Python side to show that the
# comparison notices); its plugin root is then three folders up
AUTO = os.environ.get("Q_AUTO") or os.path.join(PLUGIN, "lib", "aiskills", "auto.py")
PLUGIN_ENV = os.path.dirname(os.path.dirname(os.path.dirname(AUTO)))
PROJECT_TOKEN = "@@" + "PROJECT@@"
ALL = ("q-kb", "q-code", "q-write", "q-design", "q-review", "q-flow")
ROUTER = "q-core"


def find_exe():
    exe = os.environ.get("Q_EXE") or os.path.join(GO_DIR, "bin", "q.exe")
    if os.path.isfile(exe):
        return exe
    go = os.environ.get("QKIT_GO")
    if go and os.path.isfile(go):
        out = tempfile.mkdtemp(prefix="qcore-gobuild-")
        env = dict(os.environ, GOCACHE=os.path.join(out, "cache"), GOPATH=os.path.join(out, "path"), GOPROXY="off",
                   GOTOOLCHAIN="local", CGO_ENABLED="0", GOFLAGS="-mod=readonly")
        exe = os.path.join(out, "q.exe")
        proc = subprocess.run([go, "build", "-trimpath", "-o", exe, "."], cwd=GO_DIR, env=env, stdout=subprocess.PIPE,
                              stderr=subprocess.STDOUT, timeout=600)
        if proc.returncode == 0:
            return exe
        raise RuntimeError("go build failed: " + proc.stdout.decode("utf-8", "replace"))
    raise unittest.SkipTest("no q.exe: set Q_EXE or QKIT_GO (full path of go.exe), or run go/build.ps1")


EXE = None
_AUTO = []


def load_auto():
    """lib/aiskills/auto.py (or Q_AUTO) imported once as a module."""
    if not _AUTO:
        sys.path.insert(0, os.path.dirname(os.path.dirname(AUTO)))
        spec = importlib.util.spec_from_file_location("qcore_auto_under_test", AUTO)
        module = importlib.util.module_from_spec(spec)
        sys.modules["qcore_auto_under_test"] = module
        spec.loader.exec_module(module)
        _AUTO.append(module)
    return _AUTO[0]



def exe():
    global EXE
    if EXE is None:
        EXE = find_exe()
    return EXE


class Ctx(object):
    """The throw-away folders of one run."""

    def __init__(self, base):
        self.base = base
        self.home = os.path.join(base, "home")
        self.project = os.path.join(base, "project")

    def reset(self):
        shutil.rmtree(self.base, ignore_errors=True)
        os.makedirs(self.home)
        os.makedirs(self.project)

    def write(self, rel, text="x\n", where="project", age=None):
        path = os.path.join(self.project if where == "project" else self.home, *rel.split("/"))
        os.makedirs(os.path.dirname(path), exist_ok=True)
        with open(path, "w", encoding="utf-8", newline="\n") as handle:
            handle.write(text)
        if age is not None:
            stamp = time.time() - age
            os.utime(path, (stamp, stamp))
        return path

    def json(self, rel, data, where="project"):
        return self.write(rel, data if isinstance(data, str) else json.dumps(data), where)


class Step(object):
    def __init__(self, plugin, event=None, register=False, raw=None, setup=None, **fields):
        self.plugin, self.event, self.register, self.raw, self.setup, self.fields = plugin, event, register, raw, setup, fields


_COUNTER = [0]


def ev(event, plugin=ROUTER, setup=None, **fields):
    return Step(plugin, event, setup=setup, **fields)


def start(source="startup", plugins=ALL, setup=None):
    steps = [Step(p, "SessionStart", register=True, source=source, setup=setup if i == 0 else None)
             for i, p in enumerate(plugins)]
    steps.append(ev("SessionStart", source=source, setup=None if steps else setup))
    return steps


def prompt(text, plugin=ROUTER, setup=None, **extra):
    return ev("UserPromptSubmit", plugin, setup, prompt=text, **extra)


def tool(name, plugin=ROUTER, event="PostToolUse", setup=None, response=None, **tool_input):
    fields = {"tool_name": name, "tool_input": tool_input}
    if response is not None:
        fields["tool_response"] = response
    return ev(event, plugin, setup, **fields)


class Runner(object):
    """Runs one session through one router and records what comes out."""

    def __init__(self, ctx, kind):
        self.ctx, self.kind = ctx, kind
        self.env = dict(os.environ, CLAUDE_CONFIG_DIR=ctx.home, CLAUDE_PLUGIN_ROOT=PLUGIN_ENV, PYTHONUTF8="1")
        for name in ("CLAUDE_PROJECT_DIR", "AI_SKILLS_STATE_DIR", "AI_SKILLS_AUTO_TIMEOUT"):
            self.env.pop(name, None)

    def command(self, step, use):
        args = ["hook", "--plugin", step.plugin, "--root", self.ctx.project] + (["--register"] if step.register else [])
        if use == "pyproc":
            return [sys.executable, "-I", "-B", AUTO] + args
        return [exe()] + args

    def run_python(self, step, payload):
        """The Python router for one event, called in this process (a process per event would take hours on a busy
        machine). It does what run_hook() of auto.py does, minus the 2 s watchdog: read the JSON, handle(), emit();
        every error ends in silence. test_python_in_process_equals_the_real_command shows it gives what the real
        command gives."""
        auto = load_auto()
        saved = dict((k, os.environ.get(k)) for k in ("CLAUDE_CONFIG_DIR", "CLAUDE_PLUGIN_ROOT", "CLAUDE_PROJECT_DIR",
                                                      "AI_SKILLS_STATE_DIR", "AI_SKILLS_AUTO_TIMEOUT"))
        for key, value in self.env.items():
            if key in saved:
                os.environ[key] = value
        for key in ("CLAUDE_PROJECT_DIR", "AI_SKILLS_STATE_DIR", "AI_SKILLS_AUTO_TIMEOUT"):
            os.environ.pop(key, None)
        out, old_stdout = io.StringIO(), sys.stdout
        try:
            sys.stdout = out
            raw = payload.decode("utf-8", "replace").strip("\ufeff \r\n\t")
            data = json.loads(raw) if raw else {}
            if isinstance(data, dict):
                event, line = auto.handle(data, step.plugin, self.ctx.project, step.register)
                if line:
                    auto.emit(event, line)
        except BaseException:  # noqa: B036 - a hook never breaks the turn
            out = io.StringIO()
        finally:
            sys.stdout = old_stdout
            for key, value in saved.items():
                if value is None:
                    os.environ.pop(key, None)
                else:
                    os.environ[key] = value
        return out.getvalue()

    def payload(self, step, sid, number):
        if step.raw is not None:
            return step.raw
        data = {"hook_event_name": step.event, "session_id": sid, "cwd": PROJECT_TOKEN, "tool_use_id": "t%d" % number}
        data.update(step.fields)
        text = json.dumps(data, ensure_ascii=False)
        return text.replace(PROJECT_TOKEN, json.dumps(self.ctx.project)[1:-1]).encode("utf-8")

    def state(self):
        folder = os.path.join(self.ctx.home, "qkit", "state")
        out = {"files": [], "locks": 0, "data": {}}
        if not os.path.isdir(folder):
            return out
        for name in sorted(os.listdir(folder)):
            full = os.path.join(folder, name)
            if name == "locks":
                out["locks"] = len(os.listdir(full))
            elif name.endswith(".json"):
                out["files"].append(name)
                with open(full, "rb") as handle:
                    data = json.loads(handle.read().decode("utf-8"))
                for entry in data["sessions"].values():
                    entry.pop("t", None)
                    entry["last"] = dict((k, True) for k in (entry.get("last") or {}))
                out["data"][name] = data
            else:
                out["files"].append(name)
        return out

    def run(self, steps, sid):
        self.ctx.reset()
        results = []
        for number, step in enumerate(steps):
            if step.setup:
                step.setup(self.ctx)
            payload = self.payload(step, sid, number)
            if self.kind == "py" or (self.kind == "mixed" and step.register):
                results.append({"out": self.run_python(step, payload), "rc": 0, "state": self.state()})
                continue
            use = "pyproc" if self.kind == "pyproc" else "go"
            proc = subprocess.run(self.command(step, use), input=payload, env=self.env, cwd=self.ctx.project,
                                  stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=120)
            results.append({"out": proc.stdout.decode("utf-8", "replace"), "rc": proc.returncode, "state": self.state()})
        return results


class Compare(unittest.TestCase):
    maxDiff = None

    @classmethod
    def setUpClass(cls):
        cls.exe = exe()
        # one fixed folder for every run: the state file is named by a hash of the project path, so py and go must share it
        cls.base = os.path.join(tempfile.gettempdir(), "qcore-gotest-run" + os.environ.get("Q_WORKER", ""))
        shutil.rmtree(cls.base, ignore_errors=True)
        ctx = Ctx(cls.base)
        cls.runners = dict((kind, Runner(ctx, kind)) for kind in ("py", "go", "mixed", "pyproc"))

    @classmethod
    def tearDownClass(cls):
        shutil.rmtree(cls.base, ignore_errors=True)

    def baseline(self, name, steps, sid):
        return self.runners["py"].run(steps, sid)

    def lines_of(self, results):
        out = []
        for r in results:
            if r["out"].strip():
                out.append(json.loads(r["out"])["hookSpecificOutput"]["additionalContext"])
        return out

    def same(self, name, steps, expect=(), mixed=False):
        """Run the session through py and go (and mixed): every step must print the same, exit alike, leave one state."""
        _COUNTER[0] += 1
        sid = "sess-%d" % _COUNTER[0]
        base = self.baseline(name, steps, sid)
        kinds = ["go"] + (["mixed"] if mixed else [])
        for kind in kinds:
            got = self.runners[kind].run(steps, sid)
            for number, (a, b) in enumerate(zip(base, got)):
                label = "%s [%s] step %d (%s %s)" % (name, kind, number, steps[number].plugin, steps[number].event)
                self.assertEqual(a["rc"], b["rc"], label + ": exit code")
                self.assertEqual(a["out"], b["out"], label + ": printed text")
                self.assertEqual(a["state"]["files"], b["state"]["files"], label + ": state file names")
                self.assertEqual(a["state"]["data"], b["state"]["data"], label + ": state content")
                self.assertEqual(a["state"]["locks"], b["state"]["locks"], label + ": lock files")
        lines = self.lines_of(base)
        for text in expect:
            self.assertTrue(any(text in line for line in lines), "%s: no line with %r in %r" % (name, text, lines))
        return lines

    # ------------------------------------------------------------ items by prompt
    def test_kb_first(self):
        def kb(ctx):
            ctx.json("kb.config.json", {"kb_root": "kb", "issue_id_patterns": ["[A-Z]+-\\d+"],
                                        "project_scopes": {"acme/alpha": {}}, "hooks": {"route_keywords": ["Orion"]}})
            ctx.write("kb/zeta/readme.md")
            ctx.write("kb/shared/x.md")
        steps = start(setup=kb) + [
            prompt("Theo KB, quy tắc đặt tên là gì?"), prompt("kb"), prompt("/q-kb:search alpha naming"),
            prompt("Please check ABC-1234 for me"), prompt("what does orion do here?"), prompt("hỏi về zeta nhé"),
            prompt("the shared folder is not a word"), prompt("Knowledge Base   của dự án ở đâu?"),
            prompt("KNOWLEDGE BASE lookup please"), prompt("alpha module list"), prompt("thuật ngữ này nghĩa là gì?"),
            prompt("ナレッジを検索して"), prompt("kbd is not kb"), prompt("sub-kb is joined by a dash")]
        lines = self.same("kb_first", steps, ["/q-kb:search"], mixed=True)
        self.assertGreaterEqual(len([x for x in lines if "/q-kb:search" in x]), 8)

    def test_kb_first_switches_in_config(self):
        for name, cfg in (("mode off", {"hooks": {"mode": "off"}}), ("route false", {"hooks": {"route": False}}),
                          ("min chars", {"hooks": {"route_min_chars": 40}}), ("empty object", {})):
            steps = start(setup=lambda ctx, cfg=cfg: ctx.json("kb.config.json", cfg)) + \
                [prompt("Theo KB, quy tắc đặt tên là gì?"), prompt("A very long question about the kb naming rules, please answer it")]
            self.same("kb_first " + name, steps)
        self.same("kb_first broken config", start(setup=lambda ctx: ctx.json("kb.config.json", "{not json"))
                  + [prompt("Theo KB, quy tắc đặt tên là gì?")])
        self.same("kb_first no config", start() + [prompt("Theo KB, quy tắc đặt tên là gì?")])
        self.same("kb_first no kb plugin", start(plugins=("q-flow",), setup=lambda ctx: ctx.json("kb.config.json", {}))
                  + [prompt("Theo KB, quy tắc đặt tên là gì?")])

    def test_writing_groups(self):
        texts = ["Dịch mail này sang tiếng Nhật giúp tôi", "Viết email trả lời khách về lịch giao hàng",
                 "取引先へのメール返信を作成してください", "Cập nhật glossary cho dự án từ tài liệu mới", "用語集を更新してください",
                 "Tóm tắt biên bản họp hôm qua", "Write a report on the Q3 release", "Please TRANSLATE this paragraph",
                 "write   an   email to Nam", "draft an email about the delay", "reply to this email politely",
                 "meeting minutes from Monday", "Summarize the document", "Summarize the document and translate it",
                 "Tóm tắt rồi dịch biên bản này", "summarise it", "요약", "要約してください",
                 "議事録を作って", "リライトしてほしい", "文章を直して", "Viết lại đoạn này cho tự nhiên", "viết báo cáo tuần",
                 "release note for 3.0.0", "proofread my text", "humanize the draft", "the report shows a wrong total",
                 "so sánh phiên bản v1 và v2", "bản dịch có lỗi", "translation memory", "translated", "dịch-vụ",
                 "dịch", "DỊCH", "bài viết mới", "slide về dự án", "blog", "minutes", "ビジネスメールの書き方"]
        steps = start() + [prompt(t) for t in texts]
        lines = self.same("writing groups", steps, ["/q-write:translate", "/q-write:mail",
                                                     "/q-write:glossary", "/q-write:digest", "/q-write:edit"])
        self.assertGreaterEqual(len(lines), 20)

    def test_figure_review_prompts(self):
        texts = ["Vẽ biểu đồ cột từ file csv", "draw a flowchart of the login", "chart and diagram of the flow",
                 "シーケンス図を描いて", "グラフを作って", "sơ đồ khối của module", "a graph of the sales",
                 "Soát xong rồi, gửi khách hôm nay", "send to the customer after the code review", "submit the script",
                 "pull request を提出", "納品前の確認", "社外に送付", "deliver to the client tomorrow", "nộp mã nguồn",
                 "send out the report", "gửi cho khách bản thiết kế"]
        steps = start() + [prompt(t) for t in texts]
        self.same("figure review", steps, ["/q-design:chart", "/q-design:diagram", "/q-review:design", "/q-review:code"])

    def test_language_of_the_line(self):
        cases = [("auto", ["Vẽ biểu đồ cột", "Draw a chart please", "グラフを描いて", "12345", "dịch giúp", "..."]),
                 ("en", ["Vẽ biểu đồ cột", "Draw a chart please"]), ("ja", ["Vẽ biểu đồ cột", "Draw a chart please"]),
                 ("vi", ["Draw a chart please"]), ("de", ["Draw a chart please"]), ("xx\n", ["Draw a chart please"]),
                 ("EN", ["Draw a chart please"]), ("", ["グラフを描いて"]), (5, ["Draw a chart please"])]
        for setting, texts in cases:
            steps = start(setup=lambda ctx, s=setting: ctx.json(".qkit.json", {"language": s})) + [prompt(t) for t in texts]
            self.same("language %r" % (setting,), steps)
        self.same("language broken file", start(setup=lambda ctx: ctx.json(".qkit.json", "[1]")) + [prompt("Draw a chart please")])
        self.same("language BOM file", start(setup=lambda ctx: ctx.write(".qkit.json", '﻿{"language": "ja"}')) + [prompt("Draw a chart please")])

    def test_unicode_forms(self):
        def nfd(text):
            return unicodedata.normalize("NFD", text)
        texts = [nfd("Dịch bản này"), nfd("Vẽ biểu đồ cột"), nfd("tóm tắt biên bản họp"), nfd("グラフを作って"),
                 nfd("ビジネスメールの書き方"), "ＤＩＡＧＲＡＭ", "ﬁnd a DIAGRAM", "Straße chart", "İstanbul diagram", "ΣΊΣΥΦΟΣ graph",
                 "Ǆ chart", "chart and　diagram", "viết email　trả lời", "ℌ chart", "K chart", "ǅ graph"]
        self.same("unicode forms", start() + [prompt(t) for t in texts], ["/q-design:chart", "/q-write:translate"])

    # ------------------------------------------------------------ switches, silence
    def test_switches(self):
        texts = [prompt("Vẽ biểu đồ cột"), prompt("Dịch cái này"), prompt("trạng thái tự động"), prompt("tắt tự động đi")]
        for name, where, data in (
                ("user item off", "home", {"items": {"figure": False}}),
                ("project item off", "project", {"items": {"figure": False}}),
                ("user on project off", "both", None), ("enabled false", "home", {"enabled": False}),
                ("project enabled false", "project", {"enabled": False}),
                ("session line off", "home", {"session_line": False, "items": {"debug": False}}),
                ("several off", "home", {"items": {"debug": False, "figure": False, "kb-fresh": False}}),
                ("broken", "home", "{not json"), ("not an object", "home", "[1, 2]"), ("chains off", "home", {"chains": {"design": False}})):
            def setup(ctx, where=where, data=data):
                if where == "both":
                    ctx.json("qkit.auto.json", {"items": {"figure": True}}, "home")
                    ctx.json(".claude/qkit.auto.json", {"items": {"figure": False}})
                else:
                    ctx.json("qkit.auto.json" if where == "home" else ".claude/qkit.auto.json", data, where)
            self.same("switch " + name, start(setup=setup) + texts)

    def test_names_before_3_1_0_are_read_until_the_new_file_exists(self):
        texts = [prompt("Vẽ biểu đồ cột"), prompt("Draw a chart please")]
        off, on = {"items": {"figure": False}}, {"items": {"figure": True}}

        def old_home(ctx):
            ctx.json("ai-skills.auto.json", off, "home")

        def old_project(ctx):
            ctx.json(".claude/ai-skills.auto.json", off)

        def both(ctx):
            ctx.json("ai-skills.auto.json", off, "home")
            ctx.json("qkit.auto.json", on, "home")

        def common(ctx):
            ctx.json(".ai-skills.json", {"language": "ja"})

        def common_both(ctx):
            ctx.json(".ai-skills.json", {"language": "ja"})
            ctx.json(".qkit.json", {"language": "en"})
        for name, setup, want in (("old user switch", old_home, None), ("old project switch", old_project, None),
                                  ("new user switch wins", both, ["/q-design:chart"]), ("old common file", common, ["グラフ"]),
                                  ("new common file wins", common_both, ["A chart / diagram is wanted"])):
            self.same(name, start(setup=setup) + texts, *([want] if want else []))

    def test_session_line_and_sources(self):
        def off(ctx):
            ctx.json("qkit.auto.json", {"items": {"debug": False}}, "home")
        for source in ("startup", "clear", "compact", "resume", None):
            steps = start(source=source, setup=off)
            self.same("session line %s" % source, steps)
        self.same("session line no plugins", [ev("SessionStart", source="startup", setup=off)], ["8 / 9"])

    def test_robust_input(self):
        raws = [b"", b"   \n", b"not json", b"[1, 2]", b"null", b'"text"', b"{}", b'{"hook_event_name": "Nope", "session_id": "x"}',
                b'{"hook_event_name": "UserPromptSubmit"}', b'{"hook_event_name": "UserPromptSubmit", "session_id": ""}',
                b'{"hook_event_name": 5, "session_id": "x"}', b'\xef\xbb\xbf{"hook_event_name": "UserPromptSubmit", "session_id": "bom", "prompt": "Draw a chart"}',
                b'{"hook_event_name": "UserPromptSubmit", "session_id": "x", "prompt": "Draw a chart"} trailing',
                b'{"hook_event_name": "UserPromptSubmit", "session_id": "x", "prompt": "\xff\xfe Draw a chart"}',
                b'{"hook_event_name": "UserPromptSubmit", "session_id": 77, "prompt": "Draw a chart"}',
                b'{"hook_event_name": "UserPromptSubmit", "session_id": "x", "prompt": 12}',
                b'{"hook_event_name": "UserPromptSubmit", "session_id": "x", "prompt": null}',
                b'{"hook_event_name": "PostToolUse", "session_id": "x", "tool_name": 5, "tool_input": []}',
                b'{"hook_event_name": "PostToolUse", "session_id": "x", "tool_name": "Write", "tool_input": "oops"}',
                b'{"hook_event_name": "PostToolUseFailure", "session_id": "x", "tool_name": "Bash", "tool_input": {"command": 5}}',
                b'{"hook_event_name": "SessionStart", "session_id": "x"}', b'{"hook_event_name": "Stop", "session_id": "x"}']
        steps = start() + [Step(ROUTER, raw=raw) for raw in raws]
        self.same("robust input", steps)
        for plugin in ("q-kb", ROUTER, ""):
            self.same("empty stdin plugin %r" % plugin, [Step(plugin, raw=b"")])

    def test_sub_agents_and_unknown_events(self):
        steps = start() + [prompt("Vẽ biểu đồ cột", agent_id="a1"), prompt("Vẽ biểu đồ cột", agent_type="Explore"),
                           prompt("Vẽ biểu đồ cột", agent_id=""), prompt("Vẽ biểu đồ cột", agent_id=0),
                           ev("Stop"), ev("PreToolUse", tool_name="Bash", tool_input={"command": "ls"}),
                           ev("UserPromptSubmit", prompt="Vẽ biểu đồ cột", session_id="")]
        self.same("sub agents", steps)

    def test_register_only(self):
        steps = [Step("q-kb", "SessionStart", register=True, source="startup"),
                 Step("q-kb", "UserPromptSubmit", register=True, prompt="Theo KB, quy tắc?"),
                 Step("q-kb", "PostToolUse", register=True, tool_name="Bash", tool_input={"command": "unzip a.zip"}),
                 Step("", "SessionStart", register=True, source="startup"),
                 Step("q-kb", "SessionStart", register=True, source="clear"),
                 ev("UserPromptSubmit", prompt="Theo KB, quy tắc đặt tên là gì?", setup=lambda ctx: ctx.json("kb.config.json", {}))]
        self.same("register only", steps, ["/q-kb:search"])

    def test_router_reads_enabled_plugins(self):
        """R1 (4.0.0): no plugin records itself; the router reads enabledPlugins (user, project, local: the nearest
        scope wins) and the install record of a folder install. q.exe and auto.py must leave the same state."""
        def files(ctx):
            ctx.json("kb.config.json", {})
            ctx.json("settings.json", {"enabledPlugins": {"q-kb@qkit": True, "q-code@qkit": True, "q-flow@qkit": True}},
                     where="home")
            ctx.json(".claude/settings.json", {"enabledPlugins": {"q-code@qkit": False, "other@x": True}})
            ctx.json(".claude/settings.local.json", {"enabledPlugins": {"q-write@qkit": "yes", "q-review@qkit": True}})
            ctx.json(".qkb/install-record.json", {})
            ctx.json(".design/other.json", {})
        steps = [ev("SessionStart", source="startup", setup=files),
                 prompt("Theo KB, quy tắc đặt tên là gì?"),
                 prompt("Vẽ biểu đồ cột"),                                  # q-design is not on: no figure line
                 ev("SessionStart", source="clear"),
                 prompt("Soát xong rồi, gửi khách hôm nay")]                 # q-review is on
        lines = self.same("router reads enabledPlugins", steps, ["/q-kb:search", "/q-review:design"])
        self.assertFalse(any("/q-design:" in line for line in lines), lines)

    def test_router_folder_install_record_only(self):
        """No settings at all: the install record of a folder install is enough (q-kb here)."""
        steps = [ev("SessionStart", source="startup", setup=lambda ctx: (ctx.json("kb.config.json", {}),
                                                                          ctx.json(".qkb/install-record.json", {}))),
                 prompt("Theo KB, quy tắc đặt tên là gì?")]
        self.same("router folder install record", steps, ["/q-kb:search"])

    def test_router_session_start_never_seen(self):
        steps = [prompt("Theo KB, quy tắc đặt tên là gì?", setup=lambda ctx: (
            ctx.json("kb.config.json", {}),
            ctx.json(".claude/settings.json", {"enabledPlugins": {"q-kb@qkit": True}})))]
        self.same("router reads the files at the first prompt", steps, ["/q-kb:search"])

    def test_router_broken_settings(self):
        def broken(ctx):
            ctx.json("kb.config.json", {})
            ctx.json("settings.json", "{broken", where="home")
            ctx.json(".claude/settings.json", "[1]")
            ctx.json(".claude/settings.local.json", {"enabledPlugins": [1]})
        self.same("router broken settings", [ev("SessionStart", source="startup", setup=broken),
                                             prompt("Theo KB, quy tắc đặt tên là gì?")])

    # ------------------------------------------------------------ tools
    def test_failed_tests_and_kb_fresh(self):
        ex = {"exit_code": 1}
        steps = start(setup=lambda ctx: ctx.json("kb.config.json", {})) + [
            tool("Bash", command="pytest -q", response={"exit_code": 0}),
            tool("Bash", command="python -m pytest -q", response=ex), tool("Bash", command="npm run test", response={"exitCode": 2}),
            tool("Bash", command="cargo build", response={"returncode": 101}), tool("Bash", command="go vet ./...", response={"code": 1}),
            tool("Bash", command="make", response=ex), tool("Bash", command="make test", response=ex),
            tool("PowerShell", command="msbuild app.sln", response=ex), tool("Bash", command="python check.py", response=ex),
            tool("Bash", command="ls -la", response=ex), tool("Bash", command="pytest", response={"exit_code": True}),
            tool("Bash", command="pytest", response={"exit_code": 1.0}), tool("Bash", command="pytest"),
            tool("Bash", command="pytest-cov foo", response=ex), tool("Bash", command="not-pytest", response=ex),
            tool("Bash", command="PYTEST", response=ex),
            tool("Bash", event="PostToolUseFailure", command="python -m pytest -q", error="Exit code 1\nFAILED"),
            tool("Bash", event="PostToolUseFailure", command="python -m pytest -q", error="boom"),
            tool("Bash", event="PostToolUseFailure", command="python -m pytest -q"),
            tool("Bash", event="PostToolUseFailure", command="unzip a.zip", error="Exit code 9"),
            tool("Bash", command="unzip src.zip -d projects/x"), tool("Bash", command="7z x a.7z"), tool("Bash", command="tar -xzf a.tgz"),
            tool("Bash", command="tar czf a.tgz x"), tool("PowerShell", command="Expand-Archive a.zip -DestinationPath x"),
            tool("Bash", command="gunzip x"), tool("Skill", skill="q-code:debug")]
        lines = self.same("tool commands", steps, ["/q-code:debug", "/q-kb:update"])
        self.assertGreaterEqual(len([x for x in lines if "/q-code:debug" in x]), 1)

    def test_written_files(self):
        def f(rel, text="x\n", **kw):
            return lambda ctx: ctx.write(rel, text, **kw)
        base = []
        steps = start() + [
            prompt("hello there"), tool("Write", setup=f("out/a.md"), file_path=PROJECT_TOKEN + "/out/a.md"),
            tool("Write", file_path="out/b.md"), tool("Write", file_path="out/c.MD"), tool("Edit", file_path=".git/x.md"),
            tool("Edit", file_path="node_modules/x.md"), tool("Edit", file_path="src/__pycache__/x.py"), tool("Edit", file_path="/outside/x.md"),
            tool("Edit", file_path="../x.md"), tool("Edit", file_path="docs/BD_main.md"), tool("Edit", file_path="docs/basic-design.docx"),
            tool("Edit", file_path="docs/detail_design.xlsx"), tool("Edit", file_path="docs/基本設計.pptx"), tool("Edit", file_path="docs/ddx.md"),
            tool("MultiEdit", file_path="src/app.py"), tool("Write", file_path="src/app.ts"), tool("NotebookEdit", notebook_path="n.ipynb"),
            tool("Edit", path="src/lib.rs"), tool("Edit", file_path="x.pdf"), tool("Edit", file_path="page.html"), tool("Edit", file_path="README"),
            tool("Edit", file_path="a/b.c/readme"), tool("Edit", file_path=".md"), tool("Edit", file_path="dir/.md.md"),
            prompt("next turn"), prompt("and one more turn"), prompt("and the last one"),
            tool("Edit", file_path="src/app.py"), prompt("t2"), tool("Skill", skill="q-code:change"), prompt("t3"), prompt("t4")]
        self.same("written files", steps, ["/q-write:edit", "/q-code:change", "/q-review:design"], mixed=True)

    def test_repeat_until_done(self):
        steps = start() + [tool("Write", file_path="out/a.md"), prompt("tiếp tục"), prompt("tiếp tục nữa"),
                           tool("Write", file_path="out/a.md"), prompt("ok"), tool("Skill", skill="q-write:edit"), prompt("ok nữa"),
                           tool("Edit", file_path="src/a.py"), prompt("ok"), tool("Bash", command="pytest -q", response={"exit_code": 1}),
                           prompt("ok"), tool("Edit", file_path="src/a.py"), tool("Bash", command="pytest -q", response={"exit_code": 0}),
                           prompt("ok"), prompt("ok"), tool("Edit", file_path="src/b.py"), prompt("a"), tool("Skill", skill="change"), prompt("b")]
        self.same("repeat until done", steps, ["/q-write:edit", "/q-code:change"])

    def test_k7_said_once_per_write(self):
        steps = start() + [prompt("one"), tool("Write", file_path="out/a.md"), prompt("two"), prompt("three"),
                           tool("Edit", file_path="src/a.py"), prompt("four"), prompt("five"),
                           tool("Write", file_path="out/b.md"), tool("Write", file_path="out/c.md"), prompt("six"),
                           tool("Write", file_path="out/d.md")]
        lines = self.same("K-7 once per write", steps, ["/q-write:edit", "/q-code:change"], mixed=True)
        self.assertEqual(len(lines), 4, lines)

    def test_k9_style_config(self):
        cases = [
            ("none", None, ["/q-write:edit"]), ("broken", "{not json", ["/q-write:edit"]), ("off", {"enabled": False}, []),
            ("prompt off", {"prompt_reminder": {"enabled": False}}, []),
            ("file off", {"file_reminder": {"enabled": False}}, []),
            ("keywords", {"prompt_reminder": {"keywords": ["zorbex", " ", 5, "phiếu yêu cầu"]}}, ["/q-write:edit"]),
            ("extensions", {"file_reminder": {"extensions": [".TXT", "bad", ".md"]}}, [".txt"]),
            ("no extensions", {"file_reminder": {"extensions": []}}, []),
            ("dirs", {"file_reminder": {"output_dirs": ["deliver/", "Reports", "\\x\\", ""]}}, []),
            ("no dirs", {"file_reminder": {"output_dirs": []}}, []),
            ("skill", {"skill_name": "team-style"}, ["/team-style"]), ("skill slash", {"skill_name": " /t:edit "}, ["/t:edit"]),
            ("old skill", {"skill_name": "q-writing-style"}, ["/q-write:edit"]), ("bad skill", {"skill_name": "a b"}, []),
            ("wrong types", {"enabled": "no", "prompt_reminder": [], "skill_name": 7,
                             "file_reminder": {"extensions": "md", "output_dirs": 3, "enabled": 0}}, ["/q-write:edit"]),
        ]

        def make(data):
            def run(ctx):
                if data is not None:
                    ctx.json(".writing-style/style.config.json", data)
                for rel in ("deliver/s.md", "notes/s.md", "out/s.txt"):
                    ctx.write(rel)
            return run
        for name, data, expect in cases:
            steps = start(setup=make(data)) + [
                prompt("viết báo cáo tuần"), prompt("soạn zorbex số 5"), prompt("dịch đoạn này sang tiếng Nhật"),
                tool("Write", file_path="out/a.md"), prompt("t2"), tool("Write", file_path="out/a.txt"), prompt("t3"),
                tool("Write", file_path="deliver/a.md"), prompt("t4"), tool("Write", file_path="sub/reports/a.md"),
                prompt("t5"), tool("Bash", command="cat notes/s.md"), prompt("t6"), tool("Bash", command="cat deliver/s.md"),
                prompt("t7"), tool("Bash", command="cat out/s.txt")]
            self.same("K-9 " + name, steps, expect)

    def test_shell_written_files(self):
        def make(ctx):
            ctx.write("out/new.md")
            ctx.write("out/old.md", age=1000)
            ctx.write("out/two words.md")
            ctx.write("report.docx")
            ctx.write(".hidden/x.md")
            ctx.write("a.mdx")
            ctx.write("notes/readme.md.bak")
        cmds = ["python build.py out/new.md", "cat out/old.md", 'cp "out/new.md" x', "echo out/new.md out/old.md", "python x.py --out=out/new.md",
                "type out\\new.md", "node a.js,out/new.md", "libreoffice report.docx", "cat .hidden/x.md", "cat a.mdx", "cat notes/readme.md.bak",
                "cat out/new.md.", "cat (out/new.md)", "cat OUT/NEW.MD", "cat /nonexistent/new.md", "cat ../new.md", "cat out/two words.md",
                "cat 'out/new.md'", "cat out/new.md/", "cat out/new.md-x", "cat out/new.md_x", "cat out/new.mdd.md", "x" * 30 + " out/new.md"]
        steps = start() + [tool("Bash", command=c, setup=make if i == 0 else None) for i, c in enumerate(cmds)]
        steps += [prompt("p%d" % i) for i in range(2)]
        steps += [tool("Bash", command="cat out/new.md", cwd=PROJECT_TOKEN), tool("Bash", command="cat new.md", cwd=PROJECT_TOKEN + "/out"),
                  tool("Bash", command="y" * 25000 + " out/new.md"), tool("Bash", command=""), tool("Bash", command=5)]
        self.same("shell files", steps, ["/q-write:edit"])
        self.same("shell files failure event", start() + [tool("Bash", event="PostToolUseFailure", command="cat out/new.md", setup=make)])

    def test_shell_written_files_one_command_each(self):
        """Each command alone: a file named only by that command, so a wrong word edge cannot hide behind another command."""
        def make(ctx):
            ctx.write("out/new.md")
            ctx.write("notes/readme.md.bak")
            ctx.write(".hidden/x.md")
            ctx.write("node_modules/x.md")
            ctx.write("pkg/__pycache__/x.md")
        for command in ("cat .hidden/x.md", "cat node_modules/x.md", "cat pkg/__pycache__/x.md", "cat out/new.md.", "cat out/new.md.bak", "cat out/new.md.x", "cat notes/readme.md.bak", "cat out/new.md",
                        "cat out/new.md,", "cat out/new.md;", "cat out/new.md-x", "cat out/new.mdx", "cat out/new.md_"):
            steps = start() + [tool("Bash", command=command, setup=make), prompt("p1"), prompt("p2")]
            lines = self.same("shell file alone: " + command, steps)
            if command in ("cat out/new.md", "cat out/new.md,", "cat out/new.md;"):  # the edge cases that must count
                self.assertTrue(lines, command)
        def old_only(ctx):
            ctx.write("out/old.md", age=1000)
            ctx.write("out/edge.md", age=200)
        # freshness window: 1000 s old is too old (no line); 200 s old still counts (line)
        steps = start() + [tool("Bash", command="cat out/old.md", setup=old_only), prompt("p1"), prompt("p2")]
        self.assertFalse(self.same("old file alone", steps), "a file 1000 s old must not count")
        steps = start() + [tool("Bash", command="cat out/edge.md", setup=old_only), prompt("p1"), prompt("p2")]
        self.assertTrue(self.same("recent file alone", steps), "a file 200 s old must count")

    def test_test_commands_one_each(self):
        """One command per run, so a changed command word cannot hide behind another command."""
        for command, code, listed in (("zzzz --run", 1, False), ("pytest -q", 1, True), ("ls -la", 1, False), ("make test", 1, True),
                                      ("pytest -q", 0, False)):
            steps = start() + [tool("Bash", command=command, response={"exit_code": code}), prompt("p1"), prompt("p2")]
            lines = self.same("test command alone: %s (%d)" % (command, code), steps)
            self.assertEqual(bool(lines), listed, "%s exit %d: %r" % (command, code, lines))

    def test_context_level(self):
        def transcript(tokens, extra=""):
            def run(ctx):
                lines = [json.dumps({"type": "user", "message": {"content": "hi"}}),
                         json.dumps({"type": "assistant", "isSidechain": True, "message": {"usage": {"input_tokens": 999999}}}),
                         json.dumps({"type": "assistant", "message": {"usage": {"input_tokens": tokens, "cache_read_input_tokens": 5}}}) + extra]
                ctx.write("t.jsonl", "\n".join(lines) + "\n")
            return run
        for name, tokens, cfg in (("warn", 250000, None), ("strong", 600000, None), ("below", 1000, None),
                                  ("percent", 90000, {"context": {"window_tokens": 100000, "warn_percent": 80, "strong_percent": 95}}),
                                  ("disabled", 600000, {"context": {"enabled": False}}),
                                  ("bool limit", 250000, {"context": {"warn_tokens": True}})):
            def setup(ctx, tokens=tokens, cfg=cfg):
                transcript(tokens)(ctx)
                if cfg is not None:
                    ctx.json(".workflow/workflow.config.json", cfg)
            steps = start(setup=setup) + [prompt("tiếp tục nhé", transcript_path=PROJECT_TOKEN + "/t.jsonl"),
                                          prompt("tiếp tục nữa", transcript_path=PROJECT_TOKEN + "/t.jsonl"),
                                          prompt("và nữa", transcript_path=PROJECT_TOKEN + "/t.json"),
                                          prompt("và nữa", transcript_path=PROJECT_TOKEN + "/missing.jsonl"), prompt("no path")]
            self.same("context " + name, steps, ["/compact"] if name in ("warn", "strong", "percent") else ())

        def compact(ctx):
            ctx.write("t.jsonl", json.dumps({"type": "assistant", "message": {"usage": {"input_tokens": 300000}}}) + "\n"
                      + json.dumps({"type": "system", "subtype": "compact_boundary"}) + "\n")
        self.same("context compact boundary", start(setup=compact) + [prompt("go on", transcript_path=PROJECT_TOKEN + "/t.jsonl")])

        def big(ctx):
            filler = json.dumps({"type": "user", "message": {"content": "x" * 5000}})
            body = "\n".join([filler] * 120 + [json.dumps({"type": "assistant", "message": {"usage": {"input_tokens": 260000}}})])
            ctx.write("t.jsonl", body + "\n")
        self.same("context long transcript", start(setup=big) + [prompt("go on", transcript_path=PROJECT_TOKEN + "/t.jsonl")], ["/compact"])

    def test_kb_fresh_at_start(self):
        def kb(ctx):
            ctx.json("kb.config.json", {})
        # in the 3.0 router kb_fresh_at_start can never speak (the item needs the kb plugin, and the line is skipped when the
        # kb plugin is present): both routers are silent here; the case keeps them equal if that is ever changed
        self.same("kb fresh no index", start(plugins=("q-flow", "q-code"), setup=kb))
        self.same("kb fresh kb present", start(setup=kb))
        self.same("kb fresh item off", start(plugins=("q-flow",), setup=lambda ctx: (kb(ctx), ctx.json("qkit.auto.json", {"items": {"kb-fresh": False}}, "home"))))
        self.same("kb fresh unreadable index", start(plugins=("q-flow",), setup=lambda ctx: (kb(ctx), ctx.write(".qkb/cache/index.sqlite3", "not a database"))))
        self.same("kb fresh with off item", start(plugins=("q-flow",), setup=lambda ctx: (kb(ctx), ctx.json("qkit.auto.json", {"items": {"debug": False}}, "home"))), ["8 / 9"])

    def test_clear_and_compact_reset(self):
        steps = start() + [tool("Write", file_path="out/a.md"), prompt("a"), prompt("b")] + start(source="clear") + [prompt("c"), prompt("d")]
        steps += start(source="compact") + [prompt("e")]
        self.same("clear compact", steps, mixed=True)

    def test_chat_command(self):
        steps = start() + [prompt("cho tôi xem trạng thái tự động"), prompt("bật tự động lại đi"), prompt("show the auto status"),
                           prompt("turn off auto"), prompt("tắt auto"), prompt("自動の状態を確認"), prompt("自動をオフ"), prompt("auto"),
                           prompt("xem trạng thái"), prompt("automatic"), prompt("auto-fix")]
        self.same("chat command", steps, ["status --json", "on|off"], mixed=True)
        self.same("chat command while disabled", start(setup=lambda ctx: ctx.json("qkit.auto.json", {"enabled": False}, "home"))
                  + [prompt("bật tự động lại đi"), prompt("Vẽ biểu đồ cột")], ["on|off"])

    # ------------------------------------------------------------ the design chain
    def test_design_chain_full(self):
        def docs(ctx):
            ctx.write("docs/module-dd-map.md")
        steps = start(setup=docs) + [
            prompt("Thiết kế BD cho module nhập liệu, có màn hình và csv"), tool("Read", file_path="data/in.csv"),
            prompt("ok, tiếp"), prompt("/q-kb:search naming"), prompt("/q-write:edit"), tool("Read", file_path="docs/template/BD_template.md"),
            tool("Skill", skill="q-design:diagram"), tool("Write", file_path="docs/BD_input.md"), tool("Write", file_path="figure.mmd"),
            prompt("thêm hình"), tool("Skill", skill="q-design:chart"), tool("Skill", skill="q-design:web"), tool("Write", file_path="ui/screen.html"),
            tool("Skill", skill="q-design:print", args="pdf"), tool("Edit", file_path="src/module.py"), tool("Edit", file_path="docs/DD_input.md"),
            prompt("gửi khách bản thiết kế"), tool("Skill", skill="q-review:design", args="light"), prompt("full pass"),
            tool("Skill", skill="q-review:design", args="full"), prompt("xong"), tool("Skill", skill="q-write:edit")]
        lines = self.same("design chain", steps, ["[thiết kế"], mixed=True)
        self.assertGreaterEqual(len([x for x in lines if "[thiết kế" in x]), 4)

    def test_design_chain_variants(self):
        variants = {
            "ui only": [prompt("thiết kế màn hình dashboard"), tool("Write", file_path="ui/a.html"), tool("Skill", skill="q-design:web"), prompt("ok")],
            "japanese": [prompt("基本設計書を書いて"), tool("Write", file_path="docs/基本設計.md"), prompt("次は"), prompt("次は")],
            "english": [prompt("write the spec of the login screen"), prompt("another"), tool("Bash", command="cat out/x.md"), prompt("again")],
            "idle closes": [prompt("thiết kế kiến trúc")] + [prompt("việc khác %d" % i) for i in range(12)],
            "skill with namespace": [prompt("thiết kế BD"), tool("Skill", skill="/q-kb:search"), tool("Skill", skill="q-kb:search", args=5),
                                     prompt("/q-kb:search again"), prompt("/"), prompt("/q-design:diagram x")],
            "reads and edits": [prompt("thiết kế DD module"), tool("Read", file_path="a.csv"), tool("Read", file_path="docs/template/x.md"),
                                tool("Edit", file_path="src/a.cpp"), tool("Edit", file_path="docs/DD_a.md"), tool("Read", file_path="b.xlsx")],
            "shell files": [prompt("spec of the report"), tool("Bash", command="python mk.py out/r.md", setup=lambda ctx: ctx.write("out/r.md")),
                            prompt("x"), tool("Bash", command="pytest", response={"exit_code": 1})],
            "two prompts same turn marker": [prompt("thiết kế BD"), prompt("viết báo cáo thiết kế"), prompt("vẽ sơ đồ thiết kế"), prompt("debug thiết kế")],
        }
        for name, extra in variants.items():
            self.same("chain " + name, start(setup=lambda ctx: ctx.write("docs/module-dd.md")) + extra)
        for name, plugins in (("no design plugin", ("q-kb", "q-write")), ("only flow", ("q-flow",)), ("none", ())):
            self.same("chain plugins " + name, start(plugins=plugins) + [prompt("thiết kế BD màn hình csv"), tool("Write", file_path="docs/BD_a.md"), prompt("ok")])
        steps = start() + [prompt("thiết kế BD"), tool("Write", file_path="docs/BD_a.md")] + start(source="compact") + [prompt("tiếp")]
        self.same("chain after compact", steps, ["thiết kế"])
        steps = start(setup=lambda ctx: ctx.json("qkit.auto.json", {"items": {"debug": False}}, "home")) + \
            [prompt("thiết kế BD"), tool("Write", file_path="docs/BD_a.md")] + \
            start(source="compact", setup=lambda ctx: ctx.json("qkit.auto.json", {"items": {"debug": False}}, "home")) + [prompt("tiếp")]
        self.same("chain after compact with item off", steps, ["thiết kế"])

    def test_python_in_process_equals_the_real_command(self):
        """The comparisons call the Python router inside this process; here it is shown to equal the real command
        (python -I -B auto.py hook ...) on a mixed session, so the baseline is the real Python router."""
        steps = start(setup=lambda ctx: ctx.json("kb.config.json", {})) + [
            prompt("Theo KB, quy tắc đặt tên là gì?"), prompt("Dịch bản này"), prompt("Vẽ biểu đồ"), prompt("auto status"),
            tool("Write", file_path="out/a.md"), prompt("tiếp"), tool("Bash", command="pytest", response={"exit_code": 1}),
            Step(ROUTER, raw=b"not json"), Step(ROUTER, raw=b""), prompt("trạng thái tự động", agent_id="x")]
        a = self.runners["py"].run(steps, "inproc-1")
        b = self.runners["pyproc"].run(steps, "inproc-1")
        for number, (x, y) in enumerate(zip(a, b)):
            self.assertEqual((x["out"], x["rc"], x["state"]), (y["out"], y["rc"], y["state"]), "step %d" % number)

    # ------------------------------------------------------------ races
    def test_two_routers_one_line(self):
        ctx = self.runners["go"].ctx
        ctx.reset()
        runner = self.runners["go"]
        for step in start():
            subprocess.run(runner.command(step, "go"), input=runner.payload(step, "race-1", 0), env=runner.env, cwd=ctx.project,
                           stdout=subprocess.PIPE, timeout=60)
        step = prompt("Vẽ biểu đồ cột")
        data = runner.payload(step, "race-1", 99)
        procs = [subprocess.Popen(runner.command(step, "go"), env=runner.env, cwd=ctx.project, stdin=subprocess.PIPE, stdout=subprocess.PIPE)
                 for _ in range(3)]
        outs = [p.communicate(data, timeout=60)[0] for p in procs]
        self.assertEqual(len([o for o in outs if o.strip()]), 1, outs)


class Pieces(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.exe = exe()

    def test_embedded_rules_equal_python(self):
        for name in ("auto.rules.json", "auto.chain.json"):
            with open(os.path.join(PLUGIN, "lib", "aiskills", name), "rb") as a, open(os.path.join(GO_DIR, "rules", name), "rb") as b:
                self.assertEqual(hashlib.sha256(a.read()).hexdigest(), hashlib.sha256(b.read()).hexdigest(), name + " differs from lib/aiskills (run go/build.ps1)")

    def norm_go(self, text):
        proc = subprocess.run([self.exe, "--norm"], input=text.encode("utf-8"), stdout=subprocess.PIPE, timeout=30)
        return proc.stdout.decode("utf-8")

    def test_norm_equals_python(self):
        rng = random.Random(20261214)
        marks = [chr(c) for c in list(range(0x300, 0x370)) + [0x323, 0x31b, 0x309, 0x3099, 0x309a, 0x5b4, 0x64b, 0x1e9b, 0x345]]
        pool = list("abcdeioux AEIOUĐđ-_.ßẞſΣσςİıǅǄﬁﬃKÅΩ") + [chr(c) for c in range(0x1ea0, 0x1efa)] + \
            list("グラフカガキギクゲ゛゜ｶﾞ") + ["가", "한", "ᄀ", "ᅡ", "ᆨ", " ", "　", "\U0001d15e", "\U0001f600", "ﬀ", "ǆ"]
        samples = ["Dịch", "tiếng Việt", "グラフ", "ﾌﾞ", "Ǆ", "STRASSE", "ΣΊΣΥΦΟΣ", "한글", "각"]
        for _ in range(400):
            samples.append("".join(rng.choice(pool + marks) for _ in range(rng.randint(1, 12))))
        text = "\x00".join(samples)
        want = [unicodedata.normalize("NFC", s).casefold() for s in samples]
        got = self.norm_go("\x00".join(samples)).split("\x00")
        self.assertEqual(len(got), len(want))
        for s, a, b in zip(samples, want, got):
            self.assertEqual(a, b, "norm of %r" % s)
        self.assertTrue(text)

    def run_selftest(self, *args, env=None):
        start_time = time.time()
        proc = subprocess.run([self.exe, "--selftest"] + list(args), stdout=subprocess.PIPE, stderr=subprocess.PIPE, env=env, timeout=30)
        return proc, time.time() - start_time

    def test_selftest(self):
        home = tempfile.mkdtemp(prefix="qcore-selftest-home-")
        private_tmp = tempfile.mkdtemp(prefix="qcore-selftest-tmp-")  # own TEMP: a parallel worker's selftest cannot show up in it
        try:
            env = dict(os.environ, CLAUDE_CONFIG_DIR=home, TEMP=private_tmp, TMP=private_tmp, TMPDIR=private_tmp)
            proc, seconds = self.run_selftest(env=env)
            self.assertEqual(proc.returncode, 0, proc.stdout)
            text = proc.stdout.decode("utf-8").strip()
            self.assertEqual(len(text.splitlines()), 1)
            self.assertTrue(text.startswith("selftest: OK "), text)
            self.assertTrue(text.endswith("(register ok, line ok, once ok, turn ok)"), text)
            self.assertLess(seconds, 2.0)
            self.assertEqual(os.listdir(home), [], "selftest wrote into the Claude home")
            self.assertEqual(os.listdir(private_tmp), [], "selftest left its temporary folder behind")
            proc, _ = self.run_selftest("--json", env=env)
            info = json.loads(proc.stdout.decode("utf-8"))
            self.assertEqual((info["ok"], info["schema"], info["detail"]), (True, 1, "register ok, line ok, once ok, turn ok"))
            self.assertEqual(list(info), ["schema", "ok", "ms", "detail"])
        finally:
            shutil.rmtree(home, ignore_errors=True)
            shutil.rmtree(private_tmp, ignore_errors=True)

    def test_selftest_reads_no_switch_file(self):
        home = tempfile.mkdtemp(prefix="qcore-selftest-home-")
        try:
            with open(os.path.join(home, "qkit.auto.json"), "w", encoding="utf-8") as handle:
                handle.write('{"enabled": false}')
            proc, _ = self.run_selftest(env=dict(os.environ, CLAUDE_CONFIG_DIR=home))
            self.assertEqual(proc.returncode, 0, proc.stdout)
            self.assertEqual(os.listdir(home), ["qkit.auto.json"])
        finally:
            shutil.rmtree(home, ignore_errors=True)

    def test_selftest_fails_when_the_temp_folder_is_unusable(self):
        home = tempfile.mkdtemp(prefix="qcore-selftest-home-")
        try:
            blocked = os.path.join(home, "not-a-folder")
            with open(blocked, "w") as handle:
                handle.write("x")
            env = dict(os.environ, TEMP=blocked, TMP=blocked, TMPDIR=blocked)
            proc, _ = self.run_selftest(env=env)
            self.assertEqual(proc.returncode, 1)
            lines = proc.stdout.decode("utf-8").strip().splitlines()
            self.assertEqual(len(lines), 1, lines)
            self.assertTrue(lines[0].startswith("selftest: FAIL"), lines)
        finally:
            shutil.rmtree(home, ignore_errors=True)

    def test_other_commands(self):
        proc = subprocess.run([self.exe], stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=30)
        self.assertEqual(proc.returncode, 2)
        proc = subprocess.run([self.exe, "status"], stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=30)
        self.assertEqual(proc.returncode, 2)
        proc = subprocess.run([self.exe, "--version"], stdout=subprocess.PIPE, timeout=30)
        self.assertEqual(proc.returncode, 0)
        self.assertIn(b"q-core router (go)", proc.stdout)
        proc = subprocess.run([self.exe, "hook", "--bogus", "--plugin"], input=b"{", stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=30)
        self.assertEqual((proc.returncode, proc.stdout), (0, b""))


def run_parallel(jobs, argv):
    """--jobs N: the tests spread over N worker processes (each with its own throw-away folder); process start is slow on
    a busy Windows machine, so this keeps the run short. With -f the first failing worker stops the others. Output and
    exit code are joined."""
    loader = unittest.TestLoader()
    ids = []
    for case in (Pieces, Compare):  # the quick pieces first: a broken router is found early
        ids.extend("%s.%s" % (case.__name__, name) for name in loader.getTestCaseNames(case))
    groups = [ids[i::jobs] for i in range(jobs)]
    work = tempfile.mkdtemp(prefix="qcore-jobs-")
    procs, handles = [], []
    try:
        for number, group in enumerate(groups):
            if group:
                handle = open(os.path.join(work, "w%d.txt" % number), "wb")
                handles.append(handle)
                env = dict(os.environ, Q_WORKER=str(number))
                proc = subprocess.Popen([sys.executable, "-I", "-B", os.path.abspath(__file__)] + argv + group, env=env,
                                        stdout=handle, stderr=subprocess.STDOUT)
                procs.append((number, handle, proc))
        code = 0
        while procs and not (code and "-f" in argv):
            time.sleep(0.5)
            for item in list(procs):
                if item[2].poll() is not None:
                    procs.remove(item)
                    code = code or item[2].returncode
        for number, handle, proc in procs:  # still running after a failure with -f
            proc.kill()
            proc.wait()
        for handle in handles:
            handle.close()
        for number, group in enumerate(groups):
            path = os.path.join(work, "w%d.txt" % number)
            if group and os.path.isfile(path):
                with open(path, "rb") as stream:
                    sys.stdout.write(stream.read().decode("utf-8", "replace"))
        return code
    finally:
        shutil.rmtree(work, ignore_errors=True)
        for number in range(jobs):  # a worker killed by -f did not clean its folder
            shutil.rmtree(os.path.join(tempfile.gettempdir(), "qcore-gotest-run%d" % number), ignore_errors=True)


if __name__ == "__main__":
    args = sys.argv[1:]
    if args[:1] == ["--jobs"]:
        sys.exit(run_parallel(int(args[1]), args[2:]))
    unittest.main(verbosity=2)
