#!/usr/bin/env python3
"""doc_scan.py - scan one document for mechanical problems a reviewer should confirm (standard library only).

Usage:
  python -I -B doc_scan.py DOCUMENT [--lang vi|ja|en] [--limit N] [--full FILE] [--json]
                           [--max-sentence N] [--max-paragraph N]

DOCUMENT is a Markdown / text file (.md .markdown .txt), a Word file (.docx) or a PowerPoint file (.pptx); the file is
only read. Every line is a HINT: the reviewer confirms it against the text before it becomes a finding.

  DS01  unfinished text: TBD / TODO / XXX / lorem ipsum / "Click to add" / {{field}} / [insert ...] / open-item words
  DS02  headings: a level skipped, several top-level headings, an empty section, the same heading twice, a long
        text with no heading at all
  DS03  numbering: numbered headings or list items with a gap or a repeat
  DS04  Markdown links and images to a local file that does not exist, or with an empty target
  DS05  mixed formats: thousands / decimal marks of two styles, dates written in two or more styles
  DS06  a sentence over --max-sentence (default 60 words; Japanese 100 characters) or a paragraph over
        --max-paragraph (default 180 words; Japanese 300 characters)
  DS07  filler or announcement phrases (own lists for vi, ja, en)
  DS08  the same paragraph twice
  DS09  Word / PowerPoint leftovers: comments, tracked changes, hidden text, hidden slides, author / company fields,
        a default file title
Output: a summary line, then at most --limit hint lines (default 40; 0 = all, still capped at 30,000 characters); the
rest: the exact command with --full FILE (writes the complete JSON list to a new file). --json prints JSON (cut the
same way, with "truncated" and "next").
Exit code: 0 = read (hints do not change it), 2 = usage error or unreadable file.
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

OUTPUT_CAP = 30000
NS = {
    "w": "http://schemas.openxmlformats.org/wordprocessingml/2006/main",
    "a": "http://schemas.openxmlformats.org/drawingml/2006/main",
    "p": "http://schemas.openxmlformats.org/presentationml/2006/main",
    "r": "http://schemas.openxmlformats.org/officeDocument/2006/relationships",
    "rel": "http://schemas.openxmlformats.org/package/2006/relationships",
    "cp": "http://schemas.openxmlformats.org/package/2006/metadata/core-properties",
    "dc": "http://purl.org/dc/elements/1.1/",
    "ep": "http://schemas.openxmlformats.org/officeDocument/2006/extended-properties",
}
W, A, P = "{%s}" % NS["w"], "{%s}" % NS["a"], "{%s}" % NS["p"]
JA_CHARS = re.compile("[぀-ヿ㐀-䶿一-鿿]")
VI_MARKS = re.compile("[ăâđêôơưàáảãạằắẳẵặầấẩẫậèéẻẽẹềếểễệìíỉĩịòóỏõọồốổỗộờớởỡợùúủũụừứửữựỳýỷỹỵ]", re.IGNORECASE)


class Unreadable(Exception):
    pass


# ---- reading: every format becomes a list of items {kind, level, text, loc, table} -----------------------------
def read_text_file(path):
    try:
        with open(path, encoding="utf-8-sig") as handle:
            lines = handle.read().splitlines()
    except (OSError, UnicodeDecodeError) as exc:
        raise Unreadable("%s: cannot read as UTF-8 text (%s)" % (path, exc))
    items, block, fence = [], [], False
    start = 0
    if lines and lines[0].strip() == "---":
        for i in range(1, len(lines)):
            if lines[i].strip() == "---":
                start = i + 1
                break

    def flush():
        if block:
            items.append({"kind": "para", "level": 0, "text": " ".join(t for _, t in block), "loc": "L%d" % block[0][0], "table": False})
            block.clear()

    for number, raw in enumerate(lines[start:], start + 1):
        line = raw.rstrip()
        if line.lstrip().startswith(("```", "~~~")):
            flush()
            fence = not fence
            continue
        if fence:
            continue
        heading = re.match(r"^(#{1,6})\s+(.*?)\s*#*\s*$", line)
        if heading:
            flush()
            items.append({"kind": "heading", "level": len(heading.group(1)), "text": heading.group(2), "loc": "L%d" % number, "table": False})
        elif not line.strip():
            flush()
        elif line.lstrip().startswith("|"):
            flush()
            items.append({"kind": "para", "level": 0, "text": line.strip(), "loc": "L%d" % number, "table": True})
        elif re.match(r"^\s*(?:[-*+]|\d+[.)])\s+", line):
            flush()
            block.append((number, line.strip()))
            flush()
        else:
            block.append((number, line.strip()))
    flush()
    return items, {"text": True}


def xml_of(zf, name):
    try:
        return ET.fromstring(zf.read(name))
    except KeyError:
        return None
    except ET.ParseError as exc:
        raise Unreadable("%s: not valid XML (%s)" % (name, exc))


def open_zip(path):
    try:
        return zipfile.ZipFile(path)
    except (OSError, zipfile.BadZipFile) as exc:
        raise Unreadable("%s: not an Office file (%s)" % (path, exc))


def core_meta(zf):
    meta = {}
    core = xml_of(zf, "docProps/core.xml")
    if core is not None:
        meta["title"] = (core.findtext("dc:title", default="", namespaces=NS) or "").strip()
        meta["author"] = (core.findtext("dc:creator", default="", namespaces=NS) or "").strip()
        meta["last modified by"] = (core.findtext("cp:lastModifiedBy", default="", namespaces=NS) or "").strip()
    app = xml_of(zf, "docProps/app.xml")
    if app is not None:
        meta["company"] = (app.findtext("ep:Company", default="", namespaces=NS) or "").strip()
    return meta


def read_docx(path):
    with open_zip(path) as zf:
        doc = xml_of(zf, "word/document.xml")
        if doc is None:
            raise Unreadable("%s: no word/document.xml" % path)
        items, count = [], 0
        in_table = {id(p) for tbl in doc.iter(W + "tbl") for p in tbl.iter(W + "p")}
        for par in doc.iter(W + "p"):
            count += 1
            text = "".join((t.text or "") if t.tag == W + "t" else ("\t" if t.tag == W + "tab" else "")
                           for t in par.iter() if t.tag in (W + "t", W + "tab"))
            style = par.find("w:pPr/w:pStyle", NS)
            sval = style.get(W + "val") if style is not None else ""
            level = 0
            m = re.match(r"(?i)heading\s*(\d)$", sval or "")
            if m:
                level = int(m.group(1))
            elif (sval or "").lower() == "title":
                level = 1
            else:
                ol = par.find("w:pPr/w:outlineLvl", NS)
                if ol is not None and ol.get(W + "val", "").isdigit():
                    level = int(ol.get(W + "val")) + 1
            items.append({"kind": "heading" if level else "para", "level": level, "text": text.strip(),
                          "loc": "para %d" % count, "table": id(par) in in_table})
        extra = {"comments": 0, "ins": len(list(doc.iter(W + "ins"))), "del": len(list(doc.iter(W + "del"))),
                 "vanish": len(list(doc.iter(W + "vanish"))), "meta": core_meta(zf)}
        comments = xml_of(zf, "word/comments.xml")
        if comments is not None:
            extra["comments"] = len(comments.findall("w:comment", NS))
        return [i for i in items if i["text"] or i["kind"] == "heading"], extra


def read_pptx(path):
    with open_zip(path) as zf:
        pres = xml_of(zf, "ppt/presentation.xml")
        if pres is None:
            raise Unreadable("%s: no ppt/presentation.xml" % path)
        rels = xml_of(zf, "ppt/_rels/presentation.xml.rels")
        target = {}
        if rels is not None:
            for rel in rels.findall("rel:Relationship", NS):
                target[rel.get("Id")] = posixpath.normpath(posixpath.join("ppt", rel.get("Target", "")))
        items, hidden = [], 0
        for n, sid in enumerate(pres.findall("p:sldIdLst/p:sldId", NS), 1):
            root = xml_of(zf, target.get(sid.get("{%s}id" % NS["r"]), ""))
            if root is None:
                continue
            if root.get("show") == "0":
                hidden += 1
            for shape in root.iter(P + "sp"):
                c = shape.find(".//p:cNvPr", NS)
                ph = shape.find(".//p:nvPr/p:ph", NS)
                is_title = ph is not None and ph.get("type") in ("title", "ctrTitle")
                for k, par in enumerate(shape.iter(A + "p"), 1):
                    text = "".join(t.text or "" for t in par.iter(A + "t")).strip()
                    if text:
                        items.append({"kind": "heading" if is_title and k == 1 else "para", "level": 1 if is_title and k == 1 else 0,
                                      "text": text, "loc": "slide %d shape %s para %d" % (n, c.get("id") if c is not None else "?", k), "table": False})
        comments = [n for n in zf.namelist() if n.startswith("ppt/comments/") and n.endswith(".xml")]
        return items, {"comments": len(comments), "hidden_slides": hidden, "meta": core_meta(zf), "deck": True}


def load(path):
    ext = os.path.splitext(path)[1].lower()
    if ext in (".md", ".markdown", ".txt", ""):
        return read_text_file(path)
    if ext == ".docx":
        return read_docx(path)
    if ext == ".pptx":
        return read_pptx(path)
    raise Unreadable("%s: unsupported file type %s (use .md, .txt, .docx or .pptx)" % (path, ext))


# ---- language and phrase lists -----------------------------------------------------------------------------------
def guess_lang(items):
    text = " ".join(i["text"] for i in items)[:20000]
    if len(JA_CHARS.findall(text)) > 0.15 * max(1, len(text)):
        return "ja"
    return "vi" if len(VI_MARKS.findall(text)) > 0.02 * max(1, len(text)) else "en"


FILLER = {
    "en": ["it is worth noting", "it should be noted", "it goes without saying", "needless to say", "here is the thing",
           "here's the thing", "in today's", "at the end of the day", "game-changer", "game changer", "plays a vital role",
           "plays a crucial role", "in this section we will", "as we will see", "let me explain", "the reality is",
           "when it comes to", "it turns out", "delve into", "a testament to"],
    "vi": ["điều đáng chú ý là", "cần lưu ý rằng", "đóng vai trò quan trọng", "đóng vai trò then chốt", "trong bối cảnh hiện nay",
           "không thể phủ nhận", "như chúng ta đã biết", "không chỉ mà còn", "nói một cách khác", "có thể nói rằng"],
    "ja": ["と言えるでしょう", "と言えます", "言うまでもなく", "重要な役割を果たし", "近年、", "ということができ", "と考えられるでしょう",
           "注目すべきは", "特筆すべき"],
}
UNFINISHED = [
    (re.compile(r"\b(?:TBD|TODO|FIXME)\b"), "open-item marker"),
    (re.compile(r"\bX{3,}\b"), "XXX filler"),
    (re.compile(r"lorem\s+ipsum|dolor\s+sit\s+amet", re.I), "sample text"),
    (re.compile(r"click\s+to\s+(?:add|edit)|nh[ấa]p\s+(?:v[àa]o\s+)?(?:đ|d)[ểe]\s+th[êe]m|クリックして(?:タイトル|テキスト)|ここに(?:テキスト|タイトル|内容)", re.I), "template prompt"),
    (re.compile(r"\{\{[^}]*\}\}|<<[^>]+>>|\[(?:insert|your|tên|name|ここに)[^\]]*\]", re.I), "unfilled field"),
    (re.compile(r"[○△□●]{2,}|\?{3,}"), "blank filler"),
    (re.compile(r"未定|要確認|chưa xác định|đang cập nhật|to be (?:decided|confirmed)", re.I), "open item"),
]
DEFAULT_TITLES = {"presentation1", "powerpoint presentation", "document1", "untitled", "bản trình bày powerpoint", "プレゼンテーション1"}
NUM_COMMA = re.compile(r"(?<![\d.,])\d{1,3}(?:,\d{3})+(?:\.\d+)?(?![\d,])")
NUM_DOT = re.compile(r"(?<![\d.,])(?:\d{1,3}(?:\.\d{3}){2,}(?:,\d+)?|\d{1,3}(?:\.\d{3})+,\d+)(?![\d.])")
DATE_STYLES = [
    ("yyyy-mm-dd", re.compile(r"\b\d{4}-\d{2}-\d{2}\b")),
    ("dd/mm/yyyy", re.compile(r"\b\d{1,2}/\d{1,2}/\d{4}\b")),
    ("yyyy/mm/dd", re.compile(r"\b\d{4}/\d{1,2}/\d{1,2}\b")),
    ("yyyy年m月d日", re.compile(r"\d{4}年\s?\d{1,2}月\s?\d{1,2}日")),
    ("ngày d tháng m", re.compile(r"ngày\s+\d{1,2}\s+tháng\s+\d{1,2}", re.I)),
    ("Month d, yyyy", re.compile(r"\b(?:Jan|Feb|Mar|Apr|May|Jun|Jul|Aug|Sep|Oct|Nov|Dec)[a-z]*\.?\s+\d{1,2},\s+\d{4}\b")),
]


def clip(text, size=70):
    text = re.sub(r"\s+", " ", text).strip()
    return text if len(text) <= size else text[:size - 1] + "…"


class Hints:
    def __init__(self):
        self.items = []

    def add(self, code, loc, message):
        self.items.append({"code": code, "where": loc, "message": message})


def scan(items, extra, lang, args, base_dir, hints):
    headings = [i for i in items if i["kind"] == "heading"]
    paras = [i for i in items if i["kind"] == "para"]
    # DS01 unfinished text
    for item in items:
        for rx, what in UNFINISHED:
            m = rx.search(item["text"])
            if m:
                hints.add("DS01", item["loc"], "%s: %s" % (what, clip(item["text"])))
                break
    # DS02 headings
    last = 0
    tops = [h for h in headings if h["level"] == 1]
    for h in headings:
        if last and h["level"] > last + 1:
            hints.add("DS02", h["loc"], "heading level skipped (level %d after %d): %s" % (h["level"], last, clip(h["text"])))
        last = h["level"]
    if len(tops) > 1 and not extra.get("deck"):
        hints.add("DS02", tops[1]["loc"], "%d top-level headings; a document has one title: %s" % (len(tops), clip(tops[1]["text"])))
    for pos, h in enumerate(items):
        if h["kind"] != "heading" or not h["text"] or extra.get("deck"):
            continue
        after = items[pos + 1] if pos + 1 < len(items) else None
        empty = after is None or (after["kind"] == "heading" and after["level"] <= h["level"])
        if empty:
            hints.add("DS02", h["loc"], "empty section: %s" % clip(h["text"]))
    seen = {}
    for h in headings:
        key = (h["level"], re.sub(r"\s+", " ", h["text"]).casefold())
        if key[1] and key in seen and not extra.get("deck"):
            hints.add("DS02", h["loc"], "same heading as %s: %s" % (seen[key], clip(h["text"])))
        seen.setdefault(key, h["loc"])
    if not headings and len(paras) > 60 and not extra.get("deck"):
        hints.add("DS02", paras[0]["loc"], "%d paragraphs and no heading" % len(paras))
    # DS03 numbering of headings and list items
    counters = {}
    for h in headings:
        m = re.match(r"^(?:第)?(\d+(?:\.\d+)*)(?:[.)\s、章節]|$)", h["text"])
        if not m:
            continue
        parts = [int(x) for x in m.group(1).split(".")]
        depth = len(parts)
        for deeper in [d for d in counters if d > depth]:
            del counters[deeper]
        prev = counters.get(depth)
        last_num = parts[-1]
        if prev is not None and last_num != prev + 1:
            hints.add("DS03", h["loc"], "heading number %s after %s at the same level: %s" % (m.group(1), prev, clip(h["text"])))
        elif prev is None and last_num not in (0, 1) and depth == 1:
            hints.add("DS03", h["loc"], "first numbered heading is %s, not 1: %s" % (m.group(1), clip(h["text"])))
        counters[depth] = last_num
    run, prev_loc = None, None
    for item in items:
        m = re.match(r"^(\d+)[.)]\s", item["text"]) if item["kind"] == "para" and not item["table"] and item["loc"].startswith("L") else None
        if not m:
            if item["kind"] != "para" or item["table"] or not item["text"]:
                run = None
            continue
        number = int(m.group(1))
        if run is not None and number != run + 1 and number != 1:
            hints.add("DS03", item["loc"], "list item %d after %d" % (number, run))
        run = number
    # DS04 local links (Markdown)
    if extra.get("text"):
        for item in items:
            if not item["loc"].startswith("L"):
                continue
            for m in re.finditer(r"!?\[[^\]]*\]\(([^)]*)\)", item["text"]):
                target = m.group(1).strip().split(" ")[0].strip("<>")
                if not target:
                    hints.add("DS04", item["loc"], "link with an empty target: %s" % clip(m.group(0)))
                elif re.match(r"^[A-Za-z][A-Za-z0-9+.-]*:|^#|^/", target):
                    continue
                elif not os.path.exists(os.path.join(base_dir, target.split("#")[0])):
                    hints.add("DS04", item["loc"], "local target not found: %s" % clip(target))
    # DS05 formats
    all_text = "\n".join(i["text"] for i in items)
    comma, dot = NUM_COMMA.findall(all_text), NUM_DOT.findall(all_text)
    if comma and dot:
        hints.add("DS05", "document", "two number styles: %d like %s and %d like %s" % (len(comma), comma[0], len(dot), dot[0]))
    styles = [(name, rx.findall(all_text)) for name, rx in DATE_STYLES]
    styles = [(n, f) for n, f in styles if f]
    if len(styles) > 1:
        hints.add("DS05", "document", "dates in %d styles: %s" % (len(styles), "; ".join("%s (%d, e.g. %s)" % (n, len(f), f[0]) for n, f in styles)))
    # DS06 length
    for item in paras:
        if item["table"]:
            continue
        text = item["text"]
        is_ja = lang == "ja"
        size = len(re.sub(r"\s", "", text)) if is_ja else len(text.split())
        if size > (args.max_paragraph * (300 / 180.0 if is_ja else 1)):
            hints.add("DS06", item["loc"], "paragraph of %d %s: %s" % (size, "characters" if is_ja else "words", clip(text, 50)))
        for sentence in re.split(r"(?<=[。！？])|(?<=[.!?])\s+", text):
            n = len(re.sub(r"\s", "", sentence)) if is_ja else len(sentence.split())
            if n > (args.max_sentence * (100 / 60.0) if is_ja else args.max_sentence):
                hints.add("DS06", item["loc"], "sentence of %d %s: %s" % (n, "characters" if is_ja else "words", clip(sentence, 50)))
    # DS07 filler
    lowered = [(i, unicodedata.normalize("NFKC", i["text"]).casefold()) for i in items]
    for phrase in FILLER.get(lang, []):
        key = unicodedata.normalize("NFKC", phrase).casefold()
        hits = [i for i, t in lowered if key in t]
        if hits:
            hints.add("DS07", hits[0]["loc"], "filler \"%s\" (%d time%s)" % (phrase, len(hits), "" if len(hits) == 1 else "s"))
    # DS08 duplicate paragraphs
    first = {}
    for item in paras:
        key = re.sub(r"\s+", " ", unicodedata.normalize("NFKC", item["text"])).casefold()
        if len(key) < 40 or item["table"]:
            continue
        if key in first:
            hints.add("DS08", item["loc"], "same paragraph as %s: %s" % (first[key], clip(item["text"], 50)))
        else:
            first[key] = item["loc"]
    # DS09 Office leftovers
    meta = extra.get("meta", {})
    if extra.get("comments"):
        hints.add("DS09", "file", "%d comment(s) in the file" % extra["comments"])
    if extra.get("ins") or extra.get("del"):
        hints.add("DS09", "file", "tracked changes: %d insertion(s), %d deletion(s)" % (extra.get("ins", 0), extra.get("del", 0)))
    if extra.get("vanish"):
        hints.add("DS09", "file", "%d run(s) of hidden text" % extra["vanish"])
    if extra.get("hidden_slides"):
        hints.add("DS09", "file", "%d hidden slide(s)" % extra["hidden_slides"])
    for key in ("author", "last modified by", "company"):
        if meta.get(key):
            hints.add("DS09", "docProps", "%s is set (%s): check before the file goes out" % (key, clip(meta[key], 40)))
    if meta.get("title", "").casefold() in DEFAULT_TITLES:
        hints.add("DS09", "docProps", "file title is the default: %s" % meta["title"])


def main(argv=None):
    ap = argparse.ArgumentParser(description="scan a document for mechanical problems (hints for a reviewer)")
    ap.add_argument("document")
    ap.add_argument("--lang", choices=("vi", "ja", "en"), help="language of the text (default: guessed)")
    ap.add_argument("--max-sentence", type=int, default=60)
    ap.add_argument("--max-paragraph", type=int, default=180)
    ap.add_argument("--limit", type=int, default=40, help="hint lines printed (default 40; 0 = all, still capped)")
    ap.add_argument("--full", metavar="FILE", help="also write the complete hint list as JSON to a new FILE")
    ap.add_argument("--json", action="store_true")
    args = ap.parse_args(argv)
    if args.full and os.path.exists(args.full):
        print("doc_scan: --full %s already exists; nothing was written. Fix: give a new file name" % args.full)
        return 2
    try:
        items, extra = load(args.document)
    except Unreadable as exc:
        print("doc_scan: cannot read - %s" % exc)
        return 2
    lang = args.lang or guess_lang(items)
    hints = Hints()
    scan(items, extra, lang, args, os.path.dirname(os.path.abspath(args.document)), hints)
    summary = {"file": os.path.basename(args.document), "lang": lang, "headings": sum(1 for i in items if i["kind"] == "heading"),
               "paragraphs": sum(1 for i in items if i["kind"] == "para"), "hints": len(hints.items)}
    full = {"summary": summary, "hints": hints.items}
    if args.full:
        with open(args.full, "w", encoding="utf-8") as handle:
            json.dump(full, handle, ensure_ascii=False, indent=1)
    rest = args.full or 'python -I -B doc_scan.py "%s" --full doc_scan.json' % args.document
    if args.json:
        data = dict(full, truncated=False, next=None)
        text = json.dumps(data, ensure_ascii=False, indent=1)
        while len(text) > OUTPUT_CAP and data["hints"]:
            data["hints"] = data["hints"][: len(data["hints"]) // 2]
            data["truncated"], data["next"] = True, rest
            text = json.dumps(data, ensure_ascii=False, indent=1)
        print(text)
        return 0
    print("doc_scan: %s: %d hint(s) (language %s, %d heading(s), %d paragraph(s))" % (
        summary["file"], summary["hints"], lang, summary["headings"], summary["paragraphs"]))
    size, shown = 200, 0
    for h in hints.items if args.limit <= 0 else hints.items[:args.limit]:
        line = "HINT %s %s: %s" % (h["code"], h["where"], h["message"])
        if size + len(line) + 200 > OUTPUT_CAP:
            break
        print(line)
        size, shown = size + len(line) + 1, shown + 1
    if shown < len(hints.items):
        print("... %d more line(s). All of them: %s" % (len(hints.items) - shown, rest))
    return 0


if __name__ == "__main__":
    sys.exit(main())
