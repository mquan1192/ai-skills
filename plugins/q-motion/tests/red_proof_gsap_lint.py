"""Red proof for tests/test_gsap.py: each mutant of skills/gsap/scripts/gsap_lint.py must make the tests FAIL.

Run from the plugin folder: python -I -B tests/red_proof_gsap_lint.py
Each mutant is a copy of the plugin in a temporary folder with one change in the script:
  layout-off      layout properties are not reported (G01)
  reduced-off     missing reduced-motion handling is not reported (G02)
  register-off    ScrollTrigger without registerPlugin is not reported (G03)
  react-off       a React effect without cleanup is not reported (G04)
  cdn-off         a CDN URL is not reported (G05)
  repeat-off      an endless repeat is not reported (G06)
  duration-off    a long duration is not reported (G07)
  markers-off     leftover markers are not reported (G08)
  comment-read    comments are read as code
  ignore-off      the ignore comment is not honoured
Exit code 0 when every mutant fails at least one test and the real script passes them all.
"""
import os
import shutil
import subprocess
import sys
import tempfile

PLUGIN = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SCRIPT = os.path.join("skills", "gsap", "scripts", "gsap_lint.py")
TEST = os.path.join("tests", "test_gsap.py")
MUTANTS = {
    "layout-off": [("        for lm in LAYOUT.finditer(block):\n", "        for lm in []:\n")],
    "reduced-off": [("    if first and not REDUCED.search(text):\n", "    if False:\n")],
    "register-off": [("    if use and not REGISTER.search(text):\n", "    if False:\n")],
    "react-off": [("and not CLEANUP.search(block):\n", "and False:\n")],
    "cdn-off": [("    for m in CDN.finditer(text):\n", "    for m in []:\n")],
    "repeat-off": [("        for m in REPEAT_INF.finditer(text):\n", "        for m in []:\n")],
    "duration-off": [("        if float(m.group(1)) > 2:\n", "        if False:\n")],
    "markers-off": [("    for m in MARKERS.finditer(text):\n", "    for m in []:\n")],
    "comment-read": [("    text = blank_comments(raw)\n", "    text = raw\n")],
    "ignore-off": [("        if rule not in ignored:\n", "        if True:\n")],
}


def run_tests(folder):
    env = {k: v for k, v in os.environ.items() if not k.startswith("GSAP_NODE")}
    proc = subprocess.run([sys.executable, "-I", "-B", TEST], cwd=folder, stdout=subprocess.PIPE,
                          stderr=subprocess.STDOUT, timeout=300, env=env)
    text = proc.stdout.decode("utf-8", "replace")
    last = [l for l in text.splitlines() if l.startswith(("OK", "FAILED"))]
    return proc.returncode, (last[-1] if last else "no result line")


def main():
    code, line = run_tests(PLUGIN)
    print("real script: %s" % line)
    ok = code == 0
    for name, edits in MUTANTS.items():
        tmp = tempfile.mkdtemp(prefix="q-motion-red-")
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
            print("mutant %-13s %s  %s" % (name, "RED ok" if red else "NOT CAUGHT", line))
            ok = ok and red
        finally:
            shutil.rmtree(tmp, True)
    print("red proof gsap_lint: %s" % ("OK" if ok else "FAILED"))
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
