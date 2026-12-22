"""test_agents.py - the Managed Agents runner (scripts/agents/ma_run.py, Q Kit 4.0.0), fully offline: plan (request
shape, same files -> same SHA-256), estimate (arithmetic on fixed prices, shipped price table), the four refusal
rules of run, a run through a fake transport (headers, order, session budget, hour limit, a call that needs a person),
the key-leak check (a canary key never reaches stdout, stderr, logs or files), the gate secret scan on the runner
files, and the sample project (tools/sample-project).

No test uses the network: urllib.request.urlopen and socket connect are replaced by a function that fails the test.
Red proof (LESSON-9): two mutated copies of the runner, one without masking and one without the approval check, are
caught by the same checks (RedProof).
Run: python -I -B tests/test_agents.py   (or tests/run_tests.py).
"""
import decimal
import importlib.util
import io
import json
import os
import shutil
import socket
import subprocess
import sys
import tempfile
import unittest
import urllib.error
import urllib.request
import uuid

HERE = os.path.dirname(os.path.abspath(__file__))
PLUGIN = os.path.dirname(HERE)
REPO = os.path.dirname(os.path.dirname(PLUGIN))
SCRIPTS = os.path.join(PLUGIN, "scripts")
MA_RUN = os.environ.get("QK_P34_MA_RUN") or os.path.join(SCRIPTS, "agents", "ma_run.py")
SAMPLE = os.path.join(REPO, "tools", "sample-project")
PRICES = os.path.join(PLUGIN, "config", "prices.json")
TEMPLATE = os.path.join(PLUGIN, "templates", "agents", "agent.example.json")
TMP_PREFIX = "qk-agents-"
KEY_ENV = "ANTHROPIC_API_KEY"
if SCRIPTS not in sys.path:
    sys.path.insert(0, SCRIPTS)
from cardflow import core  # noqa: E402


def load(path, name):
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


ma = load(MA_RUN, "qk_ma_run_under_test")


def canary():
    """A fresh fake key; built at run time so no file of the repo holds a key-shaped string."""
    return "QKCANARY" + uuid.uuid4().hex


def ant_shaped():
    return "sk-" + "ant-" + "api03-" + uuid.uuid4().hex + uuid.uuid4().hex


def rj(path):
    with open(path, encoding="utf-8") as handle:
        return json.load(handle)


def wj(path, data):
    with open(path, "w", encoding="utf-8", newline="\n") as handle:
        json.dump(data, handle, indent=2, ensure_ascii=False)


def no_network(*args, **kwargs):
    raise AssertionError("network use in an offline test")


class Answer(object):
    def __init__(self, status, body):
        self.status = status
        self._body = body if isinstance(body, bytes) else json.dumps(body).encode("utf-8")

    def read(self):
        return self._body


class FakeApi(object):
    """Fake transport: records every request, answers like the Managed Agents API."""

    def __init__(self, stop="end_turn", idle_after=2, error=None):
        self.requests = []
        self.stop, self.idle_after, self.error = stop, idle_after, error
        self.polls = 0

    def __call__(self, request, timeout):
        body = json.loads(request.data.decode("utf-8")) if request.data else None
        headers = dict((k.lower(), v) for k, v in request.header_items())
        path = request.full_url.replace("https://api.anthropic.com", "")
        self.requests.append({"method": request.get_method(), "path": path, "headers": headers, "body": body})
        if self.error and path.startswith(self.error[0]):
            raise urllib.error.HTTPError(request.full_url, self.error[1], "fake", {}, io.BytesIO(self.error[2]))
        if path == "/v1/environments":
            return Answer(200, {"id": "env_fake1"})
        if path == "/v1/agents":
            return Answer(200, {"id": "agent_fake1", "version": 1})
        if path == "/v1/sessions":
            return Answer(200, {"id": "sesn_fake1"})
        if request.get_method() == "POST":
            return Answer(200, {})
        self.polls += 1
        if self.polls < self.idle_after:
            return Answer(200, {"data": [{"id": "e%d" % self.polls, "type": "session.status_running"}],
                                "next_page": "p%d" % self.polls})
        return Answer(200, {"data": [
            {"id": "e8", "type": "agent.message", "content": [{"type": "text", "text": "=== FILE notes/report-intro.md"}]},
            {"id": "e9", "type": "session.usage", "usage": {"list_cost": "12"}},
            {"id": "e10", "type": "session.status_idle", "stop_reason": {"type": self.stop}}], "next_page": None})

    def steps(self):
        return [(r["method"], r["path"].split("?")[0]) for r in self.requests]


class Base(unittest.TestCase):
    def setUp(self):
        self._saved = (urllib.request.urlopen, socket.socket.connect)
        urllib.request.urlopen = no_network
        socket.socket.connect = no_network

    def tearDown(self):
        urllib.request.urlopen, socket.socket.connect = self._saved

    def project(self, enabled=False, **api):
        top = tempfile.TemporaryDirectory(prefix=TMP_PREFIX)
        self.addCleanup(top.cleanup)
        p = os.path.join(top.name, "Sample Proj テạ")
        shutil.copytree(SAMPLE, p)
        cfg_path = os.path.join(p, ".workflow", "workflow.config.json")
        cfg = rj(cfg_path)
        cfg["api"]["enabled"] = enabled
        cfg["api"].update(api)
        wj(cfg_path, cfg)
        return p

    def call(self, argv, p, environ=None, opener=None, module=None, extra=None, clock=None):
        module = module or ma
        out, err = io.StringIO(), io.StringIO()
        args = list(argv) + ["--root", p] + list(extra or [])
        code = module.main(args, opener=opener or self.forbidden_opener, environ=environ or {}, out=out, err=err,
                           sleep=lambda s: None, clock=clock or (lambda: 0.0))
        return code, out.getvalue(), err.getvalue()

    def forbidden_opener(self, request, timeout):
        raise AssertionError("opener called: %s %s" % (request.get_method(), request.full_url))

    def ready(self, p, module=None):
        for cmd in ("plan", "estimate"):
            code, out, err = self.call([cmd, "SAMPLE-1"], p, module=module)
            self.assertEqual(code, 0, err)
        return rj(os.path.join(p, ".workflow", "log", "agents", "SAMPLE-1.estimate.json"))

    def all_text(self, p):
        texts = []
        for base, _dirs, names in os.walk(p):
            for name in names:
                full = os.path.join(base, name)
                with open(full, "rb") as handle:
                    texts.append((os.path.relpath(full, p), handle.read().decode("utf-8", "replace")))
        return texts

    def leak_scan(self, module=None):
        """Every command with a canary key (two shapes); returns where the key was found (empty = no leak)."""
        found = []
        for key in (canary(), ant_shaped()):
            p = self.project(enabled=True)
            env = {KEY_ENV: key}
            outputs = []
            for argv, opener, approved in (
                    (["plan", "SAMPLE-1"], None, None), (["estimate", "SAMPLE-1"], None, None),
                    (["run", "SAMPLE-1"], None, None),                                  # refused: no approval
                    (["run", "SAMPLE-1"], None, "0.01"),                                # refused: below estimate
                    (["run", "SAMPLE-1"], FakeApi(), "9"),                              # a full run
                    (["run", "SAMPLE-1"], FakeApi(error=("/v1/sessions", 401, ("echo " + key).encode())), "9")):
                more = ["--approved-usd", approved] if approved else []
                code, out, err = self.call(argv, p, environ=env, opener=opener, module=module, extra=more)
                outputs.append(("%s %s output" % (" ".join(argv), approved), out + err))
            for where, text in outputs + self.all_text(p):
                if key in text:
                    found.append(where)
        return found


class Plan(Base):
    def test_plan_request_shape_and_no_network(self):
        p = self.project()
        code, out, err = self.call(["plan", "SAMPLE-1"], p)
        self.assertEqual(code, 0, err)
        self.assertIn("no network", out)
        saved = rj(os.path.join(p, ".workflow", "log", "agents", "SAMPLE-1.plan.json"))
        plan = saved["plan"]
        self.assertEqual([r["step"] for r in plan["requests"]], ["environment", "agent", "session", "message"])
        self.assertEqual([r["path"] for r in plan["requests"]],
                         ["/v1/environments", "/v1/agents", "/v1/sessions", "/v1/sessions/{session_id}/events"])
        self.assertEqual(plan["sessions"], 1, "one task = one session (CHOICE-8)")
        # SAMPLE-1: complete spec, no automatic check -> rule 6, default tier opus, effort medium
        self.assertEqual((plan["tier"], plan["effort"], plan["model"]), ("opus", "medium", "claude-opus-5-6"))
        agent = plan["requests"][1]["body"]
        self.assertEqual(agent["model"], {"id": "claude-opus-5-6", "effort": "medium"})
        web = dict((c["name"], c["enabled"]) for c in agent["tools"][0]["configs"])
        self.assertEqual(web, {"web_fetch": False, "web_search": False})
        session = plan["requests"][2]["body"]
        self.assertEqual(session["budget"]["max_list_cost"]["currency"], "USD")
        self.assertEqual(session["async_tools"], {"type": "disabled"})
        self.assertNotIn("multiagent", json.dumps(plan))
        text = plan["requests"][3]["body"]["events"][0]["content"][0]["text"]
        self.assertIn("SAMPLE-1", text)
        self.assertIn("notes/report-intro.md", text)
        self.assertIn("Tạo repo thử", text, "input file content is in the kickoff")
        self.assertEqual(plan["api"]["beta"], "managed-agents-2026-04-01")

    def test_same_files_same_plan_sha(self):
        p = self.project()
        shas = []
        for _ in range(2):
            self.assertEqual(self.call(["plan", "SAMPLE-1"], p)[0], 0)
            shas.append(rj(os.path.join(p, ".workflow", "log", "agents", "SAMPLE-1.plan.json"))["plan_sha256"])
        self.assertEqual(shas[0], shas[1])
        tpl = rj(TEMPLATE)
        tpl["tier"] = "haiku"
        os.makedirs(os.path.join(p, ".workflow", "agents"))
        wj(os.path.join(p, ".workflow", "agents", "agent.json"), tpl)
        code, out, err = self.call(["plan", "SAMPLE-1"], p)
        self.assertEqual(code, 0, err)
        self.assertIn("claude-haiku-5-5", out, "a project template wins over the example")
        self.assertNotEqual(rj(os.path.join(p, ".workflow", "log", "agents", "SAMPLE-1.plan.json"))["plan_sha256"],
                            shas[0])

    def test_changed_input_is_refused(self):
        p = self.project()
        with open(os.path.join(p, "notes", "todo-sample.md"), "a", encoding="utf-8") as handle:
            handle.write("- [ ] thêm\n")
        code, out, err = self.call(["plan", "SAMPLE-1"], p)
        self.assertEqual(code, 1)
        self.assertIn("SHA-256 differs", err)

    def test_bad_task_id_and_missing_task(self):
        p = self.project()
        self.assertIn("not valid", self.call(["plan", "../x"], p)[2])
        self.assertIn("not found", self.call(["plan", "NOPE-1"], p)[2])


class Estimate(Base):
    PRICES = {"checked_at": "2026-12-18", "session_hour_usd": 0.08,
              "models": {"claude-opus-5-5": {"input_per_mtok": 4, "output_per_mtok": 20},
                         "claude-haiku-5-5": {"input_per_mtok": 0.1, "output_per_mtok": 0.5,
                                              "long_context": {"over_prompt_tokens": 100000, "input_per_mtok": 0.5,
                                                               "output_per_mtok": 2.5}}},
              "estimate_defaults": {"turns": 2, "output_tokens_per_turn": 100, "chars_per_token": 3,
                                    "overhead_tokens": 0}}

    def test_arithmetic_with_fixed_prices(self):
        plan = {"task": "T", "model": "claude-opus-5-5", "sessions": 1, "prompt_chars": 3000}
        est = ma.estimate(plan, self.PRICES, 1, 2, 100)
        # prompt 1000 tokens; input 2*1000 + 100*2*1/2 = 2100; output 200
        self.assertEqual((est["prompt_tokens"], est["input_tokens"], est["output_tokens"]), (1000, 2100, 200))
        # tokens 2100*4/1e6 + 200*20/1e6 = 0.0124 -> 0.02 (rounded up); runtime 1 h * 0.08; total 0.0924 -> 0.10
        self.assertEqual((est["token_usd"], est["runtime_usd"], est["total_usd"]), ("0.02", "0.08", "0.10"))
        est = ma.estimate(plan, self.PRICES, 2.5, 2, 100)
        self.assertEqual(est["runtime_usd"], "0.20")

    def test_long_context_price(self):
        plan = {"task": "T", "model": "claude-haiku-5-5", "sessions": 1, "prompt_chars": 3 * 99000}
        short = ma.estimate(plan, self.PRICES, 1, 1, 100)
        self.assertFalse(short["long_context_price"])
        longer = ma.estimate(plan, self.PRICES, 1, 20, 1000)        # context grows past 100,000 tokens
        self.assertTrue(longer["long_context_price"])
        # 20*99000 + 1000*20*19/2 = 2,170,000 in; 20,000 out at 0.5 / 2.5 -> 1.085 + 0.05 = 1.135 -> 1.14
        self.assertEqual(longer["token_usd"], "1.14")

    def test_unknown_model_is_refused(self):
        with self.assertRaises(ma.Refused):
            ma.estimate({"task": "T", "model": "x", "sessions": 1, "prompt_chars": 1}, self.PRICES, 1, 1, 1)

    def test_shipped_price_table(self):
        data = rj(PRICES)
        self.assertEqual(data["checked_at"], "2026-12-22")
        self.assertEqual(data["session_hour_usd"], 0.08)
        self.assertIs(data["batch_applies"], False)
        want = {"claude-fable-5-2": (8, 40), "claude-opus-5-6": (4, 20), "claude-sonnet-5-6": (2, 10),
                "claude-haiku-5-5": (0.10, 0.50), "claude-opus-5-5": (4, 20), "claude-sonnet-5-5": (2, 10)}
        got = dict((k, (v["input_per_mtok"], v["output_per_mtok"])) for k, v in data["models"].items())
        self.assertEqual(got, want)
        models = rj(os.path.join(PLUGIN, "config", "models.json"))["models"]
        self.assertLessEqual(set(m["id"] for m in models), set(want), "every model of the tier table has a price")

    def test_cli_table_and_file(self):
        p = self.project()
        self.assertEqual(self.call(["plan", "SAMPLE-1"], p)[0], 0)
        code, out, err = self.call(["estimate", "SAMPLE-1"], p)
        self.assertEqual(code, 0, err)
        self.assertIn("| Total USD (to approve) |", out)
        est = rj(os.path.join(p, ".workflow", "log", "agents", "SAMPLE-1.estimate.json"))
        plan = rj(os.path.join(p, ".workflow", "log", "agents", "SAMPLE-1.plan.json"))
        self.assertEqual(est["plan_sha256"], plan["plan_sha256"])
        self.assertGreater(decimal.Decimal(est["total_usd"]), 0)
        code, out, err = self.call(["estimate", "SAMPLE-1", "--hours", "3"], p)
        self.assertIn("WARN session hours 3.0 > api.max_session_hours", out)

    def test_estimate_needs_untouched_plan(self):
        p = self.project()
        self.assertIn("run plan first", self.call(["estimate", "SAMPLE-1"], p)[2])
        self.assertEqual(self.call(["plan", "SAMPLE-1"], p)[0], 0)
        f = os.path.join(p, ".workflow", "log", "agents", "SAMPLE-1.plan.json")
        saved = rj(f)
        saved["plan"]["model"] = "claude-haiku-5-5"
        wj(f, saved)
        self.assertIn("edited by hand", self.call(["estimate", "SAMPLE-1"], p)[2])


class Refusals(Base):
    """Red tests of the four rules: each refusal exits 1, names the point and never calls the transport."""

    def refused(self, p, environ, approved="100", want=()):
        extra = ["--approved-usd", approved] if approved is not None else []
        code, out, err = self.call(["run", "SAMPLE-1"], p, environ=environ, extra=extra)
        self.assertEqual(code, 1, out + err)
        for text in want:
            self.assertIn(text, err)
        return err

    def test_not_enabled(self):
        p = self.project(enabled=False)
        self.ready(p)
        self.refused(p, {KEY_ENV: canary()}, want=["api.enabled is not true"])

    def test_no_key(self):
        p = self.project(enabled=True)
        self.ready(p)
        self.refused(p, {}, want=["variable ANTHROPIC_API_KEY is not set"])

    def test_no_approval_and_below_estimate(self):
        p = self.project(enabled=True)
        est = self.ready(p)
        self.refused(p, {KEY_ENV: canary()}, approved=None, want=["--approved-usd is missing"])
        low = str(decimal.Decimal(est["total_usd"]) - decimal.Decimal("0.01"))
        self.refused(p, {KEY_ENV: canary()}, approved=low, want=["is below the estimate"])
        self.refused(p, {KEY_ENV: canary()}, approved="-5", want=["positive amount"])
        self.refused(p, {KEY_ENV: canary()}, approved="nan", want=["positive amount"])

    def test_no_estimate_or_estimate_of_another_plan(self):
        p = self.project(enabled=True)
        self.refused(p, {KEY_ENV: canary()}, want=["no estimate"])
        self.ready(p)
        task = os.path.join(p, ".workflow", "tasks", "SAMPLE-1", "TASK.json")
        data = rj(task)
        data["title"] = data["title"] + " (sửa)"
        wj(task, data)
        self.refused(p, {KEY_ENV: canary()}, want=["estimate was made for another plan"])

    def test_over_the_caps(self):
        p = self.project(enabled=True)
        self.assertEqual(self.call(["plan", "SAMPLE-1"], p)[0], 0)
        self.assertEqual(self.call(["estimate", "SAMPLE-1", "--hours", "2"], p)[0], 0)
        self.refused(p, {KEY_ENV: canary()}, approved="1000", want=["session hours 2.0 > api.max_session_hours 1"])
        p = self.project(enabled=True, max_sessions=0)
        self.ready(p)
        self.refused(p, {KEY_ENV: canary()}, want=["sessions 1 > api.max_sessions 0"])

    def test_all_points_named_at_once(self):
        p = self.project(enabled=False)
        err = self.refused(p, {}, approved=None)
        for text in ("api.enabled is not true", "is not set", "--approved-usd is missing", "no estimate"):
            self.assertIn(text, err)

    def test_key_value_in_config_is_refused_unseen(self):
        value = ant_shaped()
        p = self.project(enabled=True, key_env=value)
        code, out, err = self.call(["plan", "SAMPLE-1"], p)
        self.assertEqual(code, 1)
        self.assertIn("must be the NAME of an environment variable", err)
        self.assertNotIn(value, out + err)


class Run(Base):
    def test_run_through_fake_transport(self):
        p = self.project(enabled=True)
        est = self.ready(p)
        key, fake = canary(), FakeApi()
        code, out, err = self.call(["run", "SAMPLE-1"], p, environ={KEY_ENV: key}, opener=fake,
                                   extra=["--approved-usd", "4.50"])
        self.assertEqual(code, 0, out + err)
        self.assertEqual(fake.steps()[:4], [("POST", "/v1/environments"), ("POST", "/v1/agents"),
                                            ("POST", "/v1/sessions"), ("POST", "/v1/sessions/sesn_fake1/events")])
        self.assertEqual(fake.steps()[4:], [("GET", "/v1/sessions/sesn_fake1/events")] * 2)
        self.assertTrue(fake.requests[5]["path"].endswith("?page=p1"), "next_page cursor followed")
        for r in fake.requests:
            self.assertEqual(r["headers"]["x-api-key"], key)
            self.assertEqual(r["headers"]["anthropic-beta"], "managed-agents-2026-04-01")
            self.assertEqual(r["headers"]["anthropic-version"], "2026-10-21")
        session = fake.requests[2]["body"]
        self.assertEqual(session["agent"], {"type": "agent", "id": "agent_fake1"})
        self.assertEqual(session["environment_id"], "env_fake1")
        self.assertEqual(session["budget"], {"type": "limit", "max_list_cost": {"amount": "450", "currency": "USD"}})
        self.assertGreaterEqual(decimal.Decimal("4.50"), decimal.Decimal(est["total_usd"]))
        record = rj(os.path.join(p, ".workflow", "log", "agents", "SAMPLE-1.run.json"))
        self.assertEqual(record["ids"], {"environment": "env_fake1", "agent": "agent_fake1", "session": "sesn_fake1"})
        self.assertEqual((record["status"], record["stop_reason"]), ("idle", "end_turn"))
        self.assertEqual(record["messages"], ["=== FILE notes/report-intro.md"])
        self.assertIn("OK: run SAMPLE-1 session sesn_fake1", out)
        self.assertNotIn("DELETE", [r["method"] for r in fake.requests], "nothing is deleted")

    def test_needs_a_person(self):
        p = self.project(enabled=True)
        self.ready(p)
        code, out, err = self.call(["run", "SAMPLE-1"], p, environ={KEY_ENV: canary()},
                                   opener=FakeApi(stop="requires_action"), extra=["--approved-usd", "9"])
        self.assertEqual(code, 3, out + err)
        self.assertIn("NEXT: the session needs a person (requires_action)", out)

    def test_hour_limit_sends_interrupt(self):
        p = self.project(enabled=True)
        self.ready(p)
        ticks = iter([0.0, 10.0, 3601.0])
        fake = FakeApi(idle_after=99)
        code, out, err = self.call(["run", "SAMPLE-1"], p, environ={KEY_ENV: canary()}, opener=fake,
                                   extra=["--approved-usd", "9"], clock=lambda: next(ticks))
        self.assertEqual(code, 3, out + err)
        last = fake.requests[-1]
        self.assertEqual((last["method"], last["body"]), ("POST", {"events": [{"type": "user.interrupt"}]}))
        self.assertEqual(rj(os.path.join(p, ".workflow", "log", "agents", "SAMPLE-1.run.json"))["stop_reason"],
                         "hour_limit")

    def test_http_error_is_reported_and_recorded(self):
        p = self.project(enabled=True)
        self.ready(p)
        fake = FakeApi(error=("/v1/agents", 400, b'{"error":{"message":"bad model"}}'))
        code, out, err = self.call(["run", "SAMPLE-1"], p, environ={KEY_ENV: canary()}, opener=fake,
                                   extra=["--approved-usd", "9"])
        self.assertEqual(code, 1)
        self.assertIn("HTTP 400", err)
        record = rj(os.path.join(p, ".workflow", "log", "agents", "SAMPLE-1.run.json"))
        self.assertEqual(record["ids"], {"environment": "env_fake1"})
        self.assertIn("bad model", record["error"])


class KeyLeak(Base):
    """Red test of the key: a canary in the key variable, every command run, every output and file scanned."""

    def test_canary_never_written_or_printed(self):
        self.assertEqual(self.leak_scan(), [])

    def test_canary_in_a_real_process(self):
        p = self.project(enabled=True)
        key = canary()
        env = dict(os.environ)
        env[KEY_ENV] = key
        texts = []
        for args in (["plan", "SAMPLE-1"], ["estimate", "SAMPLE-1"], ["run", "SAMPLE-1"],
                     ["run", "SAMPLE-1", "--approved-usd", "0.01"]):
            proc = subprocess.run([sys.executable, "-I", "-B", MA_RUN] + args + ["--root", p], env=env,
                                  stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=60)
            texts.append(proc.stdout.decode("utf-8", "replace") + proc.stderr.decode("utf-8", "replace"))
            self.assertEqual(proc.returncode, 1 if args[0] == "run" else 0, texts[-1])
        leaks = [w for w, t in self.all_text(p) if key in t] + [i for i, t in enumerate(texts) if key in t]
        self.assertEqual(leaks, [])
        log = os.path.join(p, ".workflow", "log", "agents", "ma_run.log")
        self.assertFalse(os.path.exists(log), "a refused run makes no request")


class GateScan(Base):
    FILES = [os.path.join(SCRIPTS, "agents"), os.path.join(PLUGIN, "templates", "agents"), PRICES]

    def test_runner_files_pass_the_gate_secret_scan(self):
        hits = []
        for item in self.FILES:
            paths = [item] if os.path.isfile(item) else [os.path.join(item, n) for n in sorted(os.listdir(item))]
            for path in paths:
                if os.path.isfile(path):
                    with open(path, encoding="utf-8") as handle:
                        hits += [(os.path.basename(path), line, rule)
                                 for line, rule in core.find_secrets_in_text(handle.read())]
        self.assertEqual(hits, [])

    def test_scan_finds_a_planted_key(self):
        self.assertTrue(core.find_secrets_in_text("x = " + ant_shaped()), "red: the scan itself works")

    def test_api_json_has_no_value_fields(self):
        data = rj(os.path.join(SCRIPTS, "agents", "api.json"))
        self.assertEqual(data["beta"], "managed-agents-2026-04-01")
        self.assertEqual(data["checked_at"], "2026-12-22")
        self.assertFalse([k for k in data if "key" in k.lower() and k != "_note"])


class Sample(Base):
    def test_sample_project_as_shipped(self):
        cfg = rj(os.path.join(SAMPLE, ".workflow", "workflow.config.json"))
        self.assertEqual((cfg["schema"], cfg["mode"], cfg["api"]["enabled"]), (3, "solo", False))
        task = rj(os.path.join(SAMPLE, ".workflow", "tasks", "SAMPLE-1", "TASK.json"))
        self.assertEqual(task["inputs"][0]["sha256"], ma.sha256_file(os.path.join(SAMPLE, "notes", "todo-sample.md")))
        self.assertFalse(os.path.exists(os.path.join(SAMPLE, ".workflow", "log")), "no test writes into the sample")
        for where, text in self.all_text(SAMPLE):
            self.assertEqual(core.find_secrets_in_text(text), [], where)
            self.assertNotIn(":\\", text, where)


class RedProof(Base):
    """LESSON-9: mutated copies of the runner fail the checks above."""

    def mutant(self, *changes):
        """A copy of scripts/, config/ and templates/agents/ (same layout) with ma_run.py changed."""
        top = tempfile.TemporaryDirectory(prefix=TMP_PREFIX)
        self.addCleanup(top.cleanup)
        shutil.copytree(SCRIPTS, os.path.join(top.name, "scripts"), ignore=shutil.ignore_patterns("__pycache__"))
        shutil.copytree(os.path.join(PLUGIN, "config"), os.path.join(top.name, "config"))
        shutil.copytree(os.path.join(PLUGIN, "templates", "agents"), os.path.join(top.name, "templates", "agents"))
        path = os.path.join(top.name, "scripts", "agents", "ma_run.py")
        with open(path, encoding="utf-8") as handle:
            text = handle.read()
        for old, new in changes:
            self.assertEqual(text.count(old), 1, "mutation point not found: %s" % old)
            text = text.replace(old, new)
        with open(path, "w", encoding="utf-8") as handle:
            handle.write(text)
        return load(path, "qk_ma_run_mutant_%s" % uuid.uuid4().hex[:8])

    def test_red_without_masking_the_leak_check_fails(self):
        mutant = self.mutant(("            text = text.replace(value, MASK)", "            pass"),
                             ("        return SECRET_TEXT_RE.sub(MASK, text)", "        return text"))
        found = self.leak_scan(module=mutant)
        self.assertTrue(found, "red: a runner that does not mask must leak the canary of the HTTP error")

    def test_red_without_the_approval_check_the_refusal_test_fails(self):
        mutant = self.mutant(("        elif approved is not None and approved < ",
                              "        elif False and approved is not None and approved < "))
        p = self.project(enabled=True)
        self.ready(p, module=mutant)
        fake = FakeApi()
        code, out, err = self.call(["run", "SAMPLE-1"], p, environ={KEY_ENV: canary()}, opener=fake,
                                   module=mutant, extra=["--approved-usd", "0.01"])
        self.assertEqual(code, 0, "red: without the check a run below the estimate goes through")
        self.assertTrue(fake.requests, "red: and it reaches the transport")


class ZzCleanup(unittest.TestCase):
    def test_no_temp_folder_left(self):
        left = [n for n in os.listdir(tempfile.gettempdir()) if n.startswith(TMP_PREFIX)]
        self.assertEqual(left, [])


if __name__ == "__main__":
    unittest.main(verbosity=1)
