#!/usr/bin/env python3
"""bench.py - small timing harness (standard library only, no network).

  bench.py run [--runs N] [--warmup W] [--timeout S] [--out FILE] [--json] [--apply] -- COMMAND [ARGS...]
  bench.py compare BASE.json NEW.json [--threshold PERCENT] [--json]

`run` is a dry run: it prints what it would execute. With --apply it runs COMMAND (no shell) W warm-up
times, then N timed times, and prints median / min / max in milliseconds; --out writes the JSON result
(an existing file is never overwritten). `compare` reads two results and checks the median: exit 1 when
NEW is slower than BASE by more than the threshold (default 10 percent).
Exit code: 0 = pass, 1 = check failed (command failed or regression), 2 = unusable command or input.
"""
import argparse
import json
import os
import statistics
import subprocess
import sys
import time

OUTPUT_CAP = 30000


def cap(text):
    if len(text) <= OUTPUT_CAP:
        return text
    return text[:OUTPUT_CAP - 80] + "\n... cut at %d characters; use --out FILE for the full result" % OUTPUT_CAP


def fail_usage(message, fix):
    print("ERROR: %s\nFix: %s" % (message, fix), file=sys.stderr)
    return 2


def measure(command, runs, warmup, timeout):
    """Return (times_ms, failed_exit_code or None)."""
    times = []
    for index in range(warmup + runs):
        start = time.perf_counter()
        try:
            proc = subprocess.run(command, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, timeout=timeout)
        except subprocess.TimeoutExpired:
            return times, "timeout"
        elapsed = (time.perf_counter() - start) * 1000.0
        if proc.returncode != 0:
            return times, proc.returncode
        if index >= warmup:
            times.append(elapsed)
    return times, None


def summarize(times):
    return {"median_ms": round(statistics.median(times), 3), "min_ms": round(min(times), 3),
            "max_ms": round(max(times), 3), "runs": len(times), "times_ms": [round(t, 3) for t in times]}


def cmd_run(args):
    command = list(args.command)
    if command and command[0] == "--":
        command = command[1:]
    if not command:
        return fail_usage("no command given", "put the command after --, e.g. bench.py run --runs 5 -- python app.py")
    if args.runs < 1 or args.warmup < 0 or args.timeout <= 0:
        return fail_usage("runs must be >= 1, warmup >= 0, timeout > 0", "pass sane numbers, e.g. --runs 5 --warmup 1")
    if args.out and os.path.exists(args.out):
        return fail_usage("%s already exists" % args.out, "choose a new --out file name; results are never overwritten")
    if not args.apply:
        print("DRY RUN: would run %s  (%d warm-up + %d timed)" % (json.dumps(command), args.warmup, args.runs))
        print("Next: add --apply to run it.")
        return 0
    try:
        times, bad = measure(command, args.runs, args.warmup, args.timeout)
    except OSError as exc:
        return fail_usage("cannot start the command: %s" % exc, "check the program name or path")
    if bad is not None:
        print("FAIL: the command did not finish cleanly (%s) after %d timed runs\nFix: make the command exit 0 "
              "before timing it; a failing command gives meaningless numbers." % (bad, len(times)))
        return 1
    result = {"tool": "bench.py", "command": command, "warmup": args.warmup}
    result.update(summarize(times))
    if args.out:
        with open(args.out, "x", encoding="utf-8", newline="\n") as handle:
            json.dump(result, handle, indent=2)
            handle.write("\n")
    if args.json:
        print(cap(json.dumps(result)))
    else:
        print("PASS: median %.1f ms, min %.1f ms, max %.1f ms over %d runs" % (
            result["median_ms"], result["min_ms"], result["max_ms"], result["runs"]))
        if args.out:
            print("Result file: %s" % args.out)
    return 0


def load(path):
    try:
        with open(path, encoding="utf-8") as handle:
            data = json.load(handle)
        if not isinstance(data, dict) or not isinstance(data.get("median_ms"), (int, float)):
            raise ValueError("no median_ms")
        return data
    except (OSError, ValueError) as exc:
        raise SystemExit(fail_usage("cannot read %s as a bench.py result (%s)" % (path, exc),
                                    "pass files written by `bench.py run --out`"))


def cmd_compare(args):
    base, new = load(args.base), load(args.new)
    if args.threshold < 0:
        return fail_usage("threshold must be >= 0", "use e.g. --threshold 10")
    if base["median_ms"] <= 0:
        return fail_usage("base median is 0", "re-measure with a command that takes measurable time")
    change = (new["median_ms"] - base["median_ms"]) / base["median_ms"] * 100.0
    regressed = change > args.threshold
    result = {"base_median_ms": base["median_ms"], "new_median_ms": new["median_ms"],
              "change_percent": round(change, 2), "threshold_percent": args.threshold,
              "result": "FAIL" if regressed else "PASS"}
    if args.json:
        print(cap(json.dumps(result)))
    else:
        print("%s: median %.1f ms -> %.1f ms (%+.1f%%, threshold %.1f%%)" % (
            result["result"], base["median_ms"], new["median_ms"], change, args.threshold))
        if regressed:
            print("Fix: find what slowed it down (one change at a time), or raise --threshold only with a reason.")
    return 1 if regressed else 0


def main(argv=None):
    parser = argparse.ArgumentParser(prog="bench.py", description="timing harness")
    sub = parser.add_subparsers(dest="cmd")
    run = sub.add_parser("run")
    run.add_argument("--runs", type=int, default=5)
    run.add_argument("--warmup", type=int, default=1)
    run.add_argument("--timeout", type=float, default=300.0)
    run.add_argument("--out")
    run.add_argument("--json", action="store_true")
    run.add_argument("--apply", action="store_true")
    run.add_argument("command", nargs=argparse.REMAINDER)
    cmp_ = sub.add_parser("compare")
    cmp_.add_argument("base")
    cmp_.add_argument("new")
    cmp_.add_argument("--threshold", type=float, default=10.0)
    cmp_.add_argument("--json", action="store_true")
    try:
        args = parser.parse_args(argv)
    except SystemExit as exc:
        return 2 if exc.code not in (0, None) else 0
    if args.cmd == "run":
        return cmd_run(args)
    if args.cmd == "compare":
        return cmd_compare(args)
    parser.print_usage(sys.stderr)
    return 2


if __name__ == "__main__":
    sys.exit(main())
