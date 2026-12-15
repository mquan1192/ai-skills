#!/usr/bin/env python3
"""check_report.py - check the shape of a debug report written with the q-code:debug skill. Standard library only.

Usage:
  python check_report.py REPORT.md

It reads the report and writes nothing. Output: one line per problem, `FAIL <rule> ...` or `CHECK <rule> ...`, then a
result line. Exit code: 0 = no FAIL, 1 = at least one FAIL, 2 = usage or unreadable file.

Rules:
  D01  a section "Cause" (## heading) exists and is not empty
  D02  the Cause section cites a source location `file:line` (no citation = the finding is dropped = FAIL)
  D03  a section "Not reviewed, with reason" exists. Only the old heading "Not checked and risks" = CHECK (alias, one
       version); none = CHECK
"""
import argparse
import re
import sys

LOCATION = re.compile(r"[^\s:|`]+\.\w+:\d+")


def sections(text):
    result, name = [], None
    for line in text.splitlines():
        m = re.match(r"^#{1,6}\s+(.+?)\s*$", line)
        if m:
            name = [m.group(1), []]
            result.append(name)
        elif name is not None:
            name[1].append(line)
    return [(h, "\n".join(b)) for h, b in result]


def run(report, out):
    fails = 0
    secs = sections(report)
    causes = [b for h, b in secs if re.match(r"cause\b", h, re.I)]
    if not causes or not "".join(causes).strip():
        fails += 1
        out.append("FAIL D01: no section 'Cause' (or it is empty)")
    elif not LOCATION.search("\n".join(causes)):
        fails += 1
        out.append("FAIL D02: the Cause has no source citation file:line: a finding without a citation is dropped")
    heads = [h for h, _ in secs]
    if any(re.search(r"not\s+reviewed", h, re.I) for h in heads):
        pass
    elif any(re.search(r"not\s+checked", h, re.I) for h in heads):
        out.append("CHECK D03: heading 'Not checked and risks' is the old name; use 'Not reviewed, with reason' (accepted for now)")
    else:
        out.append("CHECK D03: no section 'Not reviewed, with reason': list what was not run or read and why, or write 'nothing left out'")
    out.append("check_report: %d section(s), %d FAIL" % (len(secs), fails))
    return fails


def main(argv=None):
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("report")
    args = parser.parse_args(argv)
    try:
        with open(args.report, encoding="utf-8-sig") as handle:
            report = handle.read()
    except OSError as exc:
        print("check_report: %s" % exc)
        return 2
    out = []
    fails = run(report, out)
    print("\n".join(out))
    return 1 if fails else 0


if __name__ == "__main__":
    sys.exit(main())
