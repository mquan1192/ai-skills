#!/usr/bin/env python3
"""gsap_lint.py - machine checks for GSAP animation code (gsap skill of the q-motion plugin).

Rules:
  G01 CHECK  a layout property (width, height, top, left, right, bottom, margin*, padding*) is animated in a
             gsap.to / from / fromTo / set call; transform (x, y, scale, rotation) and opacity are cheaper
  G02 CHECK  the file animates but has no prefers-reduced-motion query and no gsap.matchMedia
  G03 FAIL   ScrollTrigger is used (scrollTrigger: key, ScrollTrigger.create, new ScrollTrigger) but never
             passed to gsap.registerPlugin
  G04 CHECK  React: a useEffect / useLayoutEffect that animates has no cleanup (revert, kill, gsap.context,
             matchMedia); a useGSAP that adds an event listener or a timer without contextSafe
  G05 FAIL   gsap loaded from a CDN or a URL, or written as gsap@latest (use the package installed in the project)
  G06 CHECK  repeat: -1 and nothing in the file can stop it (kill, pause, revert, paused, context, matchMedia)
  G07 CHECK  duration longer than 2 seconds
  G08 CHECK  ScrollTrigger markers: true left in the code
Skipped: comments. Suppress one finding with the comment `gsap-lint: ignore G07` on the same line or the line
before.

Usage: python gsap_lint.py PATH [PATH ...] [--json] [--max N]
  PATH is a .js .jsx .ts .tsx .mjs .html .htm file or a folder (node_modules, dist, build are skipped).
Output: a summary line first, then one line per finding: "FAIL|CHECK G<nn> line <n>: <message>" (file name
before the line when more than one file). At most --max lines (default 30); the rest are counted.
Exit code: 0 = no FAIL (CHECK lines may exist); 1 = at least one FAIL; 2 = usage error.
Standard library only; reads the files, writes nothing, no network.
"""
import argparse
import json
import os
import re
import sys

EXTS = (".js", ".jsx", ".ts", ".tsx", ".mjs", ".html", ".htm")
SKIP_DIRS = {"node_modules", "dist", "build", ".git", "__pycache__"}
LAYOUT = re.compile(r"""(?<![\w.$])["']?(width|height|minWidth|minHeight|maxWidth|maxHeight|top|left|right|bottom|"""
                    r"""margin\w*|padding\w*)["']?\s*:""")
TWEEN = re.compile(r"\.(to|from|fromTo|set)\s*\(")
ANIMATES = re.compile(r"\.(to|from|fromTo)\s*\(|gsap\.timeline\s*\(|scrollTrigger\s*:|ScrollTrigger\.create")
TIMELINE_VAR = re.compile(r"\b(\w+)\s*=\s*(?:gsap\.)?timeline\s*\(")
SCROLL_USE = re.compile(r"\bscrollTrigger\s*:|ScrollTrigger\s*\.\s*(?:create|batch|refresh|getAll)|new\s+ScrollTrigger")
REGISTER = re.compile(r"registerPlugin\s*\([^)]*ScrollTrigger")
REDUCED = re.compile(r"prefers-reduced-motion|matchMedia", re.I)
CDN = re.compile(r"https?://[^\s\"'<>)`]*(?:gsap|ScrollTrigger)[^\s\"'<>)`]*", re.I)
LATEST = re.compile(r"gsap@latest", re.I)
REPEAT_INF = re.compile(r"\brepeat\s*:\s*-1\b")
STOPPERS = re.compile(r"\.kill\s*\(|\.pause\s*\(|\.revert\s*\(|\bpaused\s*:|killTweensOf|\.context\s*\(|matchMedia|"
                      r"useGSAP\s*\(")
DURATION = re.compile(r"\bduration\s*:\s*(\d+(?:\.\d+)?)")
MARKERS = re.compile(r"\bmarkers\s*:\s*true\b")
HOOK = re.compile(r"\b(useEffect|useLayoutEffect|useGSAP)\s*\(")
CLEANUP = re.compile(r"\.revert\s*\(|\.kill\s*\(|gsap\.context\s*\(|matchMedia|killTweensOf")
SIDE_EFFECT = re.compile(r"addEventListener\s*\(|setTimeout\s*\(|setInterval\s*\(")
IGNORE = re.compile(r"gsap-lint:\s*ignore\s+((?:G\d\d[\s,]*)+)")


def blank_comments(text):
    """Return text with comments replaced by spaces (newlines kept), so offsets and line numbers stay the same."""
    out = []
    i, n = 0, len(text)
    quote = None
    while i < n:
        c = text[i]
        if quote:
            out.append(c)
            if c == "\\" and i + 1 < n:
                out.append(text[i + 1])
                i += 2
                continue
            if c == quote or (c == "\n" and quote != "`"):
                quote = None
            i += 1
            continue
        if c in "\"'`":
            quote = c
            out.append(c)
            i += 1
        elif text.startswith("//", i):
            j = text.find("\n", i)
            j = n if j < 0 else j
            out.append(" " * (j - i))
            i = j
        elif text.startswith("/*", i) or text.startswith("<!--", i):
            end = "*/" if text.startswith("/*", i) else "-->"
            j = text.find(end, i + 2)
            j = n if j < 0 else j + len(end)
            out.append(re.sub(r"[^\n]", " ", text[i:j]))
            i = j
        else:
            out.append(c)
            i += 1
    return "".join(out)


def matching_paren(text, start):
    """Index just after the parenthesis that closes the one at text[start]; end of text when unbalanced."""
    depth = 0
    i, n = start, len(text)
    quote = None
    while i < n:
        c = text[i]
        if quote:
            if c == "\\":
                i += 2
                continue
            if c == quote:
                quote = None
        elif c in "\"'`":
            quote = c
        elif c == "(":
            depth += 1
        elif c == ")":
            depth -= 1
            if depth == 0:
                return i + 1
        i += 1
    return n


def line_of(text, pos):
    return text.count("\n", 0, pos) + 1


def scan(raw):
    """Return the findings of one source text as a list of (level, rule, line, message)."""
    text = blank_comments(raw)
    found = []

    def add(level, rule, pos, message):
        found.append((level, rule, line_of(text, pos), message))

    timelines = {"tl", "timeline"} | set(TIMELINE_VAR.findall(text))
    receivers = re.compile(r"(?:\bgsap|\b(?:%s)|\))\s*\.(?:to|from|fromTo|set)\s*\(" % "|".join(
        re.escape(name) for name in sorted(timelines)))
    # G01 layout properties, G07 durations: inside tween calls
    for m in receivers.finditer(text):
        open_at = m.end() - 1
        block = text[open_at:matching_paren(text, open_at)]
        for lm in LAYOUT.finditer(block):
            add("CHECK", "G01", open_at + lm.start(),
                "animates the layout property '%s'; use x / y / scale / opacity, or measure and use a transform "
                "(Flip) so the page does not reflow every frame" % lm.group(1))
    for m in DURATION.finditer(text):
        if float(m.group(1)) > 2:
            add("CHECK", "G07", m.start(), "duration %s s is long for a UI element; 0.2 to 0.8 s is usual, "
                "longer only for a deliberate scene (then add a gsap-lint ignore comment)" % m.group(1))
    # G02 reduced motion
    first = ANIMATES.search(text)
    if first and not REDUCED.search(text):
        add("CHECK", "G02", first.start(), "animation without prefers-reduced-motion or gsap.matchMedia; "
            "give reduced-motion users no movement (opacity only, or the end state at once)")
    # G03 ScrollTrigger not registered
    use = SCROLL_USE.search(text)
    if use and not REGISTER.search(text):
        add("FAIL", "G03", use.start(), "ScrollTrigger is used but never passed to gsap.registerPlugin(ScrollTrigger)")
    # G05 CDN / latest
    for m in CDN.finditer(text):
        add("FAIL", "G05", m.start(), "gsap loaded from a URL; install the package in the project (or use the "
            "offline copy) and import it")
    for m in LATEST.finditer(text):
        add("FAIL", "G05", m.start(), "gsap@latest is not a fixed version; pin the version in the lock file")
    # G06 infinite repeat
    if not STOPPERS.search(text):
        for m in REPEAT_INF.finditer(text):
            add("CHECK", "G06", m.start(), "repeat: -1 and nothing in this file stops it; keep a handle and "
                "kill / pause it (on unmount, on hidden tab, or on reduced motion)")
    # G08 markers
    for m in MARKERS.finditer(text):
        add("CHECK", "G08", m.start(), "ScrollTrigger markers: true left in the code; remove it before hand-over")
    # G04 React hooks
    for m in HOOK.finditer(text):
        open_at = m.end() - 1
        block = text[open_at:matching_paren(text, open_at)]
        if m.group(1) == "useGSAP":
            if SIDE_EFFECT.search(block) and "contextSafe" not in block:
                add("CHECK", "G04", m.start(), "useGSAP adds a listener or a timer without contextSafe; "
                    "animations made inside it are not reverted")
        elif re.search(r"\bgsap\b|\.(?:to|from|fromTo)\s*\(|ScrollTrigger", block) and not CLEANUP.search(block):
            add("CHECK", "G04", m.start(), "%s animates without cleanup; return () => ctx.revert() from a "
                "gsap.context (or use useGSAP)" % m.group(1))
    # suppression comments (read from the original text)
    raw_lines = raw.splitlines()
    kept = []
    for level, rule, line, message in found:
        ignored = set()
        for no in (line, line - 1):
            if 1 <= no <= len(raw_lines):
                for im in IGNORE.finditer(raw_lines[no - 1]):
                    ignored.update(re.findall(r"G\d\d", im.group(1)))
        if rule not in ignored:
            kept.append((level, rule, line, message))
    kept.sort(key=lambda f: (f[2], f[1]))
    return kept


def collect(paths):
    files = []
    for path in paths:
        if os.path.isdir(path):
            for root, dirs, names in os.walk(path):
                dirs[:] = sorted(d for d in dirs if d not in SKIP_DIRS)
                files.extend(os.path.join(root, n) for n in sorted(names) if n.lower().endswith(EXTS))
        elif os.path.isfile(path):
            files.append(path)
        else:
            raise FileNotFoundError(path)
    return files


def main(argv=None):
    parser = argparse.ArgumentParser(description="Machine checks for GSAP animation code.")
    parser.add_argument("paths", nargs="+")
    parser.add_argument("--json", action="store_true")
    parser.add_argument("--max", type=int, default=30, help="most finding lines to print (default 30)")
    args = parser.parse_args(argv)
    try:
        files = collect(args.paths)
    except FileNotFoundError as error:
        print("gsap_lint: path not found: %s (give a .js .jsx .ts .tsx .html file or a folder)" % error)
        return 2
    if not files:
        print("gsap_lint: no .js .jsx .ts .tsx .html file found in the given paths")
        return 2
    results = []
    for path in files:
        try:
            with open(path, encoding="utf-8-sig", errors="replace") as handle:
                raw = handle.read()
        except OSError as error:
            print("gsap_lint: cannot read %s: %s" % (path, error))
            return 2
        for level, rule, line, message in scan(raw):
            results.append({"file": path, "level": level, "rule": rule, "line": line, "message": message})
    fails = sum(r["level"] == "FAIL" for r in results)
    checks = len(results) - fails
    status = "FAIL" if fails else "OK"
    summary = "gsap_lint: %s (%d FAIL, %d CHECK in %d file(s))" % (status, fails, checks, len(files))
    if args.json:
        print(json.dumps({"status": status, "fail": fails, "check": checks, "files": len(files),
                          "findings": results}, ensure_ascii=False, indent=2))
        return 1 if fails else 0
    print(summary)
    several = len(files) > 1
    for r in results[:args.max]:
        where = "%s " % r["file"] if several else ""
        print("%s %s %sline %d: %s" % (r["level"], r["rule"], where, r["line"], r["message"]))
    if len(results) > args.max:
        print("... %d more finding(s); run again with --max %d or --json" % (len(results) - args.max, len(results)))
    return 1 if fails else 0


if __name__ == "__main__":
    sys.exit(main())
