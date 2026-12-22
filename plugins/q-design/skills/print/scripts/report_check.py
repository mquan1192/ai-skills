#!/usr/bin/env python3
"""report_check.py - structure check of a finished report file (HTML or PDF). Standard library only.

Usage:
  python report_check.py FILE [FILE ...] [--pages N] [--quiet]

Prints one line per finding:  <FAIL|CHECK> <rule> <file>: <message>
then one summary line per file. FAIL = fix before handing over. CHECK = look at it; may be fine.

HTML rules
  H01 FAIL   <html> has no lang attribute
  H02 FAIL   no <title>, or an empty one
  H03 FAIL   a heading level is skipped (h2 -> h4); CHECK more than one <h1>
  H04 FAIL   a <table> without <thead> or without <th> header cells
  H05 FAIL   merged cells (colspan / rowspan > 1) in the table body; CHECK merged header cells
  H06 FAIL   <img> without alt, or inline <svg> without <title> / aria-label
  H07 CHECK  <figure> without <figcaption>; <table> without <caption>
  H08 FAIL   a resource from the network: any URL attribute (src, href except links, srcset items, xlink:href,
             data, poster, action, ...), <meta http-equiv="refresh">, CSS url() / image-set() / @import strings.
             Network = a scheme such as http(s), ftp or ws, "//host", a Windows UNC path (two backslashes), file://host
  H09 FAIL   no @page rule; CHECK no break-inside / page-break-inside rule
  H10 CHECK  font-family without a generic family (sans-serif, serif, monospace, system-ui) at the end
  H11 CHECK  a numeric column whose cells are not right aligned (class "num" or text-align: right)
  H12 FAIL   code or embedded documents: <script>, on* event attributes, javascript: URLs, <iframe>, <frame>,
             <object>, <embed>
  H13 FAIL   meta block: unknown report-type, a required part (data-part) missing or out of order, report-date
             not YYYY-MM-DD; CHECK no meta block (<meta name="report-type">) at all
  H14 FAIL   a status symbol without a word (a table cell or .status element holding only symbols such as a tick)
  H15 FAIL   a class outside the closed set of the templates (REPORT_CLASSES); classes inside <svg> are free
  H16 FAIL   an inline style attribute outside <svg>, or more than one <style> block
  H17 FAIL   a waiver without a reason (10 characters or more), or a waiver of a rule that cannot be waived
H08 and H12 are also run by html_to_pdf.py before it starts the browser (offline_problems()).
Tiers: 1 = must (FAIL, never waived); 2 = may be waived with a reason (WAIVABLE); 3 = advice (every CHECK line).
A tier-2 FAIL is waived by <meta name="report-check-waive" content="H15: reason; H14: reason"> in the HTML: it is
printed as  WAIVED <rule> <file>: <message> (reason: ...)  and does not count as a FAIL.
PDF rules (structure only; the pages are not drawn)
  P01 FAIL   not a PDF file; CHECK encrypted (most other checks are skipped)
  P02 FAIL   no pages found; CHECK page count differs from --pages
  P03 CHECK  no document language (/Lang)
  P04 CHECK  no document title
  P05 FAIL   a font is not embedded (non-standard font without font file); CHECK a standard-14 font is used
  P06 CHECK  not a tagged PDF (no structure tree): weaker for screen readers
  P07 FAIL   text drawn with the missing glyph (code 0 of a font): it prints as an empty box
  P08 FAIL   text that starts outside its page (MediaBox) or outside the clip rectangle in force: text that
             overflowed its box, measured on the PDF itself (4.0.0). The start point of each text run is checked,
             with 1 pt of tolerance; a run that starts inside and runs past the right edge is not seen

Exit code: 0 = no FAIL, 1 = at least one FAIL, 2 = usage error (missing file, unknown type).
Limits: no layout check (overflow, overlapping text, clipped tables) - render the pages to see those.
"""
import argparse
import os
import re
import sys
import zlib
from html.parser import HTMLParser

URL_ATTRS = ("src", "href", "xlink:href", "data", "poster", "action", "formaction", "background", "longdesc",
             "lowsrc", "dynsrc", "manifest", "codebase", "archive", "icon", "profile", "ping")
LIST_ATTRS = ("srcset", "imagesrcset")
LINK_TAGS = ("a", "area")  # a link the reader may click is not loaded when the page prints
SAFE_SCHEMES = ("data", "about", "cid", "mailto", "tel")
EMBEDDED = ("iframe", "frame", "object", "embed", "applet", "portal")
CSS_CANDIDATE = re.compile(r"""url\(\s*(?:"([^"]*)"|'([^']*)'|([^)\s]*))\s*\)|"([^"]*)"|'([^']*)'""", re.IGNORECASE)
META_URL = re.compile(r"""url\s*=\s*['"]?\s*([^'"\s;]+)""", re.IGNORECASE)
GENERIC = ("sans-serif", "serif", "monospace", "system-ui", "cursive", "fantasy", "inherit", "initial", "unset",
           "ui-sans-serif", "ui-serif", "ui-monospace", "var(")
NUMERIC = re.compile(r"^[\s(+\-−]*[\d.,\s ]+\s*%?[)\s]*$")
STANDARD14 = ("Times-", "Helvetica", "Courier", "Symbol", "ZapfDingbats")
WAIVABLE = ("H04", "H05", "H09", "H13", "H14", "H15", "H16")
# Closed class set: every class the two templates use or style. Keep in step with templates/*.html (test).
REPORT_CLASSES = frozenset(("meta", "summary", "num", "source", "status", "status-ok", "status-risk", "status-late",
                            "appendix", "keep", "grid", "box", "note"))
# Fixed parts per report type, in order (report-structure.md). Other data-part values may stand between them.
REPORT_PARTS = {
    "one-page": ("background", "current", "goal", "analysis", "actions", "follow-up"),
    "status": ("summary", "progress", "risks", "next"),
    "technical": ("summary", "purpose", "method", "results", "conclusion"),
    "data": ("summary", "key-figures", "definitions"),
}
ISO_DATE = re.compile(r"^\d{4}-(0[1-9]|1[0-2])-(0[1-9]|[12]\d|3[01])$")
STATUS_SYMBOLS = frozenset("✓✔✗✘×✕○●◯◎△▲▼▽◆◇■□★☆⚠✅❌⭕❗❓❎🔴🟡🟢🟠🔵⚪⚫")
SYMBOL_FILLER = frozenset(" \t\r\n ︎️‍")


def clean_url(value):
    """URL text as a browser reads it: tabs and line breaks removed, outer spaces and control characters cut."""
    return re.sub(r"[\t\n\r]", "", value or "").strip(" \x00\x01\x02\x03\x04\x05\x06\x07\x08\x0b\x0c\x0e\x0f"
                                                      "\x10\x11\x12\x13\x14\x15\x16\x17\x18\x19\x1a\x1b\x1c\x1d\x1e\x1f")


def is_network(value):
    """True when the browser would fetch the URL from another machine (or cannot be shown to stay local)."""
    url = clean_url(value).lower()
    if re.match(r"[\\/]{2}[^\\/\s]", url):
        return True  # //host/... (scheme-relative) or a UNC path (two backslashes, opened through SMB)
    scheme = re.match(r"([a-z][a-z0-9+.\-]*):(.*)", url, re.S)
    if not scheme:
        return False  # relative path
    name, rest = scheme.group(1), scheme.group(2)
    if len(name) == 1 or name in SAFE_SCHEMES or name == "javascript":
        return False  # drive letter (C:/...), inline data; javascript: is rule H12
    if name == "file":
        host = re.match(r"[\\/]{2}([^\\/]*)", rest)
        if not host:
            return False
        if re.match(r"[\\/]{4}", rest):
            return True  # file:////host/share
        return host.group(1) not in ("", "localhost", "127.0.0.1") and not re.fullmatch(r"[a-z]:|[a-z]\|", host.group(1))
    return True  # http, https, ftp, ws, wss and any other scheme


def srcset_urls(value):
    """The URL of every candidate in a srcset value (data: URLs may contain commas)."""
    urls, i, text = [], 0, value or ""
    while i < len(text):
        while i < len(text) and (text[i].isspace() or text[i] == ","):
            i += 1
        start = i
        while i < len(text) and not text[i].isspace():
            i += 1
        url = text[start:i]
        if url.endswith(","):
            urls.append(url.rstrip(","))
            continue
        if url:
            urls.append(url)
        depth = 0
        while i < len(text) and not (text[i] == "," and depth == 0):
            depth += {"(": 1, ")": -1}.get(text[i], 0)
            i += 1
    return urls


class Report:
    def __init__(self, path, quiet):
        self.path, self.quiet, self.fail, self.check, self.waived = path, quiet, 0, 0, 0
        self.waivers = {}

    def add(self, level, rule, message):
        if level == "FAIL" and rule in self.waivers:
            self.waived += 1
            if not self.quiet:
                print("WAIVED %s %s: %s (reason: %s)" % (rule, self.path, message, self.waivers[rule]))
            return
        if level == "FAIL":
            self.fail += 1
        else:
            self.check += 1
        if not (self.quiet and level == "CHECK"):
            print("%s %s %s: %s" % (level, rule, self.path, message))


class HtmlScan(HTMLParser):
    def __init__(self):
        super().__init__(convert_charrefs=True)
        self.lang = None
        self.title, self.in_title = None, False
        self.headings = []
        self.styles, self.in_style = [], False
        self.inline_styles = []
        self.tables = []
        self.stack = []
        self.imgs_no_alt = []
        self.svgs = []
        self.figures = []
        self.network = []
        self.code = []
        self.cell = None
        self.metas = {}
        self.parts = []
        self.classes = {}
        self.style_attrs = []
        self.style_blocks = 0
        self.status = []

    def handle_starttag(self, tag, attrs):
        a = {k: (v or "") for k, v in attrs}
        line = self.getpos()[0]
        in_svg = tag == "svg" or "svg" in self.stack
        if tag == "meta" and a.get("name", "").strip().lower().startswith("report-"):
            self.metas.setdefault(a["name"].strip().lower(), a.get("content", "").strip())
        if "data-part" in a:
            self.parts.append((line, a["data-part"].strip().lower()))
        if not in_svg:
            for name in a.get("class", "").split():
                self.classes.setdefault(name, []).append(line)
            if "style" in a:
                self.style_attrs.append(line)
            if tag == "style":
                self.style_blocks += 1
            if "status" in a.get("class", "").split():
                self.status.append({"line": line, "text": "", "depth": len(self.stack)})
        if tag == "html":
            self.lang = a.get("lang", "").strip() or None
        elif tag == "title" and "svg" not in self.stack:
            self.in_title, self.title = True, ""
        elif re.fullmatch(r"h[1-6]", tag):
            self.headings.append((int(tag[1]), line))
        elif tag == "style":
            self.in_style = True
            self.styles.append("")
        if tag == "script":
            self.code.append((line, "<script>"))
        elif tag in EMBEDDED:
            self.code.append((line, "<%s> (embedded document)" % tag))
        if "style" in a:
            self.inline_styles.append(a["style"])
        for key, value in a.items():
            if key.startswith("on"):
                self.code.append((line, "<%s %s> event attribute" % (tag, key)))
            urls = []
            if key in URL_ATTRS and not (tag in LINK_TAGS and key in ("href", "xlink:href", "ping")):
                urls = [value]
            elif key in LIST_ATTRS:
                urls = srcset_urls(value)
            elif tag == "meta" and key == "content" and a.get("http-equiv", "").strip().lower() == "refresh":
                urls = [m.group(1) for m in META_URL.finditer(value)]
            for url in urls:
                if is_network(url):
                    self.network.append((line, tag, key))
                    break
            if key in URL_ATTRS and clean_url(value).lower().startswith("javascript:"):
                self.code.append((line, "<%s %s> javascript: URL" % (tag, key)))
        if tag == "img" and "alt" not in a:
            self.imgs_no_alt.append(line)
        if tag == "svg":
            self.svgs.append({"line": line, "label": bool(a.get("aria-label", "").strip()), "title": False, "depth": 0})
        if tag == "title" and self.stack and "svg" in self.stack:
            for svg in reversed(self.svgs):
                svg["title"] = True
                break
        if tag == "figure":
            self.figures.append({"line": line, "caption": False})
        if tag == "figcaption" and self.figures:
            self.figures[-1]["caption"] = True
        if tag == "table":
            self.tables.append({"line": line, "thead": False, "th": 0, "caption": False, "body_merge": 0,
                                "head_merge": 0, "rows": [], "section": None})
        if self.tables:
            t = self.tables[-1]
            if tag == "thead":
                t["thead"], t["section"] = True, "thead"
            elif tag == "tbody":
                t["section"] = "tbody"
            elif tag == "caption":
                t["caption"] = True
            elif tag == "tr" and t["section"] != "thead":
                t["rows"].append([])
            elif tag in ("td", "th"):
                if tag == "th":
                    t["th"] += 1
                span = max(_int(a.get("colspan")), _int(a.get("rowspan")))
                if span > 1:
                    t["head_merge" if t["section"] == "thead" else "body_merge"] += 1
                if t["section"] != "thead" and tag == "td":
                    if not t["rows"]:
                        t["rows"].append([])
                    style = a.get("style", "").replace(" ", "").lower()
                    right = "num" in a.get("class", "").split() or "text-align:right" in style
                    self.cell = {"text": "", "right": right}
                    t["rows"][-1].append(self.cell)
        if tag not in ("meta", "link", "br", "img", "hr", "input", "col", "source", "wbr", "area", "base"):
            self.stack.append(tag)

    def handle_endtag(self, tag):
        if self.status and tag in self.stack and self.stack.index(tag) <= self.status[-1]["depth"] \
                and self.status[-1].get("open", True):
            self.status[-1]["open"] = False
        if tag == "title":
            self.in_title = False
        elif tag == "style":
            self.in_style = False
        elif tag in ("td", "th"):
            self.cell = None
        elif tag == "thead" and self.tables:
            self.tables[-1]["section"] = None
        if tag in self.stack:
            while self.stack and self.stack.pop() != tag:
                pass

    def handle_data(self, data):
        if self.in_title and "svg" not in self.stack:
            self.title += data
        if self.in_style:
            self.styles[-1] += data
        if self.cell is not None:
            self.cell["text"] += data
        for item in self.status:
            if item.get("open", True):
                item["text"] += data


def _int(value):
    try:
        return int(value)
    except (TypeError, ValueError):
        return 1


def scan_html(text):
    scan = HtmlScan()
    scan.feed(text)
    scan.close()
    return scan


def css_text(scan):
    """All CSS of the page (style elements and style attributes) without comments."""
    return re.sub(r"/\*.*?\*/", "", "\n".join(scan.styles + scan.inline_styles), flags=re.S)


def offline_findings(scan):
    """[(rule, message)] for H08 (network) and H12 (code, embedded documents); all are FAIL."""
    found = [("H08", "line %d: <%s %s> loads from the network" % (line, tag, key)) for line, tag, key in scan.network]
    for match in CSS_CANDIDATE.finditer(css_text(scan)):
        value = next(g for g in match.groups() if g is not None)
        if is_network(value):
            found.append(("H08", "CSS loads %s from the network" % clean_url(value)[:80]))
    found += [("H12", "line %d: %s: a report runs no code (remove it; write the values into the HTML)" % item)
              for item in scan.code]
    return found


def offline_problems(text):
    """H08 / H12 findings of an HTML text; used by html_to_pdf.py before it starts the browser."""
    return offline_findings(scan_html(text))


def check_html(path, rep):
    try:
        with open(path, encoding="utf-8-sig") as handle:
            text = handle.read()
    except UnicodeDecodeError:
        rep.add("FAIL", "H00", "not UTF-8 text")
        return
    scan = scan_html(text)
    waivers(scan, rep)
    if not scan.lang:
        rep.add("FAIL", "H01", "<html> has no lang attribute (fonts and hyphenation depend on it)")
    if not (scan.title or "").strip():
        rep.add("FAIL", "H02", "no document <title>")
    previous = 0
    for level, line in scan.headings:
        if previous and level > previous + 1:
            rep.add("FAIL", "H03", "line %d: h%d follows h%d (a level is skipped)" % (line, level, previous))
        previous = level
    if sum(1 for level, _ in scan.headings if level == 1) > 1:
        rep.add("CHECK", "H03", "more than one <h1>")
    for t in scan.tables:
        if not t["thead"] or not t["th"]:
            rep.add("FAIL", "H04", "line %d: table without <thead> / <th> header cells" % t["line"])
        if t["body_merge"]:
            rep.add("FAIL", "H05", "line %d: %d merged cell(s) in the table body" % (t["line"], t["body_merge"]))
        if t["head_merge"]:
            rep.add("CHECK", "H05", "line %d: %d merged header cell(s)" % (t["line"], t["head_merge"]))
        if not t["caption"]:
            rep.add("CHECK", "H07", "line %d: table without <caption>" % t["line"])
        rows = [r for r in t["rows"] if r]
        width = max((len(r) for r in rows), default=0)
        for col in range(width):
            cells = [r[col] for r in rows if col < len(r) and r[col]["text"].strip()]
            numeric = [c for c in cells if NUMERIC.match(c["text"]) and re.search(r"\d", c["text"])]
            if len(cells) >= 2 and len(numeric) >= 0.8 * len(cells) and not all(c["right"] for c in numeric):
                rep.add("CHECK", "H11", "line %d: column %d holds numbers that are not right aligned (class \"num\")"
                        % (t["line"], col + 1))
    for line in scan.imgs_no_alt:
        rep.add("FAIL", "H06", "line %d: <img> without alt" % line)
    for svg in scan.svgs:
        if not (svg["title"] or svg["label"]):
            rep.add("FAIL", "H06", "line %d: <svg> without <title> or aria-label" % svg["line"])
    for fig in scan.figures:
        if not fig["caption"]:
            rep.add("CHECK", "H07", "line %d: <figure> without <figcaption>" % fig["line"])
    css = "\n".join(scan.styles + scan.inline_styles)
    for rule, message in offline_findings(scan):
        rep.add("FAIL", rule, message)
    plain = re.sub(r"/\*.*?\*/", "", css, flags=re.S)
    if not re.search(r"@page\b", plain):
        rep.add("FAIL", "H09", "no @page rule (page size, margins, page numbers)")
    if not re.search(r"(page-)?break-inside\s*:", plain):
        rep.add("CHECK", "H09", "no break-inside rule: tables, figures and rows may split across pages")
    for decl in re.findall(r"font-family\s*:\s*([^;}]+)", plain):
        last = decl.strip().split(",")[-1].strip().strip("'\"").lower()
        if not last.startswith(GENERIC):
            rep.add("CHECK", "H10", "font-family %r ends without a generic family" % decl.strip()[:60])
    frame_findings(scan, rep)
    closed_set_findings(scan, rep)


def waivers(scan, rep):
    """Read <meta name="report-check-waive" content="H15: reason; H14: reason"> into rep.waivers; H17 on misuse."""
    raw = scan.metas.get("report-check-waive", "")
    for entry in [e.strip() for e in raw.split(";") if e.strip()]:
        rule, _, reason = entry.partition(":")
        rule, reason = rule.strip().upper(), reason.strip()
        if rule not in WAIVABLE:
            rep.add("FAIL", "H17", "waiver for %s: this rule cannot be waived (tier 1) or does not exist" % rule[:10])
        elif len(reason) < 10:
            rep.add("FAIL", "H17", "waiver for %s has no reason (10 characters or more)" % rule)
        else:
            rep.waivers[rule] = reason[:120]


def frame_findings(scan, rep):
    """H13 (meta block and fixed parts per report type) and H14 (status symbol without a word)."""
    kind = scan.metas.get("report-type", "").lower()
    if not kind:
        rep.add("CHECK", "H13", "no meta block: add <meta name=\"report-type\"> and \"report-date\" (report-structure.md)")
    elif kind not in REPORT_PARTS:
        rep.add("FAIL", "H13", "report-type %r is not one of %s" % (kind[:30], ", ".join(sorted(REPORT_PARTS))))
    else:
        found = [name for _, name in scan.parts]
        position = 0
        for part in REPORT_PARTS[kind]:
            if part not in found:
                rep.add("FAIL", "H13", "%s report: required part data-part=\"%s\" is missing" % (kind, part))
            elif found.index(part) < position:
                rep.add("FAIL", "H13", "%s report: part \"%s\" is out of order" % (kind, part))
            else:
                position = found.index(part)
    date = scan.metas.get("report-date")
    if kind and not date:
        rep.add("FAIL", "H13", "no <meta name=\"report-date\"> (YYYY-MM-DD)")
    elif date is not None and not ISO_DATE.match(date):
        rep.add("FAIL", "H13", "report-date %r is not YYYY-MM-DD" % date[:20])
    cells = [(t["line"], c["text"]) for t in scan.tables for row in t["rows"] for c in row]
    cells += [(s["line"], s["text"]) for s in scan.status]
    for line, value in cells:
        chars = set(value) - SYMBOL_FILLER
        if chars and chars <= STATUS_SYMBOLS:
            rep.add("FAIL", "H14", "line %d: status symbol %r without a word (\"✓ Done\", not \"✓\")"
                    % (line, value.strip()[:8]))


def closed_set_findings(scan, rep):
    """H15 (class outside the closed set) and H16 (inline style attribute, extra <style> block)."""
    for name in sorted(scan.classes):
        if name not in REPORT_CLASSES:
            lines = scan.classes[name]
            rep.add("FAIL", "H15", "line %d: class %r is not in the template set (%d use(s)); use a template class"
                    % (lines[0], name[:40], len(lines)))
    if scan.style_attrs:
        rep.add("FAIL", "H16", "line %d: %d inline style attribute(s); move the styling to a template class"
                % (scan.style_attrs[0], len(scan.style_attrs)))
    if scan.style_blocks > 1:
        rep.add("FAIL", "H16", "%d <style> blocks; keep the one style block of the template" % scan.style_blocks)


def pdf_objects(data):
    """{object number: body bytes}; objects inside compressed object streams are added too."""
    objs = {int(m.group(1)): m.group(2) for m in re.finditer(rb"(\d+)\s+\d+\s+obj\b(.*?)\bendobj", data, re.S)}
    for body in list(objs.values()):
        if re.search(rb"/Type\s*/ObjStm", body):
            raw = stream(body)
            first = re.search(rb"/First\s+(\d+)", body)
            if not raw or not first:
                continue
            head = raw[:int(first.group(1))].split()
            nums = [(int(head[i]), int(head[i + 1])) for i in range(0, len(head) - 1, 2)]
            for k, (num, off) in enumerate(nums):
                end = nums[k + 1][1] if k + 1 < len(nums) else len(raw) - int(first.group(1))
                objs.setdefault(num, raw[int(first.group(1)) + off:int(first.group(1)) + end])
    return objs


def stream(body):
    m = re.search(rb"stream\r?\n(.*?)\r?\n?endstream", body, re.S)
    if not m:
        return b""
    raw = m.group(1)
    if re.search(rb"/FlateDecode", body[:m.start()]):
        try:
            return zlib.decompress(raw)
        except zlib.error:
            return b""
    return raw


def literal_string(blob, key):
    m = re.search(rb"/" + key + rb"\s*\((.*?)(?<!\\)\)", blob, re.S)
    if m:
        return m.group(1).strip()
    m = re.search(rb"/" + key + rb"\s*<([0-9A-Fa-f\s]*)>", blob)
    return re.sub(rb"\s", b"", m.group(1)) if m else None


# ---------------------------------------------------------------- P08: text outside its page or its clip (4.0.0, L4)

BOX_RE = re.compile(rb"/MediaBox\s*\[\s*([-\d.]+)\s+([-\d.]+)\s+([-\d.]+)\s+([-\d.]+)\s*\]")
TOKEN_RE = re.compile(rb"""
    (?P<str>\((?:\\.|[^\\()]|\((?:\\.|[^\\()])*\))*\))      # literal string (one level of nesting)
  | (?P<hex><[0-9A-Fa-f\s]*>)                              # hex string
  | (?P<dict><<|>>)
  | (?P<arr>[\[\]])
  | (?P<name>/[^\s/\[\]()<>{}%]*)
  | (?P<num>[-+]?(?:\d+\.?\d*|\.\d+))
  | (?P<op>[A-Za-z'"*]+[0-9]?\*?)
  | (?P<comment>%[^\r\n]*)
""", re.X | re.S)
OVERFLOW_TOLERANCE = 1.0          # points
TEXT_SHOW = (b"Tj", b"TJ", b"'", b'"')


def _mul(a, b):
    """3x3 affine matrices as [a b c d e f] (PDF order): a then b."""
    return [a[0] * b[0] + a[1] * b[2], a[0] * b[1] + a[1] * b[3],
            a[2] * b[0] + a[3] * b[2], a[2] * b[1] + a[3] * b[3],
            a[4] * b[0] + a[5] * b[2] + b[4], a[4] * b[1] + a[5] * b[3] + b[5]]


def _apply(m, x, y):
    return m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5]


def _rect(m, x, y, w, h):
    pts = [_apply(m, px, py) for px, py in ((x, y), (x + w, y), (x, y + h), (x + w, y + h))]
    xs, ys = [p[0] for p in pts], [p[1] for p in pts]
    return (min(xs), min(ys), max(xs), max(ys))


def _cut(a, b):
    return (max(a[0], b[0]), max(a[1], b[1]), min(a[2], b[2]), min(a[3], b[3]))


def _outside(box, x, y):
    tol = OVERFLOW_TOLERANCE
    return x < box[0] - tol or x > box[2] + tol or y < box[1] - tol or y > box[3] + tol


def text_positions(content, page_box, forms=None, depth=0):
    """[(x, y, clip box, where)] for every text-showing operator of a content stream: the text origin in page space
    (CTM x text matrix), with the clip in force (rectangles of 're W n' only; any other clip path counts as no clip).
    forms: {name: (content bytes, matrix)} of Form XObjects drawn with 'Do' (followed 3 levels deep)."""
    out = []
    ctm, clip = [1, 0, 0, 1, 0, 0], page_box
    stack = []
    tm = tlm = [1, 0, 0, 1, 0, 0]
    leading = 0.0
    nums, rect, pending_clip = [], None, False
    last_name = None
    for m in TOKEN_RE.finditer(content):
        kind = m.lastgroup
        tok = m.group(kind)
        if kind == "num":
            nums.append(float(tok))
            continue
        if kind == "name":
            last_name = tok[1:]
            continue
        if kind != "op":
            continue
        op = tok
        if op == b"q":
            stack.append((ctm, clip))
        elif op == b"Q":
            if stack:
                ctm, clip = stack.pop()
        elif op == b"cm" and len(nums) >= 6:
            ctm = _mul(nums[-6:], ctm)
        elif op == b"re" and len(nums) >= 4:
            rect = _rect(ctm, *nums[-4:])
        elif op in (b"W", b"W*"):
            pending_clip = True
        elif op in (b"n", b"f", b"f*", b"S", b"B", b"B*", b"b", b"b*", b"s", b"F"):
            if pending_clip and rect is not None:
                clip = _cut(clip, rect)
            pending_clip, rect = False, None
        elif op == b"BT":
            tm = tlm = [1, 0, 0, 1, 0, 0]
        elif op == b"Tm" and len(nums) >= 6:
            tm = tlm = list(nums[-6:])
        elif op in (b"Td", b"TD") and len(nums) >= 2:
            if op == b"TD":
                leading = -nums[-1]
            tm = tlm = _mul([1, 0, 0, 1, nums[-2], nums[-1]], tlm)
        elif op == b"TL" and nums:
            leading = nums[-1]
        elif op == b"T*":
            tm = tlm = _mul([1, 0, 0, 1, 0, -leading], tlm)
        elif op in TEXT_SHOW:
            if op in (b"'", b'"'):
                tm = tlm = _mul([1, 0, 0, 1, 0, -leading], tlm)
            x, y = _apply(_mul(tm, ctm), 0, 0)
            out.append((x, y, clip))
        elif op == b"Do" and forms and last_name in forms and depth < 3:
            body, matrix = forms[last_name]
            sub = text_positions(body, (-1e9, -1e9, 1e9, 1e9), forms, depth + 1)
            m2 = _mul(matrix, ctm)
            for sx, sy, sclip in sub:
                px, py = _apply(m2, sx, sy)
                c = clip if sclip[0] < -1e8 else _cut(clip, _rect(m2, sclip[0], sclip[1], sclip[2] - sclip[0],
                                                                  sclip[3] - sclip[1]))
                out.append((px, py, c))
        nums = []
    return out


def page_box_of(objs, num):
    body, seen = objs.get(num, b""), set()
    while True:
        m = BOX_RE.search(body)
        if m:
            x0, y0, x1, y1 = (float(v) for v in m.groups())
            return (min(x0, x1), min(y0, y1), max(x0, x1), max(y0, y1))
        parent = re.search(rb"/Parent\s+(\d+)\s+\d+\s+R", body)
        if not parent or int(parent.group(1)) in seen:
            return None
        seen.add(int(parent.group(1)))
        body = objs.get(int(parent.group(1)), b"")


def page_forms(objs, body):
    """{name: (content, matrix)} of the Form XObjects a page names in its /Resources (direct or referenced)."""
    res = body
    ref = re.search(rb"/Resources\s+(\d+)\s+\d+\s+R", body)
    if ref:
        res = objs.get(int(ref.group(1)), b"")
    xo = re.search(rb"/XObject\s*(?:(\d+)\s+\d+\s+R|<<(.*?)>>)", res, re.S)
    if not xo:
        return {}
    table = objs.get(int(xo.group(1)), b"") if xo.group(1) else xo.group(2)
    forms = {}
    for name, num in re.findall(rb"/([^\s/<>\[\]()]+)\s+(\d+)\s+\d+\s+R", table):
        obj = objs.get(int(num), b"")
        if not re.search(rb"/Subtype\s*/Form", obj):
            continue
        mat = re.search(rb"/Matrix\s*\[([^\]]*)\]", obj)
        matrix = [float(v) for v in mat.group(1).split()] if mat else [1, 0, 0, 1, 0, 0]
        forms[name] = (stream(obj), matrix if len(matrix) == 6 else [1, 0, 0, 1, 0, 0])
    return forms


def overflow_findings(objs):
    """[(page number from 1, 'page' | 'clip', count)]: text whose origin lies outside the page (MediaBox) or outside
    the clip rectangle in force (overflow: hidden cut it off). Measured on the PDF itself, not on the HTML."""
    found = []
    page_nums = [n for n, b in objs.items() if re.search(rb"/Type\s*/Page(?![s\w])", b)]
    order = page_order(objs) or sorted(page_nums)
    for index, num in enumerate(order, 1):
        body = objs.get(num, b"")
        box = page_box_of(objs, num)
        if box is None:
            continue
        content = b""
        for ref in re.findall(rb"/Contents\s*(?:\[([^\]]*)\]|(\d+\s+\d+\s+R))", body):
            for part in re.findall(rb"(\d+)\s+\d+\s+R", ref[0] or ref[1]):
                content += stream(objs.get(int(part), b"")) + b"\n"
        page_out = clip_out = 0
        for x, y, clip in text_positions(content, box, page_forms(objs, body)):
            if _outside(box, x, y):
                page_out += 1
            elif _outside(clip, x, y) or clip[0] > clip[2] or clip[1] > clip[3]:
                clip_out += 1
        if page_out:
            found.append((index, "page", page_out))
        if clip_out:
            found.append((index, "clip", clip_out))
    return found


def page_order(objs):
    """Page object numbers in reading order, from the /Kids of the page tree root; [] when it cannot be read."""
    catalog = next((b for b in objs.values() if re.search(rb"/Type\s*/Catalog", b)), b"")
    root = re.search(rb"/Pages\s+(\d+)\s+\d+\s+R", catalog)
    if not root:
        return []
    order, seen = [], set()

    def walk(num):
        if num in seen or len(seen) > 100000:
            return
        seen.add(num)
        body = objs.get(num, b"")
        if re.search(rb"/Type\s*/Page(?![s\w])", body):
            order.append(num)
            return
        kids = re.search(rb"/Kids\s*\[([^\]]*)\]", body)
        for k in re.findall(rb"(\d+)\s+\d+\s+R", kids.group(1) if kids else b""):
            walk(int(k))
    walk(int(root.group(1)))
    return order


def check_pdf(path, rep, pages_expected):
    with open(path, "rb") as handle:
        data = handle.read()
    if not data.startswith(b"%PDF-"):
        rep.add("FAIL", "P01", "not a PDF file")
        return
    if b"/Encrypt" in data:
        rep.add("CHECK", "P01", "encrypted PDF: content checks skipped")
        return
    objs = pdf_objects(data)
    pages = [n for n, b in objs.items() if re.search(rb"/Type\s*/Page(?![s\w])", b)]
    if not pages:
        rep.add("FAIL", "P02", "no pages found")
    elif pages_expected and len(pages) != pages_expected:
        rep.add("CHECK", "P02", "%d page(s), expected %d" % (len(pages), pages_expected))
    catalog = next((b for b in objs.values() if re.search(rb"/Type\s*/Catalog", b)), b"")
    if not literal_string(catalog, b"Lang"):
        rep.add("CHECK", "P03", "no document language (/Lang): set <html lang> before printing")
    if not any(literal_string(b, b"Title") for b in objs.values() if b"/Title" in b):
        rep.add("CHECK", "P04", "no document title: set <title> before printing")
    missing, standard = set(), set()
    for body in objs.values():
        if not re.search(rb"/Type\s*/Font\b", body):
            continue
        name = re.search(rb"/BaseFont\s*/([^\s/<>\[\]()]+)", body)
        name = name.group(1).decode("latin-1") if name else "?"
        subtype = re.search(rb"/Subtype\s*/(\w+)", body)
        subtype = subtype.group(1) if subtype else b""
        if subtype in (b"Type0", b"Type3"):
            continue
        desc = re.search(rb"/FontDescriptor\s+(\d+)\s+\d+\s+R", body)
        if not desc:
            (standard if name.split("+")[-1].startswith(STANDARD14) else missing).add(name)
            continue
        if not re.search(rb"/FontFile[23]?\s+\d+\s+\d+\s+R", objs.get(int(desc.group(1)), b"")):
            missing.add(name)
    for name in sorted(missing):
        rep.add("FAIL", "P05", "font %s is not embedded: the PDF may look different elsewhere" % name)
    for name in sorted(standard):
        rep.add("CHECK", "P05", "standard font %s is not embedded (no Vietnamese / Japanese glyphs)" % name)
    if b"/StructTreeRoot" not in data:
        rep.add("CHECK", "P06", "not a tagged PDF (no structure tree)")
    notdef = 0
    for body in objs.values():
        if not re.search(rb"/Type\s*/Page(?![s\w])", body):
            continue
        for ref in re.findall(rb"/Contents\s*(?:\[([^\]]*)\]|(\d+\s+\d+\s+R))", body):
            for num in re.findall(rb"(\d+)\s+\d+\s+R", ref[0] or ref[1]):
                content = stream(objs.get(int(num), b""))
                for hexes in re.findall(rb"<([0-9A-Fa-f]{4,})>\s*Tj|\[([^\]]*)\]\s*TJ", content):
                    for h in [hexes[0]] if hexes[0] else re.findall(rb"<([0-9A-Fa-f]+)>", hexes[1]):
                        notdef += sum(1 for i in range(0, len(h) - 3, 4) if h[i:i + 4] == b"0000")
    if notdef:
        rep.add("FAIL", "P07", "%d character(s) drawn with the missing glyph: they print as empty boxes "
                "(use a font that has them)" % notdef)
    for page, kind, count in overflow_findings(objs):
        if kind == "page":
            rep.add("FAIL", "P08", "page %d: %d text run(s) start outside the page: the text overflowed its box "
                    "(shorten it, or make the box larger)" % (page, count))
        else:
            rep.add("FAIL", "P08", "page %d: %d text run(s) start outside their clip box: overflow hidden cut the "
                    "text off (shorten it, or make the box larger)" % (page, count))
    if pages and not rep.quiet:
        print("INFO %s: %d page(s), %d font(s)" % (rep.path, len(pages), len(re.findall(rb"/Type\s*/Font\b", data))))


class ArgParser(argparse.ArgumentParser):
    """argparse that names every missing or wrong parameter on stdout as well as stderr, then exits 2 (4.0.0, L4:
    a caller that reads only stdout still sees which parameter is missing)."""

    def error(self, message):
        if "required:" in message:
            text = "%s: missing parameter(s): %s" % (self.prog, message.split("required:", 1)[1].strip())
        else:
            text = "%s: %s" % (self.prog, message)
        text += "; usage: %s (--help for all)" % " ".join(self.format_usage().split()[1:])
        sys.stdout.write(text + "\n")
        sys.stdout.flush()
        sys.stderr.write(text + "\n")
        sys.exit(2)


def main(argv=None):
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    parser = ArgParser(description="Structure check of a report file (HTML or PDF).")
    parser.add_argument("files", nargs="+", metavar="FILE.html|FILE.pdf")
    parser.add_argument("--pages", type=int, default=0, help="expected page count of a PDF")
    parser.add_argument("--quiet", action="store_true", help="print FAIL lines and the summary only")
    args = parser.parse_args(argv)
    total_fail, usage = 0, False
    for path in args.files:
        rep = Report(path, args.quiet)
        ext = os.path.splitext(path)[1].lower()
        if not os.path.isfile(path):
            print("report_check: %s: no such file" % path)
            usage = True
            continue
        if ext in (".html", ".htm"):
            check_html(path, rep)
        elif ext == ".pdf":
            check_pdf(path, rep, args.pages)
        else:
            print("report_check: %s: only .html and .pdf are checked in this version" % path)
            usage = True
            continue
        waived = ", %d WAIVED" % rep.waived if rep.waived else ""
        print("report_check: %s: %d FAIL, %d CHECK%s" % (path, rep.fail, rep.check, waived))
        total_fail += rep.fail
    if usage:
        return 2
    return 1 if total_fail else 0


if __name__ == "__main__":
    sys.exit(main())
