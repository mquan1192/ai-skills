"""Red proof for tests/test_present.py: each mutant of skills/present/scripts/storyline_check.py must make the
tests FAIL.

Run from the plugin folder: python -I -B tests/red_proof_storyline_check.py
Each mutant is a copy of the plugin in a temporary folder with one change in the script:
  no-label        topic-label headlines are not reported (S03)
  roles-ignored   Role: does not exempt a label headline
  notes-off       missing speaker notes are not reported (S05)
  notes-check     missing notes are a CHECK instead of a FAIL
  placeholder-off placeholders are not found (S07)
  time-off        notes longer than the slot are not reported (S08)
  ja-words        Japanese headlines are counted in words, not characters
  method-off      method labels on slides are not reported (S09)
  source-off      a number without Source: is not reported (S12)
  compare-off     a change without a comparison point is not reported (S14)
  compare-ignored a comparison word on the line does not clear S14
Exit code 0 when every mutant fails at least one test and the real script passes them all.
"""
import os
import shutil
import subprocess
import sys
import tempfile

PLUGIN = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SCRIPT = os.path.join("skills", "present", "scripts", "storyline_check.py")
TEST = os.path.join("tests", "test_present.py")
MUTANTS = {
    "no-label": [("            if role not in LABEL_OK_ROLES and (key in labels or short):\n",
                  "            if False:\n")],
    "roles-ignored": [('LABEL_OK_ROLES = {"title", "agenda", "divider", "appendix", "qa"}', "LABEL_OK_ROLES = set()")],
    "notes-off": [('        if need_notes and role not in NO_NOTES_ROLES and not s["notes"]:\n', "        if False:\n")],
    "notes-check": [('add("FAIL", "S05"', 'add("CHECK", "S05"')],
    "placeholder-off": [("PLACEHOLDER = re.compile(", 'PLACEHOLDER = re.compile(r"(?!x)x") or re.compile(')],
    "time-off": [("    if minutes and est > minutes:\n", "    if False:\n")],
    "ja-words": [('    if lang == "ja":\n        return len(JA_SKIP', "    if False:\n        return len(JA_SKIP")],
    "method-off": [("            if METHOD_LABEL.match(part) or SCQA_WORD.search(part):\n", "            if False:\n")],
    "source-off": [('        if not s["source"] and any(', "        if False and any(")],
    "compare-off": [("            if hit and not COMPARE.search(part):\n", "            if False:\n")],
    "compare-ignored": [("            if hit and not COMPARE.search(part):\n", "            if hit:\n")],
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
        tmp = tempfile.mkdtemp(prefix="ws-red-story-")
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
    print("red proof storyline_check: %s" % ("OK" if ok else "FAILED"))
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
