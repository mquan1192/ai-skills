#!/usr/bin/env python3
"""pptx_check.py - check a translated PowerPoint file against its source (standard library only).

Usage:
  python -I -B pptx_check.py <source.pptx> <translated.pptx> --from vi|ja|en --to vi|ja|en
                             [--ea-font <typeface>] [--lang-tag <tag>] [--jp-space consistent|none|space]
                             [--strict] [--json]
  python -I -B pptx_check.py --text <deck.pptx> [--mode read|balanced|present] [--max-line N] [--max-title N]
                             [--max-slide N] [--min-chars N] [--strict] [--json]
  (the second form checks the text of one deck on its own: see "Text mode" below)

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

Text mode (--text FILE, one deck, no source needed; works on a deck made by hand or by a tool):
  SIZE         ERROR  body text of a shape (40 characters or more) is under the hard floor (12 pt on a 7.5 in high slide)
               CHECK  ... under the minimum of --mode (read 13.5 pt, balanced 16.5 pt, present 21 pt on a 7.5 in high
                      slide; scaled with the slide height). The size is the one PowerPoint shows: the run, else the
                      shape, layout and master text styles, else the deck default, times the autofit scale.
  LINELEN      CHECK  a paragraph longer than --max-line (default 110 width units; a Japanese / Chinese character
                      counts 2, any other character 1) or a title longer than --max-title (default 70)
  DENSE        CHECK  the body text of one slide is longer than --max-slide (default 600 width units)
  FIT          CHECK  estimate only: the lines the text needs (average character width, 1.2 line height) are taller
                      than the box (more than 15 % over). Not read for tables, shapes in a group, no-wrap or auto-grow boxes.
  PLACEHOLDER  ERROR  sample text left: "Click to add ...", lorem ipsum, "your text here", the Vietnamese / Japanese
                      forms of these; CHECK  TBD / TODO / XXX / ○○ / {{...}} / a paragraph that is only "Title" or "Text"
  EMPTY        CHECK  an empty title / text / picture / chart placeholder (it shows a prompt in edit view and nothing
                      when shown)
  METADATA     CHECK  the file title is the PowerPoint default (Presentation1, PowerPoint Presentation)
Judged: slide text and notes (PLACEHOLDER only); not judged: footers, date and slide number, pictures.
Sizes that cannot be resolved are counted in a note line, never guessed.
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


# ---------------------------------------------------------------------------------------------------------------
# Text mode: the text of one deck on its own (size, line length, density, fit, sample text left)
# ---------------------------------------------------------------------------------------------------------------
EMU_PT = 12700.0
MODE_MIN_PT = {"read": 13.5, "balanced": 16.5, "present": 21.0}  # body text, slide 7.5 in (540 pt) high
HARD_FLOOR_PT = 12.0  # same reference height
REF_HEIGHT_PT = 540.0
FOOTER_TYPES = ("ftr", "dt", "sldNum", "hdr")
PH_NEEDS_CONTENT = ("title", "ctrTitle", "subTitle", "body", "obj", "pic", "chart", "tbl", "media", "dgm", "clipArt")
PLACEHOLDER_ERROR = [re.compile(p, re.IGNORECASE) for p in (
    r"lorem\s+ipsum", r"dolor\s+sit\s+amet", r"click\s+to\s+(?:edit|add)", r"click\s+here\s+to\s",
    r"(?:your|insert|add|enter|type)\s+(?:text|title|subtitle|content|heading)\s+here",
    r"(?:text|title|subtitle|content)\s+(?:goes\s+)?here\b", r"\bsample\s+(?:text|title)\b",
    r"nh[ấa]p\s+(?:v[àa]o\s+)?(?:đ|d)[ểe]\s+(?:th[êe]m|ch[ỉi]nh)", r"(?:chèn|nhập|thêm)\s+(?:tiêu đề|nội dung|văn bản)\s+(?:vào\s+)?(?:ở|tại)\s+đây",
    r"(?:nội dung|tiêu đề|văn bản)\s+(?:ở|tại)\s+đây",
    "(?:クリック|タップ)して(?:タイトル|テキスト|サブタイトル|マスター)", "ここに(?:テキスト|タイトル|内容|文章)を?(?:入力|記入)",
    "(?:テキスト|タイトル)を入力", "ダミー(?:テキスト|文)?", "サンプル(?:テキスト|文)")]
PLACEHOLDER_CHECK = [re.compile(p, re.IGNORECASE) for p in (
    r"\bTBD\b", r"\bTODO\b", r"\bFIXME\b", r"\bX{3,}\b", "[○△□●]{2,}", r"\{\{[^}]*\}\}", r"<<[^>]+>>",
    r"\[(?:insert|your|tên|name|ここに)[^\]]*\]")]
LABEL_ONLY = {"title", "subtitle", "text", "heading", "content", "tiêu đề", "tiêu đề slide", "nội dung", "văn bản",
              "タイトル", "サブタイトル", "テキスト", "見出し", "本文"}
DEFAULT_TITLES = {"presentation1", "powerpoint presentation", "bản trình bày powerpoint", "プレゼンテーション1",
                  "powerpoint プレゼンテーション"}


def wide(ch):
    return unicodedata.east_asian_width(ch) in ("W", "F")


def units(text):
    """Width units: a wide (Japanese / Chinese) character counts 2, any other 1."""
    return sum(2 if wide(c) else 1 for c in text)


def text_em(text):
    """Estimated width in em: wide characters 1.0, others 0.5, a space 0.3."""
    return sum(1.0 if wide(c) else (0.3 if c == " " else 0.5) for c in text)


def ph_kind(ph):
    t = ph.get("type") if ph is not None else None
    if t in ("title", "ctrTitle"):
        return "title"
    return t if t in FOOTER_TYPES else "body"


def lvl_size(style, lvl):
    if style is None:
        return None
    d = style.find("a:lvl%dpPr/a:defRPr" % (lvl + 1), NS)
    try:
        return int(d.get("sz")) / 100.0 if d is not None and d.get("sz") else None
    except ValueError:
        return None


def sp_tree(root):
    return root.find("p:cSld/p:spTree", NS) if root is not None else None


def ph_of(el):
    return el.find("p:nvSpPr/p:nvPr/p:ph", NS)


def find_placeholder(root, ph):
    """The placeholder of a layout / master that a slide placeholder inherits from (idx first, then type)."""
    tree = sp_tree(root)
    if tree is None or ph is None:
        return None
    idx, kind = ph.get("idx"), ph_kind(ph)
    best = None
    for sp in tree.iter(P + "sp"):
        cand = ph_of(sp)
        if cand is None:
            continue
        if idx is not None and cand.get("idx") == idx:
            return sp
        if best is None and ph_kind(cand) == kind and (idx is None or root.tag.endswith("sldMaster")):
            best = sp
    return best


def xfrm_pt(sp):
    x = sp.find("p:spPr/a:xfrm", NS)
    if x is None:
        x = sp.find("p:xfrm", NS)
    if x is None:
        return None
    off, ext = x.find("a:off", NS), x.find("a:ext", NS)
    if off is None or ext is None:
        return None
    try:
        return (int(off.get("x")) / EMU_PT, int(off.get("y")) / EMU_PT, int(ext.get("cx")) / EMU_PT, int(ext.get("cy")) / EMU_PT)
    except (TypeError, ValueError):
        return None


def read_text_deck(path):
    try:
        zf = zipfile.ZipFile(path)
    except (OSError, zipfile.BadZipFile) as exc:
        raise Unreadable("%s: not a pptx file (%s)" % (path, exc))
    with zf:
        pres = xml(zf, "ppt/presentation.xml")
        if pres is None:
            raise Unreadable("%s: no ppt/presentation.xml" % path)
        size = pres.find("p:sldSz", NS)
        try:
            frame = (int(size.get("cx")) / EMU_PT, int(size.get("cy")) / EMU_PT)
        except (AttributeError, TypeError, ValueError):
            frame = (960.0, 540.0)
        prel = rels(zf, "ppt/presentation.xml")
        cache = {}

        def part_root(name):
            if name not in cache:
                cache[name] = xml(zf, name)
            return cache[name]

        slides = []
        for sid in pres.findall("p:sldIdLst/p:sldId", NS):
            part = prel.get(sid.get(R_ID), ("", ""))[1]
            root = part_root(part)
            if root is None:
                continue
            layout = master = None
            notes = []
            for rtype, target in rels(zf, part).values():
                if rtype.endswith("/slideLayout"):
                    layout = part_root(target)
                    for ltype, ltarget in rels(zf, target).values():
                        if ltype.endswith("/slideMaster"):
                            master = part_root(ltarget)
                elif rtype.endswith(NOTES_TYPE):
                    nroot = part_root(target)
                    if nroot is not None:
                        notes = [p for p in paragraphs(nroot) if p[1].strip()]
            slides.append({"root": root, "layout": layout, "master": master, "notes": notes})
        core = xml(zf, "docProps/core.xml")
        title = (core.findtext("dc:title", default="", namespaces=NS) or "").strip() if core is not None else ""
    return {"frame": frame, "slides": slides, "title": title, "default_style": pres.find("p:defaultTextStyle", NS)}


def shape_records(slide, default_style):
    """The text shapes of a slide: role, box, paragraphs with the size PowerPoint would show."""
    tree = sp_tree(slide["root"])
    out = []

    def visit(parent, grouped):
        for el in parent:
            if el.tag in (P + "sp", P + "graphicFrame"):
                out.append(build_record(el, slide, default_style, grouped))
            elif el.tag == P + "grpSp":
                visit(el, True)

    if tree is not None:
        visit(tree, False)
    return out


def build_record(el, slide, default_style, grouped):
    is_sp = el.tag == P + "sp"
    nv = el.find("p:nvSpPr" if is_sp else "p:nvGraphicFramePr", NS)
    c = nv.find("p:cNvPr", NS) if nv is not None else None
    sid = c.get("id") if c is not None else "?"
    ph = nv.find("p:nvPr/p:ph", NS) if nv is not None else None
    role = ph_kind(ph) if ph is not None else "body"
    if ph is not None and ph.get("type") == "subTitle":
        role = "subtitle"
    body = el.find("p:txBody", NS) if is_sp else None
    lst = body.find("a:lstStyle", NS) if body is not None else None
    lay = find_placeholder(slide["layout"], ph)
    mas = find_placeholder(slide["master"], ph)
    lay_lst = lay.find("p:txBody/a:lstStyle", NS) if lay is not None else None
    mas_lst = mas.find("p:txBody/a:lstStyle", NS) if mas is not None else None
    tx = slide["master"].find("p:txStyles", NS) if slide["master"] is not None else None
    style_name = "titleStyle" if role == "title" else ("bodyStyle" if ph is not None else "otherStyle")
    style = tx.find("p:" + style_name, NS) if tx is not None else None
    bpr = body.find("a:bodyPr", NS) if body is not None else None
    scale, autofit = 1.0, None
    if bpr is not None:
        auto = bpr.find("a:normAutofit", NS)
        if auto is not None:
            autofit = "norm"
            try:
                scale = int(auto.get("fontScale", "100000")) / 100000.0
            except ValueError:
                scale = 1.0
        elif bpr.find("a:spAutoFit", NS) is not None:
            autofit = "shape"
    box = xfrm_pt(el) or (xfrm_pt(lay) if lay is not None else None) or (xfrm_pt(mas) if mas is not None else None)
    rec = {"id": sid, "role": role, "ph": ph is not None, "box": box, "grouped": grouped, "autofit": autofit,
           "table": not is_sp, "wrap_none": bpr is not None and bpr.get("wrap") == "none", "paras": [], "kind": ph.get("type") if ph is not None else None,
           "insets": (7.2, 3.6, 7.2, 3.6)}
    if bpr is not None:
        try:
            rec["insets"] = (int(bpr.get("lIns", 91440)) / EMU_PT, int(bpr.get("tIns", 45720)) / EMU_PT,
                             int(bpr.get("rIns", 91440)) / EMU_PT, int(bpr.get("bIns", 45720)) / EMU_PT)
        except ValueError:
            pass
    for i, par in enumerate(el.iter(A + "p"), 1):
        ppr = par.find("a:pPr", NS)
        try:
            lvl = min(int(ppr.get("lvl", "0")), 8) if ppr is not None else 0
        except ValueError:
            lvl = 0
        runs = []
        for text, rpr in paragraph_runs(par):
            if not text.strip():
                continue
            sz = None
            if rpr is not None and rpr.get("sz"):
                try:
                    sz = int(rpr.get("sz")) / 100.0
                except ValueError:
                    sz = None
            for src in (lst, lay_lst, mas_lst, style, default_style):
                if sz is not None:
                    break
                sz = lvl_size(src, lvl)
            runs.append((text, sz * scale if sz is not None else None))
        text = "".join(t for t, _ in paragraph_runs(par))
        rec["paras"].append({"no": i, "text": text, "runs": runs, "ppr": ppr, "lvl": lvl})
    return rec


def median_size(rec):
    """Median size of the characters of a shape (pt), or None when no run has a resolved size."""
    pairs = sorted((s, len(t)) for p in rec["paras"] for t, s in p["runs"] if s is not None)
    total = sum(n for _, n in pairs)
    if not total:
        return None
    acc = 0
    for s, n in pairs:
        acc += n
        if acc * 2 >= total:
            return s


def estimate_height(rec):
    """(needed pt, available pt) for the text of a shape, or None when the box cannot be judged."""
    if rec["box"] is None or rec["grouped"] or rec["table"] or rec["wrap_none"] or rec["autofit"] == "shape":
        return None
    left, top, right, bottom = rec["insets"]
    width, height = rec["box"][2] - left - right, rec["box"][3] - top - bottom
    if width <= 0 or height <= 0:
        return None
    need = 0.0
    for p in rec["paras"]:
        sizes = [s for _, s in p["runs"] if s is not None]
        size = max(sizes) if sizes else 18.0
        ppr = p["ppr"]
        indent, pct, before = 0.0, 1.0, 0.0
        if ppr is not None:
            try:
                indent = int(ppr.get("marL", "0")) / EMU_PT
                pc = ppr.find("a:lnSpc/a:spcPct", NS)
                pct = int(pc.get("val")) / 100000.0 if pc is not None else 1.0
                pt = ppr.find("a:spcBef/a:spcPts", NS)
                before = int(pt.get("val")) / 100.0 if pt is not None else 0.0
            except (TypeError, ValueError):
                pass
        avail = max(width - indent, size)
        lines = max(1, -(-int(text_em(p["text"]) * size * 100) // int(avail * 100))) if p["text"].strip() else 1
        need += lines * size * 1.2 * pct + before
    return need, height


def check_text_deck(path, args):
    deck = read_text_deck(path)
    rep = Report()
    scale = deck["frame"][1] / REF_HEIGHT_PT
    floor, mode_min = HARD_FLOOR_PT * scale, MODE_MIN_PT[args.mode] * scale
    unresolved = 0
    for n, slide in enumerate(deck["slides"], 1):
        body_units = 0
        for rec in shape_records(slide, deck["default_style"]):
            loc = "slide %d shape %s" % (n, rec["id"])
            full = " ".join(p["text"].strip() for p in rec["paras"] if p["text"].strip())
            if not full:
                if rec["ph"] and rec["kind"] in PH_NEEDS_CONTENT:
                    rep.add("CHECK", "EMPTY", loc, "empty %s placeholder (a prompt shows in edit view, nothing when shown)" % (rec["kind"] or "content"))
                continue
            for p in rec["paras"]:
                text = p["text"].strip()
                if not text:
                    continue
                ploc = "%s para %d" % (loc, p["no"])
                if any(r.search(text) for r in PLACEHOLDER_ERROR):
                    rep.add("ERROR", "PLACEHOLDER", ploc, "sample text left: %s" % text[:80])
                elif any(r.search(text) for r in PLACEHOLDER_CHECK) or text.casefold().rstrip(" :：") in LABEL_ONLY:
                    rep.add("CHECK", "PLACEHOLDER", ploc, "unfinished or label-only text: %s" % text[:80])
                if rec["role"] == "footer":
                    continue
                limit = args.max_title if rec["role"] == "title" else args.max_line
                if units(text) > limit:
                    rep.add("CHECK", "LINELEN", ploc, "%d width units, limit %d (%s): %s" % (
                        units(text), limit, "title" if rec["role"] == "title" else "paragraph", text[:60]))
            if rec["role"] == "footer":
                continue
            if rec["role"] in ("body", "subtitle"):
                body_units += sum(units(p["text"].strip()) for p in rec["paras"])
            if rec["role"] == "body" and units(full) >= args.min_chars:
                size = median_size(rec)
                if size is None:
                    unresolved += 1
                elif size < floor:
                    rep.add("ERROR", "SIZE", loc, "body text %.1f pt, hard floor %.1f pt: %s" % (size, floor, full[:50]))
                elif size < mode_min:
                    rep.add("CHECK", "SIZE", loc, "body text %.1f pt, minimum for mode %s is %.1f pt: %s" % (size, args.mode, mode_min, full[:50]))
            est = estimate_height(rec)
            if est is not None and est[0] > est[1] * 1.15:
                rep.add("CHECK", "FIT", loc, "estimate: the text needs about %d pt of height, the box has %d pt" % (est[0], est[1]))
        if body_units > args.max_slide:
            rep.add("CHECK", "DENSE", "slide %d" % n, "body text %d width units, limit %d" % (body_units, args.max_slide))
        for p in slide["notes"]:
            text = p[1].strip()
            if any(r.search(text) for r in PLACEHOLDER_ERROR):
                rep.add("ERROR", "PLACEHOLDER", where(n, p[0], notes=True), "sample text left: %s" % text[:80])
            elif any(r.search(text) for r in PLACEHOLDER_CHECK):
                rep.add("CHECK", "PLACEHOLDER", where(n, p[0], notes=True), "unfinished text: %s" % text[:80])
    if deck["title"].casefold() in DEFAULT_TITLES:
        rep.add("CHECK", "METADATA", "docProps", "title is the PowerPoint default: %s" % deck["title"])
    info = {"width_in": round(deck["frame"][0] / 72.0, 2), "height_in": round(deck["frame"][1] / 72.0, 2),
            "mode": args.mode, "min_pt": round(mode_min, 1), "floor_pt": round(floor, 1), "unresolved": unresolved}
    return rep, info


def frame_name(width, height):
    ratio = width / height if height else 0
    for label, value in (("16:9", 16 / 9.0), ("16:10", 1.6), ("4:3", 4 / 3.0)):
        if abs(ratio - value) < 0.02:
            return label
    return "ratio %.2f" % ratio


def emit(rep, args, rest, header_lines, extra):
    """Print the report (text or JSON) under the output contract; return (errors, checks)."""
    errors, checks = rep.count("ERROR"), rep.count("CHECK")
    full = dict({"findings": rep.items, "errors": errors, "checks": checks}, **extra)
    if args.full:
        with open(args.full, "w", encoding="utf-8") as handle:
            json.dump(full, handle, ensure_ascii=False, indent=1)
    rest = args.full or rest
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
        for line in header_lines:
            print(line)
        size, shown = 200 + sum(len(l) + 1 for l in header_lines), 0
        for i in rep.items if args.limit <= 0 else rep.items[:args.limit]:
            line = "%-5s %-11s %s: %s" % (i["level"], i["code"], i["where"], i["message"])
            if size + len(line) + 200 > OUTPUT_CAP:
                break
            print(line)
            size, shown = size + len(line) + 1, shown + 1
        if shown < len(rep.items):
            print("... %d more line(s). All of them: %s" % (len(rep.items) - shown, rest))
    return errors, checks


def main(argv=None):
    ap = argparse.ArgumentParser(description="check a translated pptx against its source (or, with --text, the text of one deck)")
    ap.add_argument("files", nargs="*", metavar="FILE", help="<source.pptx> <translation.pptx> (not with --text)")
    ap.add_argument("--from", dest="src", choices=sorted(LANG_TAGS))
    ap.add_argument("--to", choices=sorted(LANG_TAGS))
    ap.add_argument("--ea-font", help="required East Asian typeface for Japanese runs")
    ap.add_argument("--lang-tag", help="required run language tag prefix (default ja-JP / vi-VN / en-)")
    ap.add_argument("--jp-space", choices=("consistent", "none", "space"), default="consistent")
    ap.add_argument("--text", metavar="DECK", help="text mode: check the text of this one deck (size, line length, density, sample text)")
    ap.add_argument("--mode", choices=sorted(MODE_MIN_PT), default="balanced", help="text mode: reading distance, sets the body size minimum")
    ap.add_argument("--max-line", type=int, default=110, help="text mode: longest paragraph, in width units (default 110)")
    ap.add_argument("--max-title", type=int, default=70, help="text mode: longest title, in width units (default 70)")
    ap.add_argument("--max-slide", type=int, default=600, help="text mode: most body text on one slide, in width units (default 600)")
    ap.add_argument("--min-chars", type=int, default=40, help="text mode: shapes with fewer width units are not judged for size (default 40)")
    ap.add_argument("--strict", action="store_true", help="CHECK findings fail too")
    ap.add_argument("--json", action="store_true")
    ap.add_argument("--limit", type=int, default=40, help="finding lines printed (default 40; 0 = all, still capped)")
    ap.add_argument("--full", metavar="FILE", help="also write the complete report as JSON to a new FILE")
    args = ap.parse_args(argv)
    if args.text:
        if args.files or args.src or args.to:
            ap.error("--text takes one deck and no source / --from / --to")
    elif len(args.files) != 2 or not args.src or not args.to:
        ap.error("give <source.pptx> <translation.pptx> --from .. --to .., or --text <deck.pptx>")
    if args.full and os.path.exists(args.full):
        print("pptx_check: --full %s already exists; nothing was written. Fix: give a new file name" % args.full)
        return 2
    try:
        if args.text:
            rep, info = check_text_deck(args.text, args)
        else:
            args.source, args.translation = args.files
            rep = check(args.source, args.translation, args)
    except Unreadable as exc:
        print("pptx_check: cannot read - %s" % exc)
        return 2
    if args.text:
        header = ["frame: %.2f x %.2f in (%s), mode %s: body text at least %.1f pt, hard floor %.1f pt" % (
            info["width_in"], info["height_in"], frame_name(info["width_in"], info["height_in"]), info["mode"],
            info["min_pt"], info["floor_pt"]),
            "FIT: estimate only (box size, font size, average character width); look at rendered slides for real overflow"]
        if info["unresolved"]:
            header.append("SIZE: %d shape(s) with no resolvable font size were not judged" % info["unresolved"])
        rest = "python -I -B pptx_check.py --text %s --full pptx.json" % args.text
        errors, checks = emit(rep, args, rest, header, {"overflow": "estimated", "frame": info})
    else:
        rest = "python -I -B pptx_check.py %s %s --from %s --to %s --full pptx.json" % (
            args.source, args.translation, args.src, args.to)
        errors, checks = emit(rep, args, rest, [OVERFLOW_LINE], {"overflow": "not checked"})
    return 1 if errors or (args.strict and checks) else 0


if __name__ == "__main__":
    sys.exit(main())
