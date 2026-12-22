#!/usr/bin/env python3
"""html_to_pdf.py - print one local HTML file to PDF with a browser already installed (Edge or Chrome, headless).

Usage:
  python html_to_pdf.py REPORT.html [--out REPORT.pdf] [--browser PATH] [--timeout 120] [--force]
                        [--net-log FILE.json]

- First runs rules H08 (network) and H12 (script, embedded documents) of report_check.py on the HTML; any
  finding stops the script before the browser starts and nothing is written.
- Looks for a browser in this order: --browser, the REPORT_BROWSER environment variable, Microsoft Edge,
  Google Chrome, Chromium (usual install paths, then PATH; a match in the current folder is ignored).
  Nothing is downloaded or installed.
- The browser runs headless with a throw-away profile, host name lookup mapped to "not found" and every
  request (loopback included) sent to an unusable proxy, so it cannot fetch anything; its own update and
  sync traffic is off. --net-log writes the browser's network log to check that.
- Page size, margins, page numbers and breaks come from the CSS of the HTML file (@page and break-* rules);
  the browser's own header and footer are turned off.
- Prints into a temporary file next to the output and moves it into place only when it is a PDF, so a
  failed run keeps an older file. Never overwrites an existing PDF unless --force is given.

Exit code: 0 = PDF written, 1 = conversion failed, 2 = usage error, 3 = no browser found,
4 = the HTML loads from the network or holds code (H08 / H12): nothing written.
Standard library only, Python 3.8 or newer.
"""
import argparse
import importlib.util
import os
import pathlib
import shutil
import subprocess
import sys
import tempfile
import time

HERE = os.path.dirname(os.path.abspath(__file__))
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


def offline_problems(text):
    """H08 / H12 findings from report_check.py in this folder (loaded by path, not from sys.path)."""
    spec = importlib.util.spec_from_file_location("report_check_offline", os.path.join(HERE, "report_check.py"))
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module.offline_problems(text)


def browser_command(browser, html, pdf, profile, net_log=None):
    cmd = [browser, "--headless=new", "--disable-gpu", "--no-first-run", "--no-default-browser-check",
           "--no-pdf-header-footer", "--user-data-dir=" + profile] + OFFLINE_FLAGS
    if net_log:
        cmd.append("--log-net-log=" + str(net_log))
    return cmd + ["--print-to-pdf=" + str(pdf), pathlib.Path(html).resolve().as_uri()]


def remove_tree(path):
    """Remove the profile; browser helper processes may still hold it for a moment after a timeout."""
    for _ in range(3):
        shutil.rmtree(path, ignore_errors=True)
        if not os.path.exists(path):
            return
        time.sleep(2)


def convert(browser, html, pdf, timeout, net_log=None):
    """Print into a temporary file next to pdf, then move it into place; return (ok, message)."""
    profile = tempfile.mkdtemp(prefix="report-pdf-")
    handle, temp = tempfile.mkstemp(prefix=pdf.stem + ".", suffix=".part.pdf", dir=str(pdf.parent))
    os.close(handle)
    temp = pathlib.Path(temp)
    try:
        cmd = browser_command(browser, html, temp, profile, net_log)
        try:
            run = subprocess.run(cmd, stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=timeout)
        except subprocess.TimeoutExpired:
            return False, "the browser did not finish within %d s" % timeout
        except OSError as exc:
            return False, "the browser could not start: %s" % exc
        if not temp.is_file() or temp.stat().st_size == 0:
            tail = run.stderr.decode("utf-8", "replace").strip().splitlines()[-1:] or ["no message"]
            return False, "no PDF was written (exit %d: %s)" % (run.returncode, tail[0][:200])
        with open(temp, "rb") as stream:
            if stream.read(5) != b"%PDF-":
                return False, "the output is not a PDF file"
        os.replace(str(temp), str(pdf))
        return True, "ok"
    finally:
        if temp.exists():
            temp.unlink()
        remove_tree(profile)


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
    parser = ArgParser(description="Print a local HTML report to PDF with Edge or Chrome (headless).")
    parser.add_argument("html", metavar="REPORT.html", help="the HTML file to print")
    parser.add_argument("--out", help="PDF path (default: same name, .pdf)")
    parser.add_argument("--browser", help="browser executable (default: search)")
    parser.add_argument("--timeout", type=int, default=120, help="seconds before giving up (default 120)")
    parser.add_argument("--force", action="store_true", help="overwrite an existing PDF")
    parser.add_argument("--net-log", help="also write the browser's network log (JSON) to this file")
    args = parser.parse_args(argv)
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8", errors="replace")

    html = pathlib.Path(args.html)
    if html.suffix.lower() not in (".html", ".htm") or not html.is_file():
        print("html_to_pdf: input must be an existing .html file: %s" % html)
        return 2
    pdf = pathlib.Path(args.out) if args.out else html.with_suffix(".pdf")
    if pdf.suffix.lower() != ".pdf":
        print("html_to_pdf: --out must end with .pdf")
        return 2
    if pdf.exists() and not args.force:
        print("html_to_pdf: %s exists; use another name or --force" % pdf)
        return 2
    try:
        with open(html, encoding="utf-8-sig") as handle:
            problems = offline_problems(handle.read())
    except UnicodeDecodeError:
        print("html_to_pdf: %s is not UTF-8 text" % html)
        return 2
    if problems:
        for rule, message in problems:
            print("FAIL %s %s: %s" % (rule, html, message))
        print("html_to_pdf: the HTML loads from the network or holds code (%d finding(s)); fix them, then print "
              "again. Nothing was written." % len(problems))
        return 4
    browser = find_browser(args.browser)
    if not browser:
        print("html_to_pdf: no Edge, Chrome or Chromium found. Install one of them, or pass --browser PATH "
              "(or set REPORT_BROWSER). Nothing was written.")
        return 3
    pdf.parent.mkdir(parents=True, exist_ok=True)
    ok, message = convert(browser, html, pdf.resolve(), args.timeout, args.net_log)
    if not ok:
        print("html_to_pdf: FAILED - %s" % message)
        return 1
    print("html_to_pdf: wrote %s (%d bytes) with %s" % (pdf, pdf.stat().st_size, os.path.basename(browser)))
    return 0


if __name__ == "__main__":
    sys.exit(main())
