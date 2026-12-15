#!/usr/bin/env python3
"""golden_diff.py - run two commands on the same input files and compare their output (standard library only).

  golden_diff.py --inputs DIR --cmd-a CMD --cmd-b CMD [--glob PATTERN] [--mode arg|stdin]
                 [--trim] [--report FILE] [--json] [--apply]

CMD is a JSON list (["python","a.py"]) or a shell-style string; it is run without a shell. For each input
file, --mode arg (default) appends the file path as the last argument, --mode stdin feeds the file on
stdin. Compared: exit code and stdout. --trim ignores trailing whitespace on each line and at the end.
Dry run by default: lists the files and the commands. --apply runs both commands on every file
(trusted commands only). --report FILE writes the full diff (never overwrites an existing file).
Exit code: 0 = every input matches, 1 = at least one difference, 2 = unusable input.
"""
import argparse
import difflib
import fnmatch
import json
import os
import shlex
import subprocess
import sys

OUTPUT_CAP = 30000
SHOW_FILES = 10
SHOW_LINES = 12


def cap(text):
    if len(text) <= OUTPUT_CAP:
        return text
    return text[:OUTPUT_CAP - 80] + "\n... cut at %d characters; use --report FILE for the rest" % OUTPUT_CAP


def usage_error(message, fix):
    print("ERROR: %s\nFix: %s" % (message, fix), file=sys.stderr)
    return 2


def parse_cmd(text):
    text = text.strip()
    if text.startswith("["):
        value = json.loads(text)
        if not isinstance(value, list) or not value or not all(isinstance(v, str) for v in value):
            raise ValueError("not a list of strings")
        return value
    value = shlex.split(text)
    if not value:
        raise ValueError("empty command")
    return value


def run_one(command, path, mode, timeout):
    cmd = list(command) + ([path] if mode == "arg" else [])
    stdin = open(path, "rb") if mode == "stdin" else subprocess.DEVNULL
    try:
        proc = subprocess.run(cmd, stdin=stdin, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, timeout=timeout)
        return proc.returncode, proc.stdout.decode("utf-8", "replace")
    except subprocess.TimeoutExpired:
        return "timeout", ""
    finally:
        if mode == "stdin":
            stdin.close()


def normalize(text, trim):
    text = text.replace("\r\n", "\n")
    if trim:
        text = "\n".join(line.rstrip() for line in text.split("\n")).rstrip("\n") + "\n"
    return text


def main(argv=None):
    parser = argparse.ArgumentParser(prog="golden_diff.py")
    parser.add_argument("--inputs", required=True)
    parser.add_argument("--cmd-a", required=True)
    parser.add_argument("--cmd-b", required=True)
    parser.add_argument("--glob", default="*")
    parser.add_argument("--mode", choices=("arg", "stdin"), default="arg")
    parser.add_argument("--trim", action="store_true")
    parser.add_argument("--timeout", type=float, default=60.0)
    parser.add_argument("--report")
    parser.add_argument("--json", action="store_true")
    parser.add_argument("--apply", action="store_true")
    try:
        args = parser.parse_args(argv)
    except SystemExit as exc:
        return 2 if exc.code not in (0, None) else 0
    try:
        cmd_a, cmd_b = parse_cmd(args.cmd_a), parse_cmd(args.cmd_b)
    except ValueError as exc:
        return usage_error("cannot read a command (%s)" % exc, 'give a JSON list such as ["python","port.py"] or a quoted string')
    if not os.path.isdir(args.inputs):
        return usage_error("%s is not a folder" % args.inputs, "pass the folder of golden inputs with --inputs")
    files = sorted(n for n in os.listdir(args.inputs)
                   if os.path.isfile(os.path.join(args.inputs, n)) and fnmatch.fnmatch(n, args.glob))
    if not files:
        return usage_error("no input files match %r in %s" % (args.glob, args.inputs), "add input files or change --glob")
    if args.report and os.path.exists(args.report):
        return usage_error("%s already exists" % args.report, "choose a new --report file name")
    if not args.apply:
        print("DRY RUN: %d input files in %s, mode %s" % (len(files), args.inputs, args.mode))
        print("  A: %s\n  B: %s" % (json.dumps(cmd_a), json.dumps(cmd_b)))
        print("Next: add --apply to run both commands on every file (trusted commands only).")
        return 0
    rows, full = [], []
    for name in files:
        path = os.path.join(args.inputs, name)
        try:
            code_a, out_a = run_one(cmd_a, path, args.mode, args.timeout)
            code_b, out_b = run_one(cmd_b, path, args.mode, args.timeout)
        except OSError as exc:
            return usage_error("cannot start a command: %s" % exc, "check the program name or path")
        out_a, out_b = normalize(out_a, args.trim), normalize(out_b, args.trim)
        same = code_a == code_b and out_a == out_b
        diff = []
        if not same:
            diff = list(difflib.unified_diff(out_a.splitlines(), out_b.splitlines(), "A", "B", lineterm="", n=1))
            if code_a != code_b:
                diff.insert(0, "exit code A=%s B=%s" % (code_a, code_b))
        rows.append({"input": name, "same": same, "exit_a": code_a, "exit_b": code_b, "diff": diff[:SHOW_LINES]})
        if not same:
            full.append("== %s\n%s" % (name, "\n".join(diff)))
    different = [r for r in rows if not r["same"]]
    if args.report:
        with open(args.report, "x", encoding="utf-8", newline="\n") as handle:
            handle.write("\n".join(full) + ("\n" if full else ""))
    if args.json:
        print(cap(json.dumps({"result": "FAIL" if different else "PASS", "total": len(rows),
                              "different": len(different), "rows": rows})))
    else:
        print("%s: %d of %d inputs differ" % ("FAIL" if different else "PASS", len(different), len(rows)))
        for r in different[:SHOW_FILES]:
            print("--- %s" % r["input"])
            print("\n".join(r["diff"]))
        if len(different) > SHOW_FILES:
            print("... %d more; use --report FILE for the full diff" % (len(different) - SHOW_FILES))
        if different:
            print("Fix: make the port produce the same output as the source for these inputs, or record why "
                  "the difference is intended.")
        if args.report:
            print("Report file: %s" % args.report)
    return 1 if different else 0


if __name__ == "__main__":
    sys.exit(main())
