#!/usr/bin/env python3
"""autonomy.py - may the session go on alone, or must it ask the project owner first? Read only.

  python .workflow/scripts/cardflow/autonomy.py <command> [--root <project>] [options]

  level                                       the level in force (autonomy.level) and what it means
  write   (--task <ID> | --write-set <p> ...) --path <p> [--path ...] [STOPS]
                                              a change to files: inside the write set of the task, or not
  command [STOPS] -- <flow.py arguments>      a flow.py command: does it write?  (autonomy.py command -- task claim T1 ...)
  merge   [--repo OWNER/NAME] [--branch B] [--gh PROGRAM] [STOPS]
                                              merging a pull request by itself, after repo-check (cardflow/repocheck.py)
  env                                         environment.kind (local / cloud); when not set, the one question to ask
STOPS (the four cases that always ask, at both levels): --irreversible, --sensitive, --outside, --plan-broken.

Levels (design 1.7, #5 A):
  standard (default)  work inside the write set of the task goes on without asking; the four stops ask; a pull
                      request is merged by itself only when repo-check finds a required status check on the branch
                      (required_checks OK); UNKNOWN or WARN never allows it.
  cautious            ask before every command that writes (every flow.py command except the read-only ones, every
                      file change, every merge), as mode solo did up to 3.1.0.
An unknown autonomy.level is read as cautious, with a WARN line (the safer reading).

Output: one line "autonomy: GO - <reason>" or "autonomy: ASK - <reason>" (env: "env: <kind>" or "QUESTION env: ...").
Exit code: 0 GO (env: set), 1 ASK (env: the question is open), 2 wrong input. Nothing is written; merge starts the gh
program through repo-check (GET requests only). The installer asks the environment question once and writes
environment.kind (with_environment); this script never writes the config.
Standard library only, Python 3.8+.
"""
import argparse
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
try:
    from . import core, repocheck, tasks
except ImportError:                                   # started as a script, or loaded without its package
    _scripts = os.path.dirname(HERE)
    if _scripts not in sys.path:
        sys.path.insert(0, _scripts)
    from cardflow import core, repocheck, tasks

LEVELS = ("standard", "cautious")
DEFAULT_LEVEL = "standard"
KINDS = ("local", "cloud")
GO, ASK = "GO", "ASK"
EXIT_GO, EXIT_ASK, EXIT_USAGE = 0, 1, 2
STOPS = (("irreversible", "cannot be undone"),
         ("sensitive", "touches sensitive data"),
         ("outside", "acts outside the work zone"),
         ("plan_broken", "the plan no longer holds"))
MEANING = {
    "standard": "work inside the task's write set goes on; the four stops ask; merge alone only when repo-check "
                "finds a required check",
    "cautious": "ask before every command that writes, every file change and every merge",
}
# flow.py commands that never write. Everything else (and anything unknown) counts as a write.
READ_ONLY = {"intake", "manifest", "preload", "stale", "repo-check", "ci-check", "scope-check", "outscan", "help"}
READ_ONLY_SUB = {"task": {"list", "tier"}, "trash": {"list", "scan"}, "steplog": {"report"}}
WRITE_FLAGS = ("--out", "--apply", "--write")         # these make a read-only command write a file
ENV_QUESTION = ("QUESTION env: does this project run on this machine (local) or in a cloud session (cloud)? "
                "The installer records the answer once: qkit_setup.py ... --env local|cloud")


class Usage(Exception):
    """Wrong input (exit code 2)."""


# ---------------------------------------------------------------- library (the skill and other scripts use these)

def level_of(cfg):
    """(level, warning): autonomy.level, default standard; an unknown value -> cautious with a warning."""
    raw = core.s(core.prop(core.prop(cfg, "autonomy"), "level")).strip().lower()
    if not raw:
        return DEFAULT_LEVEL, ""
    if raw in LEVELS:
        return raw, ""
    return "cautious", "autonomy.level '%s' is not standard or cautious; read as cautious" % raw


def stops_of(flags):
    """The stop reasons among the flags (a dict or an object with the STOPS attributes)."""
    get = flags.get if isinstance(flags, dict) else (lambda k: getattr(flags, k, False))
    return [why for key, why in STOPS if get(key)]


def decide_write(level, paths, write_set, flags=None):
    """(verdict, reason) for changing the files 'paths' in a task whose write set is 'write_set'."""
    stops = stops_of(flags or {})
    if stops:
        return ASK, "stop case: " + "; ".join(stops)
    if not paths:
        raise Usage("give at least one --path.")
    norm_set = [tasks.norm_path(w) for w in write_set or []]
    outside = [p for p in paths if not tasks.inside_set(tasks.norm_path(p), norm_set)]
    if outside:
        return ASK, "outside the write set: %s" % ", ".join(outside[:3]) + (" ..." if len(outside) > 3 else "")
    if level == "cautious":
        return ASK, "autonomy.level cautious: ask before every file change (%d file(s) inside the write set)" % len(paths)
    return GO, "%d file(s) inside the write set" % len(paths)


def writes(argv):
    """(True|False, what): whether the flow.py command line argv writes anything."""
    args = [core.s(a) for a in argv]
    words = [a for a in args if not a.startswith("-")]
    if not words:
        raise Usage("give the flow.py command after '--' (autonomy.py command -- task claim T1 ...).")
    cmd = words[0]
    sub = words[1] if len(words) > 1 else ""
    what = ("%s %s" % (cmd, sub)).strip() if cmd in READ_ONLY_SUB or cmd == "task" else cmd
    if any(a in ("-h", "--help") for a in args):
        return False, what + " --help"
    flags = [a for a in args if a.split("=", 1)[0] in WRITE_FLAGS]
    if flags:
        return True, "%s %s" % (what, flags[0].split("=", 1)[0])
    if "--dry-run" in args:
        return False, what + " --dry-run"
    if cmd in READ_ONLY:
        return False, what
    if cmd == "task" and sub == "status":
        return False, what
    if cmd == "task" and sub == "decide" and len(words) < 4:
        return False, what + " (list)"
    if sub in READ_ONLY_SUB.get(cmd, ()):
        return False, what
    return True, what


def decide_command(level, argv, flags=None):
    stops = stops_of(flags or {})
    if stops:
        return ASK, "stop case: " + "; ".join(stops)
    w, what = writes(argv)
    if not w:
        return GO, "flow.py %s does not write" % what
    if level == "cautious":
        return ASK, "autonomy.level cautious: flow.py %s writes; ask first" % what
    return GO, "flow.py %s writes inside the protocol (autonomy.level standard)" % what


def decide_merge(level, items, flags=None):
    """(verdict, reason) for merging a pull request alone, from the repo-check items."""
    stops = stops_of(flags or {})
    if stops:
        return ASK, "stop case: " + "; ".join(stops)
    if level == "cautious":
        return ASK, "autonomy.level cautious: never merge alone"
    req = [i for i in items if i.get("item") == "required_checks"]
    state = req[0]["state"] if req else "UNKNOWN"
    why = req[0].get("reason", "") if req else "repo-check gave no required_checks item"
    if repocheck.auto_merge_allowed(items):
        return GO, "repo-check required_checks OK (%s)" % why
    return ASK, "repo-check required_checks %s (%s): merge only with the owner" % (state, why)


def environment_of(cfg):
    """environment.kind when it is local or cloud, else ''."""
    kind = core.s(core.prop(core.prop(cfg, "environment"), "kind")).strip().lower()
    return kind if kind in KINDS else ""


def with_environment(cfg, kind):
    """The config dict with environment.kind = kind (for the installer, which writes the config). Other keys kept."""
    kind = core.s(kind).strip().lower()
    if kind not in KINDS:
        raise Usage("environment.kind must be local or cloud (got '%s')." % kind)
    env = cfg.get("environment") if isinstance(cfg.get("environment"), dict) else {}
    env = dict(env)
    env["kind"] = kind
    out = dict(cfg)
    out["environment"] = env
    return out


# ---------------------------------------------------------------- command line

def parser():
    ap = argparse.ArgumentParser(prog="autonomy.py", description=__doc__.split("\n")[0],
                                 formatter_class=argparse.RawDescriptionHelpFormatter, allow_abbrev=False)
    ap.add_argument("--root", default="", help="project root (default: the current folder upward)")
    sub = ap.add_subparsers(dest="cmd", metavar="<command>")

    def stops(x):
        for key, why in STOPS:
            x.add_argument("--" + key.replace("_", "-"), dest=key, action="store_true", help="stop case: " + why)
    sub.add_parser("level", help="the level in force")
    x = sub.add_parser("write", help="a change to files")
    x.add_argument("--task", default="", help="task ID: its TASK.json write_set")
    x.add_argument("--write-set", dest="write_set", action="append", default=[])
    x.add_argument("--path", action="append", default=[])
    stops(x)
    x = sub.add_parser("command", help="a flow.py command (after --)")
    stops(x)
    x.add_argument("rest", nargs=argparse.REMAINDER)
    x = sub.add_parser("merge", help="merge a pull request alone")
    x.add_argument("--repo", default="")
    x.add_argument("--branch", default="")
    x.add_argument("--gh", default="")
    stops(x)
    sub.add_parser("env", help="environment.kind, or the question")
    return ap


def emit(verdict, reason, warning=""):
    if warning:
        core.out("WARN autonomy: %s" % warning)
    core.out("autonomy: %s - %s" % (verdict, reason))
    return EXIT_GO if verdict == GO else EXIT_ASK


def main(argv, root="", runner=None):
    """Exit code 0 GO, 1 ASK, 2 wrong input. runner: tests only (repo-check without gh)."""
    argv = list(argv)
    try:
        try:
            a = parser().parse_args(argv)
        except SystemExit as exc:
            return EXIT_USAGE if exc.code else EXIT_GO
        if not a.cmd:
            raise Usage("give a command: level, write, command, merge or env (autonomy.py --help).")
        p = core.Project(core.resolve_root(root or a.root, HERE))
        level, warning = level_of(p.cfg)
        if a.cmd == "level":
            if warning:
                core.out("WARN autonomy: %s" % warning)
            core.out("autonomy: level %s - %s" % (level, MEANING[level]))
            return EXIT_GO
        if a.cmd == "env":
            kind = environment_of(p.cfg)
            if kind:
                core.out("env: %s (environment.kind)" % kind)
                return EXIT_GO
            core.out(ENV_QUESTION)
            return EXIT_ASK
        if a.cmd == "write":
            write_set = list(a.write_set)
            if a.task:
                t = tasks.load(tasks.Ctx(p), a.task)
                write_set += list(t.meta.get("write_set") or [])
            if not write_set and not stops_of(a):
                raise Usage("give --task <ID> or --write-set <path>.")
            return emit(*decide_write(level, a.path, write_set, a), warning=warning)
        if a.cmd == "command":
            rest = [x for x in a.rest if x != "--"]
            return emit(*decide_command(level, rest, a), warning=warning)
        if a.cmd == "merge":
            if stops_of(a) or level == "cautious":
                return emit(*decide_merge(level, [], a), warning=warning)
            if a.repo and not repocheck.REPO_RE.match(a.repo):
                raise Usage("--repo '%s' must be OWNER/NAME." % a.repo)
            if runner is None:
                runner = repocheck.make_runner(repocheck.gh_command(a.gh), p.root)
            items, _target, _branch = repocheck.check(runner, a.repo, a.branch)
            return emit(*decide_merge(level, items, a), warning=warning)
        raise Usage("unknown command '%s'." % a.cmd)
    except Usage as exc:
        core.out("ERROR: %s" % exc)
        return EXIT_USAGE
    except core.CfError as exc:
        core.out(exc.message)
        return EXIT_USAGE
    finally:
        sys.stdout.flush()


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
