"""Red proof for tests/test_fact_check.py: each mutant of scripts/fact_check.py must make the tests FAIL.

Run from the plugin folder: python -I -B tests/red_proof_fact_check.py
Each mutant is a copy of the plugin in a temporary folder with one change in the script:
  no-dates     dates are not read (they fall apart into plain numbers)
  no-locale    Vietnamese separators are read like English ones (1.234,5 is no longer 1234.5)
  no-scale     scale words (triệu, million, 万) are ignored
  added-ok     an ADDED fact no longer fails the run
  small-error  a small number (0-10) is an error instead of a hint
  no-cap       the JSON output is no longer cut at 30,000 characters
  count-detect Vietnamese is detected by a fixed count of marked letters (a short line is taken for English)
  no-summary   mode summary reports a dropped fact as an error
  no-files     file names of a summary are not checked against the source (#9)
  no-quotes    quotes of a summary are not checked against the source (#9)
  claims-off   file / quote findings do not fail the run (#9)
  no-rounding  a rounded or unit-changed number is an error instead of a hint (#9)
Exit code 0 when every mutant fails at least one test and the real script passes them all.
"""
import os
import shutil
import subprocess
import sys
import tempfile

PLUGIN = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SCRIPT = os.path.join("skills", "edit", "scripts", "fact_check.py")
MUTANTS = {
    "no-dates": [("        for rx, kind in DATE_PATTERNS:\n", "        for rx, kind in []:\n")],
    "no-locale": [('    thousands, decimal = (".", ",") if lang == "vi" else (",", ".")\n',
                   '    thousands, decimal = (",", ".")\n')],
    "no-scale": [("            if scale and len(val) == 1:\n", "            if False:\n")],
    "added-ok": [('    errors = sum(1 for i in items if i["level"] == "error")\n',
                  '    errors = sum(1 for i in items if i["level"] == "error" and i["type"] != "added")\n')],
    "small-error": [('            if f["small"]:\n', '            if False:\n')],
    "no-cap": [('        while len(text) > OUTPUT_CAP and report["items"]:\n', '        while False:\n')],
    "count-detect": [("    if vi and vi / letters >= 0.03:\n", "    if vi >= 5:\n")],
    "no-summary": [('            elif label == "missing" and mode == "summary":\n', '            elif False:\n')],
    "no-files": [('        found = [("file", m.group(0)) for m in FILE_RX.finditer(line)]\n', '        found = []\n')],
    "no-quotes": [('        if quotes:\n', '        if False:\n')],
    "claims-off": [('        errors += len(extra)\n', '        errors += 0\n')],
    "no-rounding": [('                near = _near(float(f["keys"][0].split(":", 1)[1]), src_numbers)\n',
                     '                near = None\n')],
}


def run_tests(folder):
    proc = subprocess.run([sys.executable, "-I", "-B", os.path.join("tests", "test_fact_check.py")],
                          cwd=folder, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, timeout=300)
    text = proc.stdout.decode("utf-8", "replace")
    last = [l for l in text.splitlines() if l.startswith(("OK", "FAILED"))]
    return proc.returncode, (last[-1] if last else "no result line")


def main():
    code, line = run_tests(PLUGIN)
    print("real script: %s" % line)
    ok = code == 0
    for name, edits in MUTANTS.items():
        tmp = tempfile.mkdtemp(prefix="ws-red-facts-")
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
            print("mutant %-12s %s  %s" % (name, "RED ok" if red else "NOT CAUGHT", line))
            ok = ok and red
        finally:
            shutil.rmtree(tmp, True)
    print("red proof fact_check: %s" % ("OK" if ok else "FAILED"))
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
