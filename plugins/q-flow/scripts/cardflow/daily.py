#!/usr/bin/env python3
"""daily.py - flow.py daily: a one-day work report built only from the project's own records.

Usage (through flow.py, or alone for tests):
  flow.py daily [--date yyyy-MM-dd] [--json] [--out FILE] [--apply]
  python daily.py --root <project> [--date yyyy-MM-dd] [--json] [--out FILE] [--apply]

Sources (one day, and nothing else - there is no option to read anything more):
  step log   <paths.process_log>/steps/*.jsonl      events of that day (start / end / wait / resume)
  cards      <paths.cards>/*/CARD.md                state (front matter) and the "State log" lines of that day
  tickets    <paths.cards>/*/handoff/H-NN.json      history entries whose "at" is on that day
The report never reads a session transcript or any file outside the project root. Session turn files, the
.claude folder and anything else are not opened.

Default is a dry run: a summary of at most 40 lines and the path <folder>/<date>.md the report would go to.
The file is written only with --apply (--out FILE picks another path inside the project). --json prints the data
as one JSON object (at most 30000 characters; lists are cut and "truncated" is true).

Percent (same rule as the old percent.ps1): the weight of a task is its work minutes of the day (step minutes
from start to end, cut at midnight, minus the waiting inside them; at least 1). The weights become whole
percentages that are multiples of 5 and sum to exactly 100: 20 units of 5 %, each task at least 1 unit, the rest
given one by one to the task with the largest remainder (exact - units; ties: the larger weight). When more than
20 tasks exist, the 19 largest stay and the others are folded into one row "(other N tasks)". A unit is taken
back, when the minimum units overshoot, from the task that loses the least relative to its exact share.

Config key "daily" in .workflow/workflow.config.json (missing keys use the defaults):
  folder            ".workflow/reports/daily"   where <date>.md goes (a plain relative path)
  exclude_sessions  []                          session titles left out (step log sessions, ticket "by")
  task_prefixes     []                          only tasks / cards whose id starts with one of these (empty = all)
State log lines have no year (dd/MM HH:mm); a line counts for the day when its dd/MM equals the day.
Exit code: 0 done, 1 refused or failed, 2 wrong usage (bad --date, bad --out). Standard library only, Python 3.8+.
"""
import argparse
import datetime
import json
import os
import re
import sys

try:
    from . import core, steplog
except ImportError:                                  # run as a file: python daily.py --root <project> ...
    _scripts = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
    if _scripts not in sys.path:
        sys.path.insert(0, _scripts)
    from cardflow import core, steplog

DEFAULT_FOLDER = ".workflow/reports/daily"
MAX_LINES = 40
MAX_CHARS = 30000
UNITS = 20
SCREEN_TASKS, SCREEN_CARDS, SCREEN_TICKETS = 12, 6, 6
DATE_RE = re.compile(r"^\d{4}-\d{2}-\d{2}$")
LOG_RE = re.compile(r"^-\s+(\d{2})/(\d{2})\s+(\d{2}:\d{2})\s+(.*)$")
CONTROL_RE = re.compile(r"[\x00-\x1f\x7f]")


class Usage(Exception):
    """A wrong option value (exit code 2); the message says how to fix it."""


# ---------------------------------------------------------------- small helpers

def text_of(value, limit=0):
    t = " ".join(CONTROL_RE.sub(" ", str(value)).split())
    if limit and len(t) > limit:
        t = t[:limit - 1] + "~"
    return t


def cell(value):
    return text_of(value).replace("|", "/") or "-"


def parse_date(value):
    if not DATE_RE.match(value or ""):
        raise Usage("--date '%s' is not a date; use yyyy-MM-dd, for example --date 2026-12-07." % text_of(value, 40))
    try:
        return datetime.datetime.strptime(value, "%Y-%m-%d")
    except ValueError:
        raise Usage("--date '%s' is not a real calendar day; use yyyy-MM-dd, for example --date 2026-12-07."
                    % text_of(value, 40))


def plain_rel(value, what):
    v = str(value).replace("\\", "/").strip().strip("/")
    if not v or ":" in v or any(part in ("..", "") for part in v.split("/")):
        core.refuse("%s: %s '%s' must be a plain relative path inside the project (fix it in "
                    ".workflow/workflow.config.json)." % (core.CFG_REL, what, text_of(value, 60)))
    return v


def read_config(p):
    """(folder, exclude lower-case set, prefixes lower-case list) from the config key 'daily'."""
    raw = p.get("daily")
    if raw is None:
        raw = {}
    if not isinstance(raw, dict):
        core.refuse("%s: 'daily' must be an object like {\"folder\": \"%s\"}." % (core.CFG_REL, DEFAULT_FOLDER))
    folder = core.prop(raw, "folder")
    folder = plain_rel(folder if folder not in (None, "") else DEFAULT_FOLDER, "daily.folder")
    lists = []
    for key in ("exclude_sessions", "task_prefixes"):
        value = core.prop(raw, key)
        if value is None:
            value = []
        if not isinstance(value, list) or any(not isinstance(v, str) for v in value):
            core.refuse("%s: daily.%s must be a list of text values, for example []." % (core.CFG_REL, key))
        lists.append([v.strip().lower() for v in value if v.strip()])
    return folder, set(lists[0]), lists[1]


# ---------------------------------------------------------------- percent

def percentages(weights):
    """Whole percentages (multiples of 5, sum 100) for a list of weights (> 0, at most UNITS entries)."""
    count = len(weights)
    if count == 0:
        return []
    total = float(sum(weights))
    rows = []
    for w in weights:
        exact = w / total * UNITS
        units = max(1, int(exact // 1))
        rows.append({"w": w, "exact": exact, "units": units, "rem": exact - units})
    left = UNITS - sum(r["units"] for r in rows)
    while left > 0:
        best = rows[0]
        for r in rows[1:]:
            if (r["rem"], r["w"]) > (best["rem"], best["w"]):
                best = r
        best["units"] += 1
        best["rem"] -= 1
        left -= 1
    while left < 0:
        cands = [r for r in rows if r["units"] > 1]
        best = cands[0]
        for r in cands[1:]:
            if (r["exact"] - (r["units"] - 1)) / r["exact"] < (best["exact"] - (best["units"] - 1)) / best["exact"]:
                best = r
        best["units"] -= 1
        best["rem"] += 1
        left += 1
    return [r["units"] * 5 for r in rows]


# ---------------------------------------------------------------- collecting

def collect_steps(p, day, exclude, prefixes):
    start, end = day, day + datetime.timedelta(days=1)
    lg = p.rel("process_log")
    events, _bad = steplog.read_events(p, steplog.add_months(day, -1), steplog.add_months(day, 1),
                                       steplog.alias_map(p), lg)
    pr = steplog.pairs(events)

    def ok(task, session):
        if exclude and session.lower() in exclude:
            return False
        return not prefixes or any(task.lower().startswith(x) for x in prefixes)

    tasks, order = {}, []

    def row(task):
        if task not in tasks:
            tasks[task] = {"task": task, "steps": 0, "last_step": "-", "last_at": None, "minutes": 0.0}
            order.append(task)
        return tasks[task]

    for e in events:
        if e.event == "start" and start <= e.at < end and ok(e.task, e.session):
            r = row(e.task)
            r["steps"] += 1
            if r["last_at"] is None or e.at >= r["last_at"]:
                r["last_at"], r["last_step"] = e.at, e.step or "-"
    for x in pr.steps:
        if start <= x.start < end and ok(x.task, x.session):
            stop = min(x.end, end)
            work = steplog.minutes(x.start, stop) - steplog.wait_in(pr.waits, x.task, x.start, stop)
            row(x.task)["minutes"] += max(0.0, work)
    result = []
    for t in order:
        r = tasks[t]
        result.append({"task": t, "steps": r["steps"], "last_step": r["last_step"],
                       "minutes": round(r["minutes"], 1), "weight": max(1.0, r["minutes"])})
    return result


def card_front(text):
    m = re.match(r"^\ufeff?---\r?\n(.*?)\r?\n---", text, re.S)
    front = m.group(1) if m else ""
    st = re.search(r"(?m)^state:[ \t]*([A-Za-z_\-]+)", front)
    tk = re.search(r"(?m)^task:[ \t]*([A-Za-z0-9_\-]+)", front)
    return (st.group(1) if st else "-"), (tk.group(1) if tk else "")


def collect_cards_tickets(p, day, exclude, prefixes):
    """(cards changed that day, tickets with an entry that day, unreadable count)."""
    cards_dir, cards, tickets, bad = p.path("cards"), [], [], 0
    dd, mm = "%02d" % day.day, "%02d" % day.month
    for name in core.path_list("in", cards_dir, directory=True):
        if not core.CARD_RE.match(name):
            continue
        card_dir = os.path.join(cards_dir, name)
        state, task = "-", ""
        changes = []
        f = os.path.join(card_dir, "CARD.md")
        if os.path.isfile(f) and not core.is_link(f):
            try:
                text = core.read_text(f).replace("\r\n", "\n")
            except OSError:
                bad += 1
                text = ""
            state, task = card_front(text)
            inside = False
            for line in text.split("\n"):
                if re.match(r"^##\s+State log\s*$", line, re.I):
                    inside = True
                    continue
                if inside and re.match(r"^##\s", line):
                    break
                m = LOG_RE.match(line) if inside else None
                if m and m.group(1) == dd and m.group(2) == mm:
                    changes.append("%s %s" % (m.group(3), text_of(m.group(4), 80)))
        keep = not prefixes or any(name.lower().startswith(x) or task.lower().startswith(x) for x in prefixes)
        if not keep:
            continue
        if changes:
            cards.append({"card": name, "state": state, "changes": changes})
        hd = os.path.join(card_dir, "handoff")
        for hf in core.path_list("in", hd, pattern="H-*.json"):
            full = os.path.join(hd, hf)
            if core.is_link(full):
                bad += 1
                continue
            try:
                data = json.loads(core.read_text(full))
            except (ValueError, OSError):
                bad += 1
                continue
            hist = core.prop(data, "history")
            if not isinstance(data, dict) or not isinstance(hist, list):
                bad += 1
                continue
            events = []
            for h in hist:
                at = core.parse_at(core.prop(h, "at"))
                if at is None or at.date() != day.date():
                    continue
                if exclude and core.s(core.prop(h, "by")).lower() in exclude:
                    continue
                events.append("%s %s" % (at.strftime("%H:%M"), text_of(core.s(core.prop(h, "state")), 20) or "-"))
            if events:
                tickets.append({"card": name, "ticket": os.path.splitext(hf)[0],
                                "route": "%s > %s" % (text_of(core.s(core.prop(data, "from")), 20) or "-",
                                                      text_of(core.s(core.prop(data, "to")), 20) or "-"),
                                "events": events})
    return cards, tickets, bad


def build(p, day, exclude, prefixes):
    tasks = collect_steps(p, day, exclude, prefixes)
    cards, tickets, bad = collect_cards_tickets(p, day, exclude, prefixes)
    ordered = sorted(tasks, key=lambda t: -t["weight"])
    folded = []
    if len(ordered) > UNITS:
        folded = ordered[UNITS - 1:]
        ordered = ordered[:UNITS - 1]
        ordered.append({"task": "(other %d tasks)" % len(folded), "steps": sum(t["steps"] for t in folded),
                        "last_step": "-", "minutes": round(sum(t["minutes"] for t in folded), 1),
                        "weight": sum(t["weight"] for t in folded)})
    for t, pct in zip(ordered, percentages([t["weight"] for t in ordered])):
        t["percent"] = pct
    for t in ordered:
        del t["weight"]
    sent = sum(1 for t in tickets for e in t["events"] if e.endswith(" SENT"))
    done = sum(1 for t in tickets for e in t["events"] if e.endswith(" DONE"))
    return {"date": day.strftime("%Y-%m-%d"), "tasks": ordered, "folded": [t["task"] for t in folded],
            "cards": cards, "tickets": tickets,
            "totals": {"tasks": len(tasks), "steps": sum(t["steps"] for t in tasks), "cards_changed": len(cards),
                       "tickets_sent": sent, "tickets_done": done, "unreadable_files": bad},
            "truncated": False}


# ---------------------------------------------------------------- output

def markdown(data):
    d, t = data["date"], data["totals"]
    lines = ["# Daily report %s" % d, "",
             "Built by `flow.py daily` from the step log, the cards and the tickets of this project only.", "",
             "## Tasks", "", "| Task | Steps | Last step | Percent |", "|---|---:|---|---:|"]
    for x in data["tasks"]:
        lines.append("| %s | %d | %s | %d%% |" % (cell(x["task"]), x["steps"], cell(x["last_step"]), x["percent"]))
    if not data["tasks"]:
        lines.append("| - | 0 | - | - |")
    lines += ["", "## Cards that changed state", "", "| Card | State now | Changes of the day |", "|---|---|---|"]
    for c in data["cards"]:
        lines.append("| %s | %s | %s |" % (cell(c["card"]), cell(c["state"]), cell("; ".join(c["changes"]))))
    if not data["cards"]:
        lines.append("| - | - | - |")
    lines += ["", "## Tickets sent or closed", "", "| Card | Ticket | Route | Events |", "|---|---|---|---|"]
    for x in data["tickets"]:
        lines.append("| %s | %s | %s | %s |" % (cell(x["card"]), cell(x["ticket"]), cell(x["route"]),
                                               cell("; ".join(x["events"]))))
    if not data["tickets"]:
        lines.append("| - | - | - | - |")
    lines += ["", "Totals: %d task(s), %d step(s), %d card(s) changed, %d ticket(s) sent, %d done." % (
        t["tasks"], t["steps"], t["cards_changed"], t["tickets_sent"], t["tickets_done"])]
    if data["folded"]:
        lines.append("Folded into one row (smallest weights): %s." % ", ".join(cell(x) for x in data["folded"]))
    return "\n".join(lines) + "\n"


def capped_json(data):
    """JSON text of at most MAX_CHARS characters: the longest list loses its last item until it fits."""
    data = json.loads(json.dumps(data))
    while True:
        text = json.dumps(data, ensure_ascii=False, indent=1)
        if len(text) <= MAX_CHARS:
            return text
        data["truncated"] = True
        key = max(("tasks", "cards", "tickets", "folded"), key=lambda k: len(json.dumps(data[k])))
        if not data[key]:
            return json.dumps({"date": data["date"], "totals": data["totals"], "truncated": True})
        data[key].pop()


def summary(data, shown_path, applied, shown_next):
    t = data["totals"]
    lines = ["daily %s: %d task(s), %d step(s), %d card(s) changed, %d ticket(s) sent, %d done" % (
        data["date"], t["tasks"], t["steps"], t["cards_changed"], t["tickets_sent"], t["tickets_done"])]
    lines.append("%s: %s" % ("report written" if applied else "dry run, nothing written; report would go to",
                             shown_path))
    if data["tasks"]:
        lines.append("tasks (percent, steps, last step):")
        for x in data["tasks"][:SCREEN_TASKS]:
            lines.append("  %3d%%  %-28s %2d step(s)  %s" % (x["percent"], text_of(x["task"], 28), x["steps"],
                                                              text_of(x["last_step"], 12)))
        if len(data["tasks"]) > SCREEN_TASKS:
            lines.append("  ... %d more row(s) in the report" % (len(data["tasks"]) - SCREEN_TASKS))
    if data["cards"]:
        lines.append("cards that changed state:")
        for c in data["cards"][:SCREEN_CARDS]:
            lines.append("  %s -> %s (%d change(s))" % (text_of(c["card"], 40), text_of(c["state"], 12),
                                                       len(c["changes"])))
        if len(data["cards"]) > SCREEN_CARDS:
            lines.append("  ... %d more card(s) in the report" % (len(data["cards"]) - SCREEN_CARDS))
    if data["tickets"]:
        lines.append("tickets:")
        for x in data["tickets"][:SCREEN_TICKETS]:
            lines.append("  %s %s %s: %s" % (text_of(x["card"], 30), x["ticket"], x["route"],
                                              text_of(", ".join(x["events"]), 40)))
        if len(data["tickets"]) > SCREEN_TICKETS:
            lines.append("  ... %d more ticket(s) in the report" % (len(data["tickets"]) - SCREEN_TICKETS))
    if t["unreadable_files"]:
        lines.append("note: %d unreadable card / ticket file(s) skipped" % t["unreadable_files"])
    if shown_next:
        lines.append(shown_next)
    if len(lines) > MAX_LINES:
        lines = lines[:MAX_LINES - 1] + [lines[-1]]
    text = "\n".join(lines)
    if len(text) > MAX_CHARS:
        text = text[:MAX_CHARS - 20] + "\n(cut)"
    return text


def target_path(p, folder, day_text, out_arg):
    """(full path, shown path) of the report; Usage / refused when it is not a plain file path inside the project."""
    root = os.path.realpath(p.root)
    if out_arg:
        full = os.path.abspath(out_arg if os.path.isabs(out_arg) else os.path.join(p.root, out_arg))
        real = os.path.realpath(os.path.dirname(full))
        base = os.path.normcase(root)
        if os.path.normcase(real) != base and not os.path.normcase(real).startswith(base + os.sep):
            raise Usage("--out '%s' is outside the project; give a path inside '%s' (the report never writes "
                        "elsewhere)." % (text_of(out_arg, 80), os.path.basename(root)))
        if os.path.isdir(full):
            raise Usage("--out '%s' is a folder; give a file name, for example %s/%s.md." % (
                text_of(out_arg, 80), folder, day_text))
    else:
        full = os.path.join(p.root, *folder.split("/"), day_text + ".md")
    cur = p.root
    for part in os.path.relpath(full, p.root).split(os.sep):
        cur = os.path.join(cur, part)
        if os.path.lexists(cur) and core.is_link(cur):
            core.refuse("the report path goes through a link (symlink / junction): %s." % text_of(part, 60))
    return full, os.path.relpath(full, p.root).replace(os.sep, "/")


def build_parser():
    parser = argparse.ArgumentParser(prog="flow.py daily", description="One-day report from the step log, cards "
                                     "and tickets.")
    parser.add_argument("--date", help="the day, yyyy-MM-dd (default: today)")
    parser.add_argument("--json", action="store_true", help="print the data as JSON")
    parser.add_argument("--out", help="write the report to this file (inside the project) instead of "
                                      "<folder>/<date>.md")
    parser.add_argument("--apply", action="store_true", help="write the report file (default: dry run)")
    return parser


def main(argv, root, today=None):
    """Run flow.py daily for the project at root. Exit code: 0 done, 1 refused or failed, 2 wrong usage."""
    if hasattr(sys.stdout, "reconfigure"):
        try:
            sys.stdout.reconfigure(errors="replace")
        except (OSError, ValueError):
            pass
    try:
        args = build_parser().parse_args(list(argv))
    except SystemExit as exc:
        return exc.code if isinstance(exc.code, int) else 2
    try:
        day = parse_date(args.date) if args.date else datetime.datetime.combine(
            today or core.now().date(), datetime.time())
        p = core.Project(os.path.abspath(root))
        folder, exclude, prefixes = read_config(p)
        full, shown = target_path(p, folder, day.strftime("%Y-%m-%d"), args.out)
        data = build(p, day, exclude, prefixes)
        empty = not (data["tasks"] or data["cards"] or data["tickets"])
        written = False
        if args.apply and not empty:
            core.ensure_dir(os.path.dirname(full))
            core.write_text(full, markdown(data))
            written = True
        if args.json:
            data["report"] = {"path": shown, "written": written}
            sys.stdout.write(capped_json(data) + "\n")
            return 0
        if empty:
            print("daily %s: no step, card or ticket record for this day; nothing to report." % data["date"])
            return 0
        more = ""
        if not written:
            more = "next: flow.py daily --date %s --apply   (writes %s)" % (data["date"], shown)
        print(summary(data, shown, written, more))
        return 0
    except Usage as exc:
        print("USAGE: %s" % exc)
        return 2
    except core.CfError as exc:
        print(core.message_of(exc))
        return 1
    except OSError as exc:
        print("ERROR: %s (%s); nothing else was changed." % (text_of(exc.strerror or exc.__class__.__name__, 80),
                                                              exc.__class__.__name__))
        return 1


def find_root(start):
    d = os.path.abspath(start)
    while True:
        if os.path.isfile(os.path.join(d, *core.CFG_REL.split("/"))):
            return d
        parent = os.path.dirname(d)
        if parent == d:
            return ""
        d = parent


def _script(argv):
    argv = list(argv)
    if argv[:1] == ["--root"]:
        if len(argv) < 2:
            print("USAGE: --root needs a folder")
            return 2
        root, argv = argv[1], argv[2:]
    else:
        root = find_root(os.getcwd())
        if not root:
            print("ERROR: no %s found from the current folder upwards; use --root <project>" % core.CFG_REL)
            return 1
    return main(argv, root)


if __name__ == "__main__":
    sys.exit(_script(sys.argv[1:]))
