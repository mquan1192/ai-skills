"""Red proof for tests/test_translate.py: each mutant of skills/translate/scripts/translate_check.py must make the tests FAIL.

Run from the plugin folder: python -I -B tests/red_proof_translate_check.py
Each mutant is a copy of the plugin in a temporary folder with one change in the script:
  headings-off     heading levels are not compared (T01)
  code-off         changed code blocks are not reported (T02)
  table-off        table shape is not compared (T03)
  links-off        link targets are not compared (T04)
  inline-off       inline code is not compared (T05)
  items-off        list items are not counted (T06)
  leftover-off     source text left is not reported (T07)
  code-as-prose    text in fenced code is read as prose (T07 on code)
  open-term-off    open-term markers are not reported (T08)
  ja-punct-off     half-width punctuation in Japanese is not reported (T09)
  short-off        a short target is not reported (T10)
  fail-exit-0      FAIL findings exit 0
Exit code 0 when every mutant fails at least one test and the real script passes them all.
"""
import os
import shutil
import subprocess
import sys
import tempfile

PLUGIN = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SCRIPT = os.path.join("skills", "translate", "scripts", "translate_check.py")
TEST = os.path.join("tests", "test_translate.py")
MUTANTS = {
    'headings-off': [('    if sl != tl:\n', '    if False:\n')],
    'code-off': [('            if a != b:' '\n', '            if False:\n')],
    'table-off': [('            if (a["rows"], a["cols"]) != (b["rows"], b["cols"]):\n', '            if False:\n')],
    'links-off': [('    if counted(s["links"]) != counted(t["links"]):\n', '    if False:\n')],
    'inline-off': [('    if counted(s["inline"]) != counted(t["inline"]):\n', '    if False:\n')],
    'items-off': [('    if s["items"] != t["items"]:\n', '    if False:\n')],
    'leftover-off': [('        if leftover and leftover[0].search(prose):\n', '        if False:\n')],
    'code-as-prose': [('        if fence is not None:\n            if m and m.group(1)[0] == fence:', '        if False:\n            if m and m.group(1)[0] == fence:')],
    'open-term-off': [('        if OPEN_TERM in prose:\n', '        if False:\n')],
    'ja-punct-off': [('        if to == "ja" and JA_HALF_PUNCT.search(prose):\n', '        if False:\n')],
    'short-off': [('    if a and b * 3 < a:' '\n', '    if False:\n')],
    'fail-exit-0': [('    return 1 if fails else 0\n', '    return 0\n')],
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
        tmp = tempfile.mkdtemp(prefix="ws-red-translate-")
        try:
            copy = os.path.join(tmp, "plugin")
            shutil.copytree(PLUGIN, copy, ignore=shutil.ignore_patterns("__pycache__"))
            path = os.path.join(copy, SCRIPT)
            with open(path, encoding="utf-8") as handle:
                source = handle.read()
            for old, new in edits:
                if source.count(old) != 1:
                    print("mutant %s: text to change not found once" % name)
                    ok = False
                    break
                source = source.replace(old, new)
            with open(path, "w", encoding="utf-8", newline="\n") as handle:
                handle.write(source)
            mcode, mline = run_tests(copy)
            red = mcode != 0
            print("mutant %-16s %s  (%s)" % (name, "RED ok" if red else "GREEN (not caught!)", mline))
            ok = ok and red
        finally:
            shutil.rmtree(tmp, ignore_errors=True)
    print("red proof translate_check: %s" % ("OK" if ok else "FAIL"))
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
