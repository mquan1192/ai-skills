#!/usr/bin/env python3
"""check_report.py - check the shape of a code review report written with the q-review:code skill. Standard library only.

Usage:
  python check_report.py REPORT.md

It reads the report and writes nothing. Output: one line per problem, `FAIL <rule> ...` or `CHECK <rule> ...`, then a
result line. Exit code: 0 = no FAIL, 1 = at least one FAIL, 2 = usage or unreadable file.

Rules:
  C01  an axis R finding row (first cell `CR-01`, `CR-02` ...) has 6 cells: ID, severity, rule, location, quote, fix
  C02  severity is Critical / Major / Minor; rule, quote and fix are not empty
  C03  the location is `file:line` (a finding without a source citation is dropped, so it is a FAIL here)
  C04  an axis S row (second cell Met / Partly / Not met / Not checked) has evidence when the verdict is Met or Partly
       or Not met; evidence holds a `file:line` or a test name (a word with `test` or a `::` / `()` form)
  C05  a section "Not reviewed, with reason" exists. Only the old heading "NOT CHECKED" = CHECK (alias, one version);
       none = CHECK
"""
import argparse
import re
import sys

SEVERITY = ["Critical", "Major", "Minor"]
VERDICT = ["Met", "Partly", "Not met", "Not checked"]
FID = re.compile(r"^CR-(\d+)$")
LOCATION = re.compile(r"[^\s:|]+:\d+")
TESTNAME = re.compile(r"test|::|\(\)", re.IGNORECASE)


def cells(line):
    return [c.strip() for c in line.strip().strip("|").split("|")]


def is_rule_row(parts):
    return all(re.fullmatch(r":?-{3,}:?", c) for c in parts if c) and any(parts)


def run(report, out):
    fails = 0

    def fail(rule, message):
        nonlocal fails
        fails += 1
        out.append("FAIL %s: %s" % (rule, message))

    findings, axis_s, outside = [], [], []
    for line in report.splitlines():
        if not line.lstrip().startswith("|"):
            outside.append(line)
            continue
        parts = cells(line)
        if is_rule_row(parts):
            continue
        if parts and FID.match(parts[0]):
            findings.append(parts)
        elif len(parts) >= 3 and parts[1] in VERDICT:
            axis_s.append(parts)
    seen = set()
    for parts in findings:
        fid = parts[0]
        if fid in seen:
            fail("C01", "%s appears twice" % fid)
        seen.add(fid)
        if len(parts) != 6:
            fail("C01", "%s has %d cells, expected 6 (ID, severity, rule, location, quote, fix)" % (fid, len(parts)))
            continue
        _, sev, rule, loc, quote, fix = parts
        if sev not in SEVERITY:
            fail("C02", "%s: severity %r is not Critical / Major / Minor" % (fid, sev))
        for name, value in (("rule", rule), ("quote", quote), ("fix", fix)):
            if not value or value in ("-", "—"):
                fail("C02", "%s: %s is empty" % (fid, name))
        if not LOCATION.search(loc):
            fail("C03", "%s: location %r is not file:line: a finding without a source citation is dropped" % (fid, loc))
    for parts in axis_s:
        item, verdict, evid = parts[0], parts[1], parts[2]
        if verdict in ("Met", "Partly", "Not met"):
            if not (LOCATION.search(evid) or TESTNAME.search(evid)):
                fail("C04", "axis S item %r: %s without evidence (file:line or a test name)" % (item, verdict))
    heads = re.findall(r"^#{1,6}\s+(.+)$", "\n".join(outside), re.M)
    if any(re.search(r"not\s+reviewed", h, re.I) for h in heads):
        pass
    elif any(re.search(r"not\s+checked", h, re.I) for h in heads):
        out.append("CHECK C05: heading 'NOT CHECKED' is the old name; use 'Not reviewed, with reason' (accepted for now)")
    else:
        out.append("CHECK C05: no section 'Not reviewed, with reason': list what was not reviewed and why, or write that nothing was left out")
    out.append("check_report: %d finding(s), %d axis S row(s), %d FAIL" % (len(findings), len(axis_s), fails))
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
