#!/usr/bin/env python3
"""<name>.py - <one line: what it checks or makes>.

Template for a plugin script that follows the script contract (docs/maintainers/STANDARDS.md, "Script contract").
Copy it to plugins/<plugin>/skills/<skill>/scripts/<name>.py (or plugins/<plugin>/scripts/), rename, then replace
every <...> and the body of work(). Standard library only, Python 3.8+.

Usage: python <name>.py <input> [--json] [--out FILE] [--apply] [--limit N]
  <input>    the file or folder to read
  --json     machine-readable result on stdout (same exit code), cut like the screen: "total", "truncated", "next"
  --out FILE full report as a file (all findings; JSON with --json); the screen gets the summary and the path
  --apply    write the change; without it the script only says what it would write (dry run)
  --limit N  findings printed (default 20, never more than fits in 40 lines); the rest goes to --out or is counted
Exit code: 0 = done / no finding, 1 = a finding or a refused write, 2 = wrong arguments or unreadable input.
"""
import argparse
import json
import os
import sys

SUMMARY_LINES = 40         # contract 1: at most 40 lines (and about 4 KB) on screen by default
MAX_CHARS = 30000          # contract 7: never print more than this in one run (Claude Code cuts command output there)


def work(path, apply):
    """Return (findings, written). A finding is {"rule", "where", "message", "fix"}.
    Replace with the real work; never write unless apply is true (contract 5)."""
    findings = []
    if not os.path.exists(path):
        raise ValueError("input not found: %s; give an existing file or folder" % path)
    written = []
    return findings, written


def line(f):
    """Contract 4: every finding names the rule and how to fix it."""
    return "FAIL %s %s: %s; fix: %s" % (f["rule"], f["where"], f["message"], f["fix"])


def headline(findings, written, args):
    """Contract 1: the first line says the result."""
    return "<name>: %s (%d finding(s)%s)" % ("FAIL" if findings else "OK", len(findings),
                                             ", %d file(s) %s" % (len(written), "written" if args.apply else
                                                                  "would be written") if written else "")


def next_command(args):
    """Contract 6: the command that gets the rest."""
    return "python %s %s%s --out <file>" % (os.path.basename(__file__), args.input, " --json" if args.json else "")


def result(findings, written, args, shown):
    """Contract 2: the same result as the screen, machine-readable."""
    data = {"result": "FAIL" if findings else "OK", "total": len(findings), "findings": shown,
            "truncated": len(shown) < len(findings), "written": written, "applied": bool(args.apply)}
    if data["truncated"]:
        data["next"] = next_command(args)
    if args.out:
        data["full_report"] = args.out
    return data


def save(findings, written, args):
    """Contract 1: the full report goes to --out. A path that cannot be written is an input error (contract 4)."""
    try:
        with open(args.out, "w", encoding="utf-8", newline="\n") as handle:
            if args.json:
                json.dump(result(findings, written, args, findings), handle, ensure_ascii=False, indent=1)
                handle.write("\n")
            else:
                handle.write("\n".join([headline(findings, written, args)] + [line(f) for f in findings]) + "\n")
    except OSError as exc:
        raise ValueError("cannot write --out %s (%s); give a file in a folder that exists"
                         % (args.out, exc.strerror or exc))


def report(findings, written, args):
    """Contract 1, 6, 7: summary first, then findings, the path of the full report and the next command.
    The fixed lines are counted first, so the cap of 40 lines never drops them; findings shrink to fit."""
    tail = []
    if args.out:
        tail.append("full report: %s" % args.out)
    if written and not args.apply:
        tail.append("dry run; to write: python %s %s --apply" % (os.path.basename(__file__), args.input))
    count = max(0, min(args.limit, SUMMARY_LINES - 2 - len(tail)))     # 2 = the headline and the "next" line
    while True:
        shown = findings[:count]
        rest = len(findings) - len(shown)
        out = [headline(findings, written, args)] + [line(f) for f in shown]
        if rest > 0:
            out.append("%d more finding(s); next: %s" % (rest, next_command(args)))
        text = "\n".join(out + tail)
        if len(text) <= MAX_CHARS or count == 0:
            return text
        count //= 2                                                     # contract 7: long lines, fewer findings


def json_report(findings, written, args):
    """Contract 2, 7: at most --limit findings and never more than MAX_CHARS; "next" says how to get the rest."""
    count = max(0, args.limit)
    while True:
        text = json.dumps(result(findings, written, args, findings[:count]), ensure_ascii=False)
        if len(text) <= MAX_CHARS or count == 0:
            return text
        count //= 2


def main(argv=None):
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("input")
    parser.add_argument("--json", action="store_true")
    parser.add_argument("--out")
    parser.add_argument("--apply", action="store_true")
    parser.add_argument("--limit", type=int, default=20)
    args = parser.parse_args(argv)          # wrong arguments: argparse exits 2 with the usage line
    try:
        findings, written = work(args.input, args.apply)
        if args.out:
            save(findings, written, args)
    except (OSError, ValueError) as exc:
        print("ERROR %s" % exc)             # contract 4: what is wrong and what to do
        return 2
    print(json_report(findings, written, args) if args.json else report(findings, written, args))
    return 1 if findings else 0             # contract 3: the exit code decides "done"; no flag relaxes it


if __name__ == "__main__":
    sys.exit(main())
