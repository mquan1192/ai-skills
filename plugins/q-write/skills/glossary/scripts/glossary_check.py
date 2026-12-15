#!/usr/bin/env python3
"""glossary_check.py - check a glossary file, check a translation against it, list candidate terms.
Read only; standard library only; nothing is sent or written.

Usage:
  python -I -B glossary_check.py lint GLOSSARY [--json]
  python -I -B glossary_check.py apply GLOSSARY SOURCE TARGET --from ja|vi|en --to ja|vi|en [--json]
  python -I -B glossary_check.py extract FILE --lang ja|vi|en [--glossary GLOSSARY] [--min 2] [--json]

Glossary file (references/format.md): the first Markdown table of a .md file, or a .csv / .tsv file. Header cells:
language codes (ja, vi, en, ...; at least two), optional "note" and "avoid". A cell "=" means "same as the source
term" (kept as is). "avoid" holds variants that must not be used, as "<lang>:<word>" separated by ";".

lint rules:
  G01 FAIL   fewer than two language columns, or an unknown column
  G02 FAIL   one term in two rows of the first language column, the key (two entries for one term)
  G03 CHECK  one term in two rows of another language column (two key terms share it: synonyms intended?)
  G04 CHECK  empty language cell
  G05 FAIL   text not in Unicode NFC
  G06 FAIL   avoid entry malformed, unknown language, or equal to the preferred term
  G07 CHECK  space at the start or end of a cell, or a full-width space
apply rules (code blocks and inline code are skipped):
  A01 FAIL   a source term occurs in SOURCE and its target term is missing from TARGET
  A02 FAIL   an avoid variant of the target language occurs in TARGET
extract: prints "CANDIDATE <count> <term>" for repeated katakana words, acronyms and CamelCase / capitalised words
that the glossary does not hold yet; candidates only, a person decides.
Exit code: 0 = no FAIL, 1 = at least one FAIL, 2 = usage error.
"""
import argparse
import csv
import io
import json
import os
import re
import sys
import unicodedata

LANG = re.compile(r"^[a-z]{2}(-[a-z0-9]+)?$")
EXTRA = ("note", "avoid")
TABLE_ROW = re.compile(r"^\s*\|.*\|\s*$")
TABLE_SEP = re.compile(r"^\s*\|?\s*:?-{3,}:?\s*(\|\s*:?-{3,}:?\s*)*\|?\s*$")
FENCE = re.compile(r"^\s{0,3}(```+|~~~+)")
INLINE = re.compile(r"(`+)(.+?)\1")
CJK = re.compile("[぀-ヿ㐀-䶿一-鿿]")
KATAKANA = re.compile("[゠-ヿ][゠-ヿー]{2,}")
ACRONYM = re.compile(r"\b[A-Z][A-Z0-9]{1,9}\b")
CAMEL = re.compile(r"\b[A-Z][a-z0-9]+(?:[A-Z][a-z0-9]+)+\b")
CAPITAL_RUN = re.compile(r"(?<![.!?]\s)(?<!^)\b[A-Z][a-z]+(?:\s+[A-Z][a-z]+)+\b")


def read(path):
    with open(path, "rb") as handle:
        return handle.read().decode("utf-8-sig").replace("\r\n", "\n").replace("\r", "\n")


def split_row(line):
    cells = line.strip()
    if cells.startswith("|"):
        cells = cells[1:]
    if cells.endswith("|"):
        cells = cells[:-1]
    return [c for c in re.split(r"(?<!\\)\|", cells)]


def load(path):
    """(header, rows) where rows are (line number, [cells]); cells keep their raw spacing for G07."""
    text = read(path)
    ext = os.path.splitext(path)[1].lower()
    if ext in (".csv", ".tsv"):
        reader = csv.reader(io.StringIO(text), delimiter="\t" if ext == ".tsv" else ",")
        data = [(i, row) for i, row in enumerate(reader, 1) if any(c.strip() for c in row)]
        if not data:
            return [], []
        return [c.strip().lower() for c in data[0][1]], data[1:]
    header, rows, fence = None, [], None
    for no, line in enumerate(text.split("\n"), 1):
        m = FENCE.match(line)
        if m:
            fence = None if fence == m.group(1)[0] else (fence or m.group(1)[0])
            continue
        if fence:
            continue
        if TABLE_ROW.match(line):
            if TABLE_SEP.match(line):
                continue
            if header is None:
                header = [c.strip().lower() for c in split_row(line)]
            else:
                rows.append((no, split_row(line)))
        elif header is not None:
            break
    return header or [], rows


def entries(header, rows):
    """List of dicts: line, terms {lang: term}, avoid [(lang, word)], raw avoid text."""
    langs = [h for h in header if LANG.match(h)]
    out = []
    for no, cells in rows:
        cells = list(cells) + [""] * (len(header) - len(cells))
        item = {"line": no, "terms": {}, "avoid_raw": "", "cells": cells}
        for name, cell in zip(header, cells):
            value = cell.strip()
            if name in langs:
                item["terms"][name] = value
            elif name == "avoid":
                item["avoid_raw"] = value
        out.append(item)
    return langs, out


def parse_avoid(raw):
    pairs, bad = [], []
    for part in [p.strip() for p in raw.split(";") if p.strip()]:
        lang, sep, word = part.partition(":")
        if not sep or not word.strip():
            bad.append(part)
        else:
            pairs.append((lang.strip().lower(), word.strip()))
    return pairs, bad


def fold(text):
    return unicodedata.normalize("NFKC", text).casefold()


def lint(path):
    header, rows = load(path)
    found = []

    def add(level, rule, line, message):
        found.append({"level": level, "rule": rule, "line": line, "message": message})

    langs = [h for h in header if LANG.match(h)]
    unknown = [h for h in header if h and not LANG.match(h) and h not in EXTRA]
    if len(langs) < 2:
        add("FAIL", "G01", 0, "header needs at least two language columns (ja, vi, en, ...); found %d" % len(langs))
        return found
    if unknown:
        add("FAIL", "G01", 0, "unknown column(s): %s; allowed: language codes, note, avoid" % ", ".join(unknown))
    langs, items = entries(header, rows)
    seen = {lang: {} for lang in langs}
    for item in items:
        for cell in item["cells"]:
            if unicodedata.normalize("NFC", cell) != cell:
                add("FAIL", "G05", item["line"], "text not in Unicode NFC")
                break
        for cell in item["cells"]:
            value = cell[1:] if cell.startswith(" ") else cell          # one space of Markdown padding
            value = value[:-1] if value.endswith(" ") else value
            if value.strip() and (value != value.strip() or "\u3000" in value):
                add("CHECK", "G07", item["line"], "space at the start or end of a cell, or a full-width space")
                break
        for lang in langs:
            term = item["terms"].get(lang, "")
            if not term:
                add("CHECK", "G04", item["line"], "empty %s cell" % lang)
                continue
            if term == "=":
                continue
            key = fold(term)
            if key in seen[lang] and lang == langs[0]:
                add("FAIL", "G02", item["line"], "%s term \"%s\" is also in the row at line %d: one term, one row"
                    % (lang, term, seen[lang][key]))
            elif key in seen[lang]:
                add("CHECK", "G03", item["line"], "%s term \"%s\" is also in the row at line %d: synonyms intended?"
                    % (lang, term, seen[lang][key]))
            else:
                seen[lang][key] = item["line"]
        pairs, bad = parse_avoid(item["avoid_raw"])
        for part in bad:
            add("FAIL", "G06", item["line"], "avoid entry \"%s\": write <lang>:<word>" % part)
        for lang, word in pairs:
            if lang not in langs:
                add("FAIL", "G06", item["line"], "avoid entry for language \"%s\", which has no column" % lang)
            elif fold(word) == fold(item["terms"].get(lang, "")):
                add("FAIL", "G06", item["line"], "avoid entry \"%s\" equals the preferred %s term" % (word, lang))
    return found


def prose(text):
    """Text outside fenced code blocks and inline code."""
    out, fence = [], None
    for line in text.split("\n"):
        m = FENCE.match(line)
        if m:
            fence = None if fence == m.group(1)[0] else (fence or m.group(1)[0])
            continue
        if fence is None:
            out.append(INLINE.sub(" ", line))
    return "\n".join(out)


def contains(text, term):
    """Term in text: substring for CJK terms, whole word (case folded) for others."""
    t, w = fold(text), fold(term)
    if CJK.search(w):
        return w in t
    return re.search(r"(?<!\w)" + re.escape(w) + r"(?!\w)", t) is not None


def apply(path, source_path, target_path, src, dst):
    header, rows = load(path)
    langs, items = entries(header, rows)
    found = []
    if src not in langs or dst not in langs:
        found.append({"level": "FAIL", "rule": "G01", "line": 0,
                      "message": "the glossary has no %s column" % (src if src not in langs else dst)})
        return found
    source, target = prose(read(source_path)), prose(read(target_path))
    for item in items:
        term, want = item["terms"].get(src, ""), item["terms"].get(dst, "")
        if not term or term == "=":
            continue
        want = term if want == "=" else want
        if want and contains(source, term) and not contains(target, want):
            found.append({"level": "FAIL", "rule": "A01", "line": item["line"],
                          "message": "\"%s\" is in the source; the target lacks \"%s\"" % (term, want)})
        pairs, _bad = parse_avoid(item["avoid_raw"])
        for lang, word in pairs:
            if lang == dst and contains(target, word):
                found.append({"level": "FAIL", "rule": "A02", "line": item["line"],
                              "message": "avoid \"%s\" in %s; use \"%s\"" % (word, dst, want or term)})
    return found


def extract(path, lang, glossary=None, minimum=2):
    text = prose(read(path))
    known = set()
    if glossary:
        header, rows = load(glossary)
        for item in entries(header, rows)[1]:
            known.update(fold(t) for t in item["terms"].values() if t and t != "=")
    counts = {}
    patterns = [ACRONYM, CAMEL] + ([KATAKANA] if lang == "ja" else [CAPITAL_RUN])
    for pattern in patterns:
        for m in pattern.finditer(text):
            term = m.group(0)
            counts[term] = counts.get(term, 0) + 1
    result = [(n, t) for t, n in counts.items() if n >= minimum and fold(t) not in known]
    return sorted(result, key=lambda x: (-x[0], x[1]))


def report(name, found, as_json):
    fails = sum(1 for f in found if f["level"] == "FAIL")
    if as_json:
        print(json.dumps({"fail": fails, "check": len(found) - fails, "findings": found}, ensure_ascii=False,
                         indent=1))
    else:
        print("glossary_check %s: %s, %d FAIL, %d CHECK" % (name, "FAIL" if fails else "OK", fails,
                                                           len(found) - fails))
        for f in found:
            where = " line %d" % f["line"] if f["line"] else ""
            print("%s %s%s: %s" % (f["level"], f["rule"], where, f["message"]))
    return 1 if fails else 0


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    sub = parser.add_subparsers(dest="command", required=True)
    p = sub.add_parser("lint")
    p.add_argument("glossary")
    p.add_argument("--json", action="store_true")
    p = sub.add_parser("apply")
    p.add_argument("glossary")
    p.add_argument("source")
    p.add_argument("target")
    p.add_argument("--from", dest="src", required=True)
    p.add_argument("--to", dest="dst", required=True)
    p.add_argument("--json", action="store_true")
    p = sub.add_parser("extract")
    p.add_argument("file")
    p.add_argument("--lang", required=True, choices=("ja", "vi", "en"))
    p.add_argument("--glossary")
    p.add_argument("--min", type=int, default=2)
    p.add_argument("--json", action="store_true")
    args = parser.parse_args(argv)
    try:
        if args.command == "lint":
            return report("lint", lint(args.glossary), args.json)
        if args.command == "apply":
            return report("apply", apply(args.glossary, args.source, args.target, args.src.lower(),
                                         args.dst.lower()), args.json)
        found = extract(args.file, args.lang, args.glossary, args.min)
    except (OSError, UnicodeDecodeError, csv.Error) as error:
        print("glossary_check: cannot read: %s" % error, file=sys.stderr)
        return 2
    if args.json:
        print(json.dumps([{"count": n, "term": t} for n, t in found], ensure_ascii=False, indent=1))
    else:
        print("glossary_check extract: %d candidate(s)" % len(found))
        for n, t in found:
            print("CANDIDATE %d %s" % (n, t))
    return 0


if __name__ == "__main__":
    sys.exit(main())
