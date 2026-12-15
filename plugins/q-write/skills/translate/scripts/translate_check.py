#!/usr/bin/env python3
"""translate_check.py - compare a translated Markdown or plain-text file with its source: structure, code, links,
left-over source text. Read only; standard library only; nothing is sent or written.

Usage: python -I -B translate_check.py SOURCE TARGET --to vi|ja|en [--from vi|ja|en] [--json]

Rules (FAIL = fix before handing over; CHECK = look at the line and fix it or say why it stays):
  T01 FAIL   headings: the sequence of heading levels differs
  T02 FAIL   fenced code blocks: count or content differs (code is never translated)
  T03 FAIL   tables: number of tables, rows or columns differs
  T04 FAIL   link targets and bare URLs differ
  T05 FAIL   inline code spans differ (commands, paths, IDs stay as they are)
  T06 CHECK  list items: count differs
  T07 CHECK  text of the source language is left in the target (kana / kanji in a VI or EN target; Vietnamese
             letters in a JA or EN target); a kept UI label or term is fine when the report says so
  T08 CHECK  an open-term marker "[??" is left: list it in the report
  T09 CHECK  Japanese target: a half-width "," or "." right after a Japanese character
  T10 CHECK  the target is under a third of the source length (a part may be missing)
Numbers, dates and names are checked by fact_check.py of the check skill; glossary terms by glossary_check.py.
Exit code: 0 = no FAIL, 1 = at least one FAIL, 2 = usage error.
"""
import argparse
import json
import re
import sys
import unicodedata

LANGS = ("vi", "ja", "en")
FENCE = re.compile(r"^\s{0,3}(```+|~~~+)")
HEADING = re.compile(r"^\s{0,3}(#{1,6})\s+\S")
TABLE_ROW = re.compile(r"^\s*\|.*\|\s*$")
TABLE_SEP = re.compile(r"^\s*\|?\s*:?-{3,}:?\s*(\|\s*:?-{3,}:?\s*)*\|?\s*$")
LIST_ITEM = re.compile(r"^\s*(?:[-*+]|\d+[.)])\s+\S")
LINK = re.compile(r"\]\(\s*<?([^)\s>]+)>?(?:\s+\"[^\"]*\")?\s*\)")
URL = re.compile(r"(?<![(<\w])https?://[^\s)>\]]+")
INLINE = re.compile(r"(`+)(.+?)\1")
KANA_KANJI = re.compile("[\u3040-\u30ff\u3400-\u4dbf\u4e00-\u9fff]")
VI_LETTER = re.compile("[ăâđêôơưĂÂĐÊÔƠƯ\u1ea0-\u1ef9]")
JA_HALF_PUNCT = re.compile("[\u3040-\u30ff\u4e00-\u9fff][,.](?=\\s|$|[\u3040-\u30ff\u4e00-\u9fff])")
OPEN_TERM = "[??"


def read(path):
    with open(path, "rb") as handle:
        text = handle.read().decode("utf-8-sig")
    return unicodedata.normalize("NFC", text).replace("\r\n", "\n").replace("\r", "\n")


def parse(text):
    """Split the file into prose lines (with line numbers) and the structures the rules compare."""
    out = {"headings": [], "code": [], "tables": [], "links": [], "inline": [], "items": 0, "prose": []}
    fence, block, table = None, [], None
    for no, line in enumerate(text.split("\n"), 1):
        m = FENCE.match(line)
        if fence is not None:
            if m and m.group(1)[0] == fence:
                out["code"].append("\n".join(block))
                fence, block = None, []
            else:
                block.append(line)
            continue
        if m:
            fence, block = m.group(1)[0], []
            continue
        if TABLE_ROW.match(line):
            if table is None:
                table = {"rows": 0, "cols": line.strip().strip("|").count("|") + 1, "line": no}
                out["tables"].append(table)
            if not TABLE_SEP.match(line):
                table["rows"] += 1
        else:
            table = None
        h = HEADING.match(line)
        if h:
            out["headings"].append((len(h.group(1)), no))
        if LIST_ITEM.match(line):
            out["items"] += 1
        out["inline"] += [s.group(2).strip() for s in INLINE.finditer(line)]
        out["links"] += LINK.findall(line) + URL.findall(line)
        prose = INLINE.sub(" ", line)
        prose = LINK.sub("]", prose)
        prose = URL.sub(" ", prose)
        out["prose"].append((no, prose))
    if fence is not None:
        out["code"].append("\n".join(block))
    return out


def counted(values):
    result = {}
    for value in values:
        result[value] = result.get(value, 0) + 1
    return result


def diff_names(a, b):
    """Items in a and not in b, by count; at most five, for the message."""
    ca, cb = counted(a), counted(b)
    gone = [k for k in sorted(ca) if ca[k] > cb.get(k, 0)]
    return ", ".join(gone[:5]) + (" …" if len(gone) > 5 else "")


def check(source, target, to, src_lang=None):
    s, t = parse(source), parse(target)
    found = []

    def add(level, rule, line, message):
        found.append({"level": level, "rule": rule, "line": line, "message": message})

    sl, tl = [lv for lv, _ in s["headings"]], [lv for lv, _ in t["headings"]]
    if sl != tl:
        at = next((i for i in range(min(len(sl), len(tl))) if sl[i] != tl[i]), min(len(sl), len(tl)))
        line = t["headings"][at][1] if at < len(t["headings"]) else 0
        add("FAIL", "T01", line, "headings differ: source %d, target %d; first difference at heading %d"
            % (len(sl), len(tl), at + 1))
    if len(s["code"]) != len(t["code"]):
        add("FAIL", "T02", 0, "code blocks: source %d, target %d" % (len(s["code"]), len(t["code"])))
    else:
        for i, (a, b) in enumerate(zip(s["code"], t["code"]), 1):
            if a != b:
                add("FAIL", "T02", 0, "code block %d differs from the source (code is never translated)" % i)
    if len(s["tables"]) != len(t["tables"]):
        add("FAIL", "T03", 0, "tables: source %d, target %d" % (len(s["tables"]), len(t["tables"])))
    else:
        for i, (a, b) in enumerate(zip(s["tables"], t["tables"]), 1):
            if (a["rows"], a["cols"]) != (b["rows"], b["cols"]):
                add("FAIL", "T03", b["line"], "table %d: source %d rows x %d columns, target %d x %d"
                    % (i, a["rows"], a["cols"], b["rows"], b["cols"]))
    if counted(s["links"]) != counted(t["links"]):
        add("FAIL", "T04", 0, "link targets differ; missing in target: %s; extra: %s"
            % (diff_names(s["links"], t["links"]) or "-", diff_names(t["links"], s["links"]) or "-"))
    if counted(s["inline"]) != counted(t["inline"]):
        add("FAIL", "T05", 0, "inline code differs; missing in target: %s; extra: %s"
            % (diff_names(s["inline"], t["inline"]) or "-", diff_names(t["inline"], s["inline"]) or "-"))
    if s["items"] != t["items"]:
        add("CHECK", "T06", 0, "list items: source %d, target %d" % (s["items"], t["items"]))
    leftover = None
    if to in ("vi", "en") and src_lang in (None, "ja"):
        leftover = (KANA_KANJI, "Japanese")
    elif to in ("ja", "en") and src_lang in (None, "vi"):
        leftover = (VI_LETTER, "Vietnamese")
    if leftover and src_lang is None and not leftover[0].search(source):
        leftover = None
    for no, prose in t["prose"]:
        if leftover and leftover[0].search(prose):
            add("CHECK", "T07", no, "%s text left in the target; keep it only for a label or term you name in the "
                "report" % leftover[1])
        if OPEN_TERM in prose:
            add("CHECK", "T08", no, "open term \"[??\" left: list it in the report")
        if to == "ja" and JA_HALF_PUNCT.search(prose):
            add("CHECK", "T09", no, "half-width \",\" or \".\" after Japanese text: use 、 or 。")
    a, b = len(source.strip()), len(target.strip())
    if a and b * 3 < a:
        add("CHECK", "T10", 0, "target is %d characters, source %d: is a part missing?" % (b, a))
    return found


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("source")
    parser.add_argument("target")
    parser.add_argument("--to", required=True, choices=LANGS)
    parser.add_argument("--from", dest="src", choices=LANGS)
    parser.add_argument("--json", action="store_true")
    args = parser.parse_args(argv)
    try:
        found = check(read(args.source), read(args.target), args.to, args.src)
    except (OSError, UnicodeDecodeError) as error:
        print("translate_check: cannot read: %s" % error, file=sys.stderr)
        return 2
    fails = sum(1 for f in found if f["level"] == "FAIL")
    checks = len(found) - fails
    if args.json:
        print(json.dumps({"fail": fails, "check": checks, "findings": found}, ensure_ascii=False, indent=1))
    else:
        print("translate_check: %s, %d FAIL, %d CHECK" % ("FAIL" if fails else "OK", fails, checks))
        for f in found:
            where = " line %d" % f["line"] if f["line"] else ""
            print("%s %s%s: %s" % (f["level"], f["rule"], where, f["message"]))
    return 1 if fails else 0


if __name__ == "__main__":
    sys.exit(main())
