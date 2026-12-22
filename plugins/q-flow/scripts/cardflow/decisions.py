"""decisions.py - task decide: the coordinating session accepts or rejects a choice a task holder made alone.

  python .workflow/scripts/flow.py task decide <ID> CHOICE-n accept|reject [--by <label>]
  python .workflow/scripts/flow.py task decide <ID>                       (read-only: the choices and their verdicts)

The choices are the choices[] of the task's RESULT.json ("task done --choice ..."): id CHOICE-n, what, why, undo.
The verdict goes to DECISIONS.json in the task folder, the only file this command writes (one writer: the
coordinating session, through this command):
  {"task": "<ID>", "decisions": [{"choice": "CHOICE-n", "verdict": "accept" | "reject", "by": "<label>", "at": "<UTC>"}]}
Entries are only added; the last entry of a choice is the one in force (task status reads it so), so a verdict can be
changed by deciding again. The same verdict again writes nothing.
On reject the line names the undo text of the choice: the coordinating session hands that undo to a new task.

Refused (exit 1, one line "REFUSED: ..."): the task is not DONE (CANCELLED included); the choice is not in RESULT.json;
a verdict other than accept / reject; a DECISIONS.json that is not this layout. The write takes the lock of the tasks
folder (cardflow/tasks.py) and goes through a temporary file. One line goes to <paths.process_log>/tasks.log.
Standard library only, Python 3.8+.
"""
import argparse
import os
import sys

try:
    from . import core, tasks
except ImportError:                                   # loaded without its package
    _scripts = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
    if _scripts not in sys.path:
        sys.path.insert(0, _scripts)
    from cardflow import core, tasks

VERDICTS = ("accept", "reject")
DEFAULT_BY = "coordinator"
USAGE = "task decide <ID> CHOICE-n accept|reject [--by <label>]   |   task decide <ID>   (list the choices)"


class Parser(argparse.ArgumentParser):
    def error(self, message):
        raise core.CfError("REFUSED: %s (%s)" % (message, USAGE))


def build_parser():
    p = Parser(prog="flow.py task decide", description=__doc__.split("\n\n")[0], allow_abbrev=False)
    p.add_argument("id")
    p.add_argument("choice", nargs="?", default="")
    p.add_argument("verdict", nargs="?", default="")
    p.add_argument("--by", default="")
    p.add_argument("--now", default="", help=argparse.SUPPRESS)               # tests only: UTC time
    p.add_argument("--hold-ms", dest="hold_ms", type=int, default=0, help=argparse.SUPPRESS)  # tests only
    return p


def choices_of(t):
    """{CHOICE-n: choice} from RESULT.json, in file order."""
    found = {}
    for c in (t.result or {}).get("choices") or []:
        if isinstance(c, dict):
            cid = core.s(c.get("id")).strip().upper()
            if tasks.CHOICE_RE.match(cid):
                found[cid] = c
    return found


def entries_of(t):
    """The entries of DECISIONS.json; a file with another layout is refused, never rewritten."""
    data = t.decisions
    if data is None:
        return []
    rows = data.get("decisions")
    if core.s(data.get("task")) != t.id or not isinstance(rows, list) or not all(isinstance(r, dict) for r in rows):
        core.refuse("%s/%s/DECISIONS.json is not {\"task\": \"%s\", \"decisions\": [...]}; fix or move it by hand."
                    % (t.ctx.rel, t.id, t.id))
    return rows


def show(t):
    choices = choices_of(t)
    verdicts = tasks.decision_map(t)
    for cid, c in choices.items():
        core.out("%s %s: %s - %s (undo: %s)" % (t.id, cid, verdicts.get(cid) or "waiting", core.one_line(c.get("what")),
                                               core.one_line(c.get("undo"))))
    open_n = len([c for c in choices if c not in verdicts])
    core.out("decide: task %s - %d choice(s), %d waiting for accept / reject" % (t.id, len(choices), open_n))
    return tasks.EXIT_OK


def decide(ctx, a):
    tid = tasks.check_id(a.id)
    with tasks.Lock(ctx, a.hold_ms):
        t = tasks.load(ctx, tid)
        st = t.state()
        if not a.choice:
            if a.verdict or a.by:
                core.refuse("give CHOICE-n and accept|reject (%s)." % USAGE)
            return show(t)
        cid = core.s(a.choice).strip().upper()
        if not tasks.CHOICE_RE.match(cid):
            core.refuse("'%s' is not CHOICE-n." % a.choice)
        verdict = core.s(a.verdict).strip().lower()
        if verdict not in VERDICTS:
            core.refuse("verdict '%s' must be accept or reject." % (a.verdict or ""))
        if st != "DONE":
            core.refuse("task %s is %s; only a DONE task has choices to decide." % (t.id, st))
        choices = choices_of(t)
        if cid not in choices:
            core.refuse("task %s has no %s in RESULT.json (choices: %s)." % (t.id, cid, ", ".join(choices) or "none"))
        by = core.s(a.by).strip() or DEFAULT_BY
        if not tasks.WORKER_RE.match(by):
            core.refuse("--by '%s' must be letters, digits, space, '.', '_' or '-' (at most 64)." % by)
        core.assert_clean_text([by])
        rows = entries_of(t)
        before = tasks.decision_map(t).get(cid, "")
        c = choices.get(cid) or {}
        if before == verdict:
            core.out("OK: task %s %s is already %sed; nothing written." % (t.id, cid, verdict))
            return tasks.EXIT_OK
        rows = list(rows) + [{"choice": cid, "verdict": verdict, "by": by, "at": tasks.fmt(ctx.now)}]
        tasks.write_obj(t.f("DECISIONS.json"), {"task": t.id, "decisions": rows})
    change = " (was %s)" % before if before else ""
    tasks.log(ctx, "decide", t.id, by, "%s %s%s" % (cid, verdict, change))
    if verdict == "accept":
        core.out("OK: task %s %s accepted%s by %s." % (t.id, cid, change, by))
    else:
        core.out("OK: task %s %s rejected%s by %s - undo: %s" % (t.id, cid, change, by, core.one_line(c.get("undo"))))
    return tasks.EXIT_OK


def main(argv, root):
    """flow.py task decide ...: exit code 0 done, 1 refused."""
    argv = list(argv)
    if argv and argv[0] in ("-h", "--help"):
        core.out(__doc__.split("\n\n")[0] + "\n" + USAGE)
        return tasks.EXIT_OK
    try:
        if not argv:
            core.refuse("give the task ID (%s)." % USAGE)
        a = build_parser().parse_args(argv)
        now = None
        if a.now:
            now = tasks.parse(a.now)
            if now is None:
                core.refuse("--now '%s' is not YYYY-MM-DDTHH:MM:SSZ." % a.now)
        ctx = tasks.Ctx(core.Project(root or core.resolve_root("", os.path.dirname(os.path.abspath(__file__)))), now)
        return decide(ctx, a)
    except core.CfError as exc:
        core.out(exc.message)
        return tasks.EXIT_REFUSED
    finally:
        sys.stdout.flush()
