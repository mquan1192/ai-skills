#!/usr/bin/env python3
"""go_check.py - run the Go checks in a fixed order and summarize them (standard library only).

  go_check.py --project DIR [--go PATH] [--gofmt PATH] [--steps fmt,vet,test] [--timeout S] [--json] [--apply]

Order: gofmt -l (any file listed = fail), go vet ./..., go test ./... . The environment is set to
GOPROXY=off, GOFLAGS=-mod=readonly and GOTOOLCHAIN=local, so nothing is downloaded and go.mod is not
changed. Dry run by default: the commands are printed, nothing runs. --apply runs them (tests execute
project code: trusted code only). --go gives the full path of go; gofmt is looked up next to it.
Exit code: 0 = every step passed, 1 = a step failed, 2 = unusable input (no go.mod, no go / gofmt).
"""
import argparse
import json
import os
import shutil
import subprocess
import sys

OUTPUT_CAP = 30000
ORDER = ["fmt", "vet", "test"]
ENV = {"GOPROXY": "off", "GOFLAGS": "-mod=readonly", "GOTOOLCHAIN": "local"}


def cap(text):
    if len(text) <= OUTPUT_CAP:
        return text
    return text[:OUTPUT_CAP - 80] + "\n... cut at %d characters; use --json to a file for the rest" % OUTPUT_CAP


def usage_error(message, fix):
    print("ERROR: %s\nFix: %s" % (message, fix), file=sys.stderr)
    return 2


def find_gofmt(go, explicit):
    if explicit:
        return explicit
    base = os.path.dirname(go) if os.path.isfile(go) else ""
    for name in ("gofmt.exe", "gofmt"):
        candidate = os.path.join(base, name) if base else shutil.which(name)
        if candidate and os.path.isfile(candidate):
            return candidate
    return shutil.which("gofmt") or "gofmt"


def main(argv=None):
    parser = argparse.ArgumentParser(prog="go_check.py")
    parser.add_argument("--project", required=True)
    parser.add_argument("--go", default="go")
    parser.add_argument("--gofmt")
    parser.add_argument("--steps", default=",".join(ORDER))
    parser.add_argument("--timeout", type=float, default=900.0)
    parser.add_argument("--json", action="store_true")
    parser.add_argument("--apply", action="store_true")
    try:
        args = parser.parse_args(argv)
    except SystemExit as exc:
        return 2 if exc.code not in (0, None) else 0
    steps = [s.strip() for s in args.steps.split(",") if s.strip()]
    unknown = [s for s in steps if s not in ORDER]
    if not steps or unknown:
        return usage_error("unknown step %s" % (unknown or "(none)"), "use a subset of fmt,vet,test")
    steps.sort(key=ORDER.index)
    if not os.path.isfile(os.path.join(args.project, "go.mod")):
        return usage_error("no go.mod in %s" % args.project, "pass the folder that holds go.mod with --project")
    if not os.path.isfile(args.go) and shutil.which(args.go) is None:
        return usage_error("go not found (%s)" % args.go, "pass the full path with --go")
    gofmt = find_gofmt(args.go, args.gofmt)
    table = {"fmt": [gofmt, "-l", "."], "vet": [args.go, "vet", "./..."], "test": [args.go, "test", "./..."]}
    commands = [(s, table[s]) for s in steps]
    if not args.apply:
        if args.json:
            print(cap(json.dumps({"dry_run": True, "project": args.project, "env": ENV,
                                  "commands": [{"step": s, "command": c} for s, c in commands]})))
        else:
            print("DRY RUN: %d steps in %s (env %s)" % (len(commands), args.project,
                                                         " ".join("%s=%s" % kv for kv in sorted(ENV.items()))))
            for s, c in commands:
                print("  %-5s %s" % (s, json.dumps(c)))
            print("Next: add --apply to run them (trusted code only).")
        return 0
    env = dict(os.environ)
    env.update(ENV)
    results = []
    for step, command in commands:
        try:
            proc = subprocess.run(command, cwd=args.project, env=env, stdout=subprocess.PIPE,
                                  stderr=subprocess.STDOUT, timeout=args.timeout)
            code, text = proc.returncode, proc.stdout.decode("utf-8", "replace")
        except subprocess.TimeoutExpired:
            code, text = -1, "timeout after %s s" % args.timeout
        except OSError as exc:
            return usage_error("cannot start %s: %s" % (command[0], exc), "check the --go / --gofmt path")
        ok = code == 0 and not (step == "fmt" and text.strip())
        results.append({"step": step, "exit": code, "ok": ok, "tail": text.strip().splitlines()[-8:]})
        if not ok:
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
            hint = "run gofmt -w on the files listed" if r["step"] == "fmt" else "correct the first failure"
            print("Fix: %s, then run `go_check.py --project %s --steps %s --apply`." % (hint, args.project, r["step"]))
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
