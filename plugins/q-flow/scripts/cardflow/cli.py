"""cli.py - the one command line of the card flow: flow.py <command> [args]. See flow.py --help."""
import argparse
import importlib
import sys

from . import board, core, gate, preload, release, steplog, ticket

DESCRIPTION = """The card flow of the flow plugin (versioning without git). Run from the project root:
  python .workflow/scripts/flow.py <command> [args]      (<command> --help for its options)
Every command finds the project root from the current folder upward (or --root) through
.workflow/workflow.config.json. Output is English; a refusal is one line "REFUSED: ..." and exit code 1."""

HELP = {
    "manifest": """manifest <card>                         prints the manifest (added / changed / removed vs
                                        baseline.manifest, "<sha256>  <path>", removed = "-") and its digest.
manifest <card> --baseline --as BUILD   BUILD start: writes <cards>/<card>/baseline.manifest from the live targets.
                                        Write-once: refused when it exists. Mode solo: --as SOLO, no ticket needed.
zones.mode task-folder: zone [<paths.tasks>/]<YYYY-MM>/<DD_NN-task>/out/<target> maps to the live target <target>.
zones.mode in-place: the zone is the live path itself (folders named in zones.ignore are not listed).""",
    "checkpoint": """checkpoint <card> --as <ROLE> --done <t> --doing <t> --next <t> --check <t>
Appends ONE line to <cards>/<card>/log.md. Refused when --as is not the turn holder of the open ticket; with no open
ticket only LEAD may write (mode solo: SOLO writes at any time).""",
    "gate": """gate <card> [--as <ROLE>] [--hosts python,ps7]
Secret scan of every zone file (file + line + rule only, never the value) + every test_*.py in the zones (run with this
Python: -I -B <file>, from the project root; exit 0 = PASS; the file must start its tests under
'if __name__ == "__main__":') + every *.Tests.ps1 on its PowerShell hosts (gate.hosts ps7 / ps5; skipped hosts give
PARTIAL, a missing PowerShell FAILs) + every command of config gate.tests (platform shell, in <root>/<cwd>, timeout_s)
-> <cards>/<card>/receipts/gate.json {manifest_digest, tests, tests_sha256, policy_sha256, secrets, skipped, result,
by, at}. Exit 0 only on PASS. No test at all -> FAIL.""",
    "ticket": """ticket send|accept|done|hold|takeover <card> --as <ROLE> [--to <ROLE>] [--phase <PHASE>] [--note <t>]
       [--agent <a>] [--session <title>] [--freeze]
Writes <cards>/<card>/handoff/H-NN.json, re-reads it, prints the 4-line bell on send (mode multi). One open ticket per
card; only the receiver changes a ticket. A send to REVIEW (or --freeze) freezes the manifest. REVIEW closes with
--note PASS | FAIL | FIX-VERIFIED and only at the frozen digest (else --note 'OUTDATED ...', no verdict).
Mode solo: --as SOLO does every step and --to may be the own role; a REVIEW verdict needs
--agent 'subagent:<model>' (logged, not proven). Old names (P1, GATE, FIXES, VERIFY, HOLD, TAKEOVER, NG,
FIXES_VERIFIED, STALE) are read; new ones are written.""",
    "intake": """intake <card>   read-only: open ticket, manifest digest vs the last frozen ticket, gate state, changed
protected paths, the release --if-safe dry-run reasons (same check as release) and one suggested next step.""",
    "release": """release <card> --if-safe --as LEAD|SOLO [--dry-run]
Mode multi: LEAD only; mode solo: SOLO only. There is no release without --if-safe and no option that skips a check.
Checks: REVIEW DONE with PASS / FIX-VERIFIED at the current digest (mode solo: by 'subagent:<model>'; or the
approver's "-> waives review" line), gate receipt PASS at that digest with every test file, every gate.tests command,
the same gate.tests list and the same release rules (policy_sha256), no other open ticket, live target unchanged since
baseline.manifest (task-folder zones), every changed protected path in protected_paths with the approver's quoted
sentence in Decisions. Then: closes the last ticket, card -> RELEASED (+ State log), log.md line. Mode solo with
task-folder zones and release.apply true: copies each added / changed zone file to its live target, re-hashes every
copy and stops on the first mismatch; never deletes; writes receipts/release.json.
Limit: --as is logged, not proven - without worktrees a script cannot prove which session calls it.""",
    "board": """board   regenerates <process_docs>/PROGRESS.md from <cards>/*/ (cards, tickets, gate receipts, log.md).
Errors are warnings only: exit code is always 0. ticket / checkpoint / release refresh the board the same way.
board part <task> <PART> --session <name> --state todo|doing|waiting|review|done|blocked [--result <file>] [--next <t>]
  writes that PART row in <process_docs>/PARTS.md; a task without a section gets one (refusals: exit 1).""",
    "stale": """stale   lists open tickets that wait too long: SENT > stale.sent_minutes (30); ACCEPTED / TAKEN-OVER with
no file change in the card zones for > stale.accepted_hours (3). Skips RELEASED / CANCELLED cards. Local clock.""",
    "preload": """preload   read-only: bytes Claude Code loads every turn (CLAUDE.md, its @imports, .claude/rules/*.md without
paths:) against preload.claude_md_warn_kb / claude_md_max_kb / total_max_kb, and (when set; 0 = off) the lines of each
file against claude_md_max_lines / import_max_lines / rule_max_lines. Exit 1 when a max is passed.""",
    "steplog": steplog.__doc__.split("\n", 1)[1],
    "trash": """trash move <path>... --reason "<why>" | list | restore <id> | purge [--days 7] [--dry-run]
Moves files into <paths.trash>/<yyyyMMdd>/ with TRASH-LOG.md (cardflow/trash.py; see trash --help).
trash scan [--days N]  read-only: candidates to clean (config trash.scan); move only what the approver confirmed.""",
    "daily": """daily [--date yyyy-MM-dd] [--json] [--out FILE] [--apply]
Day report from steplog, cards and tickets only (never transcripts); writes <daily.folder>/<date>.md only with --apply
(cardflow/daily.py; see daily --help).""",
    "scope-check": """scope-check <card> [--json] [--out FILE]
Read-only: files changed since the card baseline that lie outside the card zones; exit 1 when one is found
(cardflow/scope.py; see scope-check --help).""",
    "outscan": """outscan <path>... [--json] [--out FILE]
Scans output files before [DONE] / sending: secrets (the gate rules) and the private word list (outscan.words_file);
prints file, line and code only, never the value; exit 1 on a hit (cardflow/outscan.py; see outscan --help).""",
    "task": """task new|list|claim|renew|note|done|release|stop|cancel|takeover|status|decide|tier <ID> [options]
The task protocol of mode multi: one folder per task under tasks.dir, one writer per file, atomic claim, write-set
overlap refused, lease and takeover, stop / cancel orders (cardflow/tasks.py; see task --help).
Exit code 0 done, 1 refused, 4 a STOP is pending.""",
    "ci-check": """ci-check [options]   the CI template check of the project (cardflow/cicheck.py; see ci-check --help).""",
    "repo-check": """repo-check [options] the repository settings check (cardflow/repocheck.py; see repo-check --help).""",
    "autonomy": """autonomy level|write|command|merge|env [options]   read-only: go on alone (exit 0 GO) or ask the
project owner first (exit 1 ASK), by autonomy.level (cardflow/autonomy.py; see autonomy --help).""",
}

# commands that live in their own module: main(argv, root) -> exit code
MODULES = {"trash": "trash", "daily": "daily", "scope-check": "scope", "outscan": "outscan", "task": "tasks",
           "ci-check": "cicheck", "repo-check": "repocheck", "autonomy": "autonomy"}


class Parser(argparse.ArgumentParser):
    """argparse with one-line refusals instead of a usage error (exit 1, like every other refusal)."""

    def error(self, message):
        raise core.CfError("REFUSED: %s (%s --help)" % (message, self.prog))


def _sub(sub, name):
    return sub.add_parser(name, help=HELP[name].split("\n")[0][:70], description=HELP[name],
                          formatter_class=argparse.RawDescriptionHelpFormatter, allow_abbrev=False)


def _root(p):
    p.add_argument("--root", default="", help="project root (default: the current folder upward)")


def build_parser():
    p = Parser(prog="flow.py", description=DESCRIPTION, formatter_class=argparse.RawDescriptionHelpFormatter,
               allow_abbrev=False)
    sub = p.add_subparsers(dest="command", metavar="<command>")
    x = _sub(sub, "manifest")
    x.add_argument("card", nargs="?", default="")
    x.add_argument("--baseline", action="store_true")
    x.add_argument("--as", dest="as_", default="")
    _root(x)
    x = _sub(sub, "checkpoint")
    x.add_argument("card", nargs="?", default="")
    x.add_argument("--as", dest="as_", default="")
    for name in ("done", "doing", "next", "check"):
        x.add_argument("--" + name, default="")
    _root(x)
    x = _sub(sub, "gate")
    x.add_argument("card", nargs="?", default="")
    x.add_argument("--as", dest="as_", default="")
    x.add_argument("--hosts", default="", help="comma list of python, ps5, ps7 (default: every host a test needs)")
    _root(x)
    x = _sub(sub, "ticket")
    x.add_argument("action", nargs="?", default="")
    x.add_argument("card", nargs="?", default="")
    for name in ("as", "to", "phase", "note", "agent", "session"):
        x.add_argument("--" + name, dest=name + "_" if name == "as" else name, default="")
    x.add_argument("--freeze", action="store_true")
    x.add_argument("--session-map", dest="session_map", default="", help=argparse.SUPPRESS)   # tests only
    _root(x)
    x = _sub(sub, "intake")
    x.add_argument("card", nargs="?", default="")
    _root(x)
    x = _sub(sub, "release")
    x.add_argument("card", nargs="?", default="")
    x.add_argument("--if-safe", dest="if_safe", action="store_true")
    x.add_argument("--dry-run", dest="dry_run", action="store_true")
    x.add_argument("--as", dest="as_", default="")
    _root(x)
    x = _sub(sub, "board")
    x.add_argument("action", nargs="?", default="")
    x.add_argument("task", nargs="?", default="")
    x.add_argument("part", nargs="?", default="")
    for name in ("session", "state", "result", "next"):
        x.add_argument("--" + name, dest="b_" + name, default="")
    _root(x)
    x = _sub(sub, "stale")
    x.add_argument("--now", default="", help=argparse.SUPPRESS)      # tests only: yyyy-MM-ddTHH:mm
    _root(x)
    x = _sub(sub, "preload")
    _root(x)
    x = _sub(sub, "steplog")
    x.add_argument("action", nargs="?", default="")
    x.add_argument("task", nargs="?", default="")
    x.add_argument("--task", dest="task_opt", default="")
    for name in ("step", "as", "type", "model", "note", "result", "from", "to", "csv"):
        x.add_argument("--" + name, dest=name + "_" if name in ("as", "from") else name, default="")
    x.add_argument("--days", type=int, default=None)
    x.add_argument("--dry-run", dest="dry_run", action="store_true")
    _root(x)
    for name in MODULES:
        sub.add_parser(name, help=HELP[name].split("\n")[0][:70], add_help=False)
    return p


def run_module(command, argv, script_dir):
    """flow.py trash|daily|scope-check|outscan ... -> cardflow.<module>.main(argv, root); --root is taken out here."""
    rest, root, i = [], "", 0
    while i < len(argv):
        if argv[i] == "--root" and i + 1 < len(argv):
            root = argv[i + 1]
            i += 2
            continue
        if argv[i].startswith("--root="):
            root = argv[i][len("--root="):]
        else:
            rest.append(argv[i])
        i += 1
    try:
        module = importlib.import_module(__package__ + "." + MODULES[command])
    except ImportError as exc:
        core.out("ERROR: the %s command is not available (cardflow/%s.py: %s)." % (command, MODULES[command], exc))
        return 1
    if any(a in ("-h", "--help") for a in rest):
        return int(module.main(rest, root or "") or 0)
    try:
        resolved = core.resolve_root(root, script_dir)
        core.Project(resolved)
    except core.CfError as exc:
        core.out(exc.message)
        return 1
    return int(module.main(rest, resolved) or 0)


def main(argv=None, script_dir=None):
    if argv is None:
        argv = sys.argv[1:]
    for stream in (sys.stdout, sys.stderr):
        if hasattr(stream, "reconfigure"):
            try:
                stream.reconfigure(encoding="utf-8", errors="replace")
            except (ValueError, OSError):
                pass
    if argv and argv[0] in MODULES:
        return run_module(argv[0], argv[1:], script_dir)
    parser = build_parser()
    try:
        args = parser.parse_args(argv)
    except SystemExit as exc:                     # --help
        return exc.code if isinstance(exc.code, int) else 0
    except core.CfError as exc:
        core.out(exc.message)
        return 1
    if not args.command:
        parser.print_help()
        return 1
    if args.command == "board" and not args.action:
        try:
            board.board(core.Project(core.resolve_root(args.root, script_dir)))
        except Exception as exc:                  # errors are warnings only: exit code is always 0
            core.warn("board: %s (warning only)" % core.message_of(exc))
        return 0
    try:
        p = core.Project(core.resolve_root(args.root, script_dir))
        return dispatch(p, args) or 0
    except Exception as exc:
        core.out(core.message_of(exc))
        return 1
    finally:
        sys.stdout.flush()


def dispatch(p, a):
    c = a.command
    if c == "manifest":
        return ticket.manifest(p, a.card, a.baseline, a.as_)
    if c == "checkpoint":
        return ticket.checkpoint(p, a.card, a.as_, a.done, a.doing, a.next, a.check)
    if c == "gate":
        hosts = [h.strip() for h in a.hosts.split(",") if h.strip()] if a.hosts else None
        return gate.gate(p, a.card, a.as_, hosts)
    if c == "ticket":
        return ticket.ticket(p, a.action, a.card, a.as_, a.to, a.phase, a.note, a.agent, a.session, a.freeze,
                             a.session_map)
    if c == "intake":
        return release.intake(p, a.card)
    if c == "release":
        return release.release(p, a.card, a.as_, a.if_safe, a.dry_run)
    if c == "board":                              # with an action: only "board part" (the plain board is above)
        if a.action != "part":
            core.refuse("board knows only 'part' (flow.py board --help).")
        board.part(p, a.task, a.part, a.b_session, a.b_state, a.b_result, a.b_next)
        return 0
    if c == "stale":
        when = core.now()
        if a.now:
            when = core.parse_at(a.now)
            if when is None:
                core.refuse("--now '%s' is not yyyy-MM-ddTHH:mm." % a.now)
        board.stale(p, when)
        return 0
    if c == "preload":
        return preload.preload(p)
    if c == "steplog":
        a.task = a.task or a.task_opt
        return steplog.steplog(p, a)
    core.refuse("unknown command '%s'." % c)
