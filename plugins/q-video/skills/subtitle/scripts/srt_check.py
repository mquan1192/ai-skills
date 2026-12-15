#!/usr/bin/env python3
"""srt_check.py - read-only check of an SRT or WebVTT subtitle file.

Usage: python srt_check.py FILE.srt|FILE.vtt [--lang vi|en|ja] [--json] [--out FILE] [--limit N]
  --lang   en (default), vi or ja: sets the line length and the reading speed limits (references/subtitle-rules.md)
  --json   the same result as JSON;  --out FILE  full report to a file;  --limit N  findings on screen (default 30)
The first line is the result; then one line per finding: FAIL|CHECK T<nn> line <n>: <message>.
FAIL = the file breaks a rule a player or a reader notices. CHECK = reading speed, an estimate worth a look.
Exit code: 0 = no FAIL, 1 = at least one FAIL, 2 = unreadable input. Standard library only; writes only --out.
"""
import argparse
import json
import re
import sys
import unicodedata

MIN_DURATION, MAX_DURATION, MAX_LINES = 1.0, 7.0, 2
LINE_LENGTH = {"en": 42, "vi": 42, "ja": 16}        # characters per line
SPEED_MAX = {"en": 17.0, "vi": 17.0, "ja": 8.0}      # characters per second
SPEED_MIN = {"en": None, "vi": None, "ja": 4.0}
TIME = r"(?:\d+:)?\d{1,2}:\d{2}[,.]\d{1,3}"
TIMING_RX = re.compile(r"^\s*(%s)\s*-->\s*(%s)(?:\s+.*)?$" % (TIME, TIME))


def to_seconds(stamp):
    parts = stamp.replace(",", ".").split(":")
    secs = float(parts[-1])
    mins = int(parts[-2])
    hours = int(parts[-3]) if len(parts) == 3 else 0
    return hours * 3600 + mins * 60 + secs


def parse_cues(text):
    """(is_vtt, cues, errors). A cue: {index, index_line, start_line, start, end, lines}."""
    lines = text.replace("\r\n", "\n").replace("\r", "\n").split("\n")
    is_vtt = bool(lines) and lines[0].lstrip("\ufeff").startswith("WEBVTT")
    cues, errors, i = [], [], 0
    if is_vtt:
        while i < len(lines) and lines[i].strip():
            i += 1
    while i < len(lines):
        if not lines[i].strip():
            i += 1
            continue
        block, start_no = [], i + 1
        while i < len(lines) and lines[i].strip():
            block.append((i + 1, lines[i]))
            i += 1
        if is_vtt and block[0][1].split(" ")[0] in ("NOTE", "STYLE", "REGION"):
            continue
        t_at = next((k for k, (_n, l) in enumerate(block) if "-->" in l), None)
        if t_at is None:
            errors.append(("FAIL", "T02", start_no, "no timing line 'start --> end' in this block"))
            continue
        m = TIMING_RX.match(block[t_at][1])
        if not m:
            errors.append(("FAIL", "T02", block[t_at][0], "timing line not readable; write 00:00:01,000 --> 00:00:03,500 (VTT: a dot before the milliseconds)"))
            continue
        index = None
        if t_at >= 1 and block[0][1].strip().isdigit():
            index = int(block[0][1].strip())
        cues.append({"index": index, "index_line": block[0][0], "start_line": block[t_at][0],
                     "start": to_seconds(m.group(1)), "end": to_seconds(m.group(2)),
                     "lines": [l.rstrip() for _n, l in block[t_at + 1:]], "has_index": t_at >= 1})
    return is_vtt, cues, errors


def check(is_vtt, cues, lang):
    out = []

    def add(level, code, line, msg):
        out.append((level, code, line, msg))

    prev = None
    for pos, cue in enumerate(cues, 1):
        where = cue["start_line"]
        if not is_vtt:
            if not cue["has_index"]:
                add("FAIL", "T01", where, "cue %d has no number line; SRT cues are numbered 1, 2, 3 ..." % pos)
            elif cue["index"] != pos:
                add("FAIL", "T01", cue["index_line"], "cue number is %s, expected %d; renumber from 1 without gaps" % (cue["index"], pos))
        dur = cue["end"] - cue["start"]
        if cue["end"] <= cue["start"]:
            add("FAIL", "T03", where, "cue %d ends (%.3f s) at or before it starts (%.3f s)" % (pos, cue["end"], cue["start"]))
        else:
            if dur < MIN_DURATION:
                add("FAIL", "T05", where, "cue %d lasts %.2f s, less than %.0f s; merge it with a neighbour or lengthen it" % (pos, dur, MIN_DURATION))
            elif dur > MAX_DURATION:
                add("FAIL", "T05", where, "cue %d lasts %.2f s, more than %.0f s; split it" % (pos, dur, MAX_DURATION))
        if prev is not None and cue["start"] < prev["end"]:
            add("FAIL", "T04", where, "cue %d starts at %.3f s, before cue %d ends (%.3f s)" % (pos, cue["start"], pos - 1, prev["end"]))
        prev = cue
        text_lines = [l for l in cue["lines"] if l.strip()]
        if not text_lines:
            add("FAIL", "T06", where, "cue %d has no text" % pos)
            continue
        if len(text_lines) > MAX_LINES:
            add("FAIL", "T07", where, "cue %d has %d lines, at most %d; split the cue" % (pos, len(text_lines), MAX_LINES))
        for k, l in enumerate(text_lines):
            if len(l.strip()) > LINE_LENGTH[lang]:
                add("FAIL", "T08", where + 1 + k, "cue %d line is %d characters, limit %d for %s; break the line earlier" % (pos, len(l.strip()), LINE_LENGTH[lang], lang))
        joined = "\n".join(text_lines)
        if unicodedata.normalize("NFC", joined) != joined:
            add("FAIL", "T09", where + 1, "cue %d text is not in Unicode NFC; normalise it (python: unicodedata.normalize('NFC', text))" % pos)
        if dur > 0:
            chars = len(re.sub(r"\s", "", joined)) if lang == "ja" else len(" ".join(l.strip() for l in text_lines))
            cps = chars / dur
            if cps > SPEED_MAX[lang]:
                add("CHECK", "T10", where, "cue %d reads at %.1f characters/s, above %.0f for %s; shorten the text or lengthen the cue" % (pos, cps, SPEED_MAX[lang], lang))
            elif SPEED_MIN[lang] and cps < SPEED_MIN[lang] and dur >= 2.0:
                add("CHECK", "T10", where, "cue %d reads at %.1f characters/s, below %.0f for %s; it may be too thin for its time" % (pos, cps, SPEED_MIN[lang], lang))
    return out


def emit(summary, findings, args):
    findings = sorted(findings, key=lambda f: (f[0] != "FAIL", f[2]))
    fails = sum(1 for f in findings if f[0] == "FAIL")
    head = "srt_check: %s (%d FAIL, %d CHECK; %s)" % ("FAIL" if fails else "OK", fails, len(findings) - fails, summary)
    lines = ["%s %s line %d: %s" % f for f in findings]
    if args.out:
        try:
            with open(args.out, "w", encoding="utf-8", newline="\n") as handle:
                handle.write("\n".join([head] + lines) + "\n")
        except OSError as exc:
            print("srt_check: cannot write --out (%s); give a file in a folder that exists" % (exc.strerror or exc))
            return 2
    shown = lines[:args.limit]
    if args.json:
        print(json.dumps({"result": "FAIL" if fails else "OK", "summary": summary, "findings": [
            {"level": a, "code": b, "line": c, "message": d} for a, b, c, d in findings[:args.limit]],
            "total": len(findings), "truncated": len(shown) < len(lines)}, ensure_ascii=False))
    else:
        print("\n".join([head] + shown))
        if len(shown) < len(lines):
            print("... %d more; full list: python srt_check.py %s --lang %s --out report.txt" % (len(lines) - len(shown), args.file, args.lang))
    return 1 if fails else 0


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("file")
    ap.add_argument("--lang", choices=sorted(LINE_LENGTH), default="en")
    ap.add_argument("--json", action="store_true")
    ap.add_argument("--out")
    ap.add_argument("--limit", type=int, default=30)
    args = ap.parse_args(argv)
    try:
        with open(args.file, "r", encoding="utf-8-sig") as handle:
            text = handle.read()
    except (OSError, UnicodeDecodeError) as exc:
        print("srt_check: cannot read %s (%s); give an existing UTF-8 .srt or .vtt file" % (args.file, exc.__class__.__name__))
        return 2
    is_vtt, cues, errors = parse_cues(text)
    findings = errors + check(is_vtt, cues, args.lang)
    if not cues and not errors:
        findings.append(("FAIL", "T02", 1, "no cue found; is this an SRT or WebVTT file?"))
    total = cues[-1]["end"] if cues else 0.0
    return emit("%s, %d cue(s), ends at %.1f s, language %s" % ("VTT" if is_vtt else "SRT", len(cues), total, args.lang), findings, args)


if __name__ == "__main__":
    sys.exit(main())
