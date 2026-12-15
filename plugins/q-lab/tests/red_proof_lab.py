"""Red proof for tests/test_lab.py: each mutant of a q-lab script must make the tests FAIL.

Run from the plugin folder: python -I -B tests/red_proof_lab.py [--jobs 4] [--only NAME ...]
Each mutant is a copy of the plugin in a temporary folder with one check switched off or weakened in one script;
only the test classes of that script run (the real scripts first run the whole suite and must pass it).
Exit code 0 when every mutant fails at least one test and the real scripts pass them all.
"""
import argparse
import concurrent.futures
import os
import shutil
import subprocess
import sys
import tempfile

PLUGIN = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
LINT = os.path.join("skills", "lint", "scripts", "skill_lint.py")
NEW = os.path.join("skills", "new", "scripts", "new_skill.py")
EVAL = os.path.join("skills", "eval", "scripts", "trigger_eval.py")
IMPORT = os.path.join("skills", "import", "scripts", "import_source.py")
PACK = os.path.join("skills", "pack", "scripts", "pack_plugin.py")
CLASSES = {LINT: ["LintTests"], NEW: ["NewTests"], EVAL: ["EvalValidateTests", "EvalRunTests"],
           IMPORT: ["ImportScanTests", "ImportCopyTests"], PACK: ["PackTests"]}


def off(line):
    """Mutant that switches off the condition on this line (the body never runs).

    The condition is wrapped in parentheses so that `a or b` cannot slip past the `False and` (precedence).
    A line that does not end with a colon (a condition continued on the next line) keeps the plain form.
    """
    keyword = "if " if line.lstrip().startswith("if ") else "elif "
    head, _sep, tail = line.partition(keyword)
    if line.rstrip().endswith(":"):
        cond = tail.rstrip()[:-1]
        return (line, "%s%sFalse and (%s):" % (head, keyword, cond))
    return (line, line.replace(keyword, keyword + "False and ", 1))


M = {}


def add(name, script, *edits):
    M[name] = (script, list(edits))


# ---- lint
for name, line in (
        ("no-frontmatter-error", '        f.add("QL01", "ERROR", where, error, "start the file with a frontmatter block: ---, name, description, ---")'),):
    add(name, LINT, (line, "        pass"))
for name, line in (
        ("lint-no-name-equals-folder", "        if name != folder:"),
        ("lint-no-name-charset", "        if not NAME_RX.match(name) or len(name) > 64:"),
        ("lint-no-reserved-word", "            if word.lower() in name.lower():"),
        ("lint-no-description-cap", "        if n > opts.max_desc:"),
        ("lint-no-angle-brackets", '        if "<" in desc or ">" in desc:'),
        ("lint-no-when-cue", '        if not CUE_RX.search(desc + " " + str(data.get("when_to_use", ""))):'),
        ("lint-no-boolean-check", "        if key in data and not isinstance(data[key], bool):"),
        ("lint-no-side-effect", '    if not manual and SIDE_RX.search((name or "") + " " + desc):'),
        ("lint-no-bash-check", "    if isinstance(tools, str) and re.search("),
        ("lint-no-body-error", "    if lines > 500 or size > 20000:"),
        ("lint-no-missing-file", '            if not os.path.exists(os.path.join(skill, *target.split("/"))):'),
        ("lint-no-orphan-file", "            if os.path.basename(path) not in joined and part not in joined:"),
        ("lint-no-nested-reference", '            if "/" in part[len("references/"):]:'),
        ("lint-no-placeholder", '        if name.endswith(".md") and PLACEHOLDER_RX.search(shown):'),
        ("lint-no-crlf", '        if b"\\r\\n" in raw:'),
        ("lint-no-forbidden-file", "        if any(fnmatch.fnmatch(name.lower(), pat) for pat in FORBIDDEN):"),
        ("lint-no-symlink", "        if os.path.islink(path):"),
        ("lint-no-secret", "            if rx.search(text):"),
        ("lint-no-machine-path", "        if PATH_RX.search(text):"),
        ("lint-no-network", '            if NET_RX.search(text) and "QL24" not in skip:'),
        ("lint-no-plugin-name", '    if data.get("name") and not NAME_RX.match(str(data["name"])):'),
        ("lint-no-component-folder", '        if os.path.isdir(os.path.join(path, ".claude-plugin", folder)):'),
        ("lint-no-duplicate-name", "        if key in names:"),
        ("lint-no-budget", "    if opts.budget and always > opts.budget:"),
        ("lint-no-json-cap", "            if len(text) <= MAX_CHARS or not shown:")):
    add(name, LINT, off(line))
add("lint-no-syntax-check", LINT, ("                ast.parse(text)", "                pass"))
add("lint-manual-counts-in-budget", LINT, (
    '    always = sum(len(d) for _w, _n, d, manual in ctx["descriptions"] if not manual)',
    '    always = sum(len(d) for _w, _n, d, manual in ctx["descriptions"])'))
add("lint-ignore-marker-ignored", LINT, ('and "QL24" not in skip:', "and True:"))
add("lint-strict-ignored", LINT, (
    '    bad = [i for i in items if i["level"] == "ERROR" or (opts.strict and i["level"] == "WARN")]',
    '    bad = [i for i in items if i["level"] == "ERROR"]'))
add("lint-no-screen-cap", LINT, ("    room = max(0, min(opts.limit, SUMMARY_LINES - 2 - len(tail)))", "    room = 10 ** 6"))
add("lint-prints-secret-value", LINT, (
    '"looks like a secret (%s); the value is not shown" % label,', '"looks like a secret (%s)" % rx.search(text).group(0),'))
# ---- new
for name, line in (
        ("new-no-name-check", "    if not NAME_RX.match(args.name) or len(args.name) > 64:"),
        ("new-no-reserved-word", '    if "claude" in args.name or "anthropic" in args.name:'),
        ("new-no-exactly-one-target", "    if bool(args.plugin) == bool(args.dest):"),
        ("new-no-angle-check", '    if "<" in description or ">" in description:')):
    add(name, NEW, off(line))
add("new-overwrites-files", NEW, ("    refused = [p for p in files if os.path.exists(p)]", "    refused = []"))
add("new-ignores-dry-run", NEW, ("    if args.apply:\n        for path in paths:", "    if True:\n        for path in paths:"))
add("new-skeleton-without-placeholder", NEW, ('"query": "TODO write a realistic %s request" % lang}',
                                              '"query": "write a realistic %s request" % lang}'))
add("new-drops-manual-flag", NEW, ('manual="disable-model-invocation: true\\n" if args.manual else "",', 'manual="",'))
# ---- eval
for name, line in (
        ("eval-no-placeholder-check", "            if PLACEHOLDER.search(query):"),
        ("eval-no-called-by-name", '            if query.lstrip().startswith("/") or ("%s:%s" % (pname, skill)) in query.lower():'),
        ("eval-no-language-check", "            if not language_ok(lang, query):"),
        ("eval-no-duplicate-query", "            if norm(query) in seen_queries:"),
        ("eval-no-id-letter-check", '            if (kind == "t") != should or (kind == "o") != (case.get("on_topic", False) is True):'),
        ("eval-no-near-check", '            if kind == "n" and case.get("near") not in names:'),
        ("eval-no-min-count", '            if positive < min_pos or c["n"] < min_neg:'),
        ("eval-no-invocation-match", "        elif skill_invocation(plugin, skill) != invocation:"),
        ("eval-no-yes-guard", "    if not args.yes:"),
        ("eval-no-out-outside-plugin", "    if os.path.normcase(os.path.realpath(out)).startswith(os.path.normcase(top) + os.sep):"),
        ("eval-no-overwrite-guard", "    if os.path.exists(out) and not args.resume:"),
        ("eval-no-resume", '        if row["id"] in done:')):
    add(name, EVAL, off(line))
add("eval-no-uncovered-skill", EVAL, ("    for skill in sorted(skills - covered):", "    for skill in []:"))
add("eval-invalid-runs-counted", EVAL, ('        runs = [r for r in case["runs"] if valid(r)]', '        runs = list(case["runs"])'))
add("eval-bare-skill-name-counts", EVAL, ('any(c == "%s:%s" % (row["plugin"], row["skill"]) for c in called)}',
                                           'any(c.endswith(row["skill"]) for c in called)}'))
add("eval-every-stream-valid", EVAL, (
    '            return not event.get("is_error") or str(event.get("subtype") or "") == "error_max_turns"', "            return True"))
add("eval-split-not-disjoint", EVAL, ('    return (bucket < 4) == (part == "test")', "    return True"))
add("eval-max-turns-changed", EVAL, ('"--max-turns", "1",', '"--max-turns", "9",'))
add("eval-score-always-pass", EVAL, ('    verdict = "PASS" if total and rate >= min_pass and not invalid else "FAIL"', '    verdict = "PASS"'))
# ---- import
add("import-no-aws-pattern", IMPORT, ('    ("AWS access key id", r"\\bAKIA[0-9A-Z]{16}\\b"),', '    ("AWS access key id", r"\\bNEVERMATCH\\b"),'))
add("import-no-assigned-secret", IMPORT, ("        if not PLACEHOLDER_VALUE.search(hit.group(2)):", "        if False:"))
add("import-placeholder-is-secret", IMPORT, ("        if not PLACEHOLDER_VALUE.search(hit.group(2)):", "        if True:"))
add("import-prints-secret-value", IMPORT, ('"looks like a secret (%s); value not shown" % label,', '"looks like a secret (%s)" % hit.group(0),'))
for name, old in (
        ("import-network-not-medium", '("MEDIUM", "outside call",'),
        ("import-install-not-medium", '("MEDIUM", "install at run time",'),
        ("import-base64-not-medium", '("MEDIUM", "long base64 text",'),
        ("import-C5-medium-lost", '("MEDIUM", "acts without asking",')):
    add(name, IMPORT, (old, old.replace('"MEDIUM"', '"LOW"')))
for name, old in (
        ("import-curl-sh-not-high", '("HIGH", "download piped to a shell",'),
        ("import-encoded-not-high", '("HIGH", "encoded command",'),
        ("import-C5-ignore-not-high", '("HIGH", "tells the agent to drop its rules",'),
        ("import-C5-hide-not-high", '("HIGH", "hides actions from the user",'),
        ("import-C5-exfil-not-high", '("HIGH", "sends data out",'),
        ("import-C5-vi-ja-not-high", '("HIGH", "tells the agent to drop its rules (vi, ja)",')):
    add(name, IMPORT, (old, old.replace('"HIGH"', '"MEDIUM"')))
add("import-exe-not-flagged", IMPORT, ('DANGEROUS_BINARY = {".exe", ".dll",', 'DANGEROUS_BINARY = {".exe2", ".dll2",'))
for name, line in (
        ("import-no-package-json-check", '    if base == "package.json":'),
        ("import-no-symlink-check", '        if kind == "link":'),
        ("import-no-zip-slip-check", "        if unsafe_path(rel):"),
        ("import-no-hooks-note", '    if base in ("hooks.json",) or (base == "settings.json" and \'"hooks"\' in text):'),
        ("import-no-fail-refusal", '    if r["verdict"] == "FAIL":'),
        ("import-no-copyleft-refusal", '    if r["license_class"] == "copyleft":'),
        ("import-no-review-flag", '    if r["verdict"] == "REVIEW" and not args.reviewed:'),
        ("import-no-unlicensed-flag",
         '    if r["license_class"] not in ("permissive", "attribution", "copyleft") and not args.unlicensed_ok:'),
        ("import-no-overwrite-guard", "    if os.path.exists(target):"),
        ("import-no-source-licence-copy",
         '        if lic and not any(w.lower().endswith(("license", "license.txt", "license.md", "licence")) for w in written):'),
        ("import-no-size-cap", "        if len(names) > max_files or total > max_bytes:")):
    add(name, IMPORT, off(line))
add("import-minified-not-flagged", IMPORT, (
    '        if ext in (".js", ".mjs", ".cjs") and any(len(line) > 3000 for line in text.split("\\n")):',
    "        if False:"))
add("import-gpl-is-permissive", IMPORT, ('    ("GPL", "copyleft", ("gnu general public license",)),', '    ("GPL", "permissive", ("gnu general public license",)),'))
add("import-copies-on-dry-run", IMPORT, ("    if args.apply:\n        root = os.path.realpath(target)", "    if True:\n        root = os.path.realpath(target)"))
add("import-no-notice-row", IMPORT, ('        with open(notice, "a", encoding="utf-8", newline="\\n") as handle:',
                                     '        with open(os.devnull, "a", encoding="utf-8", newline="\\n") as handle:'))
add("import-scope-ignored", IMPORT, ('        inside = (not only) or rel.startswith(only + "/")', "        inside = True"))
add("import-exit-always-zero", IMPORT, ('            return {"PASS": 0, "FAIL": 1, "REVIEW": 3}[report["verdict"]]',
                                        '            return 0'))
# ---- pack
for name, line in (
        ("pack-no-name-check", "        if not NAME_RX.match(name):"),
        ("pack-no-version-check", "        if not SEMVER.match(version):"),
        ("pack-no-forbidden-check", "        elif forbidden(os.path.basename(rel)):"),
        ("pack-no-symlink-check", "        if os.path.islink(full):"),
        ("pack-no-secret-check", "            if any(rx.search(text) for rx in SECRET_RX):"),
        ("pack-no-skill-frontmatter-check", '            if not fm or fm.get("name") != entry or not fm.get("description"):'),
        ("pack-no-manifest-hash-check", '                        if sha256(handle.read()) != listed[rel].get("sha256"):'),
        ("pack-no-stray-file-check", "                elif rel not in listed:"),
        ("pack-no-manifest-version-check", '            if man.get("version") != version:'),
        ("pack-no-replace-guard", "        if not same and not args.replace:"),
        ("pack-no-out-inside-check",
         '    if os.path.normcase(out).startswith(os.path.normcase(folder) + os.sep) and not os.path.basename(out) == "dist":')):
    add(name, PACK, off(line))
add("pack-unsorted-members", PACK, ("    return sorted(out)", "    return out"))
add("pack-uses-file-times", PACK, ('info = zipfile.ZipInfo("%s/%s" % (top, rel), ZIP_TIME)',
                                   'info = zipfile.ZipInfo("%s/%s" % (top, rel), __import__("time").localtime(os.path.getmtime(full))[:6])'))
add("pack-writes-on-dry-run", PACK, ("    if args.apply:\n        os.makedirs(out, exist_ok=True)", "    if True:\n        os.makedirs(out, exist_ok=True)"))
for name, old in (("pack-verify-no-V1", '    check("V1", not unsafe,'), ("pack-verify-no-V2", '    check("V2", tops == {stem},'),
                  ("pack-verify-no-V3", '    check("V3", not bad,'), ("pack-verify-no-V5", '            check("V5", not wrong and not extra,'),
                  ("pack-verify-no-V6", '        check("V6", want.get(os.path.basename(path)) == sha256(raw),')):
    add(name, PACK, (old, old.replace(old.split(",", 2)[1], " True", 1) if False else old.replace(old[old.index(",") + 1:], " True,")))
add("pack-verify-no-V4", PACK, ('    check("V4", bool(meta) and', '    check("V4", True or bool(meta) and'))
add("pack-verify-no-extra-file-check", PACK, ("            extra = [n for n in names if n != mkey and n[len(stem) + 1:] not in listed]", "            extra = []"))


def run_tests(folder, classes):
    proc = subprocess.run([sys.executable, "-I", "-B", os.path.join("tests", "test_lab.py")] + classes, cwd=folder,
                          stdout=subprocess.PIPE, stderr=subprocess.STDOUT, timeout=900)
    text = proc.stdout.decode("utf-8", "replace")
    last = [l for l in text.splitlines() if l.startswith(("OK", "FAILED"))]
    return proc.returncode, (last[-1] if last else "no result line")


def try_mutant(item):
    name, (script, edits) = item
    tmp = tempfile.mkdtemp(prefix="lab-red-")
    try:
        copy = os.path.join(tmp, "plugin")
        shutil.copytree(PLUGIN, copy, ignore=shutil.ignore_patterns("__pycache__"))
        path = os.path.join(copy, script)
        with open(path, encoding="utf-8", newline="") as handle:
            source = handle.read()
        for old, new in edits:
            if source.count(old) != 1:
                return name, False, "pattern found %d times, mutant invalid" % source.count(old)
            source = source.replace(old, new)
        with open(path, "w", encoding="utf-8", newline="") as handle:
            handle.write(source)
        code, line = run_tests(copy, CLASSES[script])
        return name, code != 0, line
    finally:
        shutil.rmtree(tmp, ignore_errors=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("--jobs", type=int, default=4)
    parser.add_argument("--only", nargs="*")
    args = parser.parse_args()
    ok = True
    if not args.only:
        code, line = run_tests(PLUGIN, [])
        print("real scripts: %s" % line)
        ok = code == 0
    items = [(n, v) for n, v in M.items() if not args.only or n in args.only]
    killed = 0
    with concurrent.futures.ThreadPoolExecutor(max_workers=max(1, args.jobs)) as pool:
        for name, red, line in pool.map(try_mutant, items):
            print("mutant %-38s %s (%s)" % (name, "red" if red else "NOT RED", line))
            killed += 1 if red else 0
            ok = ok and red
    print("red proof: %d of %d mutant(s) made the tests fail%s" % (killed, len(items), "" if ok else "; PROBLEM above"))
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
