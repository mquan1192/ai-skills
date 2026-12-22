#!/usr/bin/env python3
"""deck_pdf.py - measure every slide of a 16:9 HTML deck in a browser already installed, then print it to PDF.

Usage: python deck_pdf.py DECK.html [--out DECK.pdf] [--force] [--dry-run] [--browser PATH] [--timeout 120]
                          [--json]
  --out FILE   PDF path (default: same name, .pdf); an existing PDF is kept unless --force is given
  --dry-run    run the checks and the overflow measure only; write nothing
  --browser    Edge, Chrome or Chromium executable (default: the print skill's search; REPORT_BROWSER also works)

Steps:
  1. deck_check.py rules on the HTML. A network load or code (D04) stops here: nothing is written (exit 4).
  2. The browser opens a temporary copy of the deck (your file is never changed) with a small probe added, at
     1280 x 720 px, offline (host lookup mapped to "not found", every request sent to an unusable proxy). The probe
     reports content that does not fit its slide: rule D20.
  3. The deck is printed with the print skill's html_to_pdf.convert (same offline flags, temporary file moved into
     place only when it is a PDF).
  4. deck_check.py rules on the PDF: one page per slide (D21), 16:9 pages (D22), embedded fonts and glyphs (P05, P07).
Output: `FAIL|CHECK <rule> <where>: <message>; fix: ...` lines after a headline; a PDF with findings is kept so the
pages can be looked at.
Exit code: 0 = PDF written (or dry run) and no FAIL, 1 = at least one FAIL or printing failed, 2 = usage error,
3 = no browser found, or the browser renders / prints nothing headless here (probed once),
4 = the HTML loads from the network or holds code (D04): nothing written.
Standard library only, Python 3.8+. Nothing is downloaded or installed.
"""
import argparse
import html as htmllib
import importlib.util
import json
import os
import pathlib
import re
import shutil
import subprocess
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
WIDTH, HEIGHT = 1280, 720
TOLERANCE = 1
MAX_CHARS = 30000


def load_local(name):
    spec = importlib.util.spec_from_file_location("deck_" + name, os.path.join(HERE, name + ".py"))
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


deck_check = load_local("deck_check")

PROBE = (
    "<script>(function(){function name(e){var n=e.tagName.toLowerCase();"
    "if(e.id){n+='#'+e.id;}else if(typeof e.className==='string'&&e.className.trim()){"
    "n+='.'+e.className.trim().split(/\\s+/)[0];}return n;}"
    "function run(){var out=[],s=document.querySelectorAll('section.slide');"
    "for(var i=0;i<s.length;i++){var r=s[i].getBoundingClientRect(),o=[],"
    "dy=s[i].scrollHeight-s[i].clientHeight,dx=s[i].scrollWidth-s[i].clientWidth,all=s[i].getElementsByTagName('*');"
    "for(var k=0;k<all.length&&o.length<3;k++){if(all[k].closest('.notes')){continue;}"
    "var b=all[k].getBoundingClientRect();if(b.width===0&&b.height===0){continue;}"
    "if(b.right>r.right+1||b.bottom>r.bottom+1||b.left<r.left-1||b.top<r.top-1){o.push(name(all[k]));}}"
    "out.push({w:Math.round(r.width),h:Math.round(r.height),dx:dx,dy:dy,off:o});}"
    "document.documentElement.setAttribute('data-deck',JSON.stringify(out));}"
    "window.addEventListener('load',function(){setTimeout(run,300);});})();</script>"
)
PROBE_PAGE = ("<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"><title>probe</title>"
              "<style>@page{size:1280px 720px;margin:0}</style></head><body>"
              "<section class=\"slide\"><h2>probe</h2></section></body></html>")


def inject(text, base_uri):
    """The deck text with a <base> and the probe added; the original text is not changed."""
    head = "" if re.search(r"<base\b", text, re.I) else '<base href="%s">' % htmllib.escape(base_uri, quote=True)
    m = re.search(r"<head\b[^>]*>", text, re.I)
    text = text[:m.end()] + head + text[m.end():] if m else head + text
    close = text.lower().rfind("</body>")
    return text[:close] + PROBE + text[close:] if close >= 0 else text + PROBE


def measure(browser, source, text, timeout, offline_flags):
    """[{w, h, dx, dy, off}] per slide from the probe, or None when the page did not render here."""
    base = pathlib.Path(source).resolve().parent.as_uri() + "/"
    work = tempfile.mkdtemp(prefix="deck-pdf-")
    profile = tempfile.mkdtemp(prefix="deck-pdf-profile-")
    try:
        page = os.path.join(work, "deck.html")
        with open(page, "w", encoding="utf-8") as handle:
            handle.write(inject(text, base))
        cmd = ([browser, "--headless=new", "--disable-gpu", "--no-first-run", "--no-default-browser-check",
                "--hide-scrollbars", "--force-device-scale-factor=1", "--window-size=%d,%d" % (WIDTH, HEIGHT),
                "--virtual-time-budget=4000", "--user-data-dir=" + profile] + list(offline_flags)
               + ["--dump-dom", pathlib.Path(page).resolve().as_uri()])
        try:
            run = subprocess.run(cmd, stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=timeout)
        except (subprocess.TimeoutExpired, OSError):
            return None
        m = re.search(r'data-deck="([^"]*)"', run.stdout.decode("utf-8", "replace"))
        if not m:
            return None
        try:
            data = json.loads(htmllib.unescape(m.group(1)))
        except ValueError:
            return None
        return data if isinstance(data, list) else None
    finally:
        shutil.rmtree(work, ignore_errors=True)
        shutil.rmtree(profile, ignore_errors=True)


def overflow_findings(name, slides):
    out = []
    for i, s in enumerate(slides):
        where = "%s slide %d" % (name, i + 1)
        if abs(int(s.get("w", 0)) - WIDTH) > TOLERANCE or abs(int(s.get("h", 0)) - HEIGHT) > TOLERANCE:
            out.append({"status": "FAIL", "rule": "D20", "where": where,
                        "message": "slide box is %s x %s px, not %d x %d" % (s.get("w"), s.get("h"), WIDTH, HEIGHT),
                        "fix": "keep the template's .slide size (1280 x 720 px)"})
        dx, dy, off = int(s.get("dx", 0)), int(s.get("dy", 0)), s.get("off") or []
        if dx > TOLERANCE or dy > TOLERANCE or off:
            parts = []
            if dy > TOLERANCE:
                parts.append("%d px too tall" % dy)
            if dx > TOLERANCE:
                parts.append("%d px too wide" % dx)
            if off:
                parts.append("outside the slide: %s" % ", ".join(str(x) for x in off))
            out.append({"status": "FAIL", "rule": "D20", "where": where,
                        "message": "content does not fit the slide (%s)" % "; ".join(parts),
                        "fix": "cut words, split the slide or use a roomier layout; do not shrink text below 15 px"})
    return out


def browser_prints(printer, browser, timeout):
    """True when the browser really prints a PDF here (some headless setups exit 0 and write nothing)."""
    folder = tempfile.mkdtemp(prefix="deck-pdf-probe-")
    try:
        page = os.path.join(folder, "probe.html")
        with open(page, "w", encoding="utf-8") as handle:
            handle.write(PROBE_PAGE)
        ok, _ = printer.convert(browser, page, pathlib.Path(folder, "probe.pdf"), timeout)
        return ok
    finally:
        shutil.rmtree(folder, ignore_errors=True)


def emit(args, headline, findings, extra=None):
    if args.json:
        data = {"result": "FAIL" if any(f["status"] == "FAIL" for f in findings) else "OK", "headline": headline,
                "findings": findings}
        data.update(extra or {})
        print(json.dumps(data, ensure_ascii=False)[:MAX_CHARS])
        return
    ordered = sorted(findings, key=lambda f: f["status"] != "FAIL")
    lines = [headline] + [deck_check.line(f) for f in ordered[:38]]
    if len(ordered) > 38:
        lines.append("%d more finding(s); next: python deck_check.py %s --out <file>" % (len(ordered) - 38, args.html))
    print("\n".join(lines)[:MAX_CHARS])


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
    parser.add_argument("html", metavar="DECK.html")
    parser.add_argument("--out")
    parser.add_argument("--force", action="store_true")
    parser.add_argument("--dry-run", action="store_true")
    parser.add_argument("--browser")
    parser.add_argument("--timeout", type=int, default=120)
    parser.add_argument("--json", action="store_true")
    args = parser.parse_args(argv)

    source = pathlib.Path(args.html)
    if re.match(r"^[A-Za-z][A-Za-z0-9+.-]+://", args.html) or source.suffix.lower() not in (".html", ".htm") \
            or not source.is_file():
        print("deck_pdf: input must be an existing local .html file (URLs are refused): %s" % args.html)
        return 2
    pdf = pathlib.Path(args.out) if args.out else source.with_suffix(".pdf")
    if pdf.suffix.lower() != ".pdf":
        print("deck_pdf: --out must end with .pdf")
        return 2
    if pdf.exists() and not args.force and not args.dry_run:
        print("deck_pdf: %s exists; use another name or --force" % pdf)
        return 2
    try:
        with open(source, encoding="utf-8-sig") as handle:
            text = handle.read()
    except UnicodeDecodeError:
        print("deck_pdf: %s is not UTF-8 text; save it as UTF-8" % source)
        return 2
    printer = deck_check.load_print_module("html_to_pdf")
    if printer is None:
        print("deck_pdf: the print skill of this plugin is missing (skills/print or skills/print); reinstall the "
              "design plugin")
        return 2

    findings = []
    check_args = argparse.Namespace(minutes=0, require_notes=False)
    try:
        slides = deck_check.check_html(str(source), text, check_args, findings)
    except ValueError as exc:
        print("deck_pdf: %s" % exc)
        return 2
    if any(f["rule"] == "D04" for f in findings):
        emit(args, "deck_pdf: STOPPED - the deck loads from the network or holds code; nothing was written",
             [f for f in findings if f["rule"] == "D04"])
        return 4

    browser = printer.find_browser(args.browser)
    if not browser:
        print("deck_pdf: no Edge, Chrome or Chromium found. Install one, or pass --browser PATH (or set "
              "REPORT_BROWSER). Nothing was written; hand over the HTML and say the PDF was not made.")
        return 3
    measured = measure(browser, source, text, args.timeout, printer.OFFLINE_FLAGS)
    if measured is None:
        if not browser_prints(printer, browser, args.timeout):
            print("deck_pdf: %s renders or prints nothing headless on this machine (a known setup problem); nothing "
                  "was written. Try another browser with --browser PATH, or hand over the HTML." % browser)
            return 3
        findings.append({"status": "FAIL", "rule": "D20", "where": source.name,
                         "message": "the deck did not finish rendering (no probe result)",
                         "fix": "open the HTML in the browser and look for a broken tag; run deck_check.py"})
    else:
        findings.extend(overflow_findings(source.name, measured))
        if len(measured) != slides:
            findings.append({"status": "CHECK", "rule": "D20", "where": source.name,
                             "message": "the browser counted %d slide(s), the HTML check %d" % (len(measured), slides),
                             "fix": "look for a <section class=\"slide\"> inside another one"})
    extra = {"slides": slides, "browser": os.path.basename(browser)}
    if args.dry_run:
        fails = sum(1 for f in findings if f["status"] == "FAIL")
        emit(args, "deck_pdf: DRY RUN %s (%d FAIL) - %d slide(s) measured with %s; nothing written"
             % ("FAIL" if fails else "OK", fails, slides, os.path.basename(browser)), findings, extra)
        return 1 if fails else 0

    pdf.parent.mkdir(parents=True, exist_ok=True)
    ok, message = printer.convert(browser, source, pdf.resolve(), args.timeout)
    if not ok:
        if not browser_prints(printer, browser, args.timeout):
            print("deck_pdf: %s prints nothing headless on this machine (%s); nothing was written. Try another "
                  "browser with --browser PATH, or hand over the HTML." % (browser, message))
            return 3
        findings.append({"status": "FAIL", "rule": "D20", "where": source.name, "message": "printing failed: " + message,
                         "fix": "run again with a longer --timeout, or split the deck"})
        emit(args, "deck_pdf: FAILED - no PDF written", findings, extra)
        return 1
    try:
        deck_check.check_pdf(str(pdf), slides, findings)
    except ValueError as exc:
        print("deck_pdf: %s" % exc)
        return 2
    fails = sum(1 for f in findings if f["status"] == "FAIL")
    extra["pdf"] = str(pdf)
    emit(args, "deck_pdf: %s - wrote %s (%d bytes, %d slide(s)) with %s; %d FAIL, %d CHECK"
         % ("FAIL" if fails else "OK", pdf, pdf.stat().st_size, slides, os.path.basename(browser), fails,
            len(findings) - fails), findings, extra)
    return 1 if fails else 0


if __name__ == "__main__":
    sys.exit(main())
