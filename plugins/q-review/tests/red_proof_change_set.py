"""Red proof for tests/test_code.py: each mutant of skills/code/scripts/change_set.py must make the tests FAIL.

Run from the repository root: python -I -B plugins/q-review/tests/red_proof_change_set.py
Each mutant is a copy of the plugin in a temporary folder with one change in the script (REVIEW_PLUGIN_DIR points to it):
  no-removed    removed files are not reported
  empty-ok      an empty change set exits 0 instead of 1
  no-json-cap   the JSON output is no longer cut at 30,000 characters
  full-overwrite --full / --patch / --write overwrite an existing file
  swap-counts   added and removed line counts are swapped
  skip-ignored  the skip list is ignored (.git, node_modules ... are scanned)
  no-exclude    --exclude GLOB is ignored
  dash-hash     manifest hash "-" (removed) is not understood
  no-line-cap   the default output is no longer cut at 40 lines
  key-parity    one Vietnamese message key is renamed (en and vi differ)
Exit code 0 when every mutant fails at least one test and the real script passes them all.
"""
import os
import shutil
import subprocess
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
PLUGIN = os.path.dirname(HERE)
SCRIPT = os.path.join("skills", "code", "scripts", "change_set.py")
TESTS = os.path.join("tests", "test_code.py")
MUTANTS = {
    "no-removed": [('            items.append(make_item("D", p, binary=True) if la is None else make_item("D", p, None, len(la)))\n',
                    "            pass\n")],
    "empty-ok": [("EXIT_EMPTY = 1\n", "EXIT_EMPTY = 0\n")],
    "no-json-cap": [("    while len(text) > limit and files:\n", "    while False:\n")],
    "full-overwrite": [("    if os.path.exists(path):\n", "    if False:\n"),
                       ('open(path, "x", encoding="utf-8", newline="\\n")', 'open(path, "w", encoding="utf-8", newline="\\n")')],
    "swap-counts": [("    return added, removed\n", "    return removed, added\n")],
    "skip-ignored": [("dirs[:] = sorted(d for d in dirs if d not in SKIP_DIRS)", "dirs[:] = sorted(d for d in dirs if True)")],
    "no-exclude": [("            if any(fnmatch.fnmatch(rel, g) for g in excludes):\n", "            if False:\n")],
    "dash-hash": [('        if h == "-":\n            continue\n', '        if False:\n            continue\n')],
    "no-line-cap": [("LINE_CAP = 40        #", "LINE_CAP = 4000      #")],
    "ext-diff-runs": [('"--no-ext-diff", "--no-textconv", "-M", "--no-color"', '"-M", "--no-color"')],
    "key-parity": [('        "rest": "... còn', '        "rest_x": "... còn')],
}


def run_tests(plugin):
    env = dict(os.environ, REVIEW_PLUGIN_DIR=plugin, PYTHONIOENCODING="utf-8", PYTHONUTF8="1")
    proc = subprocess.run([sys.executable, "-I", "-B", os.path.join(PLUGIN, TESTS)], env=env,
                          stdout=subprocess.PIPE, stderr=subprocess.STDOUT, timeout=900)
    text = proc.stdout.decode("utf-8", "replace")
    last = [l for l in text.splitlines() if l.startswith(("OK", "FAILED"))]
    return proc.returncode, (last[-1] if last else "no result line")


def main():
    code, line = run_tests(PLUGIN)
    print("real script: %s" % line)
    ok = code == 0
    for name, edits in MUTANTS.items():
        tmp = tempfile.mkdtemp(prefix="cs-red-")
        try:
            copy = os.path.join(tmp, "review")
            shutil.copytree(PLUGIN, copy, ignore=shutil.ignore_patterns("__pycache__"))
            path = os.path.join(copy, SCRIPT)
            with open(path, encoding="utf-8", newline="") as handle:
                source = handle.read()
            before = source
            for old, new in edits:
                if old not in source:
                    print("mutant %s: pattern not found, mutant invalid" % name)
                    ok = False
                source = source.replace(old, new)
            if source == before:
                print("mutant %s: the file did not change, mutant invalid" % name)
                ok = False
            with open(path, "w", encoding="utf-8", newline="") as handle:
                handle.write(source)
            code, line = run_tests(copy)
            red = code != 0
            print("mutant %-14s %s  %s" % (name, "RED ok" if red else "NOT CAUGHT", line))
            ok = ok and red
        finally:
            shutil.rmtree(tmp, True)
    print("red proof change_set: %s" % ("OK" if ok else "FAILED"))
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
