#!/usr/bin/env python3
"""cutlist_check.py - read-only check of a cut list (which parts of which clips to keep).

Usage: python cutlist_check.py CUTLIST.txt [--base-dir DIR] [--json] [--out FILE] [--limit N]
  A cut list has one cut per line: source | in | out | label   (label is optional; '#' starts a comment).
  Timecodes: SS, SS.mmm, MM:SS, MM:SS.mmm, HH:MM:SS or HH:MM:SS.mmm. A source is read relative to --base-dir
  (default: the folder of the cut list). Format: references/cutlist-format.md.
The first line is the result; then one line per finding: FAIL C<nn> line <n>: <message>.
Exit code: 0 = no FAIL, 1 = at least one FAIL, 2 = unreadable input. Standard library only; writes only --out.
"""
import argparse
import json
import os
import re
import sys

TC_RX = re.compile(r"^(?:(?:(\d+):)?(\d{1,2}):)?(\d+(?:\.\d{1,3})?)$")


def parse_timecode(text):
    """Seconds, or None when the text is not a timecode."""
    m = TC_RX.match(text.strip())
    if not m:
        return None
    hours, mins, secs = m.group(1), m.group(2), float(m.group(3))
    if mins is not None and (secs >= 60 or (hours is not None and int(mins) >= 60)):
        return None
    return int(hours or 0) * 3600 + int(mins or 0) * 60 + secs


def format_timecode(seconds):
    whole = int(seconds)
    ms = int(round((seconds - whole) * 1000))
    if ms == 1000:
        whole, ms = whole + 1, 0
    return "%02d:%02d:%02d.%03d" % (whole // 3600, whole % 3600 // 60, whole % 60, ms)


def parse_cutlist(text):
    """(cuts, errors). A cut: {line, source, start, end, label, start_text, end_text}."""
    cuts, errors = [], []
    for n, raw in enumerate(text.splitlines(), 1):
        body = raw.split("#", 1)[0].strip()
        if not body:
            continue
        parts = [p.strip() for p in body.split("|")]
        if len(parts) < 3 or len(parts) > 4 or not parts[0]:
            errors.append(("FAIL", "C05", n, "write one cut as: source | in | out | label (3 or 4 fields separated by '|')"))
            continue
        start, end = parse_timecode(parts[1]), parse_timecode(parts[2])
        bad = [t for t, v in ((parts[1], start), (parts[2], end)) if v is None]
        if bad:
            errors.append(("FAIL", "C04", n, "timecode %r not readable; use SS, MM:SS or HH:MM:SS with at most 3 decimals" % bad[0]))
            continue
        cuts.append({"line": n, "source": parts[0], "start": start, "end": end,
                     "label": parts[3] if len(parts) == 4 else "", "start_text": parts[1], "end_text": parts[2]})
    return cuts, errors


def resolve(base_dir, source):
    return os.path.normcase(os.path.abspath(os.path.join(base_dir, source)))


def check(cuts, base_dir):
    out = []
    seen_missing = set()
    for cut in cuts:
        path = resolve(base_dir, cut["source"])
        if not os.path.isfile(path) and path not in seen_missing:
            seen_missing.add(path)
            out.append(("FAIL", "C01", cut["line"], "source %r not found under %s; fix the path or pass --base-dir" % (cut["source"], base_dir)))
        if cut["end"] <= cut["start"]:
            out.append(("FAIL", "C02", cut["line"], "out (%s) must be later than in (%s)" % (cut["end_text"], cut["start_text"])))
    by_source = {}
    for cut in cuts:
        if cut["end"] > cut["start"]:
            by_source.setdefault(resolve(base_dir, cut["source"]), []).append(cut)
    for group in by_source.values():
        group.sort(key=lambda c: (c["start"], c["end"]))
        for a, b in zip(group, group[1:]):
            if b["start"] < a["end"]:
                out.append(("FAIL", "C03", max(a["line"], b["line"]), "cut at line %d overlaps the cut at line %d of the same source" % (b["line"], a["line"])))
    return out


def emit(summary, findings, args):
    findings = sorted(findings, key=lambda f: f[2])
    fails = sum(1 for f in findings if f[0] == "FAIL")
    head = "cutlist_check: %s (%d FAIL; %s)" % ("FAIL" if fails else "OK", fails, summary)
    lines = ["%s %s line %d: %s" % f for f in findings]
    if args.out:
        try:
            with open(args.out, "w", encoding="utf-8", newline="\n") as handle:
                handle.write("\n".join([head] + lines) + "\n")
        except OSError as exc:
            print("cutlist_check: cannot write --out (%s); give a file in a folder that exists" % (exc.strerror or exc))
            return 2
    shown = lines[:args.limit]
    if args.json:
        print(json.dumps({"result": "FAIL" if fails else "OK", "summary": summary, "findings": [
            {"level": a, "code": b, "line": c, "message": d} for a, b, c, d in findings[:args.limit]],
            "total": len(findings), "truncated": len(shown) < len(lines)}, ensure_ascii=False))
    else:
        print("\n".join([head] + shown))
        if len(shown) < len(lines):
            print("... %d more; full list: python cutlist_check.py %s --out report.txt" % (len(lines) - len(shown), args.file))
    return 1 if fails else 0


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("file")
    ap.add_argument("--base-dir")
    ap.add_argument("--json", action="store_true")
    ap.add_argument("--out")
    ap.add_argument("--limit", type=int, default=30)
    args = ap.parse_args(argv)
    try:
        with open(args.file, "r", encoding="utf-8-sig") as handle:
            text = handle.read()
    except (OSError, UnicodeDecodeError) as exc:
        print("cutlist_check: cannot read %s (%s); give an existing UTF-8 text file" % (args.file, exc.__class__.__name__))
        return 2
    base = args.base_dir or os.path.dirname(os.path.abspath(args.file))
    cuts, errors = parse_cutlist(text)
    findings = errors + check(cuts, base)
    kept = sum(c["end"] - c["start"] for c in cuts if c["end"] > c["start"])
    return emit("%d cut(s), %.1f s kept" % (len(cuts), kept), findings, args)


if __name__ == "__main__":
    sys.exit(main())
