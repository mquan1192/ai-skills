"""Red proof for tests/test_deck.py: each mutant of the deck scripts must make the tests FAIL.

Run from the plugin folder: python -I -B tests/red_proof_deck.py [--jobs N]
Each mutant is a copy of the plugin in a temporary folder with one change in a script. Mutants marked "browser"
are caught only by the print tests, which need Edge, Chrome or Chromium; without one they are reported as SKIPPED
and the proof is incomplete (exit 1).
Exit code 0 when every mutant fails at least one test and the real scripts pass them all.
"""
import argparse
import concurrent.futures
import os
import shutil
import subprocess
import sys
import tempfile

PLUGIN = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
CHECK = os.path.join("skills", "deck", "scripts", "deck_check.py")
PDF = os.path.join("skills", "deck", "scripts", "deck_pdf.py")
F = "        if False:\n"
# name: (script, [(old, new, times)], needs a browser)
MUTANTS = {
    "no-lang": (CHECK, [("    if not scan.lang:\n", "    if False:\n", 1)], False),
    "no-title": (CHECK, [('    if not (scan.title or "").strip():\n', "    if False:\n", 1)], False),
    "no-slides": (CHECK, [("    if not scan.slides:\n", "    if False:\n", 1)], False),
    "no-offline": (CHECK, [("    for rule, message in printer.offline_problems(text):\n",
                            "    for rule, message in []:\n", 1)], False),
    "no-ratio": (CHECK, [("    elif abs(size[0] / size[1] - RATIO) > RATIO * RATIO_TOLERANCE:\n", "    elif False:\n", 1)], False),
    "no-heading": (CHECK, [('        if not s["title"]:\n', F, 1)], False),
    "no-period": (CHECK, [('        elif s["title"].rstrip().endswith(', '        elif False and s["title"].rstrip().endswith(', 1)], False),
    "no-visual": (CHECK, [('        if s["kind"] not in FRAME_KINDS and not s["visual"]:\n', F, 1)], False),
    "no-latin-words": (CHECK, [("        if latin > MAX_WORDS or cjk > MAX_CJK_CHARS:\n", "        if cjk > MAX_CJK_CHARS:\n", 1)], False),
    "no-cjk-words": (CHECK, [("        if latin > MAX_WORDS or cjk > MAX_CJK_CHARS:\n", "        if latin > MAX_WORDS:\n", 1)], False),
    "no-bullets": (CHECK, [('        if s["bullets"] > MAX_BULLETS:\n', F, 1)], False),
    "no-placeholder": (CHECK, [("        found = PLACEHOLDERS.search(", "        found = None and PLACEHOLDERS.search(", 1)], False),
    "notes-as-text": (CHECK, [('        if slide is None or self._in("notes") or self._in("skip"):\n',
                               '        if slide is None or self._in("skip"):\n', 1)], False),
    "no-small-font": (CHECK, [('            if (unit == "px" and size < MIN_PX) or (unit == "pt" and size < MIN_PT):\n',
                               "            if False:\n", 1)], False),
    "no-alt": (CHECK, [('            if tag == "img" and not a.get("alt", "").strip() and "alt" not in a:' '\n',
                        "            if False:\n", 1)], False),
    "no-svg-title": (CHECK, [('            if slide is not None and self.svg_depth == 0 and not slide.pop("_svg_open", False):\n',
                              "            if False:\n", 1)], False),
    "no-layout-run": (CHECK, [("        if layout and run == 3:\n", F, 1)], False),
    "no-notes-check": (CHECK, [('        if args.require_notes and not s["notes"]:\n', F, 1)], False),
    "no-minutes": (CHECK, [("        if not low <= len(scan.slides) <= high:\n", "        if False:\n", 1)], False),
    "no-underline": (CHECK, [('    if re.search(r"(?:^|[},\\s])h[12]', '    if False and re.search(r"(?:^|[},\\s])h[12]', 1)], False),
    "no-page-count": (CHECK, [("    if slides and len(pages) != slides:\n", "    if False:\n", 1)], False),
    "no-page-ratio": (CHECK, [("    if odd:\n", "    if False:\n", 1)], False),
    "no-inherit": (CHECK, [("            size = boxes.get(int(parent.group(1)))\n", "            size = None\n", 1)], False),
    "old-print-name": (CHECK, [('PRINT_SKILLS = ("print", "report")', 'PRINT_SKILLS = ("report",)', 1)], False),
    "no-d04-stop": (PDF, [('    if any(f["rule"] == "D04" for f in findings):\n', "    if False:\n", 1)], False),
    "no-browser-exit3": (PDF, [("    if not browser:\n", "    if False:\n", 1)], False),
    "no-print-probe": (PDF, [("if not browser_prints(printer, browser, args.timeout):\n", "if False:\n", 2)], False),
    "no-overflow": (PDF, [("        if dx > TOLERANCE or dy > TOLERANCE or off:\n", F, 1)], True),
    "no-box-size": (PDF, [('        if abs(int(s.get("w", 0)) - WIDTH) > TOLERANCE or abs(int(s.get("h", 0)) - HEIGHT) > TOLERANCE:\n',
                           F, 1)], True),
    "no-pdf-check": (PDF, [("        deck_check.check_pdf(str(pdf), slides, findings)\n", "        pass\n", 1)], True),
    "no-dry-run": (PDF, [("    if args.dry_run:\n        fails", "    if False:\n        fails", 1)], True),
}


def run_tests(folder):
    proc = subprocess.run([sys.executable, "-I", "-B", os.path.join("tests", "test_deck.py")], cwd=folder,
                          stdout=subprocess.PIPE, stderr=subprocess.STDOUT, timeout=900)
    text = proc.stdout.decode("utf-8", "replace")
    last = [l for l in text.splitlines() if l.startswith(("OK", "FAILED"))]
    return proc.returncode, (last[-1] if last else "no result line"), "skipped=" in (last[-1] if last else "")


def mutate(name):
    script, edits, _ = MUTANTS[name]
    tmp = tempfile.mkdtemp(prefix="deck-red-")
    try:
        copy = os.path.join(tmp, "plugin")
        shutil.copytree(PLUGIN, copy, ignore=shutil.ignore_patterns("__pycache__"))
        path = os.path.join(copy, script)
        with open(path, encoding="utf-8") as handle:
            source = handle.read()
        for old, new, times in edits:
            if source.count(old) != times:
                return name, None, "pattern found %d times, expected %d: mutant invalid" % (source.count(old), times)
            source = source.replace(old, new)
        with open(path, "w", encoding="utf-8", newline="") as handle:
            handle.write(source)
        code, line, _ = run_tests(copy)
        return name, code != 0, line
    finally:
        shutil.rmtree(tmp, True)


def main(argv=None):
    parser = argparse.ArgumentParser(description="Red proof of tests/test_deck.py")
    parser.add_argument("--jobs", type=int, default=4)
    args = parser.parse_args(argv)
    code, line, skipped = run_tests(PLUGIN)
    print("real scripts: %s" % line)
    ok = code == 0
    with concurrent.futures.ThreadPoolExecutor(max_workers=max(1, args.jobs)) as pool:
        results = list(pool.map(mutate, MUTANTS))
    for name, red, line in results:
        if red is None:
            state, ok = "INVALID", False
        elif red:
            state = "RED ok"
        elif MUTANTS[name][2] and skipped:
            state, ok = "SKIPPED (no browser)", False
        else:
            state, ok = "NOT CAUGHT", False
        print("mutant %-17s %-11s %s" % (name, state, line))
    print("red proof deck: %s (%d mutants)" % ("OK" if ok else "FAILED", len(MUTANTS)))
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
