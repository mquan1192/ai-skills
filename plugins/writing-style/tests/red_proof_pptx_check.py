"""Red proof for tests/test_pptx_check.py: each mutant of scripts/pptx_check.py must make the tests FAIL.

Run from the plugin folder: python -I -B tests/red_proof_pptx_check.py
Each mutant is a copy of the plugin in a temporary folder with one change in the script:
  no-leftover   source-language text left in the translation is no longer reported
  no-notes      notes are not read (a translation without notes, or with source text in them, passes)
  no-font       a Japanese run without an East Asian font passes
  no-numbers    numbers are no longer compared
  leftover-ok   a LEFTOVER finding no longer fails the run (exit code 0)
Exit code 0 when every mutant fails at least one test and the real script passes them all.
"""
import os
import shutil
import subprocess
import sys
import tempfile

PLUGIN = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SCRIPT = os.path.join("skills", "writing-style", "scripts", "pptx_check.py")
MUTANTS = {
    "no-leftover": [("        if args.src != args.to and has_source_script(text, args.src):\n",
                     "        if False:\n")],
    "no-notes": [("                if rtype.endswith(NOTES_TYPE):\n", "                if False:\n")],
    "no-font": [("            if not face:\n", "            if False:\n")],
    "no-numbers": [("            if a != b" + ":\n", "            if False" + ":\n")],
    "leftover-ok": [('    return 1 if errors or (args.strict and checks) else 0\n',
                     '    return 1 if (errors and any(i["code"] != "LEFTOVER" for i in rep.items if i["level"] == "ERROR")) or (args.strict and checks) else 0\n')],
}


def run_tests(folder):
    proc = subprocess.run([sys.executable, "-I", "-B", os.path.join("tests", "test_pptx_check.py")],
                          cwd=folder, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, timeout=300)
    text = proc.stdout.decode("utf-8", "replace")
    last = [l for l in text.splitlines() if l.startswith(("OK", "FAILED"))]
    return proc.returncode, (last[-1] if last else "no result line")


def main():
    code, line = run_tests(PLUGIN)
    print("real script: %s" % line)
    ok = code == 0
    for name, edits in MUTANTS.items():
        tmp = tempfile.mkdtemp(prefix="ws-red-pptx-")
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
    print("red proof pptx_check: %s" % ("OK" if ok else "FAILED"))
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
