#!/usr/bin/env python3
"""inputs_check.py - the one test of the sample project (gate.tests "inputs", run by flow.py ci-check and gate).

Checks that every input listed in .workflow/tasks/*/TASK.json still has the SHA-256 written there, and that
kb/VERSION is a version X.Y.Z. Prints one line, "inputs: OK ..." or "inputs: FAIL ..." with every problem.
Exit code 0 / 1. Run from the project root: python -I -B checks/inputs_check.py
Standard library only, Python 3.8+.
"""
import glob
import hashlib
import json
import os
import re
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))


def sha256(path):
    with open(path, "rb") as handle:
        return hashlib.sha256(handle.read()).hexdigest()


def main():
    problems, count = [], 0
    for task in sorted(glob.glob(os.path.join(ROOT, ".workflow", "tasks", "*", "TASK.json"))):
        with open(task, encoding="utf-8") as handle:
            data = json.load(handle)
        for item in data.get("inputs") or []:
            count += 1
            path = os.path.join(ROOT, *str(item.get("path", "")).split("/"))
            if not os.path.isfile(path):
                problems.append("%s: input %s missing" % (data.get("id"), item.get("path")))
            elif sha256(path) != item.get("sha256"):
                problems.append("%s: input %s changed (SHA-256)" % (data.get("id"), item.get("path")))
    version = os.path.join(ROOT, "kb", "VERSION")
    text = open(version, encoding="utf-8").read().strip() if os.path.isfile(version) else ""
    if not re.match(r"^\d+\.\d+\.\d+$", text):
        problems.append("kb/VERSION is not X.Y.Z")
    if problems:
        print("inputs: FAIL - " + "; ".join(problems))
        return 1
    print("inputs: OK - %d task input(s) match, kb/VERSION %s" % (count, text))
    return 0


if __name__ == "__main__":
    sys.exit(main())
