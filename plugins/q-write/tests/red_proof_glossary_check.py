"""Red proof for tests/test_glossary.py: each mutant of skills/glossary/scripts/glossary_check.py must make the tests FAIL.

Run from the plugin folder: python -I -B tests/red_proof_glossary_check.py
Each mutant is a copy of the plugin in a temporary folder with one change in the script:
  columns-off      too few language columns is not reported (G01)
  dup-off          a duplicate key term is not reported (G02)
  synonym-off      synonyms are not reported (G03)
  empty-off        empty cells are not reported (G04)
  nfc-off          text not in NFC is not reported (G05)
  avoid-off        an avoid entry equal to the term is not reported (G06)
  space-off        full-width spaces are not reported (G07)
  apply-off        a missing target term is not reported (rule A01)
  kept-off         a kept term (=) is not checked
  avoid-apply-off  avoided words in the target are not reported (rule A02)
  substring        Latin terms match inside words
  code-read        code is read by apply
  known-off        extract lists terms already in the glossary
Exit code 0 when every mutant fails at least one test and the real script passes them all.
"""
import os
import shutil
import subprocess
import sys
import tempfile

PLUGIN = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SCRIPT = os.path.join("skills", "glossary", "scripts", "glossary_check.py")
TEST = os.path.join("tests", "test_glossary.py")
MUTANTS = {
    'columns-off': [('    if len(langs) < 2:\n', '    if False:\n')],
    'dup-off': [('            if key in seen[lang] and lang == langs[0]:\n', '            if False:\n')],
    'synonym-off': [('            elif key in seen[lang]:\n', '            elif False:\n')],
    'empty-off': [('            if not term:\n                add("CHECK", "G04"', '            if not term:\n                continue\n                add("CHECK", "G04"')],
    'nfc-off': [('            if unicodedata.normalize("NFC", cell) != cell:\n', '            if False:\n')],
    'avoid-off': [('            elif fold(word) == fold(item["terms"].get(lang, "")):\n', '            elif False:\n')],
    'space-off': [('            if value.strip() and (value != value.strip() or "\\u3000" in value):\n', '            if False:\n')],
    'apply-off': [('        if want and contains(source, term) and not contains(target, want):\n', '        if False:\n')],
    'kept-off': [('        want = term if want == "=" else want\n', '')],
    'avoid-apply-off': [('            if lang == dst and contains(target, word):\n', '            if False:\n')],
    'substring': [('    return re.search(r"(?<!\\w)" + re.escape(w) + r"(?!\\w)", t) is not None\n', '    return w in t\n')],
    'code-read': [('        if fence is None:\n            out.append(INLINE.sub', '        if True:\n            out.append(INLINE.sub')],
    'known-off': [('    result = [(n, t) for t, n in counts.items() if n >= minimum and fold(t) not in known]\n', '    result = [(n, t) for t, n in counts.items() if n >= minimum]\n')],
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
        tmp = tempfile.mkdtemp(prefix="ws-red-glossary-")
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
    print("red proof glossary_check: %s" % ("OK" if ok else "FAIL"))
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
