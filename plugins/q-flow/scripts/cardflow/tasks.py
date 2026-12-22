"""tasks.py - the task protocol of mode multi (Q Kit 4.0.0): several sessions, no fixed roles.

  python .workflow/scripts/flow.py task <command> [args]      (task <command> --help for its options)

One folder per task: <tasks.dir>/<ID>/ (default .workflow/tasks/<ID>/). Each file has ONE writer:
  TASK.json       the session that runs "task new" (once): id, title, part, write_set, inputs, done_when, label,
                  check_level, tier_inputs, card, created_at, created_by
  CLAIM.json      the session holding the task: worker, claim_token, claimed_at, lease_until, context_tokens,
                  reason, tier_wanted, effort_wanted, tier_used, model, checked (takeover), notes[]
  RESULT.json     the holder, at "done": files[] (path + sha256), check, choices[] (CHOICE-n: what, why, undo),
                  report (at most 2 lines), worker, done_at
  STOP.json       any session (usually the coordinating one): kind stop | cancel, reason, by, at
  DECISIONS.json  the coordinating session through "task decide" (cardflow/decisions.py):
                  {"task": ID, "decisions": [{"choice": "CHOICE-n", "verdict": "accept" | "reject", "by", "at"}]};
                  the last entry of a choice wins
  history/        the script: an old CLAIM.json (takeover, release) or a handled STOP.json (release)
Generated (never edited by hand): STATUS.md and status.json next to the tasks folder (default .workflow/).
Every command writes one line to <paths.process_log>/tasks.log; claim and done add one line to models.jsonl there.

State, read from the files only: OPEN (TASK only) -> CLAIMED (CLAIM, lease not over) -> EXPIRED (lease over) ->
DONE (RESULT; done checks the receipt for check_level light / full); STOPPED (STOP kind stop, until the holder
releases the task) and CANCELLED (STOP kind cancel, final).

Atomic claim: every command that writes takes ONE lock file <tasks.dir>/.lock (os.open O_CREAT | O_EXCL, atomic on
Windows and Linux); inside the lock it reads the state, checks write-set overlap with every held task, the
per-worker and total limits, then writes through a temporary file and os.replace. A lock older than 60 seconds is
an abandoned one: it is removed and logged. On different branches (cloud), commit CLAIM.json at once; when the push
is refused, pull and run claim again: the script then reports the task as held.
write_set: relative paths and folders only (no wildcards); overlap = one path is the other or starts with it plus
'/', after '\\' -> '/', './' and a trailing '/' are dropped; case-insensitive on Windows.
Fencing: renew, note, done and release need the claim_token printed by claim / takeover.
Times are UTC, written as YYYY-MM-DDTHH:MM:SSZ.

Exit codes: 0 done, 1 refused (one line "REFUSED: ..."), 4 a STOP is pending for the task (renew / note still
write; done is refused). Standard library only, Python 3.8+.
"""
import argparse
import datetime
import json
import os
import re
import sys
import time
import uuid

try:
    from . import core
except ImportError:                                   # loaded without its package
    _scripts = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
    if _scripts not in sys.path:
        sys.path.insert(0, _scripts)
    from cardflow import core

EXIT_OK, EXIT_REFUSED, EXIT_STOP = 0, 1, 4
STATES = ("OPEN", "CLAIMED", "EXPIRED", "DONE", "STOPPED", "CANCELLED")
HELD = ("CLAIMED", "EXPIRED", "STOPPED")              # a CLAIM.json that still counts (not released, not done)
CHECK_LEVELS = ("none", "light", "full")
RECEIPT_OK = ("PASS", "OK")
ID_RE = re.compile(r"^[A-Za-z0-9][A-Za-z0-9._\-]{0,63}$")
WORKER_RE = re.compile(r"^[A-Za-z0-9][A-Za-z0-9._ \-]{0,63}$")
CHOICE_RE = re.compile(r"^CHOICE-(\d{1,3})$", re.I)
WILDCARD = re.compile(r"[*?\[\]]")
HEX64 = re.compile(r"^[0-9a-fA-F]{64}$")
LOCK_NAME = ".lock"
LOCK_STALE_S = 60
LOCK_WAIT_S = 20.0
DEFAULTS = {"dir": ".workflow/tasks", "lease_minutes": 120, "max_active_per_worker": 1, "max_active_total": 0}
WARN_TOKENS = 200000
MAX_WAITING = 3
OLD_DAYS = 7
TIME_FMT = "%Y-%m-%dT%H:%M:%SZ"
HELP = """task new <ID> --title <t> --write-set <path> [--write-set ...] --done-when <t> [--part <t>]
         [--input <path>@<sha256|version> ...] [--check-level none|light|full] [--label <t>] [--card <card>]
         [--spec-complete] [--auto-check] [--irreversible] [--design-open] [--failed-rounds N] [--by <worker>]
task list [--open]
task claim <ID> --worker <label> --context <tokens|unknown> [--reason <t>] [--model <id>] [--tier <alias>]
task renew <ID> --token <claim_token>
task note <ID> --token <claim_token> --text <t>
task done <ID> --token <claim_token> --file <path> [--file ...] [--check <receipt.json>]
          [--choice "<what> | <why> | <undo>" ...] --report <t>
task release <ID> --token <claim_token>
task stop <ID> --reason <t> [--by <label>]          task cancel <ID> --reason <t> [--by <label>]
task takeover <ID> --worker <label> --context <tokens|unknown> --checked "<what was looked at>" [--reason <t>]
task status [--write]
task decide <ID> CHOICE-n accept|reject [--by <label>]   (cardflow/decisions.py)
task tier <ID>
Exit code 0 done, 1 refused, 4 a STOP is pending (see the lines STOP <ID>: <reason>)."""


class Stopped(Exception):
    """A STOP is pending: the command printed its line; exit code 4."""


# ---------------------------------------------------------------- time

def utc_now():
    return datetime.datetime.utcnow().replace(microsecond=0)


def fmt(when):
    return when.strftime(TIME_FMT)


def parse(text):
    """'YYYY-MM-DDTHH:MM:SSZ' (Z optional) -> naive UTC datetime, else None."""
    t = core.s(text).strip()
    if t.endswith("Z"):
        t = t[:-1]
    try:
        return datetime.datetime.strptime(t, "%Y-%m-%dT%H:%M:%S")
    except ValueError:
        return None


# ---------------------------------------------------------------- config

class Ctx(object):
    """The project, the task settings and the clock of one command."""

    def __init__(self, p, now=None):
        self.p = p
        self.now = now or utc_now()
        t = p.cfg.get("tasks") if isinstance(p.cfg.get("tasks"), dict) else {}
        rel = core.s(t.get("dir")) or DEFAULTS["dir"]
        rel = rel.replace("\\", "/").strip().strip("/")
        if not rel or ":" in rel or any(x in ("..", "") for x in rel.split("/")):
            core.refuse("%s: tasks.dir '%s' must be a plain relative path." % (core.CFG_REL, rel))
        self.rel = rel
        self.dir = core.join(p.root, rel)
        self.lease = self._int(t, "lease_minutes", positive=True)
        self.per_worker = self._int(t, "max_active_per_worker", positive=True)
        self.total = self._int(t, "max_active_total", positive=False)
        ctx = p.cfg.get("context") if isinstance(p.cfg.get("context"), dict) else {}
        self.warn_tokens = self._num(ctx.get("warn_tokens"), WARN_TOKENS, "context.warn_tokens")
        rep = p.get("report")
        self.max_waiting = int(self._num(core.prop(rep, "max_waiting_items"), MAX_WAITING,
                                         "report.max_waiting_items"))
        self.log_dir = p.path("process_log")
        self.out_dir = os.path.dirname(self.dir)

    def _int(self, group, key, positive):
        value = group.get(key)
        if value is None:
            return DEFAULTS[key]
        if isinstance(value, bool) or not isinstance(value, (int, float)) or value != int(value) or value < 0 or \
                (positive and value == 0):
            core.refuse("%s: tasks.%s must be a %s whole number (got %r)."
                        % (core.CFG_REL, key, "positive" if positive else "zero or positive", value))
        return int(value)

    @staticmethod
    def _num(value, default, name):
        if value is None:
            return default
        if isinstance(value, bool) or not isinstance(value, (int, float)) or value <= 0:
            core.refuse("%s: %s must be a positive number (got %r)." % (core.CFG_REL, name, value))
        return value

    def task_dir(self, tid):
        check_id(tid)
        return os.path.join(self.dir, tid)

    def lease_until(self):
        return fmt(self.now + datetime.timedelta(minutes=self.lease))


def check_id(tid):
    if not tid:
        core.refuse("the task ID is missing (letters, digits, . _ -; at most 64).")
    if not ID_RE.match(tid):
        core.refuse("task ID '%s' must be letters, digits, . _ - (at most 64, no space)." % tid)
    return tid


def check_worker(worker, what="--worker"):
    if not worker:
        core.refuse("%s is missing (a label you choose, e.g. the session name)." % what)
    if not WORKER_RE.match(worker):
        core.refuse("%s '%s' must be letters, digits, space . _ - (at most 64)." % (what, worker))
    core.assert_clean_text([worker])
    return worker


def parse_context(text, warn_tokens, reason):
    """--context: a whole number of tokens, or 'unknown'. Above context.warn_tokens only with --reason (L1)."""
    t = core.s(text).strip().lower()
    if not t:
        core.refuse("--context is missing: give the context size in tokens, or 'unknown'.")
    if t == "unknown":
        return "unknown"
    if not re.match(r"^\d{1,9}$", t):
        core.refuse("--context '%s' must be a whole number of tokens or 'unknown'." % text)
    n = int(t)
    if n > warn_tokens and not core.s(reason).strip():
        core.refuse("--context %d is above context.warn_tokens (%d): clear or compact first, or give --reason."
                    % (n, warn_tokens))
    return n


# ---------------------------------------------------------------- write sets

def norm_path(text):
    """A write-set or result path as compared: '/', no './', no trailing '/', lower case on Windows."""
    raw = core.s(text).strip().replace("\\", "/")
    while raw.startswith("./"):
        raw = raw[2:]
    raw = raw.rstrip("/")
    if not raw or raw == ".":
        core.refuse("an empty path in --write-set / --file.")
    if WILDCARD.search(raw):
        core.refuse("'%s': no wildcards in a write set; list the paths or folders (DESIGN CHOICE-2)." % text)
    if raw.startswith("/") or re.match(r"^[A-Za-z]:", raw) or ".." in raw.split("/") or "" in raw.split("/"):
        core.refuse("'%s' must be a plain path relative to the project root." % text)
    return raw.lower() if os.name == "nt" else raw


def overlaps(a, b):
    """Two normalised paths overlap when one is the other or a folder that holds it."""
    return a == b or a.startswith(b + "/") or b.startswith(a + "/")


def set_overlap(set_a, set_b):
    for a in set_a:
        for b in set_b:
            if overlaps(a, b):
                return a, b
    return None


def inside_set(path, write_set):
    return any(path == w or path.startswith(w + "/") for w in write_set)


# ---------------------------------------------------------------- files

def read_obj(path):
    if not os.path.isfile(path):
        return None
    data = core.parse_json_text(core.read_text(path), path)
    if not isinstance(data, dict):
        core.refuse("'%s' must hold a JSON object." % path)
    return data


def write_obj(path, data, new=False):
    core.write_text(path, core.to_json(data) + "\n", new=new)


class Task(object):
    """The files of one task folder and the state they give."""

    def __init__(self, ctx, tid):
        self.ctx = ctx
        self.id = tid
        self.dir = ctx.task_dir(tid)
        self.meta = read_obj(self.f("TASK.json"))
        if self.meta is None:
            return
        self.claim = read_obj(self.f("CLAIM.json"))
        self.result = read_obj(self.f("RESULT.json"))
        self.stop = read_obj(self.f("STOP.json"))
        self.decisions = read_obj(self.f("DECISIONS.json"))

    def f(self, name):
        return os.path.join(self.dir, name)

    @property
    def exists(self):
        return self.meta is not None

    def lease_end(self):
        return parse((self.claim or {}).get("lease_until"))

    def state(self):
        if self.stop and core.s(self.stop.get("kind")) == "cancel":
            return "CANCELLED"
        if self.result is not None:
            return "DONE"
        if self.stop:
            return "STOPPED"
        if self.claim is None:
            return "OPEN"
        end = self.lease_end()
        if end is None or end <= self.ctx.now:
            return "EXPIRED"
        return "CLAIMED"

    def write_set(self):
        return [norm_path(w) for w in (self.meta.get("write_set") or [])]

    def worker(self):
        return core.s((self.claim or {}).get("worker"))

    def history(self, name):
        """Move one file of the task into history/ under a name with the time (never overwrites)."""
        src = self.f(name)
        if not os.path.isfile(src):
            return ""
        hist = self.f("history")
        core.ensure_dir(hist)
        stem = name[:-5] if name.endswith(".json") else name
        base = "%s-%s" % (stem, self.ctx.now.strftime("%Y%m%dT%H%M%SZ"))
        target, n = os.path.join(hist, base + ".json"), 1
        while os.path.exists(target):
            n += 1
            target = os.path.join(hist, "%s-%d.json" % (base, n))
        os.replace(src, target)
        return os.path.basename(target)


def all_tasks(ctx):
    found = []
    for name in core.path_list("in", ctx.dir, directory=True):
        if not ID_RE.match(name):
            continue
        t = Task(ctx, name)
        if t.exists:
            found.append(t)
    return found


def load(ctx, tid):
    t = Task(ctx, check_id(tid))
    if not t.exists:
        core.refuse("task %s not found (%s/%s/TASK.json); see flow.py task list." % (tid, ctx.rel, tid))
    return t


def check_token(t, token):
    if t.claim is None:
        core.refuse("task %s is not held (state %s); claim it first." % (t.id, t.state()))
    if not token:
        core.refuse("--token is missing (the claim_token that claim / takeover printed).")
    if core.s(t.claim.get("claim_token")) != token:
        core.refuse("task %s: wrong token - the task was taken over or released; stop writing to it and run "
                    "flow.py task list." % t.id)


def stop_line(t):
    if not t.stop:
        return ""
    return "STOP %s: %s (%s by %s at %s)" % (t.id, core.one_line(t.stop.get("reason")), core.s(t.stop.get("kind")),
                                            core.s(t.stop.get("by")) or "-", core.s(t.stop.get("at")))


# ---------------------------------------------------------------- lock

class Lock(object):
    """The one lock of the tasks folder: created with O_CREAT | O_EXCL; an older lock than 60 s is removed."""

    def __init__(self, ctx, hold_ms=0):
        self.ctx = ctx
        self.path = os.path.join(ctx.dir, LOCK_NAME)
        self.fd = None
        self.hold_ms = hold_ms

    def pause(self):
        """Tests only (--hold-ms): wait between the checks and the write, the window a second process would use."""
        if self.hold_ms:
            time.sleep(self.hold_ms / 1000.0)

    def __enter__(self):
        core.ensure_dir(self.ctx.dir)
        deadline = time.time() + LOCK_WAIT_S
        while True:
            try:
                self.fd = os.open(self.path, os.O_CREAT | os.O_EXCL | os.O_WRONLY, 0o644)
                os.write(self.fd, ("%d %s\n" % (os.getpid(), fmt(utc_now()))).encode("ascii"))
                break
            except FileExistsError:
                try:
                    age = time.time() - os.path.getmtime(self.path)
                except OSError:
                    continue                                   # removed meanwhile: try again at once
                if age > LOCK_STALE_S:
                    try:
                        os.remove(self.path)
                        log(self.ctx, "lock", "-", "-", "removed an abandoned lock (%d s old)" % int(age))
                    except OSError:
                        pass
                    continue
                if time.time() > deadline:
                    core.refuse("the tasks folder is busy (%s held for %d s); try again." % (self.path, int(age)))
                time.sleep(0.05)
        return self

    def __exit__(self, *exc):
        try:
            os.close(self.fd)
        finally:
            try:
                os.remove(self.path)
            except OSError:
                pass
        return False


# ---------------------------------------------------------------- logs

def log(ctx, command, tid, worker, result):
    try:
        core.ensure_dir(ctx.log_dir)
        core.add_line(os.path.join(ctx.log_dir, "tasks.log"), "%s %s %s %s %s" % (
            fmt(ctx.now), command, tid or "-", (worker or "-").replace(" ", "_"), core.one_line(result)))
    except OSError as exc:
        core.warn("tasks.log not written (%s)" % exc.__class__.__name__)


def model_log(ctx, event, t, tier_wanted, tier_used, model):
    core.ensure_dir(ctx.log_dir)
    row = {"at": fmt(ctx.now), "event": event, "task": t.id, "tier_wanted": tier_wanted or "",
           "tier_used": tier_used or "", "model": model or ""}
    core.add_line(os.path.join(ctx.log_dir, "models.jsonl"), json.dumps(row, ensure_ascii=True, sort_keys=False))


# ---------------------------------------------------------------- tiers

def tiers_module():
    try:
        from . import tiers
    except ImportError:
        from cardflow import tiers
    return tiers


def model_table(ctx):
    """The model table (tiers.table, default .workflow/models.json) or None when absent / unusable."""
    tiers = tiers_module()
    t = ctx.p.cfg.get("tiers") if isinstance(ctx.p.cfg.get("tiers"), dict) else {}
    rel = core.s(t.get("table")) or ".workflow/models.json"
    full = core.join(ctx.p.root, rel)
    if not os.path.isfile(full):
        return None, "no model table (%s)" % rel
    try:
        return tiers.load_table(full), ""
    except tiers.TierError as exc:
        return None, str(exc)


def tier_of_model(table, model):
    if not table or not model:
        return ""
    for alias, row in table["models"].items():
        if row["id"] == model:
            return alias
    return ""


# ---------------------------------------------------------------- commands

def cmd_new(ctx, a):
    tid = check_id(a.id)
    missing = [name for name, value in (("--title", a.title), ("--write-set", a.write_set),
                                        ("--done-when", a.done_when)) if not value]
    if missing:
        core.refuse("task new %s: missing %s." % (tid, ", ".join(missing)))
    write_set, seen = [], set()
    for w in a.write_set:
        n = norm_path(w)
        if n not in seen:
            seen.add(n)
            write_set.append(core.s(w).strip().replace("\\", "/").rstrip("/") or n)
    inputs = []
    for item in a.input or []:
        path, sep, ver = core.s(item).rpartition("@")
        if not sep or not path.strip() or not ver.strip():
            core.refuse("--input '%s' must be <path>@<sha256 or version>." % item)
        rel = path.strip().replace("\\", "/")
        norm_path(rel)
        full = core.join(ctx.p.root, rel)
        if HEX64.match(ver.strip()):
            if not os.path.isfile(full):
                core.refuse("--input %s: file not found." % rel)
            got = core.sha256_file(full)
            if got.lower() != ver.strip().lower():
                core.refuse("--input %s: SHA-256 differs (file %s, given %s)." % (rel, core.short(got),
                                                                                  core.short(ver.strip())))
            inputs.append({"path": rel, "sha256": ver.strip().lower()})
        else:
            inputs.append({"path": rel, "version": ver.strip()})
    level = (a.check_level or "none").strip().lower()
    if level not in CHECK_LEVELS:
        core.refuse("--check-level '%s' must be none, light or full." % a.check_level)
    if a.failed_rounds < 0:
        core.refuse("--failed-rounds must be 0 or more.")
    if a.card and not core.CARD_RE.match(a.card):
        core.refuse("--card '%s' is not a card name (NNN-slug)." % a.card)
    by = check_worker(a.by, "--by") if a.by else ""
    core.assert_clean_text([a.title, a.part, a.done_when, a.label] + list(a.write_set))
    meta = {"id": tid, "title": core.one_line(a.title), "part": core.one_line(a.part),
            "write_set": write_set, "inputs": inputs, "done_when": core.one_line(a.done_when),
            "label": core.one_line(a.label), "check_level": level,
            "tier_inputs": {"spec_complete": bool(a.spec_complete), "auto_check": bool(a.auto_check),
                            "reversible": not a.irreversible, "design_open": bool(a.design_open),
                            "failed_rounds": int(a.failed_rounds)},
            "card": a.card or "", "created_at": fmt(ctx.now), "created_by": by}
    with Lock(ctx, a.hold_ms):
        d = ctx.task_dir(tid)
        if os.path.exists(d):
            core.refuse("task %s exists already (%s/%s); choose another ID." % (tid, ctx.rel, tid))
        os.makedirs(d)
        write_obj(os.path.join(d, "TASK.json"), meta, new=True)
    log(ctx, "new", tid, by, "OPEN")
    core.out("OK: task %s created (OPEN, %d path(s) in the write set, check %s)." % (tid, len(write_set), level))
    return EXIT_OK


def cmd_list(ctx, a):
    rows = all_tasks(ctx)
    shown = 0
    for t in rows:
        st = t.state()
        if a.open and st not in ("OPEN", "EXPIRED"):
            continue
        shown += 1
        left = ""
        if st in ("CLAIMED",):
            left = " lease %d min" % int((t.lease_end() - ctx.now).total_seconds() // 60)
        core.out("%-24s %-9s %-16s%s  %s" % (t.id, st, t.worker() or "-", left, core.s(t.meta.get("title"))))
    count = {}
    for t in rows:
        count[t.state()] = count.get(t.state(), 0) + 1
    core.out("tasks: %d shown, %d in all (%s)" % (shown, len(rows), ", ".join(
        "%s %d" % (s_, count[s_]) for s_ in STATES if s_ in count) or "none"))
    return EXIT_OK


def _guard_claim(ctx, t, worker):
    """Refusals shared by claim and takeover: write-set overlap, one task per worker, total limit."""
    mine = t.write_set()
    held = [o for o in all_tasks(ctx) if o.id != t.id and o.state() in HELD]
    for o in held:
        hit = set_overlap(mine, o.write_set())
        if hit:
            core.refuse("task %s: write set '%s' overlaps '%s' of task %s (%s by %s); wait, or pick another task."
                        % (t.id, hit[0], hit[1], o.id, o.state(), o.worker() or "-"))
    same = [o for o in held if o.worker().lower() == worker.lower() and o.state() != "EXPIRED"]
    if len(same) >= ctx.per_worker:
        core.refuse("worker %s already holds %s (tasks.max_active_per_worker %d); finish or release it first."
                    % (worker, ", ".join(o.id for o in same), ctx.per_worker))
    active = [o for o in held if o.state() != "EXPIRED"]
    if ctx.total and len(active) >= ctx.total:
        core.refuse("%d task(s) are held (tasks.max_active_total %d); wait for one to finish." % (len(active),
                                                                                                ctx.total))


def _new_claim(ctx, t, a, context, checked=""):
    tiers = tiers_module()
    try:
        tier, effort, _reason = tiers.pick(t.meta.get("tier_inputs"), t.meta.get("label"), ctx.p.cfg)
    except tiers.TierError as exc:
        core.refuse("task %s: TASK.json %s." % (t.id, exc))
    table, _note = model_table(ctx)
    model = core.s(a.model).strip()
    tier_used = core.s(a.tier).strip().lower() or tier_of_model(table, model)
    if tier_used and tier_used not in tiers.TIERS:
        core.refuse("--tier '%s' must be one of %s." % (a.tier, ", ".join(tiers.TIERS)))
    core.assert_clean_text([a.reason, model, checked])
    return {"worker": a.worker, "claim_token": uuid.uuid4().hex, "claimed_at": fmt(ctx.now),
            "lease_until": ctx.lease_until(), "context_tokens": context, "reason": core.one_line(a.reason),
            "tier_wanted": tier, "effort_wanted": effort, "tier_used": tier_used, "model": model,
            "checked": core.one_line(checked), "notes": []}


def cmd_claim(ctx, a):
    worker = check_worker(a.worker)
    context = parse_context(a.context, ctx.warn_tokens, a.reason)
    with Lock(ctx, a.hold_ms) as lock:
        t = load(ctx, a.id)
        st = t.state()
        if t.stop:
            core.refuse("task %s has a %s order (%s); it cannot be claimed." % (t.id, core.s(t.stop.get("kind")),
                                                                               core.one_line(t.stop.get("reason"))))
        if st == "EXPIRED":
            core.refuse("task %s is EXPIRED (held by %s until %s): use flow.py task takeover after checking the "
                        "holder's branch, PR and result files." % (t.id, t.worker(), core.s(t.claim.get(
                            "lease_until"))))
        if st != "OPEN":
            core.refuse("task %s is %s (worker %s); pick another task." % (t.id, st, t.worker() or "-"))
        _guard_claim(ctx, t, worker)
        claim = _new_claim(ctx, t, a, context)
        lock.pause()
        write_obj(t.f("CLAIM.json"), claim, new=True)
    model_log(ctx, "claim", t, claim["tier_wanted"], claim["tier_used"], claim["model"])
    log(ctx, "claim", t.id, worker, "CLAIMED until %s" % claim["lease_until"])
    core.out("OK: task %s claimed by %s until %s (tier %s / %s). TOKEN %s" % (
        t.id, worker, claim["lease_until"], claim["tier_wanted"], claim["effort_wanted"], claim["claim_token"]))
    return EXIT_OK


def _renew(ctx, t, text=""):
    claim = dict(t.claim)
    claim["lease_until"] = ctx.lease_until()
    if text:
        notes = list(claim.get("notes") or [])
        notes.append({"at": fmt(ctx.now), "text": core.one_line(text)})
        claim["notes"] = notes
    write_obj(t.f("CLAIM.json"), claim)
    return claim


def cmd_renew(ctx, a, text=""):
    with Lock(ctx, a.hold_ms):
        t = load(ctx, a.id)
        check_token(t, a.token)
        if t.state() in ("DONE", "CANCELLED"):
            core.refuse("task %s is %s; nothing to renew." % (t.id, t.state()))
        core.assert_clean_text([text])
        claim = _renew(ctx, t, text)
    what = "note" if text else "renew"
    log(ctx, what, t.id, t.worker(), "lease until %s" % claim["lease_until"])
    core.out("OK: task %s %s, lease until %s." % (t.id, "note written" if text else "renewed", claim["lease_until"]))
    if t.stop:
        core.out(stop_line(t))
        raise Stopped()
    return EXIT_OK


def cmd_note(ctx, a):
    if not core.s(a.text).strip():
        core.refuse("--text is missing (one line of progress).")
    return cmd_renew(ctx, a, a.text)


def _receipt_ok(ctx, rel):
    """--check: a JSON receipt with "result" PASS or OK (a gate.json qualifies). Returns the normalised path."""
    full = core.join(ctx.p.root, rel)
    if not os.path.isfile(full):
        core.refuse("--check %s: receipt not found." % rel)
    try:
        data = json.loads(core.read_text(full))
    except ValueError:
        core.refuse("--check %s: not a JSON receipt." % rel)
    result = core.s(data.get("result") if isinstance(data, dict) else "").strip().upper()
    if result not in RECEIPT_OK:
        core.refuse("--check %s: result is '%s', not PASS / OK; fix and check again." % (rel, result or "-"))
    return rel


def _choices(raw):
    found = []
    for n, text in enumerate(raw or [], 1):
        body = core.s(text).strip()
        m = re.match(r"^(CHOICE-\d{1,3})\s*:\s*(.*)$", body, re.I)
        cid = "CHOICE-%d" % n
        if m:
            cid, body = m.group(1).upper(), m.group(2)
        parts = [x.strip() for x in body.split("|")]
        names = ("what", "why", "undo")
        if len(parts) != 3 or not all(parts):
            missing = [names[i] for i in range(3) if i >= len(parts) or not parts[i]] or ["one '|' too many"]
            core.refuse("--choice '%s' must be \"<what> | <why> | <undo>\" (missing: %s)." % (text, ", ".join(missing)))
        if any(c["id"] == cid for c in found):
            core.refuse("--choice: %s given twice." % cid)
        found.append({"id": cid, "what": parts[0], "why": parts[1], "undo": parts[2]})
    return found


def cmd_done(ctx, a):
    report = core.s(a.report).strip()
    if not report:
        core.refuse("--report is missing (at most 2 lines).")
    if len(report.replace("\r\n", "\n").split("\n")) > 2:
        core.refuse("--report has more than 2 lines; put detail in a result file.")
    if not a.file:
        core.refuse("--file is missing (each result file, inside the write set).")
    choices = _choices(a.choice)
    core.assert_clean_text([report] + [c["what"] + c["why"] + c["undo"] for c in choices])
    with Lock(ctx, a.hold_ms):
        t = load(ctx, a.id)
        check_token(t, a.token)
        if t.stop:
            core.out(stop_line(t))
            core.out("REFUSED: task %s has a %s order; release it (or write the partial result with note)."
                     % (t.id, core.s(t.stop.get("kind"))))
            raise Stopped()
        if t.state() == "DONE":
            core.refuse("task %s is DONE already." % t.id)
        ws = t.write_set()
        files = []
        for f in a.file:
            n = norm_path(f)
            if not inside_set(n, ws):
                core.refuse("--file %s is outside the write set of task %s (%s)." % (f, t.id, ", ".join(ws)))
            rel = core.s(f).strip().replace("\\", "/")
            full = core.join(ctx.p.root, rel)
            if not os.path.isfile(full):
                core.refuse("--file %s: not found." % rel)
            files.append({"path": rel, "sha256": core.sha256_file(full)})
        level = core.s(t.meta.get("check_level")) or "none"
        check = "none"
        if a.check:
            check = _receipt_ok(ctx, core.s(a.check).strip().replace("\\", "/"))
        elif level != "none":
            core.refuse("task %s has check_level %s: give --check <receipt.json> (result PASS)." % (t.id, level))
        result = {"worker": t.worker(), "done_at": fmt(ctx.now), "files": files, "check": check,
                  "choices": choices, "report": report}
        write_obj(t.f("RESULT.json"), result, new=True)
    model_log(ctx, "done", t, core.s(t.claim.get("tier_wanted")), core.s(t.claim.get("tier_used")),
              core.s(t.claim.get("model")))
    log(ctx, "done", t.id, t.worker(), "DONE %d file(s), %d choice(s)" % (len(files), len(choices)))
    core.out("OK: task %s DONE (%d file(s), check %s, %d choice(s))." % (t.id, len(files), check, len(choices)))
    return EXIT_OK


def cmd_release(ctx, a):
    with Lock(ctx, a.hold_ms):
        t = load(ctx, a.id)
        check_token(t, a.token)
        if t.state() in ("DONE", "CANCELLED"):
            core.refuse("task %s is %s; it cannot be released." % (t.id, t.state()))
        worker = t.worker()
        old_claim = t.history("CLAIM.json")
        old_stop = t.history("STOP.json") if t.stop else ""
    log(ctx, "release", t.id, worker, "OPEN (%s%s)" % (old_claim, ", stop handled: " + old_stop if old_stop else ""))
    core.out("OK: task %s released (OPEN again%s)." % (t.id, "; the stop order is handled" if old_stop else ""))
    return EXIT_OK


def cmd_stop(ctx, a, kind):
    reason = core.s(a.reason).strip()
    if not reason:
        core.refuse("--reason is missing.")
    by = check_worker(a.by, "--by") if a.by else ""
    core.assert_clean_text([reason])
    with Lock(ctx, a.hold_ms):
        t = load(ctx, a.id)
        st = t.state()
        if st in ("DONE", "CANCELLED"):
            core.refuse("task %s is %s; nothing to %s." % (t.id, st, kind))
        if kind == "stop" and st == "OPEN":
            core.refuse("task %s is OPEN (nobody holds it); use cancel to withdraw it." % t.id)
        if kind == "stop" and t.stop:
            core.refuse("task %s has a %s order already." % (t.id, core.s(t.stop.get("kind"))))
        write_obj(t.f("STOP.json"), {"kind": kind, "reason": core.one_line(reason), "by": by, "at": fmt(ctx.now)})
    log(ctx, kind, t.id, by, reason)
    core.out("OK: task %s: %s order written; the holder sees it at the next renew / note / done." % (t.id, kind)
             if t.claim else "OK: task %s cancelled." % t.id)
    return EXIT_OK


def cmd_takeover(ctx, a):
    worker = check_worker(a.worker)
    context = parse_context(a.context, ctx.warn_tokens, a.reason)
    checked = core.s(a.checked).strip()
    if not checked:
        core.refuse("--checked is missing: say what you looked at (holder's branch, PR, result files).")
    with Lock(ctx, a.hold_ms):
        t = load(ctx, a.id)
        st = t.state()
        if st == "CANCELLED":
            core.refuse("task %s is CANCELLED." % t.id)
        if st != "EXPIRED" and not (st == "STOPPED" and t.lease_end() and t.lease_end() <= ctx.now):
            core.refuse("task %s is %s; only an EXPIRED task can be taken over." % (t.id, st))
        _guard_claim(ctx, t, worker)
        old_worker = t.worker()
        old = t.history("CLAIM.json")
        claim = _new_claim(ctx, t, a, context, checked)
        write_obj(t.f("CLAIM.json"), claim, new=True)
    model_log(ctx, "claim", t, claim["tier_wanted"], claim["tier_used"], claim["model"])
    log(ctx, "takeover", t.id, worker, "from %s (%s)" % (old_worker, old))
    core.out("OK: task %s taken over by %s from %s until %s. TOKEN %s" % (t.id, worker, old_worker,
                                                                        claim["lease_until"], claim["claim_token"]))
    if t.stop:
        core.out(stop_line(t))
        raise Stopped()
    return EXIT_OK


# ---------------------------------------------------------------- status

def decision_map(t):
    found = {}
    for d in (t.decisions or {}).get("decisions") or []:
        if isinstance(d, dict) and CHOICE_RE.match(core.s(d.get("choice"))):
            found[core.s(d.get("choice")).upper()] = core.s(d.get("verdict")).lower()
    return found


def build_status(ctx):
    tasks = all_tasks(ctx)
    rows, stops, decisions, waiting, old = [], [], [], [], []
    for t in tasks:
        st = t.state()
        end = t.lease_end()
        left = int((end - ctx.now).total_seconds() // 60) if end and st == "CLAIMED" else None
        rows.append({"id": t.id, "title": core.s(t.meta.get("title")), "state": st, "worker": t.worker(),
                     "lease_until": core.s((t.claim or {}).get("lease_until")), "lease_left_min": left,
                     "label": core.s(t.meta.get("label")), "check_level": core.s(t.meta.get("check_level")),
                     "card": core.s(t.meta.get("card")), "task_sha256": core.sha256_file(t.f("TASK.json"))})
        if t.stop and st != "CANCELLED":
            stops.append({"task": t.id, "kind": core.s(t.stop.get("kind")), "reason": core.s(t.stop.get("reason")),
                          "by": core.s(t.stop.get("by")), "at": core.s(t.stop.get("at"))})
        verdicts = decision_map(t)
        for c in (t.result or {}).get("choices") or []:
            cid = core.s(c.get("id")).upper()
            decisions.append({"task": t.id, "choice": cid, "what": core.s(c.get("what")),
                              "why": core.s(c.get("why")), "undo": core.s(c.get("undo")),
                              "verdict": verdicts.get(cid, "")})
            if cid not in verdicts:
                waiting.append("%s %s: accept or reject - %s" % (t.id, cid, core.s(c.get("what"))))
        if st == "EXPIRED":
            waiting.append("%s: lease over since %s (worker %s) - take over, or cancel"
                           % (t.id, core.s(t.claim.get("lease_until")), t.worker()))
        since = end if st == "EXPIRED" else (parse(t.meta.get("created_at")) if st == "OPEN" else None)
        if since is not None and (ctx.now - since).days >= OLD_DAYS:
            old.append({"task": t.id, "state": st, "days": (ctx.now - since).days})
    shown = [{"n": i + 1, "text": w} for i, w in enumerate(waiting[:ctx.max_waiting])]
    return {"generated_at": fmt(ctx.now), "tasks_dir": ctx.rel, "tasks": rows, "stops": stops,
            "decisions": decisions, "waiting": shown, "waiting_more": max(0, len(waiting) - len(shown)), "old": old}


def status_md(data):
    lines = ["# Tasks - status", "", "<!-- generated by flow.py task status --write at %s; do not edit -->"
             % data["generated_at"], "", "## Tasks", "",
             "| ID | State | Worker | Lease left | Title | TASK.json SHA-256 |", "|---|---|---|---|---|---|"]
    for r in data["tasks"]:
        left = "%d min" % r["lease_left_min"] if r["lease_left_min"] is not None else "-"
        lines.append("| %s | %s | %s | %s | %s | %s |" % (r["id"], r["state"], r["worker"] or "-", left,
                                                         r["title"].replace("|", "/"), r["task_sha256"][:12]))
    lines += ["", "## Stop orders not handled", ""]
    lines += ["- %s: %s - %s (by %s, %s)" % (x["task"], x["kind"], x["reason"], x["by"] or "-", x["at"])
              for x in data["stops"]] or ["- none"]
    lines += ["", "## Choices made alone", "", "| Task | Choice | What | Why | Undo | Accepted / rejected |",
              "|---|---|---|---|---|---|"]
    for d in data["decisions"]:
        lines.append("| %s | %s | %s | %s | %s | %s |" % (d["task"], d["choice"], d["what"].replace("|", "/"),
                                                         d["why"].replace("|", "/"), d["undo"].replace("|", "/"),
                                                         d["verdict"] or "waiting"))
    lines += ["", "## For the project owner", ""]
    lines += ["- #%d %s" % (w["n"], w["text"]) for w in data["waiting"]] or ["- nothing"]
    if data["waiting_more"]:
        lines.append("- and %d more (see status.json)" % data["waiting_more"])
    lines += ["", "## Waiting over %d days" % OLD_DAYS, ""]
    lines += ["- %s (%s, %d days)" % (o["task"], o["state"], o["days"]) for o in data["old"]] or ["- none"]
    return "\n".join(lines) + "\n"


def cmd_status(ctx, a):
    data = build_status(ctx)
    for x in data["stops"]:
        core.out("STOP %s: %s (%s)" % (x["task"], x["reason"], x["kind"]))
    for w in data["waiting"]:
        core.out("#%d %s" % (w["n"], w["text"]))
    count = {}
    for r in data["tasks"]:
        count[r["state"]] = count.get(r["state"], 0) + 1
    written = ""
    if a.write:
        with Lock(ctx, a.hold_ms):
            write_obj(os.path.join(ctx.out_dir, "status.json"), data)
            core.write_text(os.path.join(ctx.out_dir, "STATUS.md"), status_md(data))
        written = " - wrote %s/STATUS.md and status.json" % os.path.dirname(ctx.rel)
        log(ctx, "status", "-", "-", "written")
    core.out("status: %d task(s) (%s), %d stop order(s), %d item(s) for the owner%s" % (
        len(data["tasks"]), ", ".join("%s %d" % (k, count[k]) for k in STATES if k in count) or "none",
        len(data["stops"]), len(data["waiting"]) + data["waiting_more"], written))
    return EXIT_OK


def cmd_tier(ctx, a):
    tiers = tiers_module()
    t = load(ctx, a.id)
    table, note = model_table(ctx)
    try:
        line = tiers.describe(t.meta, ctx.p.cfg, table)
    except tiers.TierError as exc:
        core.refuse("task %s: %s." % (t.id, exc))
    full = tiers.check_tier(core.s(t.meta.get("check_level")))
    core.out("task %s: %s%s%s" % (t.id, line, "; check: %s / %s in a fresh context" % full if full else "",
                                  "; %s" % note if note else ""))
    return EXIT_OK


def cmd_decide(ctx, argv):
    try:
        try:
            from . import decisions
        except ImportError:
            from cardflow import decisions
    except ImportError:
        core.out("ERROR: task decide is not available yet (cardflow/decisions.py).")
        return EXIT_REFUSED
    return int(decisions.main(argv, ctx.p.root) or 0)


# ---------------------------------------------------------------- command line

class Parser(argparse.ArgumentParser):
    def error(self, message):
        raise core.CfError("REFUSED: %s (flow.py task --help)" % message)


def build_parser():
    p = Parser(prog="flow.py task", description=__doc__.split("\n\n")[0] + "\n\n" + HELP,
               formatter_class=argparse.RawDescriptionHelpFormatter, allow_abbrev=False)
    sub = p.add_subparsers(dest="cmd", metavar="<command>")

    def add(name, *ids):
        x = sub.add_parser(name, allow_abbrev=False, formatter_class=argparse.RawDescriptionHelpFormatter,
                           description=HELP)
        for i in ids:
            x.add_argument(i, nargs="?", default="")
        x.add_argument("--now", default="", help=argparse.SUPPRESS)              # tests only: UTC time
        x.add_argument("--hold-ms", dest="hold_ms", type=int, default=0, help=argparse.SUPPRESS)  # tests only
        return x
    x = add("new", "id")
    x.add_argument("--title", default="")
    x.add_argument("--part", default="")
    x.add_argument("--write-set", dest="write_set", action="append", default=[])
    x.add_argument("--input", action="append", default=[])
    x.add_argument("--done-when", dest="done_when", default="")
    x.add_argument("--check-level", dest="check_level", default="none")
    x.add_argument("--label", default="")
    x.add_argument("--card", default="")
    x.add_argument("--by", default="")
    for flag in ("spec-complete", "auto-check", "irreversible", "design-open"):
        x.add_argument("--" + flag, dest=flag.replace("-", "_"), action="store_true")
    x.add_argument("--failed-rounds", dest="failed_rounds", type=int, default=0)
    x = add("list")
    x.add_argument("--open", action="store_true")
    for name in ("claim", "takeover"):
        x = add(name, "id")
        x.add_argument("--worker", default="")
        x.add_argument("--context", default="")
        x.add_argument("--reason", default="")
        x.add_argument("--model", default="")
        x.add_argument("--tier", default="")
        if name == "takeover":
            x.add_argument("--checked", default="")
    for name in ("renew", "note", "release"):
        x = add(name, "id")
        x.add_argument("--token", default="")
        if name == "note":
            x.add_argument("--text", default="")
    x = add("done", "id")
    x.add_argument("--token", default="")
    x.add_argument("--file", action="append", default=[])
    x.add_argument("--check", default="")
    x.add_argument("--choice", action="append", default=[])
    x.add_argument("--report", default="")
    for name in ("stop", "cancel"):
        x = add(name, "id")
        x.add_argument("--reason", default="")
        x.add_argument("--by", default="")
    x = add("status")
    x.add_argument("--write", action="store_true")
    add("tier", "id")
    return p


COMMANDS = {"new": cmd_new, "list": cmd_list, "claim": cmd_claim, "renew": cmd_renew, "note": cmd_note,
            "done": cmd_done, "release": cmd_release, "takeover": cmd_takeover, "status": cmd_status,
            "tier": cmd_tier, "stop": lambda c, a: cmd_stop(c, a, "stop"),
            "cancel": lambda c, a: cmd_stop(c, a, "cancel")}


def main(argv, root):
    """flow.py task <command> ...: exit code 0 done, 1 refused, 4 a STOP is pending."""
    argv = list(argv)
    if not argv or argv[0] in ("-h", "--help"):
        core.out(HELP)
        return EXIT_OK if argv else EXIT_REFUSED
    try:
        if argv[0] == "decide":
            p = core.Project(root)
            return cmd_decide(Ctx(p), argv[1:])
        try:
            a = build_parser().parse_args(argv)
        except SystemExit as exc:                          # --help of a command
            return exc.code if isinstance(exc.code, int) else 0
        if not a.cmd:
            core.refuse("give a task command (flow.py task --help).")
        now = None
        if a.now:
            now = parse(a.now)
            if now is None:
                core.refuse("--now '%s' is not YYYY-MM-DDTHH:MM:SSZ." % a.now)
        ctx = Ctx(core.Project(root), now)
        return COMMANDS[a.cmd](ctx, a)
    except Stopped:
        return EXIT_STOP
    except core.CfError as exc:
        core.out(exc.message)
        return EXIT_REFUSED
    finally:
        sys.stdout.flush()
