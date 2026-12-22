#!/usr/bin/env python3
"""ma_run.py - run ONE task of the task protocol as ONE Claude Managed Agents session (Q Kit 4.0.0; beta API).

  python .workflow/scripts/agents/ma_run.py plan <ID> [--root DIR] [--agent FILE]
  python .workflow/scripts/agents/ma_run.py estimate <ID> [--root DIR] [--hours H] [--turns N] [--output-per-turn N]
  python .workflow/scripts/agents/ma_run.py run <ID> --approved-usd USD [--root DIR] [--poll-seconds S]

plan      builds every request from <tasks.dir>/<ID>/TASK.json + the agent template; writes
          <process_log>/agents/<ID>.plan.json; no network. The plan carries no time, so the same files give the same
          plan SHA-256.
estimate  cost table for that plan (sessions, session hours, tokens per model, USD) from prices.json; writes
          <process_log>/agents/<ID>.estimate.json; no network. The table is an upper bound: no cache discount.
run       the only command that uses the network. Refused (exit 1, every missing point named) unless:
            1. api.enabled is true;
            2. the variable named by api.key_env is set (only checked for presence; the value is never printed,
               logged or written);
            3. --approved-usd >= the estimate total, and the estimate was made for the plan the files give now
               (plan SHA-256 compared);
            4. sessions <= api.max_sessions and session hours <= api.max_session_hours.
          Then: create environment, agent, session (with a session budget = the approved amount, so the platform
          stops new model work at that list cost), send the task as one user.message, read events until the session
          is idle or terminated or the hour limit is reached (then user.interrupt). Writes
          <process_log>/agents/<ID>.run.json (IDs, status, stop reason, usage, the agent's messages). Nothing is
          deleted: the IDs let the owner archive or delete the resources.

One task = one session; no multiagent threads (DESIGN CHOICE-8). Standard library only (urllib). Tests inject a fake
transport through the opener parameter of main() (tests/test_agents.py); a real run is the owner's own action.
Exit codes: 0 done, 1 refused / error, 3 the session stopped and needs a person (tool confirmation, budget reached,
hour limit).
"""
import argparse
import datetime
import decimal
import hashlib
import json
import math
import os
import re
import sys
import time
import urllib.error
import urllib.request

HERE = os.path.dirname(os.path.abspath(__file__))
SCRIPTS = os.path.dirname(HERE)
PLUGIN = os.path.dirname(SCRIPTS)                       # plugins/q-flow in the source tree
if SCRIPTS not in sys.path:
    sys.path.insert(0, SCRIPTS)
from cardflow import tiers  # noqa: E402

CFG_REL = ".workflow/workflow.config.json"
API_FILE = os.path.join(HERE, "api.json")
EXIT_OK, EXIT_REFUSED, EXIT_NEEDS_PERSON = 0, 1, 3
PLAN_VERSION = 1
MAX_INPUT_BYTES = 200000                              # all inputs of one task, sent inside the kickoff message
ENV_NAME_RE = re.compile(r"^[A-Za-z_][A-Za-z0-9_]{0,63}$")
LOOKS_SECRET_RE = re.compile(r"(?i)^(?:sk-|xox|ghp_|gho_|AKIA|AIza|eyJ)")
SECRET_TEXT_RE = re.compile(r"\bsk-ant-[A-Za-z0-9_\-]{20,}|\bsk-[A-Za-z0-9]{32,}\b")
MASK = "[MASKED]"
API_DEFAULTS = {"enabled": False, "key_env": "ANTHROPIC_API_KEY", "max_sessions": 1, "max_session_hours": 1}


class Refused(Exception):
    """A rule says no; the message names what is missing, never a secret value."""


# ---------------------------------------------------------------- masking: every output line and file goes through it

class Masker(object):
    def __init__(self):
        self.values = []

    def add(self, value):
        if value and len(value) >= 4 and value not in self.values:
            self.values.append(value)

    def __call__(self, text):
        text = "%s" % (text,)
        for value in self.values:
            text = text.replace(value, MASK)
        return SECRET_TEXT_RE.sub(MASK, text)


MASKER = Masker()


def say(stream, text):
    stream.write(MASKER(text) + "\n")


def write_json(path, data):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    text = MASKER(json.dumps(data, indent=2, ensure_ascii=False, sort_keys=True)) + "\n"
    tmp = path + ".tmp"
    with open(tmp, "w", encoding="utf-8", newline="\n") as handle:
        handle.write(text)
    os.replace(tmp, path)


def append_log(path, line):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "a", encoding="utf-8", newline="\n") as handle:
        handle.write(MASKER("%s %s" % (utc_now(), line)) + "\n")


def read_json(path, what):
    try:
        with open(path, "rb") as handle:
            return json.loads(handle.read().decode("utf-8-sig"))
    except OSError:
        raise Refused("%s not found (%s)." % (what, path))
    except ValueError as exc:
        raise Refused("%s is not valid JSON (%s): %s." % (what, path, exc.__class__.__name__))


def utc_now():
    return datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")


def sha256_bytes(data):
    return hashlib.sha256(data).hexdigest()


def sha256_file(path):
    with open(path, "rb") as handle:
        return sha256_bytes(handle.read())


def canonical(obj):
    return json.dumps(obj, sort_keys=True, separators=(",", ":"), ensure_ascii=False).encode("utf-8")


# ---------------------------------------------------------------- project: config, api block, file lookup

class Project(object):
    def __init__(self, root, prices=None, agent=None):
        self.root = os.path.abspath(root or os.getcwd())
        cfg_path = os.path.join(self.root, CFG_REL)
        if not os.path.isfile(cfg_path):
            raise Refused("no Q Kit project here: %s is missing (use --root)." % CFG_REL)
        self.cfg = read_json(cfg_path, "config")
        if self.cfg.get("schema") != 3:
            raise Refused("config schema must be 3 (found %r); run the installer to upgrade it." % self.cfg.get("schema"))
        api = dict(API_DEFAULTS)
        if isinstance(self.cfg.get("api"), dict):
            api.update(self.cfg["api"])
        self.api = api
        key_env = api.get("key_env")
        # api.key_env holds the NAME of a variable. Something that looks like a key is refused without showing it.
        if not isinstance(key_env, str) or not ENV_NAME_RE.match(key_env) or LOOKS_SECRET_RE.match(key_env):
            if isinstance(key_env, str):
                MASKER.add(key_env)
            raise Refused("api.key_env must be the NAME of an environment variable (letters, digits, _), "
                          "never a key value; the value is not shown.")
        for name in ("max_sessions", "max_session_hours"):
            value = api.get(name)
            if isinstance(value, bool) or not isinstance(value, (int, float)) or value < 0:
                raise Refused("api.%s must be a number >= 0 (found %r)." % (name, value))
        tasks = self.cfg.get("tasks") if isinstance(self.cfg.get("tasks"), dict) else {}
        paths = self.cfg.get("paths") if isinstance(self.cfg.get("paths"), dict) else {}
        self.tasks_dir = self.join(tasks.get("dir") or ".workflow/tasks")
        self.out_dir = os.path.join(self.join(paths.get("process_log") or ".workflow/log"), "agents")
        self.prices_path = prices or self.first([".workflow/prices.json"], os.path.join(PLUGIN, "config", "prices.json"))
        self.agent_path = agent or self.first([".workflow/agents/agent.json"],
                                              os.path.join(PLUGIN, "templates", "agents", "agent.example.json"))
        t = self.cfg.get("tiers") if isinstance(self.cfg.get("tiers"), dict) else {}
        self.table_path = self.first([t.get("table") or ".workflow/models.json"],
                                     os.path.join(PLUGIN, "config", "models.json"))

    def join(self, rel):
        return os.path.normpath(os.path.join(self.root, rel))

    def first(self, project_rels, fallback):
        for rel in project_rels:
            full = self.join(rel)
            if os.path.isfile(full):
                return full
        return fallback

    def out(self, tid, kind):
        return os.path.join(self.out_dir, "%s.%s.json" % (tid, kind))

    def rel(self, path):
        return os.path.relpath(path, self.root).replace("\\", "/")


def load_api():
    data = read_json(API_FILE, "api.json")
    for name in ("base_url", "anthropic_version", "beta", "paths", "checked_at"):
        if not data.get(name):
            raise Refused("api.json has no %s." % name)
    return data


# ---------------------------------------------------------------- plan

def check_tid(tid):
    if not re.match(r"^[A-Za-z0-9][A-Za-z0-9._-]{0,63}$", tid or ""):
        raise Refused("task ID '%s' is not valid (letters, digits, . _ -)." % tid)
    return tid


def read_inputs(p, task):
    out, blocks, total = [], [], 0
    for item in task.get("inputs") or []:
        if not isinstance(item, dict) or not item.get("path"):
            raise Refused("TASK.json inputs: every entry needs a path.")
        rel = str(item["path"]).replace("\\", "/")
        full = p.join(rel)
        if not full.startswith(p.root + os.sep):
            raise Refused("TASK.json input %s is outside the project." % rel)
        if not os.path.isfile(full):
            raise Refused("TASK.json input %s: file not found." % rel)
        with open(full, "rb") as handle:
            data = handle.read()
        got = sha256_bytes(data)
        if item.get("sha256") and item["sha256"].lower() != got:
            raise Refused("TASK.json input %s: SHA-256 differs from the one recorded at task new." % rel)
        total += len(data)
        if total > MAX_INPUT_BYTES:
            raise Refused("inputs are larger than %d bytes; split the task or mount files yourself." % MAX_INPUT_BYTES)
        out.append({"path": rel, "sha256": got, "bytes": len(data)})
        blocks.append("--- %s (sha256 %s)\n%s" % (rel, got[:12], data.decode("utf-8", "replace")))
    return out, "\n\n".join(blocks) if blocks else "(no input files)"


def build_plan(p, tid, api):
    check_tid(tid)
    task_path = os.path.join(p.tasks_dir, tid, "TASK.json")
    task = read_json(task_path, "task %s" % tid)
    if task.get("id") != tid:
        raise Refused("TASK.json id is %r, not %s." % (task.get("id"), tid))
    template = read_json(p.agent_path, "agent template")
    for name in ("name", "system", "tools", "environment", "kickoff"):
        if not template.get(name):
            raise Refused("agent template %s has no %s." % (os.path.basename(p.agent_path), name))
    try:
        tier, effort, reason = tiers.pick(task.get("tier_inputs"), task.get("label"), p.cfg)
        if template.get("tier", "auto") != "auto":
            tier, reason = str(template["tier"]), "agent template tier"
        if template.get("effort", "auto") != "auto":
            effort = str(template["effort"])
        model, effort = tiers.resolve(tier, effort, tiers.load_table(p.table_path))
    except tiers.TierError as exc:
        raise Refused("tier / model table: %s." % exc)
    inputs, input_text = read_inputs(p, task)
    write_set = task.get("write_set") or []
    kickoff = template["kickoff"]
    for key, value in (("{id}", tid), ("{title}", task.get("title", "")), ("{done_when}", task.get("done_when", "")),
                       ("{write_set}", ", ".join(write_set) or "(none)"), ("{inputs}", input_text)):
        kickoff = kickoff.replace(key, "%s" % value)
    paths = api["paths"]
    agent_body = {"name": "%s %s" % (template["name"], tid), "model": {"id": model, "effort": effort},
                  "system": template["system"], "tools": template["tools"]}
    session = template.get("session") if isinstance(template.get("session"), dict) else {}
    session_body = {"agent": {"type": "agent", "id": "{agent_id}"}, "environment_id": "{environment_id}",
                    "title": "%s %s" % (tid, task.get("title", ""))[:200],
                    "async_tools": {"type": session.get("async_tools", "disabled")},
                    "budget": {"type": "limit", "max_list_cost": {"amount": "{approved_cents}", "currency": "USD"}}}
    requests = [
        {"step": "environment", "method": "POST", "path": paths["environments"], "body": template["environment"]},
        {"step": "agent", "method": "POST", "path": paths["agents"], "body": agent_body},
        {"step": "session", "method": "POST", "path": paths["sessions"], "body": session_body},
        {"step": "message", "method": "POST", "path": paths["events"],
         "body": {"events": [{"type": "user.message", "content": [{"type": "text", "text": kickoff}]}]}},
    ]
    plan = {"plan_version": PLAN_VERSION, "task": tid, "task_sha256": sha256_file(task_path),
            "tier": tier, "effort": effort, "model": model, "reason": reason, "inputs": inputs,
            "write_set": write_set, "sessions": 1,
            "template": {"file": os.path.basename(p.agent_path), "sha256": sha256_file(p.agent_path)},
            "api": {"base_url": api["base_url"], "anthropic_version": api["anthropic_version"], "beta": api["beta"],
                    "checked_at": api["checked_at"]},
            "prompt_chars": len(template["system"]) + len(kickoff), "requests": requests}
    return plan, sha256_bytes(canonical(plan))


def cmd_plan(p, a, out):
    api = load_api()
    plan, digest = build_plan(p, a.id, api)
    write_json(p.out(a.id, "plan"), {"plan_sha256": digest, "generated_at": utc_now(), "plan": plan})
    say(out, "OK: plan %s sha256 %s: 1 session, model %s effort %s (%s), %d input file(s), prompt %d chars; "
             "no network; file %s" % (a.id, digest[:12], plan["model"], plan["effort"], plan["reason"],
                                      len(plan["inputs"]), plan["prompt_chars"], p.rel(p.out(a.id, "plan"))))
    return EXIT_OK


# ---------------------------------------------------------------- estimate

def load_prices(path):
    data = read_json(path, "prices.json")
    if not isinstance(data.get("models"), dict) or not data["models"]:
        raise Refused("prices.json has no models.")
    for name in ("checked_at", "session_hour_usd", "estimate_defaults"):
        if name not in data:
            raise Refused("prices.json has no %s." % name)
    return data


def money(value):
    """USD rounded UP to the cent, as a Decimal."""
    return (decimal.Decimal(str(value))).quantize(decimal.Decimal("0.01"), rounding=decimal.ROUND_CEILING)


def estimate(plan, prices, hours, turns, out_per_turn):
    """The cost table of one plan. Upper bound: every turn re-reads the whole context (no cache discount)."""
    row = prices["models"].get(plan["model"])
    if not row:
        raise Refused("prices.json has no price for %s." % plan["model"])
    d = prices["estimate_defaults"]
    prompt_tokens = int(math.ceil(plan["prompt_chars"] / float(d["chars_per_token"]))) + int(d["overhead_tokens"])
    input_tokens = turns * prompt_tokens + out_per_turn * turns * (turns - 1) // 2
    output_tokens = turns * out_per_turn
    longest = prompt_tokens + (turns - 1) * out_per_turn
    rate = row
    long_row = row.get("long_context")
    if long_row and longest > long_row["over_prompt_tokens"]:
        rate = long_row
    token_usd = (decimal.Decimal(input_tokens) * decimal.Decimal(str(rate["input_per_mtok"])) +
                 decimal.Decimal(output_tokens) * decimal.Decimal(str(rate["output_per_mtok"]))) / 1000000
    runtime_usd = decimal.Decimal(plan["sessions"]) * decimal.Decimal(str(hours)) * \
        decimal.Decimal(str(prices["session_hour_usd"]))
    return {"task": plan["task"], "model": plan["model"], "sessions": plan["sessions"], "session_hours": hours,
            "turns": turns, "output_tokens_per_turn": out_per_turn, "prompt_tokens": prompt_tokens,
            "input_tokens": input_tokens, "output_tokens": output_tokens,
            "long_context_price": rate is not row,
            "token_usd": str(money(token_usd)), "runtime_usd": str(money(runtime_usd)),
            "total_usd": str(money(token_usd + runtime_usd)), "prices_checked_at": prices["checked_at"],
            "assumptions": ["upper bound: every turn re-reads the whole context, no cache discount",
                            "batch discount does not apply to Managed Agents",
                            "session runtime billed per session-hour at session_hour_usd"]}


def positive_int(text, name):
    try:
        value = int(text)
    except (TypeError, ValueError):
        raise Refused("%s must be a whole number." % name)
    if value < 1:
        raise Refused("%s must be 1 or more." % name)
    return value


def cmd_estimate(p, a, out):
    saved = read_json(p.out(a.id, "plan"), "plan of %s (run plan first)" % a.id)
    plan = saved.get("plan") or {}
    if sha256_bytes(canonical(plan)) != saved.get("plan_sha256"):
        raise Refused("plan file of %s was edited by hand; run plan again." % a.id)
    prices = load_prices(p.prices_path)
    d = prices["estimate_defaults"]
    hours = float(a.hours) if a.hours is not None else float(p.api["max_session_hours"])
    if hours <= 0:
        raise Refused("--hours must be more than 0.")
    turns = positive_int(a.turns if a.turns is not None else d["turns"], "--turns")
    per_turn = positive_int(a.output_per_turn if a.output_per_turn is not None else d["output_tokens_per_turn"],
                            "--output-per-turn")
    est = estimate(plan, prices, hours, turns, per_turn)
    est.update({"plan_sha256": saved["plan_sha256"], "generated_at": utc_now()})
    write_json(p.out(a.id, "estimate"), est)
    rows = [("Sessions", est["sessions"]), ("Session hours (each)", est["session_hours"]),
            ("Model", est["model"]), ("Turns (assumed)", est["turns"]),
            ("Input tokens (upper bound)", est["input_tokens"]), ("Output tokens", est["output_tokens"]),
            ("Tokens USD", est["token_usd"]), ("Session runtime USD", est["runtime_usd"]),
            ("Total USD (to approve)", est["total_usd"])]
    say(out, "| Item | Value |")
    say(out, "|---|---|")
    for name, value in rows:
        say(out, "| %s | %s |" % (name, value))
    warn = []
    if hours > float(p.api["max_session_hours"]):
        warn.append("session hours %s > api.max_session_hours %s" % (hours, p.api["max_session_hours"]))
    if est["sessions"] > p.api["max_sessions"]:
        warn.append("sessions %d > api.max_sessions %s" % (est["sessions"], p.api["max_sessions"]))
    for line in warn:
        say(out, "WARN %s: run will refuse" % line)
    say(out, "OK: estimate %s total %s USD for plan %s (prices of %s); no network; file %s" % (
        a.id, est["total_usd"], saved["plan_sha256"][:12], prices["checked_at"], p.rel(p.out(a.id, "estimate"))))
    return EXIT_OK


# ---------------------------------------------------------------- run: the four rules, then the network

def check_run(p, a, environ):
    """(plan, digest, estimate, approved, key) or Refused naming every missing point."""
    missing = []
    if p.api.get("enabled") is not True:
        missing.append("api.enabled is not true")
    key_env = p.api["key_env"]
    key = environ.get(key_env) or ""
    MASKER.add(key)
    if not key:
        missing.append("variable %s is not set" % key_env)
    approved = None
    if a.approved_usd is None:
        missing.append("--approved-usd is missing")
    else:
        try:
            approved = decimal.Decimal(str(a.approved_usd))
            if not approved.is_finite() or approved <= 0:
                raise decimal.InvalidOperation()
        except decimal.InvalidOperation:
            missing.append("--approved-usd must be a positive amount in USD")
            approved = None
    plan, digest = build_plan(p, a.id, load_api())
    est = None
    try:
        est = read_json(p.out(a.id, "estimate"), "estimate")
    except Refused:
        missing.append("no estimate for %s (run plan, then estimate)" % a.id)
    if est is not None:
        if est.get("plan_sha256") != digest:
            missing.append("estimate was made for another plan (files changed since); run plan and estimate again")
        elif approved is not None and approved < decimal.Decimal(str(est.get("total_usd"))):
            missing.append("--approved-usd %s is below the estimate %s USD" % (approved, est.get("total_usd")))
        if float(est.get("session_hours", 0)) > float(p.api["max_session_hours"]):
            missing.append("session hours %s > api.max_session_hours %s" % (est.get("session_hours"),
                                                                             p.api["max_session_hours"]))
    if plan["sessions"] > p.api["max_sessions"]:
        missing.append("sessions %d > api.max_sessions %s" % (plan["sessions"], p.api["max_sessions"]))
    if missing:
        raise Refused("run %s refused: %s." % (a.id, "; ".join(missing)))
    return plan, digest, est, approved, key


def default_opener(request, timeout):
    return urllib.request.urlopen(request, timeout=timeout)   # the only network call of this script


class Api(object):
    def __init__(self, api, key, opener, log):
        self.base = api["base_url"].rstrip("/")
        self.headers = {"content-type": "application/json", "anthropic-version": api["anthropic_version"],
                        "anthropic-beta": api["beta"]}
        self._key = key
        self.opener = opener
        self.timeout = api.get("timeout_seconds", 60)
        self.log = log

    def call(self, method, path, body=None):
        data = None if body is None else json.dumps(body, ensure_ascii=False).encode("utf-8")
        headers = dict(self.headers)
        headers["x-api-key"] = self._key
        request = urllib.request.Request(self.base + path, data=data, method=method, headers=headers)
        try:
            response = self.opener(request, self.timeout)
            status = getattr(response, "status", None) or response.getcode()
            text = response.read().decode("utf-8", "replace")
        except urllib.error.HTTPError as exc:
            status, text = exc.code, exc.read().decode("utf-8", "replace")
        except (urllib.error.URLError, OSError) as exc:
            self.log("%s %s -> no answer (%s)" % (method, path, exc.__class__.__name__))
            raise Refused("%s %s: no answer (%s)." % (method, path, exc.__class__.__name__))
        self.log("%s %s -> %s" % (method, path, status))
        if not 200 <= int(status) < 300:
            raise Refused("%s %s: HTTP %s: %s" % (method, path, status, MASKER(text)[:300].replace("\n", " ")))
        try:
            return json.loads(text) if text.strip() else {}
        except ValueError:
            raise Refused("%s %s: answer is not JSON." % (method, path))


def fill(obj, values):
    if isinstance(obj, dict):
        return dict((k, fill(v, values)) for k, v in obj.items())
    if isinstance(obj, list):
        return [fill(v, values) for v in obj]
    if isinstance(obj, str):
        for key, value in values.items():
            obj = obj.replace("{%s}" % key, value)
    return obj


def cmd_run(p, a, out, environ, opener, sleep, clock):
    plan, digest, est, approved, key = check_run(p, a, environ)
    api_def = load_api()
    log_path = os.path.join(p.out_dir, "ma_run.log")
    api = Api(api_def, key, opener, lambda line: append_log(log_path, "%s %s" % (a.id, line)))
    cents = int((approved * 100).to_integral_value(rounding=decimal.ROUND_FLOOR))
    values = {"approved_cents": str(cents)}
    record = {"task": a.id, "plan_sha256": digest, "approved_usd": str(approved), "estimate_usd": est["total_usd"],
              "model": plan["model"], "started_at": utc_now(), "ids": {}, "status": "", "stop_reason": "",
              "messages": [], "usage": None}
    run_path = p.out(a.id, "run")
    code = EXIT_REFUSED
    try:
        for req in plan["requests"]:
            if req["step"] == "message":
                path = req["path"].replace("{session_id}", values["session_id"])
            else:
                path = req["path"]
            answer = api.call(req["method"], path, fill(req["body"], values))
            if req["step"] in ("environment", "agent", "session"):
                if not answer.get("id"):
                    raise Refused("%s create gave no id." % req["step"])
                values["%s_id" % req["step"]] = answer["id"]
                record["ids"][req["step"]] = answer["id"]
        deadline = clock() + float(p.api["max_session_hours"]) * 3600
        events_path = api_def["paths"]["events"].replace("{session_id}", values["session_id"])
        page, seen = None, set()
        while True:
            answer = api.call("GET", events_path + ("?page=%s" % page if page else ""))
            for event in answer.get("data") or []:
                if event.get("id") in seen:
                    continue
                seen.add(event.get("id"))
                kind = event.get("type")
                if kind == "agent.message":
                    record["messages"].append("".join(b.get("text", "") for b in event.get("content") or []
                                                      if b.get("type") == "text"))
                elif kind == "session.usage":
                    record["usage"] = event.get("usage") or event
                elif kind in ("session.status_idle", "session.status_terminated"):
                    record["status"] = "terminated" if kind.endswith("terminated") else "idle"
                    record["stop_reason"] = ((event.get("stop_reason") or {}).get("type") or "")
            page = answer.get("next_page") or page
            if record["status"]:
                break
            if clock() >= deadline:
                api.call("POST", events_path, {"events": [{"type": "user.interrupt"}]})
                record["status"], record["stop_reason"] = "interrupted", "hour_limit"
                break
            sleep(a.poll_seconds)
        if record["status"] == "idle" and record["stop_reason"] == "end_turn":
            code = EXIT_OK
        elif record["status"] == "terminated":
            code = EXIT_REFUSED
        else:
            code = EXIT_NEEDS_PERSON
    except Refused as exc:
        record["error"] = "%s" % exc
        raise
    finally:
        record["ended_at"] = utc_now()
        write_json(run_path, record)
    say(out, "%s: run %s session %s status %s %s; %d message(s); budget %s USD; file %s" % (
        "OK" if code == EXIT_OK else "STOPPED", a.id, record["ids"].get("session", "-"), record["status"],
        record["stop_reason"] or "-", len(record["messages"]), approved, p.rel(run_path)))
    if code == EXIT_NEEDS_PERSON:
        say(out, "NEXT: the session needs a person (%s); open it in the Console." % (record["stop_reason"] or "-"))
    return code


# ---------------------------------------------------------------- command line

def parser():
    ap = argparse.ArgumentParser(prog="ma_run.py", description="Run one task as one Managed Agents session.")
    sub = ap.add_subparsers(dest="command")
    for name in ("plan", "estimate", "run"):
        s = sub.add_parser(name)
        s.add_argument("id")
        s.add_argument("--root")
        s.add_argument("--agent", help="agent template (default .workflow/agents/agent.json or the example)")
        s.add_argument("--prices", help="prices.json (default .workflow/prices.json or the plugin copy)")
        if name == "estimate":
            s.add_argument("--hours")
            s.add_argument("--turns")
            s.add_argument("--output-per-turn")
        if name == "run":
            s.add_argument("--approved-usd")
            s.add_argument("--poll-seconds", type=float, default=10.0)
    return ap


def main(argv=None, opener=None, environ=None, out=None, err=None, sleep=None, clock=None):
    out, err = out or sys.stdout, err or sys.stderr
    environ = os.environ if environ is None else environ
    a = parser().parse_args(argv)
    if not a.command:
        say(err, "usage: ma_run.py plan|estimate|run <ID> ... (see --help)")
        return EXIT_REFUSED
    try:
        p = Project(a.root, prices=a.prices, agent=a.agent)
        MASKER.add(environ.get(p.api["key_env"]) or "")
        if a.command == "plan":
            return cmd_plan(p, a, out)
        if a.command == "estimate":
            return cmd_estimate(p, a, out)
        return cmd_run(p, a, out, environ, opener or default_opener, sleep or time.sleep, clock or time.monotonic)
    except Refused as exc:
        say(err, "REFUSED: %s" % exc)
        return EXIT_REFUSED


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
