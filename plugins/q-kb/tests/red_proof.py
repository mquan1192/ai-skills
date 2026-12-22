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
    # 4.0.0 R3 (P3-5b): the folder install leaves out its prompt hook when q-core is on
    ("r3-route-with-core", "setup/install.py", "        if not router:", "        if True:", "test_install.py"),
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
    ("team-writes", "hooks/kb_common.py", '    if not is_manager(root):\n        return False',
     '    if False:\n        return False', "test_hooks.py"),
    # 4.0.0: K-1, K-4, K-5, qkb_command (P2-3)
    ("k1-marker-dropped", "setup/install.py", "    if exists:\n        return core.read_bytes(path)",
     "    if False:\n        return core.read_bytes(path)", "test_install.py"),
    ("k4-update-everywhere", "setup/install.py", '            if name == "update" and mode == "team":',
     '            if False:', "test_install.py"),
    ("k5-any-folder", "hooks/kb_common.py", "return folder is None or in_folder(", "return True or in_folder(",
     "test_hooks.py"),
    ("k5-prefix-match", "hooks/kb_common.py", "here.startswith(want.rstrip(os.sep) + os.sep)", "here.startswith(want)",
     "test_hooks.py"),
    ("qkb-cloud-path", "setup/install.py", 'return launcher if plain else "python3"', "return launcher",
     "test_install.py"),
    ("no-dry-run", "setup/install.py", "    if not args.apply:\n        if plan.changes():",
     "    if False:\n        if plan.changes():", "test_install.py"),
    ("request-in-solo", "setup/install.py", 'SKILLS + (("request",) if mode == "team" else ())',
     'SKILLS + ("request",)', "test_install.py"),
    ("no-manifest-check", "setup/install.py", "            bad.append(rel)\n", "            pass\n", "test_install.py"),
    ("version-outside", "hooks/kb_common.py", 'path = inside(root, str(cfg.get("version_file") or "kb/VERSION"))',
     'path = os.path.join(root, str(cfg.get("version_file") or "kb/VERSION"))', "test_hooks.py"),
    ("write-via-link", "hooks/kb_common.py", 'return inside(root, "%s/local/%s" % (STATE_DIR, name))',
     'return os.path.join(root, STATE_DIR, "local", *name.split("/"))', "test_hooks.py"),
    ("run-config-python", "setup/install.py",
     "if existing and existing not in pylauncher.CANDIDATES and not args.python:", "if False:", "test_install.py"),
    ("codemap-reuse-all", "scripts/codemap.py", 'elif old["sha"] != sha:', "elif False:", "test_codemap.py"),
    ("codemap-rewrite", "scripts/codemap.py", "if fh.read() == data:", "if False:", "test_codemap.py"),
    ("codemap-no-escape", "scripts/codemap.py", 's = s.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;")',
     "s = s", "test_codemap.py"),
    ("codemap-stale-used", "scripts/codemap.py", 'if e.get("sha") != f.get("sha"):', "if False:", "test_codemap.py"),
    ("codemap-facts-free", "scripts/codemap.py", "if ident not in have:", "if False:", "test_codemap.py"),
    # engine tests find the engine from their own path, so they run inside the mutant copy
    ("qkb-cap-removed", "engine/scripts/qkb.py", "args.max_chars > MAX_LOOKUP_CHARS", "args.max_chars > 10**9",
     "engine/test_b2_summary.py"),
    ("qkb-next-content", "engine/scripts/qkb.py", 'nxt.append("qkb read " + best)',
     'nxt.append("qkb read " + best + " " + str(results[0].get("heading", "")))', "engine/test_b2_summary.py"),
    ("qkb-changes-new", "engine/scripts/engine.py", 'new = sorted(p for p in st["changed"] if p not in known)',
     'new = sorted(p for p in st["changed"])', "engine/test_b2_summary.py"),
    ("qkb-stale-marker", "engine/scripts/qkb.py", '"⚠ Source is STALE: %d of', '"⚠ Source changed: %d of',
     "engine/test_b2_summary.py"),
    # 3.1.0 items 5-10
    ("qkb-hub-listing", "engine/scripts/reports.py", "        if not listing(src):\n", "        if True:\n", "engine/test_f_hubs.py"),
    ("qkb-orphan-project", "engine/scripts/reports.py", "if src == dst or src not in files or dst not in files:",
     "if src == dst or src not in files or dst not in files or (project and not store.scope.in_project(src, project)):",
     "engine/test_f_hubs.py"),
    ("qkb-doc-drift", "skills/index/references/commands.md", "| `hubs` |", "| `hubz` |", "engine/test_f_commands_doc.py"),
    ("qkb-exit-same", "engine/scripts/core.py", '"NOT_FOUND": 4}', '"NOT_FOUND": 2}', "engine/test_f_exit_codes.py"),
    ("qkb-like-open", "engine/scripts/engine.py", 'like = "%" + re.sub(r"([\\\\%_])", r"\\\\\\1", tail) + "%"',
     'like = "%" + tail + "%"', "engine/test_f_exit_codes.py"),
    ("qkb-gist-history", "engine/scripts/gist.py", "(history if HISTORY.match(part) else normal)", "normal", "engine/test_f_gist.py"),
    ("qkb-gist-prose-lost", "engine/scripts/gist.py", "(?:\\s+(?:on|at|by|", "[^.:：]{0,40}(?:\\s+(?:on|at|by|", "engine/test_f_gist.py"),
    ("qkb-gist-first-history", "engine/scripts/gist.py", "normal or history\n", "normal or history[:1]\n", "engine/test_f_gist.py"),
    ("qkb-gist-ruler-front", "engine/scripts/gist.py", "if raw.strip() == \"---\"), 0)", "if raw.strip() == \"---\"), len(lines))", "engine/test_f_gist.py"),
    ("qkb-gist-stale", "engine/scripts/gist.py", 'if item.get("source_status") != "CURRENT":', "if False:", "engine/test_f_gist.py"),
    ("qkb-score-required", "engine/scripts/semantic.py", 'if set(data) - {"confidence"} != required:',
     'if set(data) != required | {"confidence"}:', "engine/test_f_confidence.py"),
    ("qkb-score-in-payload", "engine/scripts/semantic.py", 'if k != "confidence"}', "}", "engine/test_f_data_kept.py"),
    ("qkb-config-hash", "engine/scripts/engine.py", "if k not in REPORT_ONLY}", "}", "engine/test_f_data_kept.py"),
    ("qkb-migrate-loses", "engine/scripts/migrate.py", "for row in kept[table]:", "for row in kept[table][1:]:",
     "engine/test_f_data_kept.py"),
    ("qkb-verify-one-file", "engine/scripts/kbchecks.py", "        if len(files) > 1:", "        if len(files) > 2:",
     "engine/test_f_verify_warnings.py"),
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


def skip(folder, names, keep_engine_tests=False):
    """Copy filter: no caches; the engine's own tests are copied only for a mutant they must catch."""
    out = [n for n in names if n == "__pycache__" or n.endswith(".pyc")]
    if not keep_engine_tests and os.path.normcase(os.path.abspath(folder)) == os.path.normcase(HERE):
        out.append("engine")
    return out


def skip_engine_kept(folder, names):
    return skip(folder, names, keep_engine_tests=True)


def run_tests(test_file, plugin):
    env = dict(os.environ, KB_PLUGIN_ROOT=plugin)
    # tests/engine/* locate the engine from their own path: run the copy's file; the others use KB_PLUGIN_ROOT
    # (unittest discover puts tests/engine on sys.path for `import support`; -I alone would not)
    if test_file.startswith("engine/"):
        cmd = [sys.executable, "-I", "-B", "-m", "unittest", "discover", "-s", os.path.join(plugin, "tests", "engine"),
               "-p", test_file.split("/", 1)[1]]
    else:
        cmd = [sys.executable, "-I", "-B", os.path.join(HERE, test_file)]
    proc = subprocess.run(cmd, capture_output=True, env=env,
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
            shutil.copytree(PLUGIN, copy, ignore=skip_engine_kept if test_file.startswith("engine/") else skip)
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
