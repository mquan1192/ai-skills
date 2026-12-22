#!/usr/bin/env python3
"""cicheck.py - ci-check: the check a CI job runs on a project that uses Q Kit. Writes nothing.

Usage (through flow.py, or alone for tests):
  flow.py ci-check [--allow-no-tests] [--json]
  python cicheck.py --root <project> ...

What it does, in this order:
1. Secret scan (the rules of the gate, core.SECRET_RULES) over every file of the project, except the folder names of
   zones.ignore (default .git, node_modules, ...), the trash and process-log folders (paths.trash,
   paths.process_log), binary files and files over 5 MB (listed as skipped). Only file, line and rule are printed,
   never the value.
2. Every gate.tests command of the config, the way gate runs them (platform shell, cwd, timeout_s).
No receipt, no log, no file is written: a CI machine checks; the gate of a card stays the release proof.
A project without gate.tests FAILs (a CI check that runs no test proves nothing); --allow-no-tests lets the secret
scan alone pass.

Output: lines "SECRET <file>:<line> (<rule>) - value not shown", "TEST FAIL <name> (exit n)" with its last lines,
"SKIPPED <file> (<why>)", then one summary line "ci-check: PASS|FAIL . secrets n . tests p/t PASS".
--json prints one JSON object instead.
Exit code: 0 PASS, 1 FAIL, 2 wrong input (the message says how to fix it).
Standard library only, Python 3.8+.
"""
import argparse
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
try:
    from . import core, gate
except ImportError:                                   # started as a script, or loaded without its package
    _scripts = os.path.dirname(HERE)
    if _scripts not in sys.path:
        sys.path.insert(0, _scripts)
    from cardflow import core, gate

MAX_BYTES = 5 * 1024 * 1024
TAIL_LINES = 8


def emit(text):
    sys.stdout.write(text + "\n")


def scan_secrets(p):
    """([{file, line, rule}], [(file, why)]) over the project tree; values never kept."""
    skip_names = p.zone_ignore()
    skip_rel = []
    for key in ("trash", "process_log"):
        try:
            skip_rel.append(p.rel(key).lower() + "/")
        except core.CfError:
            pass
    hits, skipped = [], []
    for e in core.path_list("under", p.root, skip=skip_names):
        low = e.rel.lower() + "/"
        if any(low.startswith(r) for r in skip_rel):
            continue
        if e.length > MAX_BYTES:
            skipped.append((e.rel, "over 5 MB"))
            continue
        data = core.read_bytes(e.full)
        if data[:2] in (b"\xff\xfe", b"\xfe\xff"):
            text = core.decode_text(data)
        elif b"\x00" in data[:8000]:
            skipped.append((e.rel, "binary"))
            continue
        else:
            text = data.decode("utf-8", "replace")
        for line, rule in core.find_secrets_in_text(text):
            hits.append({"file": e.rel, "line": line, "rule": rule})
    return hits, skipped


def run_tests(p):
    results = []
    for t in gate.gate_tests(p):
        r = gate.run_declared(p, t)
        results.append({"name": t["name"], "exit": int(r.exit), "result": r.result, "tail": list(r.tail)})
    return results


def check(p, allow_no_tests=False):
    hits, skipped = scan_secrets(p)
    tests = run_tests(p)
    reasons = []
    if hits:
        reasons.append("secret scan: %d finding(s)" % len(hits))
    failed = [t for t in tests if t["result"] != "PASS"]
    if failed:
        reasons.append("tests: %d of %d not PASS" % (len(failed), len(tests)))
    if not tests and not allow_no_tests:
        reasons.append("no tests: the config has no gate.tests command (add one, or run with --allow-no-tests)")
    return {"result": "FAIL" if reasons else "PASS", "secrets": hits, "skipped": skipped, "tests": tests,
            "reasons": reasons}


def masked(line):
    """A test's own output can carry anything: a line that looks like a secret is not printed."""
    return "[MASKED line]" if core.find_secrets_in_text(line) else line


def report(rec):
    for h in rec["secrets"]:
        emit("SECRET %s:%d (%s) - value not shown" % (h["file"], h["line"], h["rule"]))
    for name, why in rec["skipped"]:
        emit("SKIPPED %s (%s)" % (name, why))
    for t in rec["tests"]:
        if t["result"] != "PASS":
            emit("TEST %s %s (exit %d)" % (t["result"], t["name"], t["exit"]))
            for line in t["tail"][-TAIL_LINES:]:
                emit("   " + masked(line))
    for r in rec["reasons"]:
        emit("  - " + r)
    passed = len([t for t in rec["tests"] if t["result"] == "PASS"])
    emit("ci-check: %s %s secrets %d %s tests %d/%d PASS" % (rec["result"], core.DOT, len(rec["secrets"]), core.DOT,
                                                            passed, len(rec["tests"])))


def parser():
    ap = argparse.ArgumentParser(prog="flow.py ci-check", description=__doc__.split("\n")[0])
    ap.add_argument("--allow-no-tests", action="store_true", help="pass with the secret scan alone")
    ap.add_argument("--json", action="store_true", help="one JSON object instead of the lines")
    ap.add_argument("--root", default="", help=argparse.SUPPRESS)
    return ap


def main(argv, root):
    args = parser().parse_args(argv)
    try:
        p = core.Project(root or core.resolve_root(args.root, HERE))
        rec = check(p, args.allow_no_tests)
    except core.CfError as exc:
        emit(exc.message)
        return 2
    if args.json:
        out = dict(rec)
        out["tests"] = [{k: v for k, v in t.items() if k != "tail"} for t in rec["tests"]]
        out["skipped"] = [{"file": f, "why": w} for f, w in rec["skipped"]]
        emit(json.dumps(out, ensure_ascii=False))
    else:
        report(rec)
    return 0 if rec["result"] == "PASS" else 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:], ""))
