#!/usr/bin/env python3
"""pptx_check.py - check a translated PowerPoint file against its source (standard library only).

Usage:
  python -I -B pptx_check.py <source.pptx> <translated.pptx> --from vi|ja|en --to vi|ja|en
                             [--ea-font <typeface>] [--lang-tag <tag>] [--jp-space consistent|none|space]
                             [--strict] [--json]

Checks (each finding is ERROR or CHECK; CHECK = a person must look):
  SLIDES     ERROR  slide count differs; CHECK a slide is hidden
  LEFTOVER   ERROR  source-language text left in the translation (vi: Vietnamese letters with marks; ja: kana or
                    kanji; en: a paragraph of 3 or more words identical to the source paragraph)
  SAME       CHECK  a paragraph identical to the source (names and product terms may stay; look at each)
  FONT       ERROR  (target ja) a run with kana / kanji has no East Asian font (a:ea), or not the --ea-font typeface
  LANG       ERROR  (target ja) / CHECK (vi, en) the run language (lang) is not the target language
  SPACE      CHECK  (target ja) spaces between Japanese and Latin letters / digits: mixed styles (default
                    "consistent": the less used style is reported), or against --jp-space none / space
  NUMBERS    CHECK  the set of numbers of a paragraph differs from the same paragraph of the source
                    (paragraphs are paired by slide, shape id and paragraph number; numbers written as words
                    show up here too)
  STRUCTURE  CHECK  a shape or paragraph of the source has no partner in the translation, or the other way round
  NOTES      ERROR  the source slide has speaker notes and the translation has none; notes text gets
                    LEFTOVER / NUMBERS like the slides
  METADATA   CHECK  title still in the source language; author / last modified by / company are set
  COMMENTS   CHECK  the file has comments
  OVERFLOW   always printed: text overflow cannot be checked from the XML; look at rendered slides.
Only what is written on each run is read: a font or language inherited from the layout or master is not
resolved and counts as "not set". Fields (slide number, date) are skipped.
Output: the summary line first, then at most --limit finding lines (default 40); the rest: an exact command
(--full FILE). Never more than 30,000 characters (JSON is cut too, with "truncated" and "next").
Exit code: 0 = no ERROR (no CHECK either with --strict), 1 = findings, 2 = usage error or unreadable file.
"""
import argparse
import json
import os
import posixpath
import re
import sys
import unicodedata
import zipfile
import xml.etree.ElementTree as ET

NS = {
    "a": "http://schemas.openxmlformats.org/drawingml/2006/main",
    "p": "http://schemas.openxmlformats.org/presentationml/2006/main",
    "r": "http://schemas.openxmlformats.org/officeDocument/2006/relationships",
    "rel": "http://schemas.openxmlformats.org/package/2006/relationships",
    "cp": "http://schemas.openxmlformats.org/package/2006/metadata/core-properties",
    "dc": "http://purl.org/dc/elements/1.1/",
    "ep": "http://schemas.openxmlformats.org/officeDocument/2006/extended-properties",
}
A = "{%s}" % NS["a"]
P = "{%s}" % NS["p"]
R_ID = "{%s}id" % NS["r"]
NOTES_TYPE = "/notesSlide"

VI_MARKS = re.compile("[ăâđêôơưàáảãạằắẳẵặầấẩẫậèéẻẽẹềếểễệìíỉĩịòóỏõọồốổỗộờớởỡợùúủũụừứửữựỳýỷỹỵ]", re.IGNORECASE)
JA_CHARS = re.compile("[぀-ヿ㐀-䶿一-鿿ｦ-ﾟ]")
LATIN_DIGIT = "A-Za-z0-9"
JA_CLASS = "぀-ヿ㐀-䶿一-鿿"
JA_SPACE_LATIN = re.compile("[%s] +[%s]|[%s] +[%s]" % (JA_CLASS, LATIN_DIGIT, LATIN_DIGIT, JA_CLASS))
JA_NOSPACE_LATIN = re.compile("[%s][%s]|[%s][%s]" % (JA_CLASS, LATIN_DIGIT, LATIN_DIGIT, JA_CLASS))
NUMBER = re.compile(r"\d+(?:[.,]\d+)*")
WORD = re.compile(r"[A-Za-z]{2,}")
OUTPUT_CAP = 30000  # Claude Code cuts command output near this size
LANG_TAGS = {"vi": "vi-VN", "ja": "ja-JP", "en": "en-"}
OVERFLOW_LINE = "OVERFLOW: not checked - text overflow is not visible in the XML; look at rendered slides (PowerPoint, or an exported PNG of each slide)"


class Unreadable(Exception):
    pass


def xml(zf, name):
    try:
        return ET.fromstring(zf.read(name))
    except KeyError:
        return None
    except ET.ParseError as exc:
        raise Unreadable("%s: not valid XML (%s)" % (name, exc))


def rels(zf, part):
    folder, base = posixpath.split(part)
    root = xml(zf, posixpath.join(folder, "_rels", base + ".rels"))
    out = {}
    if root is not None:
        for rel in root.findall("rel:Relationship", NS):
            if rel.get("TargetMode") == "External":
                continue
            out[rel.get("Id")] = (rel.get("Type", ""), posixpath.normpath(posixpath.join(folder, rel.get("Target", ""))))
    return out


def paragraph_runs(par):
    """[(text, rPr element or None)] of the runs of a paragraph; fields are skipped."""
    return [(r.findtext(A + "t") or "", r.find(A + "rPr")) for r in par.findall(A + "r")]


def paragraphs(root):
    """[(key, text, runs)] of every paragraph under a slide or notes root, keyed by (shape id, paragraph no.)."""
    out = []
    seen = set()
    for tag in (P + "sp", P + "graphicFrame"):
        for shape in root.iter(tag):
            c = shape.find(".//p:cNvPr", NS)
            sid = c.get("id") if c is not None else "?"
            for i, par in enumerate(shape.iter(A + "p"), 1):
                if id(par) in seen:
                    continue
                seen.add(id(par))
                runs = paragraph_runs(par)
                text = "".join(t for t, _ in runs)
                out.append(((sid, i), text, runs))
    return out


def read_deck(path):
    try:
        zf = zipfile.ZipFile(path)
    except (OSError, zipfile.BadZipFile) as exc:
        raise Unreadable("%s: not a pptx file (%s)" % (path, exc))
    with zf:
        pres = xml(zf, "ppt/presentation.xml")
        if pres is None:
            raise Unreadable("%s: no ppt/presentation.xml" % path)
        prel = rels(zf, "ppt/presentation.xml")
        slides = []
        for sid in pres.findall("p:sldIdLst/p:sldId", NS):
            part = prel.get(sid.get(R_ID), ("", ""))[1]
            root = xml(zf, part)
            if root is None:
                continue
            notes = []
            for rtype, target in rels(zf, part).values():
                if rtype.endswith(NOTES_TYPE):
                    nroot = xml(zf, target)
                    if nroot is not None:
                        notes = [p for p in paragraphs(nroot) if p[1].strip()]
            slides.append({"hidden": root.get("show") == "0", "paras": paragraphs(root), "notes": notes})
        meta = {}
        core = xml(zf, "docProps/core.xml")
        if core is not None:
            for key, tag in (("title", "dc:title"), ("author", "dc:creator"), ("last modified by", "cp:lastModifiedBy")):
                meta[key] = (core.findtext(tag, default="", namespaces=NS) or "").strip()
        app = xml(zf, "docProps/app.xml")
        if app is not None:
            meta["company"] = (app.findtext("ep:Company", default="", namespaces=NS) or "").strip()
        comments = [n for n in zf.namelist() if n.startswith("ppt/comments/") and n.endswith(".xml")]
    return {"slides": slides, "meta": meta, "comments": len(comments)}


def has_source_script(text, src):
    if src == "vi":
        return bool(VI_MARKS.search(text))
    if src == "ja":
        return bool(JA_CHARS.search(text))
    return False


def numbers(text, lang):
    """Multiset of numbers in a text, separators normalised for the language (vi: 1.234,5; en / ja: 1,234.5)."""
    thousands, decimal = (".", ",") if lang == "vi" else (",", ".")
    out = []
    for tok in NUMBER.findall(unicodedata.normalize("NFKC", text)):
        groups = re.split("[.,]", tok)
        if len(groups) > 2 and not all(len(g) == 3 for g in groups[1:]):
            out.append(tok)  # a version, an ID or a date such as 1.2.0: compared as written
            continue
        head, _, tail = tok.rpartition(decimal) if decimal in tok else (tok, "", "")
        whole = head if decimal in tok else tok
        if thousands in whole and all(len(g) == 3 for g in whole.split(thousands)[1:]):
            whole = whole.replace(thousands, "")
        try:
            value = float(whole + ("." + tail if tail else ""))
        except ValueError:
            out.append(tok)
            continue
        out.append(("%.6f" % value).rstrip("0").rstrip(".") if abs(value) < 1e12 else tok)
    return sorted(out)


class Report:
    def __init__(self):
        self.items = []

    def add(self, level, code, where, message):
        self.items.append({"level": level, "code": code, "where": where, "message": message})

    def count(self, level):
        return sum(1 for i in self.items if i["level"] == level)


def where(slide_no, key, notes=False):
    return "slide %d%s shape %s para %d" % (slide_no, " notes" if notes else "", key[0], key[1])


def check_text_pairs(rep, slide_no, src_paras, tgt_paras, args, notes=False):
    src_by_key = {k: (t, runs) for k, t, runs in src_paras}
    tgt_by_key = {k: (t, runs) for k, t, runs in tgt_paras}
    for key, text, runs in tgt_paras:
        loc = where(slide_no, key, notes)
        if args.src != args.to and has_source_script(text, args.src):
            rep.add("ERROR", "LEFTOVER", loc, "source-language text left: %s" % text.strip()[:80])
        src = src_by_key.get(key)
        if src is not None and text.strip() and args.src != args.to:
            same = text.strip().casefold() == src[0].strip().casefold()
            if same and args.src == "en" and len(WORD.findall(text)) >= 3:
                rep.add("ERROR", "LEFTOVER", loc, "paragraph identical to the source: %s" % text.strip()[:80])
            elif same and len(WORD.findall(text)) + len(JA_CHARS.findall(text)) >= 1 and not has_source_script(text, args.src):
                rep.add("CHECK", "SAME", loc, "identical to the source (a name or term may stay): %s" % text.strip()[:80])
        if src is not None:
            a, b = numbers(src[0], args.src), numbers(text, args.to)
            if a != b:
                missing = [n for n in a if a.count(n) > b.count(n)]
                extra = [n for n in b if b.count(n) > a.count(n)]
                rep.add("CHECK", "NUMBERS", loc, "numbers differ: missing %s, extra %s" % (
                    ", ".join(sorted(set(missing))) or "-", ", ".join(sorted(set(extra))) or "-"))
        if not notes:
            check_runs(rep, loc, runs, args)
    if not notes:
        for key in sorted(set(src_by_key) - set(tgt_by_key)):
            if src_by_key[key][0].strip():
                rep.add("CHECK", "STRUCTURE", where(slide_no, key), "source paragraph has no partner in the translation")
        for key in sorted(set(tgt_by_key) - set(src_by_key)):
            if tgt_by_key[key][0].strip():
                rep.add("CHECK", "STRUCTURE", where(slide_no, key), "paragraph not in the source")


def check_runs(rep, loc, runs, args):
    tag = args.lang_tag or LANG_TAGS[args.to]
    for text, rpr in runs:
        if not text.strip():
            continue
        lang = rpr.get("lang") if rpr is not None else None
        if args.to == "ja" and JA_CHARS.search(text):
            ea = rpr.find(A + "ea") if rpr is not None else None
            face = ea.get("typeface") if ea is not None else None
            if not face:
                rep.add("ERROR", "FONT", loc, "Japanese run without an East Asian font (a:ea): %s" % text.strip()[:40])
            elif args.ea_font and face != args.ea_font:
                rep.add("ERROR", "FONT", loc, "East Asian font %s, expected %s: %s" % (face, args.ea_font, text.strip()[:40]))
            if not lang or not lang.startswith(tag):
                rep.add("ERROR", "LANG", loc, "run language %s, expected %s: %s" % (lang or "not set", tag, text.strip()[:40]))
        elif args.to != "ja" and re.search("[A-Za-z]", text) and lang and not lang.startswith(tag):
            rep.add("CHECK", "LANG", loc, "run language %s, expected %s: %s" % (lang, tag, text.strip()[:40]))


def check_spaces(rep, deck, args):
    if args.to != "ja":
        return
    found = {"space": [], "none": []}
    for n, slide in enumerate(deck["slides"], 1):
        for key, text, _ in slide["paras"]:
            for m in JA_SPACE_LATIN.finditer(text):
                found["space"].append((where(n, key), m.group(0)))
            for m in JA_NOSPACE_LATIN.finditer(text):
                found["none"].append((where(n, key), m.group(0)))
    if args.jp_space == "none":
        bad = ("space", found["space"], "space between Japanese and Latin / digit")
    elif args.jp_space == "space":
        bad = ("none", found["none"], "no space between Japanese and Latin / digit")
    elif found["space"] and found["none"]:
        minority = "space" if len(found["space"]) <= len(found["none"]) else "none"
        bad = (minority, found[minority], "mixed spacing between Japanese and Latin / digit (%d with a space, %d without); less used style" % (len(found["space"]), len(found["none"])))
    else:
        return
    for loc, sample in bad[1]:
        rep.add("CHECK", "SPACE", loc, "%s: \"%s\"" % (bad[2], sample))


def check(src_path, tgt_path, args):
    src, tgt = read_deck(src_path), read_deck(tgt_path)
    rep = Report()
    if len(src["slides"]) != len(tgt["slides"]):
        rep.add("ERROR", "SLIDES", "deck", "slide count %d in the source, %d in the translation" % (len(src["slides"]), len(tgt["slides"])))
    for n, t in enumerate(tgt["slides"], 1):
        if t["hidden"]:
            rep.add("CHECK", "SLIDES", "slide %d" % n, "hidden slide")
    for n, (s, t) in enumerate(zip(src["slides"], tgt["slides"]), 1):
        check_text_pairs(rep, n, s["paras"], t["paras"], args)
        if s["notes"] and not t["notes"]:
            rep.add("ERROR", "NOTES", "slide %d notes" % n, "the source has speaker notes, the translation has none")
        check_text_pairs(rep, n, s["notes"], t["notes"], args, notes=True)
    check_spaces(rep, tgt, args)
    title = tgt["meta"].get("title", "")
    if title and args.src != args.to and (has_source_script(title, args.src) or title == src["meta"].get("title")):
        rep.add("CHECK", "METADATA", "docProps", "title still in the source language: %s" % title[:80])
    for key in ("author", "last modified by", "company"):
        if tgt["meta"].get(key):
            rep.add("CHECK", "METADATA", "docProps", "%s is set (%s): check before the file goes out" % (key, tgt["meta"][key][:60]))
    if tgt["comments"]:
        rep.add("CHECK", "COMMENTS", "ppt/comments", "%d comment file(s) in the translation" % tgt["comments"])
    return rep


def main(argv=None):
    ap = argparse.ArgumentParser(description="check a translated pptx against its source")
    ap.add_argument("source")
    ap.add_argument("translation")
    ap.add_argument("--from", dest="src", required=True, choices=sorted(LANG_TAGS))
    ap.add_argument("--to", required=True, choices=sorted(LANG_TAGS))
    ap.add_argument("--ea-font", help="required East Asian typeface for Japanese runs")
    ap.add_argument("--lang-tag", help="required run language tag prefix (default ja-JP / vi-VN / en-)")
    ap.add_argument("--jp-space", choices=("consistent", "none", "space"), default="consistent")
    ap.add_argument("--strict", action="store_true", help="CHECK findings fail too")
    ap.add_argument("--json", action="store_true")
    ap.add_argument("--limit", type=int, default=40, help="finding lines printed (default 40; 0 = all, still capped)")
    ap.add_argument("--full", metavar="FILE", help="also write the complete report as JSON to a new FILE")
    args = ap.parse_args(argv)
    if args.full and os.path.exists(args.full):
        print("pptx_check: --full %s already exists; nothing was written. Fix: give a new file name" % args.full)
        return 2
    try:
        rep = check(args.source, args.translation, args)
    except Unreadable as exc:
        print("pptx_check: cannot read - %s" % exc)
        return 2
    errors, checks = rep.count("ERROR"), rep.count("CHECK")
    full = {"findings": rep.items, "errors": errors, "checks": checks, "overflow": "not checked"}
    if args.full:
        with open(args.full, "w", encoding="utf-8") as handle:
            json.dump(full, handle, ensure_ascii=False, indent=1)
    rest = args.full or "python -I -B pptx_check.py %s %s --from %s --to %s --full pptx.json" % (
        args.source, args.translation, args.src, args.to)
    if args.json:
        data = dict(full, truncated=False, next=None)
        text = json.dumps(data, ensure_ascii=False, indent=1)
        while len(text) > OUTPUT_CAP and data["findings"]:
            data["findings"] = data["findings"][: len(data["findings"]) // 2]
            data["truncated"], data["next"] = True, rest
            text = json.dumps(data, ensure_ascii=False, indent=1)
        print(text)
    else:
        print("pptx_check: %d error(s), %d check(s)" % (errors, checks))
        print(OVERFLOW_LINE)
        size, shown = 200, 0
        for i in rep.items if args.limit <= 0 else rep.items[:args.limit]:
            line = "%-5s %-9s %s: %s" % (i["level"], i["code"], i["where"], i["message"])
            if size + len(line) + 200 > OUTPUT_CAP:
                break
            print(line)
            size, shown = size + len(line) + 1, shown + 1
        if shown < len(rep.items):
            print("... %d more line(s). All of them: %s" % (len(rep.items) - shown, rest))
    return 1 if errors or (args.strict and checks) else 0


if __name__ == "__main__":
    sys.exit(main())
