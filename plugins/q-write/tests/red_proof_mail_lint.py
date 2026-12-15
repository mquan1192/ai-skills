"""Red proof for tests/test_mail.py: each mutant of skills/mail/scripts/mail_lint.py must make the tests FAIL.

Run from the plugin folder: python -I -B tests/red_proof_mail_lint.py
Each mutant is a copy of the plugin in a temporary folder with one change in the script:
  subject-off      a missing subject is not reported (M01)
  subject-len-off  a long subject is not reported (M02)
  placeholder-off  placeholders are not found (M03)
  greeting-off     a missing greeting is not reported (M04)
  closing-off      a missing closing is not reported (M05)
  attach-off       attachments are not reported (M06)
  exclaim-off      exclamation marks are not reported (M07)
  compare-off      a change with a comparison is still reported (M08)
  register-off     mixed です・ます / である is not reported (M09)
  ceremony-off     ceremonial chat is not reported (M10)
  long-chat-off    a long chat is not reported (M11)
  date-loose       every d/m date is reported, also 25/12 (M12)
  code-read        fenced code blocks are read
Exit code 0 when every mutant fails at least one test and the real script passes them all.
"""
import os
import shutil
import subprocess
import sys
import tempfile

PLUGIN = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SCRIPT = os.path.join("skills", "mail", "scripts", "mail_lint.py")
TEST = os.path.join("tests", "test_mail.py")
MUTANTS = {
    'subject-off': [('        if subject is None:\n', '        if False:\n')],
    'subject-len-off': [('        elif len(subject[1].strip()) > SUBJECT_MAX[lang]:\n', '        elif False:\n')],
    'placeholder-off': [('        for m in PLACEHOLDER.finditer(line):\n', '        for m in []:\n')],
    'greeting-off': [('        if not any(GREETING[lang].search(l.strip()) for _, l in body[:3]):\n', '        if False:\n')],
    'closing-off': [('        if not any(CLOSING[lang].search(l.strip()) for _, l in body[-4:]):\n', '        if False:\n')],
    'attach-off': [('        if ATTACH.search(line):\n', '        if False:\n')],
    'exclaim-off': [('        if EXCLAIM.search(line):\n', '        if False:\n')],
    'compare-off': [('            if not COMPARE.search(line):\n', '            if True:\n')],
    'register-off': [('    if lang == "ja" and desu >= 2 and dearu >= 2:\n', '    if False:\n')],
    'ceremony-off': [('    if lang == "ja" and kind == "chat" and ceremony >= 2:\n', '    if False:\n')],
    'long-chat-off': [('        if len(filled) > 15 or size > 600:\n', '        if False:\n')],
    'date-loose': [('            if 1 <= a <= 12 and 1 <= b <= 12 and a != b:' '\n', '            if True:\n')],
    'code-read': [('        if fence is None:\n            out.append((no, line))', '        if True:\n            out.append((no, line))')],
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
        tmp = tempfile.mkdtemp(prefix="ws-red-mail-")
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
    print("red proof mail_lint: %s" % ("OK" if ok else "FAIL"))
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
