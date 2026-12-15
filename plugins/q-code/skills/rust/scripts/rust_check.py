#!/usr/bin/env python3
"""rust_check.py - run the Rust checks in a fixed order and summarize them (standard library only).

  rust_check.py --project DIR [--cargo PATH] [--steps fmt,check,clippy,test] [--timeout S] [--json] [--apply]

Order: cargo fmt --check, cargo check, cargo clippy -D warnings, cargo test. Every cargo call gets --offline,
so nothing is downloaded. Dry run by default: the commands are printed, nothing runs. --apply runs them.
--cargo gives the full path of cargo (default: `cargo` on PATH). Nothing from the project is executed
except what cargo itself runs (build scripts and tests): use --apply on trusted code only.
Exit code: 0 = every step passed, 1 = a step failed, 2 = unusable input (no Cargo.toml, no cargo).
"""
import argparse
import json
import os
import shutil
import subprocess
import sys

OUTPUT_CAP = 30000
STEPS = {
    "fmt": ["fmt", "--check"],
    "check": ["check", "--offline", "--all-targets"],
    "clippy": ["clippy", "--offline", "--all-targets", "--", "-D", "warnings"],
    "test": ["test", "--offline"],
}
ORDER = ["fmt", "check", "clippy", "test"]


def cap(text):
    if len(text) <= OUTPUT_CAP:
        return text
    return text[:OUTPUT_CAP - 80] + "\n... cut at %d characters; use --json to a file for the rest" % OUTPUT_CAP


def usage_error(message, fix):
    print("ERROR: %s\nFix: %s" % (message, fix), file=sys.stderr)
    return 2


def build(cargo, step):
    return [cargo] + STEPS[step]


def main(argv=None):
    parser = argparse.ArgumentParser(prog="rust_check.py")
    parser.add_argument("--project", required=True)
    parser.add_argument("--cargo", default="cargo")
    parser.add_argument("--steps", default=",".join(ORDER))
    parser.add_argument("--timeout", type=float, default=900.0)
    parser.add_argument("--json", action="store_true")
    parser.add_argument("--apply", action="store_true")
    try:
        args = parser.parse_args(argv)
    except SystemExit as exc:
        return 2 if exc.code not in (0, None) else 0
    steps = [s.strip() for s in args.steps.split(",") if s.strip()]
    unknown = [s for s in steps if s not in STEPS]
    if not steps or unknown:
        return usage_error("unknown step %s" % (unknown or "(none)"), "use a subset of fmt,check,clippy,test")
    steps.sort(key=ORDER.index)
    if not os.path.isfile(os.path.join(args.project, "Cargo.toml")):
        return usage_error("no Cargo.toml in %s" % args.project, "pass the folder that holds Cargo.toml with --project")
    cargo = args.cargo
    if not os.path.isfile(cargo) and shutil.which(cargo) is None:
        return usage_error("cargo not found (%s)" % cargo, "pass the full path with --cargo")
    commands = [(s, build(cargo, s)) for s in steps]
    if not args.apply:
        if args.json:
            print(cap(json.dumps({"dry_run": True, "project": args.project,
                                  "commands": [{"step": s, "command": c} for s, c in commands]})))
        else:
            print("DRY RUN: %d steps in %s" % (len(commands), args.project))
            for s, c in commands:
                print("  %-6s %s" % (s, json.dumps(c)))
            print("Next: add --apply to run them (trusted code only).")
        return 0
    results = []
    for step, command in commands:
        try:
            proc = subprocess.run(command, cwd=args.project, stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                                  timeout=args.timeout)
            code, text = proc.returncode, proc.stdout.decode("utf-8", "replace")
        except subprocess.TimeoutExpired:
            code, text = -1, "timeout after %s s" % args.timeout
        except OSError as exc:
            return usage_error("cannot start %s: %s" % (command[0], exc), "check the --cargo path")
        results.append({"step": step, "exit": code, "ok": code == 0, "tail": text.strip().splitlines()[-8:]})
        if code != 0:
            break
    failed = [r for r in results if not r["ok"]]
    if args.json:
        print(cap(json.dumps({"result": "FAIL" if failed else "PASS", "steps": results})))
    else:
        print("%s: %s" % ("FAIL" if failed else "PASS",
                          ", ".join("%s %s" % (r["step"], "ok" if r["ok"] else "FAILED") for r in results)))
        for r in failed:
            print("--- %s (exit %s), last lines:" % (r["step"], r["exit"]))
            print(cap("\n".join(r["tail"])))
            print("Fix: correct the first failing step, then run `rust_check.py --project %s --steps %s --apply`." % (
                args.project, r["step"]))
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
