"""Red proof for tests/test_code_scripts.py: each mutant of a script must make the tests FAIL.

Run from the repository root: python -I -B plugins/q-code/tests/red_proof_code_scripts.py
Each mutant is a copy of the plugin in a temporary folder with one change in one script; the tests
run on the copy through the environment variable CODE_PLUGIN_DIR (stop at the first failure, several
mutants in parallel). The unmutated copy must pass first.

log_tags.py
  found-exit-0      exit code 0 although tagged lines were found
  label-ignored     --label no longer filters
  json-no-cap       the JSON output is no longer cut at 30,000 characters
  full-overwrites   --full may overwrite an existing file
  skip-dirs-off     the skipped folders (.git, node_modules, ...) are scanned
  no-line-cap       the default output is no longer cut at 40 lines / 4 KB
shortcuts.py
  empty-reason-ok   a shortcut without a reason is accepted
  string-counted    a string with no comment starter before "shortcut:" is counted
  bad-exit-0        exit code 0 although a shortcut has no reason
  closers-kept      trailing */ and --> are not stripped from the reason
  exclude-ignored   --exclude no longer skips files
  json-no-cap       the JSON output is no longer cut at 30,000 characters
script_skeleton.py
  new-overwrites    new --apply overwrites an existing file
  dry-run-writes    new writes the file without --apply
  name-unchecked    NAME is not validated
  c5-never-fails    check never fails rule C5 (writes without --apply / --dry-run)
  c3-never-fails    check never fails rule C3 (no non-zero exit path)
  docstring-counts  check counts a docstring as a message (C4 "Fix:")
  vi-key-missing    one Vietnamese message key is missing
  skeleton-no-cap   the generated skeleton no longer cuts its JSON output
Exit code 0 when every mutant fails at least one test and the real plugin passes them all.
"""
import os
import shutil
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor

PLUGIN = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
LOG = os.path.join("skills", "debug", "scripts", "log_tags.py")
SHORT = os.path.join("skills", "change", "scripts", "shortcuts.py")
SKEL = os.path.join("skills", "script", "scripts", "script_skeleton.py")
JSON_CAP = ("    if len(text) <= OUTPUT_CAP:\n        return text\n", "    if True:\n        return text\n")
OPEN_X = ('with open(path, "x", encoding="utf-8", newline="\\n") as handle:',
          'with open(path, "w", encoding="utf-8", newline="\\n") as handle:')

MUTANTS = {
    "found-exit-0": (LOG, [("    return 1 if found else 0\n", "    return 0\n")]),
    "label-ignored": (LOG, [("            if args.label is not None:\n                labels =",
                             "            if False:\n                labels =")]),
    "json-no-cap": (LOG, [JSON_CAP]),
    "full-overwrites": (LOG, [OPEN_X]),
    "skip-dirs-off": (LOG, [("dirs[:] = sorted(d for d in dirs if d not in SKIP_DIRS)", "dirs[:] = sorted(dirs)")]),
    "no-line-cap": (LOG, [("        if len(lines) >= MAX_LINES - reserve or size + need > MAX_BYTES - 400:\n",
                           "        if False:\n")]),
    "empty-reason-ok": (SHORT, [('"has_reason": len(reason) >= MIN_REASON}', '"has_reason": True}')]),
    "string-counted": (SHORT, [("    if not m or not has_starter(line[:m.start()]):\n", "    if not m:" "\n")]),
    "bad-exit-0": (SHORT, [("    return 1 if bad else 0\n", "    return 0\n")]),
    "closers-kept": (SHORT, [('        if reason.endswith("*/"):\n', "        if False:\n")]),
    "exclude-ignored": (SHORT, [("        if rel in seen or any(fnmatch.fnmatch(rel, g) for g in globs):\n",
                                 "        if rel in seen:\n")]),
    "json-no-cap-sc": (SHORT, [JSON_CAP]),
    "new-overwrites": (SKEL, [('    if os.path.exists(target):\n        return fail(t, "err_exists", path=target)\n',
                               "    if False:\n        return fail(t, \"err_exists\", path=target)\n"), OPEN_X]),
    "dry-run-writes": (SKEL, [("    if args.apply:\n        try:\n            if out and", "    if True:\n        try:\n            if out and")]),
    "name-unchecked": (SKEL, [("    if not NAME_RX.match(name):\n", "    if False:\n")]),
    "c5-never-fails": (SKEL, [('    ok5 = (not writes) or only_report or has("--dry-run") or has("--apply")\n',
                               "    ok5 = True\n")]),
    "c3-never-fails": (SKEL, [('rules.append(("C3", "PASS" if facts["nonzero_exit"] else "FAIL", "c3"))',
                               'rules.append(("C3", "PASS", "c3"))')]),
    "docstring-counts": (SKEL, [("    skip = _docstring_ids(tree)\n", "    skip = set()\n")]),
    "vi-key-missing": (SKEL, [('        "warn_one": "1 cảnh báo",\n', "")]),
    "skeleton-no-cap": (SKEL, [JSON_CAP]),
}


def run_tests(folder):
    env = dict(os.environ, CODE_PLUGIN_DIR=folder)
    proc = subprocess.run([sys.executable, "-I", "-B", os.path.join(folder, "tests", "test_code_scripts.py"), "-f"],
                          cwd=folder, env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, timeout=900)
    text = proc.stdout.decode("utf-8", "replace")
    last = [l for l in text.splitlines() if l.startswith(("OK", "FAILED"))]
    ran = [l for l in text.splitlines() if l.startswith("Ran ")]
    return proc.returncode, "%s %s" % ((ran[-1] if ran else "").strip(), (last[-1] if last else "no result line"))


def one_mutant(item):
    name, (rel, edits) = item
    tmp = tempfile.mkdtemp(prefix="code-red-")
    try:
        copy = os.path.join(tmp, "plugin")
        shutil.copytree(PLUGIN, copy, ignore=shutil.ignore_patterns("__pycache__"))
        path = os.path.join(copy, rel)
        with open(path, encoding="utf-8", newline="") as handle:
            source = handle.read()
        original = source
        for old, new in edits:
            if old not in source:
                return name, False, "pattern not found, mutant invalid"
            source = source.replace(old, new, 1)
        if source == original:
            return name, False, "mutant did not change the file"
        with open(path, "w", encoding="utf-8", newline="") as handle:
            handle.write(source)
        code, line = run_tests(copy)
        return name, code != 0, line
    finally:
        shutil.rmtree(tmp, True)


def main():
    tmp = tempfile.mkdtemp(prefix="code-red-real-")
    try:
        copy = os.path.join(tmp, "plugin")
        shutil.copytree(PLUGIN, copy, ignore=shutil.ignore_patterns("__pycache__"))
        code, line = run_tests(copy)
    finally:
        shutil.rmtree(tmp, True)
    print("real scripts: %s" % line)
    ok = code == 0
    with ThreadPoolExecutor(max_workers=6) as pool:
        results = list(pool.map(one_mutant, MUTANTS.items()))
    for name, red, line in results:
        print("mutant %-16s %s  %s" % (name, "RED ok" if red else "NOT CAUGHT", line))
        ok = ok and red
    print("red proof code scripts: %s (%d mutants)" % ("OK" if ok else "FAILED", len(results)))
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
