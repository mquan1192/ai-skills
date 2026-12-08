#!/usr/bin/env python3
"""red_proof_maint.py - red proof of the maintenance checks: break each check on purpose in a copy of the repository
and show that its tests then fail; the unbroken copy passes.

Run: python -I -B tools/tests/red_proof_maint.py
Prints one line per mutant ("caught" or "MISSED") and "red proof: OK (n/n caught)" (exit 0) or
"red proof: FAIL" (exit 1). Nothing in the repository is changed: every mutant runs in its own temporary copy.
"""
import os
import shutil
import subprocess
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))
IGNORE = shutil.ignore_patterns("__pycache__", "*.pyc", ".git")

# (name, file, text, replacement, test file)
MUTANTS = [
    ("version-ignores-bundle", "tools/version_check.py", "elif bundle and pj != bundle:", "elif False:",
     "test_maint_checks.py"),
    ("version-allows-entry-version", "tools/version_check.py", 'if isinstance(entry, dict) and "version" in entry:',
     "if False:", "test_maint_checks.py"),
    ("refs-skips-install-folders", "tools/refs_check.py", "for prefix, owner, sources in INSTALLED:",
     "for prefix, owner, sources in ():", "test_maint_checks.py"),
    ("refs-skips-subcommands", "tools/refs_check.py", "if subs is not None and word not in subs:", "if False:",
     "test_maint_checks.py"),
    ("refs-skips-missing-file", "tools/refs_check.py", "            if not os.path.exists(target):\n                rep",
     "            if False:\n                rep", "test_maint_checks.py"),
    ("readme-ignores-count", "tools/readme_check.py", "if n is not None and n >= 2 and n != len(names):", "if False:",
     "test_maint_checks.py"),
    ("readme-never-strict", "tools/readme_check.py", "say = rep.error if strict else rep.warn", "say = rep.warn",
     "test_maint_checks.py"),
    ("readme-ignores-version", "tools/readme_check.py", "if version and m.group(3) != version:", "if False:",
     "test_maint_checks.py"),
    ("tag-ignores-bundle", "tools/tag_check.py", "        if m.group(1) != bundle:", "        if False:",
     "test_maint_checks.py"),
    ("tag-require-off", "tools/tag_check.py", "if not found and require:", "if False:", "test_maint_checks.py"),
    ("check-release-no-flags", "tools/check.py", 'RELEASE_ARGS = {"readme": ["--strict"], "tag": ["--require"]}',
     "RELEASE_ARGS = {}", "test_maint_checks.py"),
    ("sync-only-ignored", "tools/sync_shared.py", '        if only and item["src"] not in only:\n            continue\n'
     "        for plugin", "        for plugin", "test_maint_checks.py"),
    ("doctor-version-not-compared", "shared/aiskills/doctor.py", "elif old < new:", "elif False:",
     "test_doctor_shared.py"),
    ("doctor-stale-copy-missed", "shared/aiskills/doctor.py", "elif sha not in known:", "elif False:",
     "test_doctor_shared.py"),
    ("doctor-missing-files-missed", "shared/aiskills/doctor.py", "if missing:\n", "if False:\n",
     "test_doctor_shared.py"),
    ("doctor-couplings-off", "shared/aiskills/doctor.py", 'if on is True and name in plugins:', "if False:",
     "test_doctor_shared.py"),
    ("package-zip-without-licence", "tools/package.py", 'extra = {"LICENSE": handle.read()}', "extra = None",
     "test_package.py"),
    ("install-all-runs-plugin-only", "tools/portable/install_all.py", 'PLUGIN_ONLY = ("code", "review")',
     "PLUGIN_ONLY = ()", "test_install_all.py"),
]


def copy():
    base = tempfile.mkdtemp(prefix="aiskills-red-")
    dest = os.path.join(base, "repo")
    shutil.copytree(ROOT, dest, ignore=IGNORE)
    return base, dest


def run_test(repo, test_file):
    env = dict(os.environ, PYTHONUTF8="1", PYTHONIOENCODING="utf-8", PYTHONDONTWRITEBYTECODE="1")
    proc = subprocess.run([sys.executable, "-I", "-B", "-m", "unittest", "discover", "-s",
                           os.path.join(repo, "tools", "tests"), "-p", test_file], cwd=repo, env=env,
                          stdout=subprocess.PIPE, stderr=subprocess.STDOUT, timeout=900)
    return proc.returncode


def main():
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    failed = 0
    base, repo = copy()
    try:
        for test_file in sorted(set(m[4] for m in MUTANTS)):
            code = run_test(repo, test_file)
            print("%-30s %s" % ("baseline " + test_file, "green" if code == 0 else "RED (the real code fails)"))
            failed += code != 0
    finally:
        shutil.rmtree(base, True)
    caught = 0
    for name, rel, old, new, test_file in MUTANTS:
        base, repo = copy()
        try:
            path = os.path.join(repo, *rel.split("/"))
            with open(path, encoding="utf-8") as handle:
                text = handle.read()
            if text.count(old) != 1:
                print("%-30s SETUP: text found %d times in %s" % (name, text.count(old), rel))
                failed += 1
                continue
            with open(path, "w", encoding="utf-8", newline="\n") as handle:
                handle.write(text.replace(old, new))
            code = run_test(repo, test_file)
            if code != 0:
                caught += 1
                print("%-30s caught by %s" % (name, test_file))
            else:
                failed += 1
                print("%-30s MISSED (%s still passes)" % (name, test_file))
        finally:
            shutil.rmtree(base, True)
    ok = failed == 0 and caught == len(MUTANTS)
    print("red proof: %s (%d/%d caught)" % ("OK" if ok else "FAIL", caught, len(MUTANTS)))
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
