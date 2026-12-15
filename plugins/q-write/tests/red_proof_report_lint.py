"""Red proof for tests/test_report.py: each mutant of skills/report/scripts/report_lint.py must make the tests FAIL.

Run from the plugin folder: python -I -B tests/red_proof_report_lint.py
Each mutant is a copy of the plugin in a temporary folder with one change in the script:
  placeholder-off placeholders are not found (R01)
  code-read       fenced code blocks are read as prose
  summary-off     a report without a summary first is not reported (R02)
  minutes-order   decisions after the discussion are not reported (R02, minutes)
  numbering-off   skipped section numbers are not reported (R03)
  dates-off       mixed date formats are not reported (R04)
  vi-number-off   English-style numbers in Vietnamese are not reported (R05)
  ja-mix-off      mixed です・ます / である is not reported (R06)
  caption-loose   a sentence that starts with "Bảng 1" counts as a caption (the bug found on 14/12/2026)
  abbr-off        abbreviations without a full form are not reported (R09)
  compare-off     a change without a comparison point is not reported (R10)
  table-read      table rows are read for R10
Exit code 0 when every mutant fails at least one test and the real script passes them all.
"""
import os
import shutil
import subprocess
import sys
import tempfile

PLUGIN = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SCRIPT = os.path.join("skills", "report", "scripts", "report_lint.py")
TEST = os.path.join("tests", "test_report.py")
MUTANTS = {
    "placeholder-off": [("PLACEHOLDER = re.compile(", 'PLACEHOLDER = re.compile(r"(?!x)x") or re.compile(')],
    "code-read": [('        if s.startswith(("```", "~~~")):\n', "        if False:\n")],
    "summary-off": [("        if not SUMMARY_HEAD.search(first[2]):\n", "        if False:\n")],
    "minutes-order": [("        elif disc is not None and disc[0] < dec[0]:\n", "        elif False:\n")],
    "numbering-off": [("        if prev is not None and value != prev + 1:\n", "        if False:\n")],
    "dates-off": [("    if len(found) > 1:\n", "    if False:\n")],
    "vi-number-off": [('    if lang == "vi":\n        for no, line in lines:', "    if False:\n        for no, line in lines:")],
    "ja-mix-off": [("        if len(desu) >= 2 and len(dearu) >= 2:\n", "        if False:\n")],
    "caption-loose": [('[0-9A-Z]+(?:[.:：　]|\\s*$)", re.I)', '[0-9A-Z]+", re.I)')],
    "abbr-off": [("    if unexplained:\n", "    if False:\n")],
    "compare-off": [("        if hit:\n            add(\"CHECK\", \"R10\"", "        if False:\n            add(\"CHECK\", \"R10\"")],
    "table-read": [('        if line.lstrip().startswith("|") or COMPARE.search(line):\n', "        if COMPARE.search(line):\n")],
}


def run_tests(folder):
    proc = subprocess.run([sys.executable, "-I", "-B", TEST], cwd=folder, stdout=subprocess.PIPE,
                          stderr=subprocess.STDOUT, timeout=300)
    text = proc.stdout.decode("utf-8", "replace")
    last = [l for l in text.splitlines() if l.startswith(("OK", "FAILED"))]
    return proc.returncode, (last[-1] if last else "no result line")


def main():
    code, line = run_tests(PLUGIN)
    print("real script: %s" % line)
    ok = code == 0
    for name, edits in MUTANTS.items():
        tmp = tempfile.mkdtemp(prefix="ws-red-report-")
        try:
            copy = os.path.join(tmp, "plugin")
            shutil.copytree(PLUGIN, copy, ignore=shutil.ignore_patterns("__pycache__"))
            path = os.path.join(copy, SCRIPT)
            with open(path, encoding="utf-8") as handle:
                source = handle.read()
            for old, new in edits:
                if old not in source:
                    print("mutant %s: pattern not found, mutant invalid" % name)
                    ok = False
                source = source.replace(old, new)
            with open(path, "w", encoding="utf-8", newline="") as handle:
                handle.write(source)
            code, line = run_tests(copy)
            red = code != 0
            print("mutant %-15s %s  %s" % (name, "RED ok" if red else "NOT CAUGHT", line))
            ok = ok and red
        finally:
            shutil.rmtree(tmp, True)
    print("red proof report_lint: %s" % ("OK" if ok else "FAILED"))
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
