#!/usr/bin/env python3
"""render_check.py - render one local HTML file at 375 / 768 / 1280 px with a browser already installed and
report horizontal overflow and script errors.

Usage:
  python render_check.py PAGE.html [--widths 375,768,1280] [--browser PATH] [--timeout 60]

- Only local .html / .htm files are accepted (no URL, no other scheme).
- The browser (Edge, Chrome or Chromium; same search as the report skill's html_to_pdf.py) runs headless with a
  throw-away profile, host name lookup mapped to "not found" and every request sent to an unusable proxy, so
  nothing is fetched. Nothing is downloaded or installed.
- The page is loaded from a temporary copy (your file is never changed) with a small probe added. The probe
  records script errors and failed resource loads, and compares scrollWidth with the window width.
- A page with a horizontal scroll bar at a given width is a FAIL; a window narrower than asked (the browser's
  own minimum) is a CHECK.

Output: one line per finding `FAIL|CHECK|OK <rule> <file>: <message>`. Rules: R01 overflow, R02 script or
resource error, R03 render did not complete.
Exit code: 0 = no FAIL, 1 = at least one FAIL, 2 = usage error, 3 = no browser found, or the browser prints nothing headless here (probed once).
Standard library only, Python 3.8 or newer.
"""
import argparse
import html as htmllib
import json
import os
import pathlib
import re
import shutil
import subprocess
import sys
import tempfile

DEFAULT_WIDTHS = (375, 768, 1280)
HEIGHT = 900
TOLERANCE = 1
OFFLINE_FLAGS = [
    "--host-resolver-rules=MAP * ~NOTFOUND",
    "--proxy-server=http://0.0.0.0:0",
    "--proxy-bypass-list=<-loopback>",
    "--disable-background-networking", "--disable-component-update", "--disable-sync",
    "--disable-extensions", "--disable-default-apps", "--no-pings", "--dns-prefetch-disable",
]
CANDIDATES = {
    "win32": [
        r"%ProgramFiles(x86)%\Microsoft\Edge\Application\msedge.exe",
        r"%ProgramFiles%\Microsoft\Edge\Application\msedge.exe",
        r"%ProgramFiles%\Google\Chrome\Application\chrome.exe",
        r"%ProgramFiles(x86)%\Google\Chrome\Application\chrome.exe",
        r"%LocalAppData%\Google\Chrome\Application\chrome.exe",
    ],
    "darwin": [
        "/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge",
        "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
        "/Applications/Chromium.app/Contents/MacOS/Chromium",
    ],
}
ON_PATH = ["msedge", "microsoft-edge", "microsoft-edge-stable", "google-chrome", "google-chrome-stable",
           "chromium", "chromium-browser", "chrome"]

HEAD_PROBE = (
    "<script>window.__rcErr=[];"
    "window.addEventListener('error',function(e){var t=e.target;"
    "if(t&&t!==window&&(t.src||t.href)){window.__rcErr.push('resource failed: '+(t.src||t.href));}"
    "else{window.__rcErr.push(String(e.message||'error'));}},true);"
    "window.addEventListener('unhandledrejection',function(e){window.__rcErr.push('unhandled rejection');});"
    "</script>"
)
TAIL_PROBE = (
    "<script>(function(){function run(){var d=document.documentElement,w=window.innerWidth,o=[];"
    "var all=document.body?document.body.getElementsByTagName('*'):[];"
    "for(var i=0;i<all.length&&o.length<3;i++){var r=all[i].getBoundingClientRect();"
    "if(r.width>0&&r.right>w+1){var n=all[i].tagName.toLowerCase();"
    "if(all[i].id){n+='#'+all[i].id;}else if(typeof all[i].className==='string'&&all[i].className){"
    "n+='.'+all[i].className.trim().split(/\\s+/)[0];}o.push(n);}}"
    "d.setAttribute('data-rc',JSON.stringify({iw:w,sw:d.scrollWidth,off:o,err:window.__rcErr||[]}));}"
    "window.addEventListener('load',function(){setTimeout(run,300);});})();</script>"
)


def find_browser(explicit=None):
    """Path of the first usable browser, or None."""
    for value in (explicit, os.environ.get("REPORT_BROWSER")):
        if value:
            return value if os.path.isfile(value) else None
    for raw in CANDIDATES.get(sys.platform, []):
        path = os.path.expandvars(raw)
        if "%" not in path and os.path.isfile(path):
            return path
    here = os.path.normcase(os.path.abspath(os.getcwd()))
    for name in ON_PATH:
        found = shutil.which(name)
        if found and os.path.normcase(os.path.dirname(os.path.abspath(found))) != here:
            return found
    return None


def inject_probe(text, base_uri):
    """Return the page text with the probe scripts and a <base> added; the original text is not changed."""
    head = HEAD_PROBE
    if not re.search(r"<base\b", text, re.I):
        head = '<base href="%s">' % htmllib.escape(base_uri, quote=True) + head
    match = re.search(r"<head\b[^>]*>", text, re.I)
    if match:
        text = text[:match.end()] + head + text[match.end():]
    else:
        match = re.search(r"<html\b[^>]*>", text, re.I)
        if match:
            text = text[:match.end()] + "<head>" + head + "</head>" + text[match.end():]
        else:
            dt = re.match(r"\s*<!doctype[^>]*>", text, re.I)
            cut = dt.end() if dt else 0
            text = text[:cut] + "<head>" + head + "</head>" + text[cut:]
    close = text.lower().rfind("</body>")
    if close >= 0:
        return text[:close] + TAIL_PROBE + text[close:]
    return text + TAIL_PROBE


def parse_probe(dom):
    """The probe result (dict) read from a dumped DOM, or None when the probe did not finish."""
    match = re.search(r'data-rc="([^"]*)"', dom)
    if not match:
        return None
    try:
        data = json.loads(htmllib.unescape(match.group(1)))
    except ValueError:
        return None
    return data if isinstance(data, dict) else None


def judge(name, width, data, tolerance=TOLERANCE):
    """Result lines (status, rule, message) for one width from a probe result."""
    if data is None:
        return [("FAIL", "R03", "%d px: the page did not finish rendering (no probe result)" % width)]
    lines = []
    iw, sw = int(data.get("iw", 0)), int(data.get("sw", 0))
    if iw and abs(iw - width) > tolerance:
        lines.append(("CHECK", "R01", "%d px: the browser window is %d px wide (its own minimum); "
                      "the overflow test used that width" % (width, iw)))
    if sw > iw + tolerance:
        off = data.get("off") or []
        extra = "; first elements past the edge: %s" % ", ".join(str(x) for x in off) if off else ""
        lines.append(("FAIL", "R01", "%d px: horizontal overflow, content %d px in a %d px window%s"
                      % (width, sw, iw, extra)))
    else:
        lines.append(("OK", "R01", "%d px: no horizontal overflow" % width))
    errors = [str(e) for e in (data.get("err") or [])]
    if errors:
        lines.append(("FAIL", "R02", "%d px: %d script or resource error(s): %s"
                      % (width, len(errors), "; ".join(errors[:3])[:300])))
    else:
        lines.append(("OK", "R02", "%d px: no script or resource errors" % width))
    return lines


def browser_command(browser, page, profile, width):
    return ([browser, "--headless=new", "--disable-gpu", "--no-first-run", "--no-default-browser-check",
             "--hide-scrollbars", "--window-size=%d,%d" % (width, HEIGHT), "--virtual-time-budget=4000",
             "--user-data-dir=" + profile] + OFFLINE_FLAGS + ["--dump-dom", pathlib.Path(page).resolve().as_uri()])


def remove_tree(path):
    for _ in range(3):
        shutil.rmtree(path, ignore_errors=True)
        if not os.path.exists(path):
            return
        import time
        time.sleep(2)


def render(browser, source, text, width, timeout):
    """Render the probed copy of one page at one width; return the probe dict or None."""
    base = pathlib.Path(source).resolve().parent.as_uri() + "/"
    work = tempfile.mkdtemp(prefix="render-check-")
    profile = tempfile.mkdtemp(prefix="render-check-profile-")
    try:
        page = os.path.join(work, "page.html")
        with open(page, "w", encoding="utf-8") as handle:
            handle.write(inject_probe(text, base))
        try:
            run = subprocess.run(browser_command(browser, page, profile, width), stdout=subprocess.PIPE,
                                 stderr=subprocess.PIPE, timeout=timeout)
        except (subprocess.TimeoutExpired, OSError):
            return None
        return parse_probe(run.stdout.decode("utf-8", "replace"))
    finally:
        shutil.rmtree(work, ignore_errors=True)
        remove_tree(profile)


def is_url(arg):
    """True when arg is a URL (scheme://, data: or javascript:); render_check reads local files only."""
    return bool(re.match(r"^[A-Za-z][A-Za-z0-9+.-]+://", arg)) or arg.lower().startswith(("data:", "javascript:"))


PROBE_PAGE = "<!doctype html><html><head><title>probe</title></head><body><p>probe</p></body></html>"


def browser_renders(browser, timeout):
    """True when the browser really prints a probed DOM here (some headless setups exit 0 and print nothing)."""
    folder = tempfile.mkdtemp(prefix="render-check-probe-")
    try:
        path = os.path.join(folder, "probe.html")
        with open(path, "w", encoding="utf-8") as handle:
            handle.write(PROBE_PAGE)
        return render(browser, path, PROBE_PAGE, 800, timeout) is not None
    finally:
        remove_tree(folder)


def check_input(arg):
    """The Path of a local .html file, or None when arg is a URL or not an existing HTML file."""
    if is_url(arg):
        return None
    path = pathlib.Path(arg)
    if path.suffix.lower() not in (".html", ".htm") or not path.is_file():
        return None
    return path


def main(argv=None):
    parser = argparse.ArgumentParser(description="Render a local HTML file at several widths; report overflow "
                                     "and script errors.")
    parser.add_argument("html", help="the local HTML file")
    parser.add_argument("--widths", default=",".join(str(w) for w in DEFAULT_WIDTHS),
                        help="comma-separated widths in px (default 375,768,1280)")
    parser.add_argument("--browser", help="browser executable (default: search)")
    parser.add_argument("--timeout", type=int, default=60, help="seconds per width (default 60)")
    args = parser.parse_args(argv)
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    source = check_input(args.html)
    if source is None:
        print("render_check: input must be an existing local .html file (URLs are refused): %s" % args.html)
        return 2
    try:
        widths = [int(w) for w in args.widths.split(",") if w.strip()]
    except ValueError:
        widths = []
    if not widths or any(w < 200 or w > 4000 for w in widths):
        print("render_check: --widths must be numbers between 200 and 4000")
        return 2
    try:
        with open(source, encoding="utf-8-sig") as handle:
            text = handle.read()
    except UnicodeDecodeError:
        print("render_check: %s is not UTF-8 text" % source)
        return 2
    browser = find_browser(args.browser)
    if not browser:
        print("render_check: no Edge, Chrome or Chromium found. Install one, or pass --browser PATH "
              "(or set REPORT_BROWSER).")
        return 3
    failed = False
    for index, width in enumerate(widths):
        data = render(browser, source, text, width, args.timeout)
        if data is None and index == 0 and not browser_renders(browser, args.timeout):
            print("render_check: %s runs but prints nothing headless on this machine (a known setup problem); "
                  "layout not rendered. Try another browser with --browser PATH." % browser)
            return 3
        for status, rule, message in judge(source.name, width, data):
            print("%s %s %s: %s" % (status, rule, source, message))
            failed = failed or status == "FAIL"
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
