"""Red proof for tests/test_doc.py: each mutant of the q-review:doc scripts must make the tests FAIL.

Run from the plugin folder: python -I -B tests/red_proof_doc.py
Each mutant is a copy of the plugin in a temporary folder with one change in a script:
  doc_scan.py   no-unfinished no-heading-skip no-numbering no-links no-mixed-numbers no-date-styles no-length
                no-filler no-duplicates no-comments no-fence no-cap
  check_report.py   no-summary-count no-viewpoint no-citation no-severity no-forbidden no-marker old-ids
Exit code 0 when every mutant fails at least one test and the real scripts pass them all.
"""
import os
import shutil
import subprocess
import sys
import tempfile

PLUGIN = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SCAN = os.path.join("skills", "doc", "scripts", "doc_scan.py")
REPORT = os.path.join("skills", "doc", "scripts", "check_report.py")
MUTANTS = {
    "no-unfinished": (SCAN, [('            m = rx.search(item["text"])\n', '            m = None\n')]),
    "no-heading-skip": (SCAN, [('        if last and h["level"] > last + 1:\n', '        if False:\n')]),
    "no-numbering": (SCAN, [('        if prev is not None and last_num != prev + 1:\n', '        if False:\n')]),
    "no-links": (SCAN, [('                elif not os.path.exists(os.path.join(base_dir, target.split("#")[0])):\n', '                elif False:\n')]),
    "no-mixed-numbers": (SCAN, [('    if comma and dot:\n', '    if False:\n')]),
    "no-date-styles": (SCAN, [('    if len(styles) > 1:\n', '    if False:\n')]),
    "no-length": (SCAN, [('            if n > (args.max_sentence * (100 / 60.0) if is_ja else args.max_sentence):\n', '            if False:\n')]),
    "no-filler": (SCAN, [('    for phrase in FILLER.get(lang, []):\n', '    for phrase in []:\n')]),
    "no-duplicates": (SCAN, [('        if key in first:\n', '        if False:\n')]),
    "no-comments": (SCAN, [('    if extra.get("comments"):\n', '    if False:\n')]),
    "no-fence": (SCAN, [('        if fence:\n            continue\n', '        if False:\n            continue\n')]),
    "no-cap": (SCAN, [('        if size + len(line) + 200 > OUTPUT_CAP:\n', '        if False:\n'),
                      ('        while len(text) > OUTPUT_CAP and data["hints"]:\n', '        while False:\n')]),
    "no-summary-count": (REPORT, [('            if got != want:\n', '            if False:\n')]),
    "no-viewpoint": (REPORT, [('        if view.lower() not in VIEWPOINT:\n', '        if False:\n')]),
    "no-citation": (REPORT, [('        if loc and not re.search(r"\\d", loc):\n', '        if False:\n')]),
    "no-severity": (REPORT, [('            elif max(SEVERITY.index(sevs[k]) if sevs[k] in SEVERITY else -1 for k in hit) < need:\n', '            elif False:\n')]),
    "no-forbidden": (REPORT, [('            if norm(word) in norm(outside):\n', '            if False:\n')]),
    "no-marker": (REPORT, [('        if label == "ASSUMPTION" and not MARKER.search(evid + " " + prob):\n', '        if False:\n')]),
    "old-ids": (REPORT, [('ID = re.compile(r"^DR-(\\d+)$")', 'ID = re.compile(r"^R-(\\d+)$")')]),
}


def run_tests(folder):
    proc = subprocess.run([sys.executable, "-I", "-B", os.path.join("tests", "test_doc.py")], cwd=folder,
                          stdout=subprocess.PIPE, stderr=subprocess.STDOUT, timeout=300)
    text = proc.stdout.decode("utf-8", "replace")
    last = [l for l in text.splitlines() if l.startswith(("OK", "FAILED"))]
    return proc.returncode, (last[-1] if last else "no result line")


def main():
    code, line = run_tests(PLUGIN)
    print("real scripts: %s" % line)
    ok = code == 0
    for name, (script, edits) in MUTANTS.items():
        tmp = tempfile.mkdtemp(prefix="doc-red-")
        try:
            copy = os.path.join(tmp, "plugin")
            shutil.copytree(PLUGIN, copy, ignore=shutil.ignore_patterns("__pycache__"))
            path = os.path.join(copy, script)
            with open(path, encoding="utf-8") as handle:
                source = handle.read()
            for old, new in edits:
                if source.count(old) != 1:
                    print("mutant %s: pattern found %d times, mutant invalid" % (name, source.count(old)))
                    ok = False
                source = source.replace(old, new)
            with open(path, "w", encoding="utf-8", newline="") as handle:
                handle.write(source)
            code, line = run_tests(copy)
            red = code != 0
            print("mutant %-17s %s  %s" % (name, "RED ok" if red else "NOT CAUGHT", line))
            ok = ok and red
        finally:
            shutil.rmtree(tmp, True)
    print("red proof doc: %s" % ("OK" if ok else "FAILED"))
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
