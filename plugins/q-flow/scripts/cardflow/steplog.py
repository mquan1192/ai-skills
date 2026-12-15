"""steplog.py - process time log: named steps per task.

  start  <task> --step <CODE> --as <session title> [--type <task type>] [--model <model effort>] [--note <t>]
  end    <task> --step <CODE> [--as <session title>] [--result OK|NG|PARTIAL] [--note <t>]
  wait   <task> --note <what the owner must answer> [--as <session title>]
  resume <task> [--as <session title>] [--note <t>]
  report [<task>] [--type <type>] [--from yyyy-MM-dd] [--to yyyy-MM-dd] [--csv <path>]
  purge  [--days 90] --as <session title> [--dry-run]   (default: config steplog.purge_days, else 90)
<task> = T-ID (T-20260105-01), card (012-sample-card) or task folder (05_01-sample-task). Time comes from the local
clock only. One JSON line per event, append-only, to <process_log>/steps/<yyyy-MM>.jsonl:
{at, event, task, step, type, session, model, result, note}. Never prompt text or file contents.
"""
import datetime
import json
import os
import re
import time

from . import core
from .core import out, refuse

STEPS = ("INTAKE", "POLICY", "READ", "PLAN", "CONFIRM", "BUILD", "SELFCHECK", "QA", "FIX", "KB", "DELIVER", "CLEANUP",
         "OTHER")
RESULTS = ("OK", "NG", "PARTIAL")
TASK_RE = re.compile(r"^(T-\d{8}-\d{2,3}|\d{3}-[A-Za-z0-9][A-Za-z0-9-]*|\d{2}_\d{2}-[A-Za-z0-9][A-Za-z0-9-]*)$", re.I)
TYPE_RE = re.compile(r"^[a-z0-9][a-z0-9-]{0,39}$")
AT_FORMAT = "%Y-%m-%dT%H:%M:%S"
AT_RE = re.compile(r"^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}$")
ARROW = " > "
ORPHANS = ("end without start", "resume without wait", "start again while open", "wait while waiting")


# ---------------------------------------------------------------- input checks

def clean_text(name, value, limit):
    v = core.one_line(value)
    if len(v) > limit:
        refuse("--%s is longer than %d characters (the step log keeps short notes, never prompt text or file "
               "contents)." % (name, limit))
    hits = core.find_secrets_in_text(v)
    if hits:
        refuse("--%s looks like a secret or session ID (rule %s); the step log never carries them." % (name, hits[0][1]))
    return v


def task_key(t):
    if re.match(r"^[Tt]-\d", t):
        return t.upper()
    return t.lower()


def task_id(t):
    """One spelling per id - T-IDs upper case (T-20260105-01), card / task-folder names lower case."""
    if not t:
        refuse("<task> is required (T-ID, card NNN-slug or task folder DD_NN-slug).")
    if not TASK_RE.match(t):
        refuse("task '%s' is not a T-ID (T-YYYYMMDD-NN), card (NNN-slug) or task folder (DD_NN-slug)." % t)
    return task_key(t)


def alias_map(p):
    """card name / task-folder name -> T-ID, read from <cards>/*/CARD.md (front matter task: + zones) and
    <lead>/board.md (rows starting with a T-ID). An alias that points at two different T-IDs is not used."""
    pairs = []
    cards_dir = p.path("cards")
    folder_rx = re.compile(r"\d{4}-\d{2}/(\d{2}_\d{2}-[A-Za-z0-9][A-Za-z0-9-]*)/")
    for card in core.path_list("in", cards_dir, directory=True):
        if not re.match(r"^\d{3}-[A-Za-z0-9][A-Za-z0-9-]*$", card):
            continue
        f = os.path.join(cards_dir, card, "CARD.md")
        if not os.path.isfile(f):
            continue
        text = core.read_text(f)
        end = text.find("\n---", 3)
        if end < 0:
            continue
        fm = text[:end]
        m = re.search(r"(?m)^task:\s*([Tt]-\d{8}-\d{2,3})\b", fm, re.I)
        if not m:
            continue
        tid = m.group(1).upper()
        pairs.append((card.lower(), tid))
        for x in folder_rx.finditer(fm):
            pairs.append((x.group(1).lower(), tid))
    board = os.path.join(p.path("lead"), "board.md")
    if os.path.isfile(board):
        for line in core.read_text(board).replace("\r\n", "\n").split("\n"):
            m = re.match(r"^\|\s*([Tt]-\d{8}-\d{2,3})\s*\|", line)
            if not m:
                continue
            tid = m.group(1).upper()
            for x in folder_rx.finditer(line):
                pairs.append((x.group(1).lower(), tid))
            for x in re.finditer(r"(?i)card\s+`(\d{3}-[a-z0-9][a-z0-9-]*)`", line):
                pairs.append((x.group(1).lower(), tid))
    found, bad = {}, set()
    for alias, tid in pairs:
        if alias in bad:
            continue
        if alias in found and found[alias] != tid:
            del found[alias]
            bad.add(alias)
            continue
        found[alias] = tid
    return found


def resolve_task(t, amap):
    k = task_key(t)
    return amap.get(k, k) if amap is not None else k


def step_code(value):
    if not value:
        refuse("--step is required (%s)." % ", ".join(STEPS))
    u = value.upper()
    if u not in STEPS:
        refuse("unknown step code '%s' (allowed: %s)." % (value, ", ".join(STEPS)))
    return u


def to_day(value, name):
    if not re.match(r"^\d{4}-\d{2}-\d{2}$", value or ""):
        refuse("--%s '%s' is not a date yyyy-MM-dd." % (name, value))
    try:
        return datetime.datetime.strptime(value, "%Y-%m-%d")
    except ValueError:
        refuse("--%s '%s' is not a date yyyy-MM-dd." % (name, value))


def add_months(when, n):
    month = when.month - 1 + n
    year = when.year + month // 12
    month = month % 12 + 1
    days = [31, 29 if (year % 4 == 0 and (year % 100 != 0 or year % 400 == 0)) else 28, 31, 30, 31, 30, 31, 31, 30,
            31, 30, 31][month - 1]
    return when.replace(year=year, month=month, day=min(when.day, days))


# ---------------------------------------------------------------- JSON line writer / reader

def jstr(value):
    if value is None or value == "":
        return "null"
    parts = ['"']
    for ch in str(value):
        code = ord(ch)
        if ch == '"':
            parts.append('\\"')
        elif ch == "\\":
            parts.append("\\\\")
        elif code < 32:
            parts.append("\\u%04x" % code)
        else:
            parts.append(ch)
    parts.append('"')
    return "".join(parts)


def log_dir(p):
    return os.path.join(p.path("process_log"), "steps")


class Locked(object):
    """An exclusive lock on an open file (several sessions may append at the same moment); retried for ~1 s."""

    def __init__(self, handle):
        self.handle = handle

    def __enter__(self):
        for _ in range(40):
            try:
                _lock(self.handle, True)
                return self.handle
            except OSError:
                time.sleep(0.025)
        core.fail("could not lock '%s' (another writer holds it); nothing was changed - run it again."
                  % self.handle.name)

    def __exit__(self, *exc):
        try:
            _lock(self.handle, False)
        except OSError:
            pass


def _lock(handle, on):
    if os.name == "nt":
        import msvcrt
        pos = handle.tell()
        handle.seek(0)
        try:
            msvcrt.locking(handle.fileno(), msvcrt.LK_NBLCK if on else msvcrt.LK_UNLCK, 1)
        finally:
            handle.seek(pos)
    else:
        import fcntl
        fcntl.flock(handle.fileno(), (fcntl.LOCK_EX | fcntl.LOCK_NB) if on else fcntl.LOCK_UN)


def add_step_line(p, when, event):
    folder = log_dir(p)
    core.ensure_dir(folder)
    file = os.path.join(folder, when.strftime("%Y-%m") + ".jsonl")
    line = "{" + ",".join(jstr(k) + ":" + jstr(v) for k, v in event.items()) + "}"
    with open(file, "a+b") as handle:
        with Locked(handle):
            handle.seek(0, os.SEEK_END)
            if handle.tell() > 0:
                handle.seek(-1, os.SEEK_END)
                if handle.read(1) != b"\n":
                    handle.seek(0, os.SEEK_END)
                    handle.write(b"\n")
            handle.seek(0, os.SEEK_END)
            handle.write((line + "\n").encode("utf-8"))
            handle.flush()
    back = core.read_text(file)
    if ("\n" + line + "\n") not in ("\n" + back):
        core.fail("re-read of '%s' does not contain the line just written." % file)
    return file


def _get(obj, name):
    value = obj.get(name) if isinstance(obj, dict) else None
    return "" if value is None else str(value)


class Ev(object):
    """One step-log event (compared by identity)."""

    def __init__(self, **fields):
        self.__dict__.update(fields)


def read_events(p, from_day, to_day, amap, lg):
    """Reads <process_log>/steps/*.jsonl (only month files between from_day and to_day when given), file + line order;
    returns (events sorted by time, unreadable 'file:line' list)."""
    folder = log_dir(p)
    events, bad, seq = [], [], 0
    for name in core.path_list("in", folder, pattern="*.jsonl"):
        m = re.match(r"^(\d{4}-\d{2})\.jsonl$", name, re.I)
        if not m:
            continue
        if from_day is not None and m.group(1) < from_day.strftime("%Y-%m"):
            continue
        if to_day is not None and m.group(1) > to_day.strftime("%Y-%m"):
            continue
        text = core.read_text(os.path.join(folder, name))
        for no, line in enumerate(text.replace("\r\n", "\n").split("\n"), 1):
            if not line.strip():
                continue
            try:
                o = json.loads(line)
            except ValueError:
                o = None
            at = None
            if isinstance(o, dict) and AT_RE.match(_get(o, "at")):
                try:
                    at = datetime.datetime.strptime(_get(o, "at"), AT_FORMAT)
                except ValueError:
                    at = None
            ev = _get(o, "event") if at else ""
            src = "%s/steps/%s:%d" % (lg, name, no)
            if at is None or ev not in ("start", "end", "wait", "resume") or not _get(o, "task"):
                bad.append(src)
                continue
            seq += 1
            events.append(Ev(seq=seq, at=at, event=ev, task=resolve_task(_get(o, "task"), amap),
                             raw=task_key(_get(o, "task")), step=_get(o, "step"), type=_get(o, "type"),
                             session=_get(o, "session"), model=_get(o, "model"), result=_get(o, "result"),
                             note=_get(o, "note"), src=src, file=name, line=no, text=line))
    events.sort(key=lambda e: (e.at, e.seq))           # chronological; same second keeps the written order
    return events, bad


def pairs(events):
    """start/end (key task|STEP, matched by session) and wait/resume (key task). Never guesses: leftovers unpaired."""
    opened, wait_open = {}, {}
    steps, waits, unpaired = [], [], []
    for e in events:
        k = (e.task + "|" + e.step).upper()
        tk = e.task.upper()
        if e.event == "start":
            lst = opened.setdefault(k, [])
            if any(x.session.lower() == e.session.lower() for x in lst):
                unpaired.append(core.Rec(kind="start again while open", ev=e))
                continue
            lst.append(e)
        elif e.event == "end":
            cand = list(opened.get(k, []))
            if e.session:
                cand = [x for x in cand if x.session.lower() == e.session.lower()]
            if len(cand) != 1:
                unpaired.append(core.Rec(kind="end without start", ev=e))
                continue
            st = cand[0]
            opened[k].remove(st)
            steps.append(core.Rec(task=st.task, step=st.step, session=st.session, model=st.model, type=st.type,
                                  start=st.at, end=e.at, result=e.result, start_ev=st, end_ev=e))
        elif e.event == "wait":
            if tk in wait_open:
                unpaired.append(core.Rec(kind="wait while waiting", ev=e))
                continue
            wait_open[tk] = e
        else:
            if tk not in wait_open:
                unpaired.append(core.Rec(kind="resume without wait", ev=e))
                continue
            w = wait_open.pop(tk)
            waits.append(core.Rec(task=w.task, start=w.at, end=e.at, note=w.note, wait_ev=w, resume_ev=e))
    open_starts = []
    for lst in opened.values():
        for st in lst:
            open_starts.append(st)
            unpaired.append(core.Rec(kind="start without end", ev=st))
    for w in wait_open.values():
        unpaired.append(core.Rec(kind="wait without resume", ev=w))
    return core.Rec(steps=steps, waits=waits, unpaired=unpaired, open_starts=open_starts,
                    open_waits=list(wait_open.values()))


def minutes(a, b):
    return round((b - a).total_seconds() / 60.0, 1)


def fmt_min(m):
    return "%.1f" % m


def fmt_at(when):
    return when.strftime("%Y-%m-%d %H:%M")


def wait_in(waits, task, a, b):
    total = 0.0
    for w in waits:
        if w.task.lower() != task.lower():
            continue
        st = w.start if w.start > a else a
        en = w.end if w.end < b else b
        if en > st:
            total += (en - st).total_seconds() / 60.0
    return round(total, 1)


def cell(text):
    return "-" if not text else text.replace("|", "\\|")


def csv_field(text):
    text = text or ""
    if re.match(r"^[=+@\t\r-]", text):
        text = "'" + text                              # a cell Excel would read as a formula becomes text
    if re.search(r"[\",\r\n]", text):
        return '"' + text.replace('"', '""') + '"'
    return text


# ---------------------------------------------------------------- commands

def start(p, a, lg):
    t = task_id(a.task)
    code = step_code(a.step)
    if not a.as_:
        refuse("--as <session title> is required for start.")
    who = clean_text("as", a.as_, 60)
    ty = ""
    if a.type:
        if not TYPE_RE.match(a.type):
            refuse("--type '%s' must be a short lowercase slug (a-z 0-9 -, max 40)." % a.type)
        ty = a.type
    mo = clean_text("model", a.model, 40)
    no = clean_text("note", a.note, 300)
    if code == "OTHER" and not no:
        refuse("step OTHER needs --note (what the step is).")
    when = core.now()
    amap = alias_map(p)
    key = resolve_task(t, amap)
    pr = pairs(read_events(p, add_months(when, -1), when, amap, lg)[0])
    same = [x for x in pr.open_starts if x.task.lower() == key.lower() and x.step.lower() == code.lower()
            and x.session.lower() == who.lower()]
    if same:
        refuse("%s %s already started at %s by %s; end it first (end %s --step %s --result PARTIAL)."
               % (t, code, fmt_at(same[0].at), who, t, code))
    ev = _event(when, "start", t, code, ty, who, mo, "", no)
    f = add_step_line(p, when, ev)
    out("OK: start %s%s %s %s (%s) -> %s/steps/%s" % (t, " (= %s)" % key if key != t else "", code, fmt_at(when), who,
                                                     lg, os.path.basename(f)))
    return 0


def _event(when, name, task, step, ty, session, model, result, note):
    return {"at": when.strftime(AT_FORMAT), "event": name, "task": task, "step": step, "type": ty, "session": session,
            "model": model, "result": result, "note": note}


def end(p, a, lg):
    t = task_id(a.task)
    code = step_code(a.step)
    res = "OK"
    if a.result:
        res = a.result.upper()
        if res not in RESULTS:
            refuse("--result '%s' (allowed: %s)." % (a.result, ", ".join(RESULTS)))
    who = clean_text("as", a.as_, 60)
    no = clean_text("note", a.note, 300)
    when = core.now()
    amap = alias_map(p)
    key = resolve_task(t, amap)
    pr = pairs(read_events(p, add_months(when, -1), when, amap, lg)[0])
    cand = [x for x in pr.open_starts if x.task.lower() == key.lower() and x.step.lower() == code.lower()]
    if who:
        cand = [x for x in cand if x.session.lower() == who.lower()]
    if not cand:
        refuse("no open start for %s %s%s (start it first; nothing is guessed)." % (t, code, " by " + who if who else ""))
    if len(cand) > 1:
        refuse("%d open starts for %s %s (%s); give --as <session title>." % (len(cand), t, code,
                                                                             ", ".join(x.session for x in cand)))
    st = cand[0]
    add_step_line(p, when, _event(when, "end", t, code, st.type, st.session, st.model, res, no))
    done = list(pr.waits) + [core.Rec(task=w.task, start=w.at, end=when) for w in pr.open_waits]
    wm = wait_in(done, key, st.at, when)
    out("OK: end %s %s %s %s - %s min (waiting %s min)" % (t, code, res, fmt_at(when), fmt_min(minutes(st.at, when)),
                                                          fmt_min(wm)))
    return 0


def wait(p, a, lg, resume):
    t = task_id(a.task)
    who = clean_text("as", a.as_, 60)
    no = clean_text("note", a.note, 300)
    if not resume and not no:
        refuse("wait needs --note (what the owner must answer).")
    when = core.now()
    amap = alias_map(p)
    key = resolve_task(t, amap)
    pr = pairs(read_events(p, add_months(when, -1), when, amap, lg)[0])
    w = [x for x in pr.open_waits if x.task.lower() == key.lower()]
    if not resume and w:
        refuse("%s is already waiting since %s; resume it first." % (t, fmt_at(w[0].at)))
    if resume and not w:
        refuse("%s is not waiting (no open wait)." % t)
    add_step_line(p, when, _event(when, "resume" if resume else "wait", t, "", "", who, "", "", no))
    if resume:
        out("OK: resume %s %s - waited %s min" % (t, fmt_at(when), fmt_min(minutes(w[0].at, when))))
    else:
        out("OK: wait %s %s" % (t, fmt_at(when)))
    return 0


def report(p, a, lg):
    from_day = to_day(a.from_, "from") if a.from_ else None
    till = to_day(a.to, "to") if a.to else None
    if a.type and not TYPE_RE.match(a.type):
        refuse("--type '%s' must be a short lowercase slug." % a.type)
    amap = alias_map(p)
    tf = resolve_task(task_id(a.task), amap) if a.task else ""
    # read one month more on each side so pairs across a month edge stay whole; filter after pairing
    events, bad = read_events(p, add_months(from_day, -1) if from_day else None,
                              add_months(till, 1) if till else None, amap, lg)
    pr = pairs(events)
    task_type = {}
    for e in events:
        if e.event == "start" and e.type and e.task.upper() not in task_type:
            task_type[e.task.upper()] = e.type

    def type_of(task):
        return task_type.get(task.upper(), "")

    def keep(task, at):
        if tf and task.lower() != tf.lower():
            return False
        if a.type and type_of(task) != a.type:
            return False
        if from_day is not None and at < from_day:
            return False
        if till is not None and at >= till + datetime.timedelta(days=1):
            return False
        return True

    rows = [x for x in pr.steps if keep(x.task, x.start)]
    un = [u for u in pr.unpaired if keep(u.ev.task, u.ev.at)]
    if a.csv:
        path = os.path.abspath(a.csv)
        if os.path.exists(path):
            refuse("'%s' exists; choose a new file name (report never overwrites)." % path)
        text = "task,type,step,session,model,start,end,minutes,waiting_minutes,result\r\n"
        for x in rows:
            fields = [x.task, type_of(x.task), x.step, x.session, x.model, fmt_at(x.start), fmt_at(x.end),
                      fmt_min(minutes(x.start, x.end)), fmt_min(wait_in(pr.waits, x.task, x.start, x.end)), x.result]
            text += ",".join(csv_field(f) for f in fields) + "\r\n"
        with open(path, "xb") as handle:                # BOM: Excel opens it as UTF-8
            handle.write(b"\xef\xbb\xbf" + text.encode("utf-8"))
        out("OK: CSV %d step row(s) -> %s" % (len(rows), path))
        if un or bad:
            out("note: %d unpaired event(s), %d unreadable line(s) - not in the CSV; run report without --csv to list "
                "them." % (len(un), len(bad)))
        return 0
    filt = []
    if a.task:
        filt.append("task " + a.task)
    if a.type:
        filt.append("type " + a.type)
    if a.from_:
        filt.append("from " + a.from_)
    if a.to:
        filt.append("to " + a.to)
    out("# Step log report%s" % (" (" + ", ".join(filt) + ")" if filt else ""))
    out("")
    out("## Steps")
    out("")
    out("| Task | Type | Step | Session | Start | End | Minutes | Waiting min | Result |")
    out("|---|---|---|---|---|---|---:|---:|---|")
    for x in rows:
        out("| %s | %s | %s | %s | %s | %s | %s | %s | %s |" % (
            cell(x.task), cell(type_of(x.task)), x.step, cell(x.session), fmt_at(x.start), fmt_at(x.end),
            fmt_min(minutes(x.start, x.end)), fmt_min(wait_in(pr.waits, x.task, x.start, x.end)), cell(x.result)))
    if not rows:
        out("| - | - | - | - | - | - | - | - | - |")
    out("")
    out("## Per task")
    out("")
    out("| Task | Type | Steps | First start | Last end | Span min | Step min (sum) | Waiting min | Work min (span - "
        "waiting) |")
    out("|---|---|---:|---|---|---:|---:|---:|---:|")
    tasks = []
    for x in rows:
        if not any(t.lower() == x.task.lower() for t in tasks):
            tasks.append(x.task)
    for tk in tasks:
        tr = [x for x in rows if x.task.lower() == tk.lower()]
        first = min(x.start for x in tr)
        last = max(x.end for x in tr)
        total = sum(minutes(x.start, x.end) for x in tr)
        span = minutes(first, last)
        wm = wait_in(pr.waits, tk, first, last)
        out("| %s | %s | %d | %s | %s | %s | %s | %s | %s |" % (
            tk, cell(type_of(tk)), len(tr), fmt_at(first), fmt_at(last), fmt_min(span), fmt_min(total), fmt_min(wm),
            fmt_min(round(span - wm, 1))))
    if not tasks:
        out("| - | - | - | - | - | - | - | - | - |")
    out("")
    out("## Per type - step order")
    out("")
    out("| Type | Tasks | Step order (start time, repeats folded) |")
    out("|---|---:|---|")
    types = []
    for tk in tasks:
        ty = type_of(tk) or "(none)"
        if ty not in types:
            types.append(ty)
    avg_lines = []
    for ty in types:
        seqs, order = {}, []
        for tk in tasks:
            if (type_of(tk) or "(none)") != ty:
                continue
            codes = []
            for x in sorted([x for x in rows if x.task.lower() == tk.lower()], key=lambda x: x.start):
                if not codes or codes[-1] != x.step:
                    codes.append(x.step)
            sq = ARROW.join(codes)
            if sq not in seqs:
                seqs[sq] = 0
                order.append(sq)
            seqs[sq] += 1
        first = True
        for sq in sorted(order, key=lambda q: (-seqs[q], order.index(q))):
            out("| %s | %d | %s%s |" % (ty, seqs[sq], "usual: " if first else "", sq))
            first = False
        ty_rows = [x for x in rows if (type_of(x.task) or "(none)") == ty]
        for code in STEPS:
            sr = [x for x in ty_rows if x.step == code]
            if not sr:
                continue
            tot = sum(minutes(x.start, x.end) for x in sr)
            wt = sum(wait_in(pr.waits, x.task, x.start, x.end) for x in sr)
            avg_lines.append("| %s | %s | %d | %s | %s |" % (ty, code, len(sr), fmt_min(round(tot / len(sr), 1)),
                                                             fmt_min(round(wt / len(sr), 1))))
    if not types:
        out("| - | - | - |")
    out("")
    out("## Per type - average minutes per step")
    out("")
    out("| Type | Step | Count | Avg min | Avg waiting min |")
    out("|---|---|---:|---:|---:|")
    for line in avg_lines:
        out(line)
    if not avg_lines:
        out("| - | - | - | - | - |")
    merged = []
    for e in events:
        if e.raw != e.task and keep(e.task, e.at):
            text = "%s -> %s" % (e.raw, e.task)
            if text not in merged:
                merged.append(text)
    if merged:
        out("")
        out("## Task ids merged (alias -> T-ID)")
        out("")
        for m in merged:
            out("- " + m)
    out("")
    out("## Unpaired events (not counted)")
    out("")
    if not un and not bad:
        out("- none")
    for u in un:
        e = u.ev
        out("- %s: %s %s%s at %s%s (%s)" % (u.kind, e.event, e.task, " " + e.step if e.step else "", fmt_at(e.at),
                                           " by " + e.session if e.session else "", e.src))
    for b in bad:
        out("- unreadable line: %s" % b)
    return 0


# ---------------------------------------------------------------- purge

def rel_of(p, full):
    return os.path.relpath(full, p.root).replace(os.sep, "/")


LOG_HEADER = ("# TRASH-LOG\n\nWritten by flow trash, one line per action. Size is in bytes.\n\n"
              "| Time | Action | Id | Original path | Trash path | Size | Reason | By |\n"
              "|---|---|---|---|---|---|---|---|\n")


def add_trash_log(p, when, act, who, why, src, dst, size):
    """One line in <trash>/TRASH-LOG.md, in the table of the trash command (header made on first use). The id is
    '-': moved log lines and turn files are not trash items (trash restore does not take them back; copy by hand)."""
    tr = p.path("trash")
    lf = os.path.join(tr, "TRASH-LOG.md")
    core.ensure_dir(tr)
    new = not os.path.isfile(lf)

    def c(x):
        return " ".join(re.sub(r"[\x00-\x1f\x7f]", " ", str(x)).replace("|", "/").split()) or "-"
    trash_rel = os.path.relpath(dst, tr).replace(os.sep, "/")
    line = "| %s |\n" % " | ".join(c(x) for x in (when.strftime("%Y-%m-%d %H:%M:%S"), act, "-", rel_of(p, src),
                                                   trash_rel, size, why, who))
    with open(lf, "ab") as handle:
        handle.write(((LOG_HEADER if new else "") + line).encode("utf-8"))


def purge(p, a, lg, tr):
    on = core.prop(p.get("steplog"), "purge_enabled")
    if on is not None and not on:
        refuse("purge is off (steplog.purge_enabled = false in .workflow/workflow.config.json); remove old log files "
               "with the project's own cleanup route.")
    days = a.days if a.days is not None else int(p.number("steplog", "purge_days", 90))
    if days < 1 or days > 3650:
        refuse("--days must be between 1 and 3650 (got %d)." % days)
    who = ""
    if not a.dry_run:
        if not a.as_:
            refuse("--as <session title> is required for purge (it is the By column of %s/TRASH-LOG.md); --dry-run "
                   "only lists." % tr)
        who = clean_text("as", a.as_, 60)
    when = core.now()
    cut = datetime.datetime(when.year, when.month, when.day) - datetime.timedelta(days=days)  # older items move
    stamp = when.strftime("%Y%m%d")
    why = "%s retention %d days" % (lg, days)
    trash_base = core.join(p.path("trash"), stamp + "/" + lg)
    tag = "would move" if a.dry_run else "moved"
    n_lines = n_files = n_turns = 0
    # step lines: whole pairs only whose newer event is before the cut-off, plus orphan end / resume / repeated start /
    # repeated wait before the cut-off. Open starts / waits stay.
    events, _bad = read_events(p, None, None, alias_map(p), lg)
    pr = pairs(events)
    sel = []
    for x in pr.steps:
        if max(x.end_ev.at, x.start_ev.at) < cut:
            sel += [x.start_ev, x.end_ev]
    for w in pr.waits:
        if max(w.resume_ev.at, w.wait_ev.at) < cut:
            sel += [w.wait_ev, w.resume_ev]
    for u in pr.unpaired:
        if u.kind in ORPHANS and u.ev.at < cut:
            sel.append(u.ev)
    kept_open = len([u for u in pr.unpaired if u.kind in ("start without end", "wait without resume") and u.ev.at < cut])
    by_file = {}
    for e in sel:
        by_file.setdefault(e.file, {})[e.line] = e.text
    step_dir = log_dir(p)
    for name in sorted(by_file):
        lines = by_file[name]
        src = os.path.join(step_dir, name)
        dst = os.path.join(trash_base, "steps", name)
        shown = "  %s %d step line(s): %s/steps/%s -> %s/%s/%s/steps/%s" % (tag, len(lines), lg, name, tr, stamp, lg,
                                                                           name)
        if a.dry_run:
            out(shown)
            n_lines += len(lines)
            n_files += 1
            continue
        with open(src, "r+b") as handle:
            with Locked(handle):
                handle.seek(0)
                cur = core.decode_text(handle.read()).replace("\r\n", "\n").split("\n")
                for no in lines:
                    if no > len(cur) or cur[no - 1] != lines[no]:
                        core.fail("%s/steps/%s changed while purge ran (line %d); nothing was moved from it - run purge "
                                  "again." % (lg, name, no))
                # 1. copy the lines to the trash (append; restorable), re-read
                moved = "".join(lines[no] + "\n" for no in sorted(lines))
                core.ensure_dir(os.path.dirname(dst))
                with open(dst, "ab") as d:
                    d.write(moved.encode("utf-8"))
                if moved not in core.read_text(dst):
                    core.fail("re-read of '%s' does not contain the moved lines; %s left unchanged." % (dst, name))
                # 2. rewrite the month file without them (under the lock)
                keep = "".join(cur[i] + "\n" for i in range(len(cur)) if (i + 1) not in lines and cur[i].strip())
                handle.seek(0)
                handle.truncate()
                handle.write(keep.encode("utf-8"))
                handle.flush()
        if core.read_text(src) != keep:
            core.fail("re-read of '%s' differs after the rewrite (the moved lines are safe in '%s')." % (src, dst))
        add_trash_log(p, when, "MoveLines", who, why, src, dst, len(moved.encode("utf-8")))
        out(shown)
        n_lines += len(lines)
        n_files += 1
    # turn day files dated before the cut-off: the whole file moves
    turn_dir = os.path.join(p.path("process_log"), "turns")
    for name in core.path_list("in", turn_dir, pattern="*.jsonl"):
        m = re.match(r"^(\d{4}-\d{2}-\d{2})\.jsonl$", name, re.I)
        if not m:
            continue
        try:
            day = datetime.datetime.strptime(m.group(1), "%Y-%m-%d")
        except ValueError:
            continue
        if day >= cut:
            continue
        src = os.path.join(turn_dir, name)
        dst = os.path.join(trash_base, "turns", name)
        n = 2
        while os.path.exists(dst):
            dst = os.path.join(trash_base, "turns", "%s-%d.jsonl" % (os.path.splitext(name)[0], n))
            n += 1
        shown = "  %s turn file: %s/turns/%s -> %s/%s/%s/turns/%s" % (tag, lg, name, tr, stamp, lg, os.path.basename(dst))
        if a.dry_run:
            out(shown)
            n_turns += 1
            continue
        size = os.path.getsize(src)
        core.ensure_dir(os.path.dirname(dst))
        try:
            os.rename(src, dst)
        except OSError:
            out("  skipped (in use, try again later): %s/turns/%s" % (lg, name))
            continue
        add_trash_log(p, when, "Move", who, why, src, dst, size)
        out(shown)
        n_turns += 1
    head = "DRY RUN (nothing changed)" if a.dry_run else "OK"
    tail = ""
    if not a.dry_run and n_lines + n_turns > 0:
        tail = " -> %s/%s/%s/ (logged in %s/TRASH-LOG.md)" % (tr, stamp, lg, tr)
    out("%s: purge --days %d (cut-off %s, older items %s): %d step line(s) from %d month file(s), %d turn file(s)%s"
        % (head, days, cut.strftime("%Y-%m-%d"), tag, n_lines, n_files, n_turns, tail))
    if kept_open > 0:
        out("note: %d open start / wait older than the cut-off kept (no half pairs); close them or they stay." % kept_open)
    return 0


def steplog(p, a):
    lg, tr = p.rel("process_log"), p.rel("trash")
    action = (a.action or "").lower()
    if action == "start":
        return start(p, a, lg)
    if action == "end":
        return end(p, a, lg)
    if action in ("wait", "resume"):
        return wait(p, a, lg, action == "resume")
    if action == "report":
        return report(p, a, lg)
    if action == "purge":
        return purge(p, a, lg, tr)
    refuse("action '%s' is not start, end, wait, resume, report or purge." % (a.action or ""))
