#!/usr/bin/env python3
"""red_proof.py - show that the tests catch real faults: each mutant is a copy of the plugin with one deliberate
bug; its test file must FAIL on the mutant and PASS on the real plugin.

Usage: python -I -B tests/red_proof.py
Prints one line per mutant ("mutant <name>: FAILED (<n> test(s))" is the expected result), then
"real plugin: OK" and "red proof: OK". Exit code 0 when every mutant failed and the real plugin passed.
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

# name, file, old text, new text, test file that must fail
MUTANTS = [
    ("every-turn", "hooks/kb_common.py", "    if kind in kinds:\n        return False", "    if False:\n        return False",
     "test_hooks.py"),
    ("no-limit", "hooks/kb_common.py", 'return text if len(text) <= limit else text[:limit - 1].rstrip() + "…"',
     "return text", "test_hooks.py"),
    ("substring", "hooks/kb_route.py", 'return re.search(r"(?<![\\w-])" + re.escape(word) + r"(?![\\w-])", text) is not None',
     "return word in text", "test_hooks.py"),
    ("always-print", "hooks/kb_session.py", "    if not items:\n        return None, []", "    if False:\n        return None, []",
     "test_hooks.py"),
    ("fixed-vi", "hooks/kb_common.py", 'language = aconfig.resolve_language((cfg or {}).get("language"), text)',
     'language = "vi"', "test_hooks.py"),
    ("team-writes", "hooks/kb_common.py", 'return (cfg or {}).get("mode") != "team" or is_manager(root)', "return True",
     "test_hooks.py"),
    ("no-dry-run", "setup/install.py", "    if not args.apply:\n        if plan.changes():",
     "    if False:\n        if plan.changes():", "test_install.py"),
    ("request-in-solo", "setup/install.py", 'SKILLS + (("kb-request",) if mode == "team" else ())',
     'SKILLS + ("kb-request",)', "test_install.py"),
    ("no-manifest-check", "setup/install.py", "            bad.append(rel)\n", "            pass\n", "test_install.py"),
    ("version-outside", "hooks/kb_common.py", 'path = inside(root, str(cfg.get("version_file") or "kb/VERSION"))',
     'path = os.path.join(root, str(cfg.get("version_file") or "kb/VERSION"))', "test_hooks.py"),
    ("write-via-link", "hooks/kb_common.py", 'return inside(root, "%s/local/%s" % (STATE_DIR, name))',
     'return os.path.join(root, STATE_DIR, "local", *name.split("/"))', "test_hooks.py"),
    ("run-config-python", "setup/install.py",
     "if existing and existing not in pylauncher.CANDIDATES and not args.python:", "if False:", "test_install.py"),
]


def rehash(folder):
    """Write MANIFEST.json of a mutant copy again, so the installer's own file check passes and the test that
    fails is the one aimed at the mutant."""
    import hashlib
    import json
    path = os.path.join(folder, "MANIFEST.json")
    if not os.path.isfile(path):
        return
    with open(path, encoding="utf-8") as handle:
        data = json.load(handle)
    files = {}
    for base, dirs, names in os.walk(folder):
        dirs[:] = sorted(d for d in dirs if d != "__pycache__")
        for name in sorted(names):
            full = os.path.join(base, name)
            rel = os.path.relpath(full, folder).replace(os.sep, "/")
            if rel == "MANIFEST.json":
                continue
            with open(full, "rb") as handle:
                raw = handle.read()
            files[rel] = {"sha256": hashlib.sha256(raw).hexdigest(), "bytes": len(raw)}
    data["files"] = files
    with open(path, "w", encoding="utf-8", newline="\n") as handle:
        json.dump(data, handle, indent=2)


def skip(folder, names):
    """Copy filter: no caches; the engine's own tests are not needed by the mutants."""
    out = [n for n in names if n == "__pycache__" or n.endswith(".pyc")]
    if os.path.normcase(os.path.abspath(folder)) == os.path.normcase(HERE):
        out.append("engine")
    return out


def run_tests(test_file, plugin):
    env = dict(os.environ, KB_PLUGIN_ROOT=plugin)
    proc = subprocess.run([sys.executable, "-I", "-B", os.path.join(HERE, test_file)], capture_output=True, env=env,
                          timeout=900)
    text = proc.stderr.decode("utf-8", "replace")
    m = re.search(r"FAILED \((?:failures=(\d+))?(?:, )?(?:errors=(\d+))?", text)
    broken = (int(m.group(1) or 0) + int(m.group(2) or 0)) if m else 0
    return proc.returncode, broken


def main():
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    tmp = tempfile.mkdtemp(prefix="kbtest-red-")
    ok = True
    try:
        for name, rel, old, new, test_file in MUTANTS:
            copy = os.path.join(tmp, name)
            shutil.copytree(PLUGIN, copy, ignore=skip)
            path = os.path.join(copy, *rel.split("/"))
            with open(path, encoding="utf-8") as handle:
                text = handle.read()
            if text.count(old) != 1:
                print("mutant %-16s: cannot apply (text not found once in %s)" % (name, rel))
                ok = False
                continue
            with open(path, "w", encoding="utf-8", newline="\n") as handle:
                handle.write(text.replace(old, new))
            rehash(copy)
            code, broken = run_tests(test_file, copy)
            if code != 0 and broken > 0:
                print("mutant %-16s: FAILED (%d test(s)) - caught" % (name, broken))
            else:
                print("mutant %-16s: passed - NOT caught" % name)
                ok = False
        for test_file in sorted(set(m[4] for m in MUTANTS)):
            code, broken = run_tests(test_file, PLUGIN)
            print("real plugin %s: %s" % (test_file, "OK" if code == 0 else "FAILED (%d)" % broken))
            ok = ok and code == 0
    finally:
        shutil.rmtree(tmp, ignore_errors=True)
    print("red proof: %s" % ("OK" if ok else "FAILED"))
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
