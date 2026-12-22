#!/usr/bin/env python3
"""deck_check.py - check a 16:9 HTML slide deck (and its PDF) before it is shown or sent.

Usage: python deck_check.py DECK.html [DECK.pdf] [--slides N] [--minutes M] [--require-notes]
                            [--json] [--out FILE] [--limit N]
  DECK.html        the deck: one <section class="slide"> per slide (templates/deck.html)
  DECK.pdf         the printed deck; with the HTML given too, its slide count is the expected page count
  --slides N       expected page count of a PDF given alone
  --minutes M      talk length; a slide count far from 1-2.5 minutes per slide is a CHECK
  --require-notes  every slide needs speaker notes (<aside class="notes"> after the slide)
  --json           machine-readable result, same exit code
  --out FILE       full report as a file; the screen gets the summary and the path
  --limit N        findings printed (default 20; at most 40 lines on screen)

Rules (FAIL blocks, CHECK is for a person to look at; details and fixes in references/checks.md):
  D01 no <html lang>          D02 no <title>             D03 no slide sections
  D04 network load or code (rules H08 / H12 of the print skill's report_check.py)
  D05 @page size missing or not 16:9                     D06 slide without a title; title ends with a period
  D07 content slide with no visual element               D08 too many words or bullets on a slide
  D09 placeholder or template text left                  D10 text smaller than 15 px / 11 pt
  D11 image without alt text; chart without a title      D12 same layout on 3 slides in a row
  D13 slide without speaker notes (--require-notes)      D14 slide count far from the talk length (--minutes)
  D15 line under a title (reads as generated)
  D21 PDF page count differs from the slide count        D22 PDF page not 16:9
  P01-P08 PDF checks of the print skill (embedded fonts, missing glyphs, title, language, text outside its
          page or clip box measured on the PDF)
Exit code: 0 = no FAIL, 1 = at least one FAIL, 2 = wrong arguments or unreadable input.
Standard library only, Python 3.8+. Reads files only; writes nothing except --out.
"""
import argparse
import importlib.util
import json
import os
import re
import sys
from html.parser import HTMLParser

SUMMARY_LINES = 40
MAX_CHARS = 30000
HERE = os.path.dirname(os.path.abspath(__file__))
SKILLS = os.path.dirname(os.path.dirname(HERE))
PRINT_SKILLS = ("print", "report")          # the print skill of this plugin: 3.0 name first, then the 2.x name
RATIO = 16 / 9
RATIO_TOLERANCE = 0.005
MAX_WORDS = 90
MAX_CJK_CHARS = 180
MAX_BULLETS = 6
MIN_PX, MIN_PT = 15.0, 11.0
TALK_MIN_PER_SLIDE = (1.0, 2.5)
FRAME_KINDS = ("title", "section", "closing")
VISUAL_TAGS = ("svg", "img", "figure", "table", "picture", "canvas")
VISUAL_CLASSES = frozenset(("mark", "stat", "stats", "compare", "steps", "visual", "chart", "icon"))
PLACEHOLDERS = re.compile(
    r"lorem|ipsum|\bTODO\b|\bTBD\b|\bx{3,}\b|\[insert|\[placeholder|"
    r"Deck title:|Speaker notes for slide|Notes for slide \d|One line of evidence|What the number counts|"
    r"\bPoint (?:one|two)\b|\bStep (?:one|two|three|four)\b|Owner, date|Source: file name|"
    r"First finding|Second finding|Third finding|Presenter · |Subtitle: who it is for|Next step, owner and date", re.I)
UNITS = {"px": 1.0, "in": 96.0, "cm": 96 / 2.54, "mm": 96 / 25.4, "pt": 96 / 72, "pc": 16.0}
CJK = re.compile(r"[぀-ヿ㐀-鿿가-힯ｦ-ﾟ]")


def load_print_module(name):
    """Load <name>.py of the print skill of this plugin by path (never from sys.path), or None when absent."""
    for skill in PRINT_SKILLS:
        path = os.path.join(SKILLS, skill, "scripts", name + ".py")
        if os.path.isfile(path):
            spec = importlib.util.spec_from_file_location("deck_print_" + name, path)
            module = importlib.util.module_from_spec(spec)
            spec.loader.exec_module(module)
            return module
    return None


class DeckScan(HTMLParser):
    """Slides, their text, headings, visuals and notes; the CSS text; title and lang."""
    VOID = frozenset(("area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "source", "track", "wbr"))

    def __init__(self):
        HTMLParser.__init__(self, convert_charrefs=True)
        self.lang = None
        self.title = None
        self.css = []
        self.inline_css = []
        self.slides = []
        self.stack = []             # open tags: (tag, role) where role is "slide", "notes", "skip" or None
        self.in_title = self.in_style = False
        self.heading = None         # [text] while inside the first h1 / h2 of a slide
        self.svg_depth = 0

    def _slide(self):
        for tag, role in reversed(self.stack):
            if role == "slide":
                return self.slides[-1]
        return None

    def _in(self, role):
        return any(r == role for _, r in self.stack)

    def handle_starttag(self, tag, attrs):
        a = {k.lower(): (v or "") for k, v in attrs}
        classes = set(a.get("class", "").split())
        if a.get("style"):
            self.inline_css.append((self.getpos()[0], a["style"]))
        if tag == "html" and a.get("lang", "").strip():
            self.lang = a["lang"].strip()
        if tag == "title" and not self.svg_depth:
            self.in_title, self.title = True, self.title or ""
        if tag == "style":
            self.in_style = True
        role = None
        if tag == "section" and "slide" in classes:
            role = "slide"
            self.slides.append({"n": len(self.slides) + 1, "line": self.getpos()[0], "kind": a.get("data-kind", ""),
                                "layout": a.get("data-layout", ""), "title": None, "text": [], "bullets": 0,
                                "visual": False, "img_no_alt": 0, "svg_no_title": 0, "notes": False})
        elif "notes" in classes:
            role = "notes"
            target = self._slide() or (self.slides[-1] if self.slides else None)
            if target is not None:
                target["notes"] = True
        elif tag in ("script", "style", "template"):
            role = "skip"
        slide = self._slide()
        if slide is not None and role is None and not self._in("notes"):
            if tag in VISUAL_TAGS or classes & VISUAL_CLASSES:
                slide["visual"] = True
            if tag == "img" and not a.get("alt", "").strip() and "alt" not in a:
                slide["img_no_alt"] += 1
            if tag == "svg" and self.svg_depth == 0:
                slide["_svg_open"] = bool(a.get("aria-label", "").strip())
            if tag == "title" and self.svg_depth:
                slide["_svg_open"] = True
            if tag == "li":
                slide["bullets"] += 1
            if tag in ("h1", "h2") and slide["title"] is None and self.heading is None:
                self.heading = []
        if tag == "svg":
            self.svg_depth += 1
        if tag not in self.VOID:
            self.stack.append((tag, role))

    def handle_startendtag(self, tag, attrs):
        self.handle_starttag(tag, attrs)
        if tag not in self.VOID and self.stack and self.stack[-1][0] == tag:
            self.stack.pop()

    def handle_endtag(self, tag):
        if tag == "title" and not self.svg_depth:
            self.in_title = False
        if tag == "style":
            self.in_style = False
        slide = self._slide()
        if slide is not None and tag in ("h1", "h2") and self.heading is not None:
            slide["title"] = " ".join("".join(self.heading).split())
            self.heading = None
        if tag == "svg" and self.svg_depth:
            self.svg_depth -= 1
            if slide is not None and self.svg_depth == 0 and not slide.pop("_svg_open", False):
                slide["svg_no_title"] += 1
        for i in range(len(self.stack) - 1, -1, -1):
            if self.stack[i][0] == tag:
                del self.stack[i:]
                break

    def handle_data(self, data):
        if self.in_title:
            self.title += data
            return
        if self.in_style:
            self.css.append(data)
            return
        slide = self._slide()
        if slide is None or self._in("notes") or self._in("skip"):
            return
        if self.heading is not None:
            self.heading.append(data)
        slide["text"].append(data)


def scan_html(text):
    scan = DeckScan()
    scan.feed(text)
    scan.close()
    return scan


def to_px(value, unit):
    return float(value) * UNITS[unit.lower()]


def page_size(css):
    """(width px, height px) of the first @page size with two lengths, or None."""
    for block in re.findall(r"@page[^{]*\{([^}]*)\}", css, re.I):
        m = re.search(r"\bsize\s*:\s*([\d.]+)\s*(px|in|cm|mm|pt|pc)\s+([\d.]+)\s*(px|in|cm|mm|pt|pc)", block, re.I)
        if m:
            return to_px(m.group(1), m.group(2)), to_px(m.group(3), m.group(4))
    return None


def words(text):
    """(word count, CJK character count) of a slide's visible text."""
    cjk = len(CJK.findall(text))
    latin = len(re.findall(r"[^\W\d_][\w'’-]*|\d[\d.,]*", CJK.sub(" ", text)))
    return latin, cjk


def small_fonts(css_texts):
    """[(where, size text)] for font sizes below the floor, in <style> blocks and style attributes."""
    out = []
    for where, css in css_texts:
        css = re.sub(r"/\*.*?\*/", "", css, flags=re.S)
        css = re.sub(r"@media\s+screen[^{]*\{(?:[^{}]*\{[^}]*\})*[^}]*\}", "", css, flags=re.I)
        for m in re.finditer(r"font-size\s*:\s*([\d.]+)\s*(px|pt)\b", css, re.I):
            size, unit = float(m.group(1)), m.group(2).lower()
            if (unit == "px" and size < MIN_PX) or (unit == "pt" and size < MIN_PT):
                out.append((where, m.group(0)))
    return out


def add(findings, status, rule, where, message, fix):
    findings.append({"status": status, "rule": rule, "where": where, "message": message, "fix": fix})


def check_html(path, text, args, findings):
    """Static checks of the deck HTML; returns the slide count."""
    scan = scan_html(text)
    name = os.path.basename(path)
    if not scan.lang:
        add(findings, "FAIL", "D01", name, "<html> has no lang attribute", "set <html lang=\"vi|en|ja\">")
    if not (scan.title or "").strip():
        add(findings, "FAIL", "D02", name, "no document <title>", "set <title> to the deck title (it becomes the PDF title)")
    if not scan.slides:
        add(findings, "FAIL", "D03", name, "no <section class=\"slide\"> found", "start from templates/deck.html")
    printer = load_print_module("report_check")
    if printer is None:
        raise ValueError("the print skill of this plugin is missing (skills/print); reinstall the design plugin")
    for rule, message in printer.offline_problems(text):
        add(findings, "FAIL", "D04", name, "%s: %s" % (rule, message),
            "remove the network address, script or embedded document; a deck is one file with inline CSS and SVG")
    css = "\n".join(scan.css)
    size = page_size(css)
    if size is None:
        add(findings, "FAIL", "D05", name, "no @page size with width and height", "keep '@page { size: 1280px 720px; margin: 0; }'")
    elif abs(size[0] / size[1] - RATIO) > RATIO * RATIO_TOLERANCE:
        add(findings, "FAIL", "D05", name, "@page size %.0f x %.0f px is not 16:9" % size, "use '@page { size: 1280px 720px; }'")
    for where, value in small_fonts([("<style>", css)] + [("line %d" % ln, s) for ln, s in scan.inline_css]):
        add(findings, "CHECK", "D10", name, "%s in %s is below %g px / %g pt" % (value, where, MIN_PX, MIN_PT),
            "cut words or split the slide instead of shrinking text")
    if re.search(r"(?:^|[},\s])h[12][^{,]*\{[^}]*(?:border-bottom\s*:\s*(?!none|0)|text-decoration\s*:\s*underline)",
                 css, re.I):
        add(findings, "CHECK", "D15", name, "a line under slide titles", "set the title apart with space or size, not a rule")
    run, last = 0, None
    for s in scan.slides:
        where = "%s slide %d (line %d)" % (name, s["n"], s["line"])
        body = " ".join(" ".join(s["text"]).split())
        if not s["title"]:
            add(findings, "FAIL", "D06", where, "no <h1> / <h2> title", "give every slide a title that states its message")
        elif s["title"].rstrip().endswith((".", "。")) and not s["title"].rstrip().endswith(("...", "…")):
            add(findings, "CHECK", "D06", where, "title ends with a period", "drop the final period")
        if s["kind"] not in FRAME_KINDS and not s["visual"]:
            add(findings, "CHECK", "D07", where, "text only: no chart, table, figure, image or layout block",
                "use a layout of the template (points, stats, compare, steps) or add a figure")
        latin, cjk = words(body)
        if latin > MAX_WORDS or cjk > MAX_CJK_CHARS:
            add(findings, "CHECK", "D08", where, "%d words / %d CJK characters on the slide (limit %d / %d)"
                % (latin, cjk, MAX_WORDS, MAX_CJK_CHARS), "move detail to the speaker notes or split the slide")
        if s["bullets"] > MAX_BULLETS:
            add(findings, "CHECK", "D08", where, "%d bullets (limit %d)" % (s["bullets"], MAX_BULLETS), "group or split the list")
        found = PLACEHOLDERS.search(body + " " + (s["title"] or ""))
        if found:
            add(findings, "FAIL", "D09", where, "placeholder or template text left: \"%s\"" % found.group(0),
                "replace every sample text of the template with the real content")
        if s["img_no_alt"]:
            add(findings, "FAIL", "D11", where, "%d image(s) without alt text" % s["img_no_alt"], "add alt=\"...\" (alt=\"\" for decoration)")
        if s["svg_no_title"]:
            add(findings, "CHECK", "D11", where, "%d inline SVG(s) without <title> or aria-label" % s["svg_no_title"],
                "add <title> inside the SVG")
        if args.require_notes and not s["notes"]:
            add(findings, "CHECK", "D13", where, "no speaker notes", "add <aside class=\"notes\"> right after the slide")
        layout = s["layout"] or None
        run = run + 1 if layout and layout == last else 1
        last = layout
        if layout and run == 3:
            add(findings, "CHECK", "D12", where, "layout '%s' on 3 slides in a row" % layout, "vary the layout")
    if args.minutes and scan.slides:
        low, high = args.minutes / TALK_MIN_PER_SLIDE[1], args.minutes / TALK_MIN_PER_SLIDE[0]
        if not low <= len(scan.slides) <= high:
            add(findings, "CHECK", "D14", name, "%d slides for %g minutes (about %d-%d fit)"
                % (len(scan.slides), args.minutes, int(low + 0.999), int(high)), "cut or merge slides, or ask for more time")
    return len(scan.slides)


def pdf_pages(printer, data):
    """[(width, height)] of each page in a PDF, from /MediaBox (inherited from the page tree when absent)."""
    objs = printer.pdf_objects(data)
    boxes = {}
    box_re = re.compile(rb"/MediaBox\s*\[\s*([-\d.]+)\s+([-\d.]+)\s+([-\d.]+)\s+([-\d.]+)\s*\]")
    for num, body in objs.items():
        m = box_re.search(body)
        if m:
            x0, y0, x1, y1 = (float(v) for v in m.groups())
            boxes[num] = (abs(x1 - x0), abs(y1 - y0))
    pages = []
    for num, body in objs.items():
        if not re.search(rb"/Type\s*/Page(?![s\w])", body):
            continue
        size, ref, seen = boxes.get(num), body, set()
        while size is None:
            parent = re.search(rb"/Parent\s+(\d+)\s+\d+\s+R", ref)
            if not parent or int(parent.group(1)) in seen:
                break
            seen.add(int(parent.group(1)))
            size = boxes.get(int(parent.group(1)))
            ref = objs.get(int(parent.group(1)), b"")
        pages.append(size)
    return pages


class _Rep(object):
    """Collects the print skill's PDF findings (its Report class interface: add, quiet, path)."""

    def __init__(self, path, findings):
        self.path, self.quiet, self.findings = path, True, findings

    def add(self, status, rule, message):
        fix = {"P05": "use fonts installed on the machine (Segoe UI, Yu Gothic UI) and print again",
               "P07": "use a font that has these characters and print again"}.get(rule, "see the print skill's quality gates")
        add(self.findings, status, rule, os.path.basename(self.path), message, fix)


def check_pdf(path, slides, findings):
    printer = load_print_module("report_check")
    if printer is None:
        raise ValueError("the print skill of this plugin is missing (skills/print); reinstall the design plugin")
    with open(path, "rb") as handle:
        data = handle.read()
    name = os.path.basename(path)
    if not data.startswith(b"%PDF-"):
        add(findings, "FAIL", "P01", name, "not a PDF file", "print again with deck_pdf.py")
        return
    printer.check_pdf(path, _Rep(path, findings), 0)
    pages = pdf_pages(printer, data)
    if slides and len(pages) != slides:
        add(findings, "FAIL", "D21", name, "%d page(s) for %d slide(s)" % (len(pages), slides),
            "a slide overflowed onto another page, or a page break is missing; run deck_pdf.py and fix the D20 lines")
    odd = [i + 1 for i, s in enumerate(pages) if s is None or abs(s[0] / s[1] - RATIO) > RATIO * RATIO_TOLERANCE]
    if odd:
        add(findings, "FAIL", "D22", name, "page(s) %s not 16:9" % ", ".join(str(n) for n in odd[:10]),
            "keep '@page { size: 1280px 720px; margin: 0; }' and print with deck_pdf.py")


def run_checks(html, pdf, args):
    findings, slides = [], args.slides
    if html:
        try:
            with open(html, encoding="utf-8-sig") as handle:
                text = handle.read()
        except UnicodeDecodeError:
            raise ValueError("%s is not UTF-8 text; save it as UTF-8" % html)
        slides = check_html(html, text, args, findings)
    if pdf:
        check_pdf(pdf, slides, findings)
    return findings, slides


def line(f):
    return "%s %s %s: %s; fix: %s" % (f["status"], f["rule"], f["where"], f["message"], f["fix"])


def headline(findings, slides):
    fails = sum(1 for f in findings if f["status"] == "FAIL")
    checks = sum(1 for f in findings if f["status"] == "CHECK")
    return "deck_check: %s (%d FAIL, %d CHECK) - %d slide(s)" % ("FAIL" if fails else "OK", fails, checks, slides or 0)


def result(findings, slides, args, shown):
    fails = sum(1 for f in findings if f["status"] == "FAIL")
    data = {"result": "FAIL" if fails else "OK", "slides": slides or 0, "fail": fails, "total": len(findings),
            "findings": shown, "truncated": len(shown) < len(findings)}
    if data["truncated"]:
        data["next"] = "python deck_check.py %s --out <file>" % " ".join(args.files)
    if args.out:
        data["full_report"] = args.out
    return data


def report(findings, slides, args):
    tail = ["full report: %s" % args.out] if args.out else []
    count = max(0, min(args.limit, SUMMARY_LINES - 2 - len(tail)))
    ordered = sorted(findings, key=lambda f: f["status"] != "FAIL")
    while True:
        shown = ordered[:count]
        out = [headline(findings, slides)] + [line(f) for f in shown]
        if len(findings) > len(shown):
            out.append("%d more finding(s); next: python deck_check.py %s --out <file>"
                       % (len(findings) - len(shown), " ".join(args.files)))
        text = "\n".join(out + tail)
        if len(text) <= MAX_CHARS or count == 0:
            return text
        count //= 2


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
    parser = ArgParser(description=__doc__.split("\n")[0])
    parser.add_argument("files", nargs="+", metavar="DECK.html|DECK.pdf", help="DECK.html and / or DECK.pdf")
    parser.add_argument("--slides", type=int, default=0)
    parser.add_argument("--minutes", type=float, default=0)
    parser.add_argument("--require-notes", action="store_true")
    parser.add_argument("--json", action="store_true")
    parser.add_argument("--out")
    parser.add_argument("--limit", type=int, default=20)
    args = parser.parse_args(argv)
    html = [f for f in args.files if f.lower().endswith((".html", ".htm"))]
    pdf = [f for f in args.files if f.lower().endswith(".pdf")]
    if len(html) > 1 or len(pdf) > 1 or len(html) + len(pdf) != len(args.files):
        print("ERROR give one .html deck and / or one .pdf file")
        return 2
    for path in html + pdf:
        if not os.path.isfile(path):
            print("ERROR %s: no such file" % path)
            return 2
    try:
        findings, slides = run_checks(html[0] if html else None, pdf[0] if pdf else None, args)
        if args.out:
            with open(args.out, "w", encoding="utf-8", newline="\n") as handle:
                if args.json:
                    json.dump(result(findings, slides, args, findings), handle, ensure_ascii=False, indent=1)
                    handle.write("\n")
                else:
                    handle.write("\n".join([headline(findings, slides)] + [line(f) for f in findings]) + "\n")
    except (OSError, ValueError) as exc:
        print("ERROR %s" % exc)
        return 2
    if args.json:
        print(json.dumps(result(findings, slides, args, findings[:max(0, args.limit)]), ensure_ascii=False))
    else:
        print(report(findings, slides, args))
    return 1 if any(f["status"] == "FAIL" for f in findings) else 0


if __name__ == "__main__":
    sys.exit(main())
