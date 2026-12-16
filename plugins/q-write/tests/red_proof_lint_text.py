"""Red proof for the --steps rules of tests/test_lint_text.py: each mutant of skills/edit/scripts/lint_text.py must make
the tests FAIL.

Run from the plugin folder: python -I -B tests/red_proof_lint_text.py
Each mutant is a copy of the plugin in a temporary folder with one change in the script:
  steps-always    the STEP rules run without --steps (old documents would get new warnings)
  two-actions-off a numbered step with two actions is not reported (STEP001)
  cond-off        a condition after the action is not reported (STEP002)
  order-as-cond   "trước khi" / "sau khi" is reported as a condition (STEP002)
  link-off        vague link text is not reported (STEP003)
  screen-off      a direction that only works on screen is not reported (STEP004)
  steps-error     the STEP rules are errors instead of warnings (exit code 1 without --strict)
Exit code 0 when every mutant fails at least one test and the real script passes them all.
"""
import os
import shutil
import subprocess
import sys
import tempfile

PLUGIN = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SCRIPT = os.path.join("skills", "edit", "scripts", "lint_text.py")
TEST = os.path.join("tests", "test_lint_text.py")
MUTANTS = {
    "steps-always": [("    if steps:\n        check_steps(prose, lang, add)", "    if True:\n        check_steps(prose, lang, add)")],
    "two-actions-off": [("            m = two.search(body)\n", "            m = None\n")],
    "cond-off": [("            if first and late and not first.match(body) and late.search(body):", "            if False:")],
    "order-as-cond": [("(?<!\\btrước)(?<!\\bsau)", "")],
    "link-off": [('            if m.group(1).strip().lower().rstrip(".") in VAGUE_LINK:', "            if False:")],
    "screen-off": [("        m = screen.search(line)\n", "        m = None\n")],
    "steps-error": [('add(i, "STEP001", "warn"', 'add(i, "STEP001", "error"')],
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
        tmp = tempfile.mkdtemp(prefix="ws-red-lint-")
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
    print("red proof lint_text: %s" % ("OK" if ok else "FAILED"))
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
