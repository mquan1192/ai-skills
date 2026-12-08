#!/usr/bin/env python3
"""red_proof_trash.py - show that tests/test_trash.py catches real faults in scripts/cardflow/trash.py: each mutant is
a copy of the plugin with one safety check broken; test_trash.py must FAIL on every mutant and PASS on the real file.

Usage: python -I -B tests/red_proof_trash.py
Prints one line per mutant ("mutant <name>: FAILED (<n> test(s)) - caught" is the expected result), one line for the
real plugin, then "red proof trash: OK". Exit code 0 when every mutant was caught and the real plugin passed.
Copies go to a temporary folder that is removed at the end.
"""
import os
import re
import shutil
import subprocess
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
PLUGIN = os.path.dirname(HERE)
TARGET = "scripts/cardflow/trash.py"
TEST_FILE = "test_trash.py"

# name, [(old text, new text), ...] applied to scripts/cardflow/trash.py
MUTANTS = [
    ("outside-root-allowed", [
        ("    if rel is None:\n        raise Refused(\"outside the project root\")\n    return",
         "    if rel is None:\n        rel = os.path.relpath(full, project.base)\n    return")]),
    ("root-itself-allowed", [
        ("    if not parts:\n        raise Refused(\"the project root itself\")\n", "")]),
    ("git-allowed", [
        ("    if any(p.lower() == \".git\" for p in rel.split(\"/\")):\n        return \".git (version control data)\"\n",
         "")]),
    ("trash-folder-allowed", [
        ("    if overlaps(rel, project.trash_rel):\n        return \"the trash folder or a folder that holds it\"\n",
         "")]),
    ("flow-files-unprotected", [("    for entry in project.flow_files:\n", "    for entry in ():\n")]),
    ("protected-paths-ignored", [("    for entry in project.protected:\n", "    for entry in ():\n")]),
    ("protected-holder-allowed", [
        ("    return r == e or r.startswith(e + \"/\") or e.startswith(r + \"/\")",
         "    return r == e or r.startswith(e + \"/\")")]),
    ("follows-links", [
        ("    return stat.S_ISLNK(st.st_mode) or bool(getattr(st, \"st_file_attributes\", 0) & REPARSE_POINT)",
         "    return False"),
        ("    if exists and os.path.normcase(os.path.realpath(full)) != os.path.normcase(full):\n"
         "        raise Refused(\"not the real path of the item (short name or link)\")\n", "")]),
    ("not-all-or-nothing", [
        ("        out(\"Nothing moved: %d of %d path(s) refused.\" % (len(refused), len(args.paths)))\n        return 1\n",
         "        out(\"Nothing moved: %d of %d path(s) refused.\" % (len(refused), len(args.paths)))\n")]),
    ("copy-not-verified", [
        ("            if not same_file(join(src, f), join(dst, f)):", "            if False:")]),
    ("restore-overwrites", [
        ("    if os.path.lexists(dst):\n        raise Refused(\"the original path exists again (no overwrite)\")\n",
         "    if os.path.lexists(dst):\n        os.remove(dst)\n")]),
    ("restore-ignores-keep-window", [("    if age > project.keep_days:\n", "    if False:\n")]),
    ("restore-trusts-log", [
        ("    rel, dst = check_parts(project, orig_parts, must_exist=False)",
         "    rel, dst = \"/\".join(orig_parts), os.path.join(project.base, *orig_parts)")]),
    ("purge-ignores-days", [("        if (now.date() - moved).days <= days:\n", "        if False:\n")]),
    ("purge-dry-run-deletes", [
        ("        if args.dry_run:\n            out(\"Would purge", "        if False:\n            out(\"Would purge")]),
    ("move-never-list-ignored", [("    if check_never:\n", "    if False:\n")]),
    ("scan-never-list-ignored", [
        ("        if never_reason(project, rel):\n            counters[\"never\"] += 1\n            return\n", "")]),
    ("scan-protection-ignored", [
        ("            check_parts(project, rel.split(\"/\"), check_never=False)\n", "            pass\n")]),
    ("scan-follows-links", [
        ("            if is_link(entry.path):          # never followed", "            if False:          # never followed")]),
    # scan --out (inside the project, never over a user file) and never-list entries that are not a path
    ("out-overwrites-user-file", [
        ("    if os.path.lexists(full) and not written_by_scan(full):", "    if False:")]),
    ("out-outside-project", [
        ('        raise Refused("--out must be a file inside the project; give a path such as .workflow/scan.txt")',
         "        return full")]),
    ("out-through-link", [
        ('            raise Refused("--out goes through a link (symlink / junction): %s" % shown(arg))',
         "            pass")]),
    ("never-bad-entry-dropped", [
        ("""self.never.append("/".join(clean_parts(entry, "trash.scan.never entry '%s'" % entry)))""",
         "self.never.append(entry.strip())")]),
]


def run_tests(plugin):
    env = dict(os.environ, FLOW_PLUGIN_ROOT=plugin)
    proc = subprocess.run([sys.executable, "-I", "-B", os.path.join(HERE, TEST_FILE)], capture_output=True, env=env,
                          timeout=900)
    text = proc.stderr.decode("utf-8", "replace")
    m = re.search(r"FAILED \((?:failures=(\d+))?(?:, )?(?:errors=(\d+))?", text)
    broken = (int(m.group(1) or 0) + int(m.group(2) or 0)) if m else 0
    return proc.returncode, broken


def main():
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    tmp = tempfile.mkdtemp(prefix="flowtest-red-trash-")
    ok = True
    try:
        for name, edits in MUTANTS:
            copy = os.path.join(tmp, name)
            shutil.copytree(PLUGIN, copy, ignore=shutil.ignore_patterns("__pycache__", "*.pyc"))
            path = os.path.join(copy, *TARGET.split("/"))
            with open(path, encoding="utf-8") as handle:
                text = handle.read()
            applied = True
            for old, new in edits:
                if text.count(old) != 1:
                    applied = False
                    break
                text = text.replace(old, new)
            if not applied:
                print("mutant %-28s: cannot apply (text not found once in %s)" % (name, TARGET))
                ok = False
                shutil.rmtree(copy, ignore_errors=True)
                continue
            with open(path, "w", encoding="utf-8", newline="\n") as handle:
                handle.write(text)
            code, broken = run_tests(copy)
            if code != 0 and broken > 0:
                print("mutant %-28s: FAILED (%d test(s)) - caught" % (name, broken))
            else:
                print("mutant %-28s: passed - NOT caught" % name)
                ok = False
            shutil.rmtree(copy, ignore_errors=True)
        code, broken = run_tests(PLUGIN)
        print("real plugin %s: %s" % (TEST_FILE, "OK" if code == 0 else "FAILED (%d)" % broken))
        ok = ok and code == 0
    finally:
        shutil.rmtree(tmp, ignore_errors=True)
    print("red proof trash: %s" % ("OK" if ok else "FAILED"))
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
