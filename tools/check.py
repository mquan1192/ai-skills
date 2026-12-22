#!/usr/bin/env python3
"""check.py - the one check to run before every commit (and in CI).

Usage: python tools/check.py [--root <repo>] [--no-tests] [--terms <list.txt>] [--require-terms] [--with-claude]
                             [--release] [--tag <tag> ...] [--log <file>] [--no-log] [-v]

Steps, one verdict line each:
  frontmatter   tools/frontmatter_check.py   SKILL.md name / description rules
  budget        tools/budget_check.py        token budget (tools/budget.json)
  layout        tools/layout_check.py        marketplace, plugin.json, README pairs
  eol           tools/eol_check.py           no CR in any text file (LF only, as .gitattributes says)
  rules         tools/rules_check.py         standard sentence of each common rule in SKILL.md
                                             (warnings; errors with --release)
  versions      tools/version_check.py       one bundle version (marketplace.json metadata.version) =
                                             plugin.json = MANIFEST.json = CHANGELOG.md of every plugin
  refs          tools/refs_check.py          files and sub-commands that SKILL.md names exist
  readme        tools/readme_check.py        root README: plugin count, names, version as in marketplace.json;
                                             README limits of budget.json "readme" (size, VI / EN pair, images
                                             with spec, plugin sections, icons, version line); level per check
                                             from readme.level (errors with --release, skill README size excepted)
  tag           tools/tag_check.py           release tags on HEAD (or --tag) name the version; no tag = OK
                                             (with --release a tag is required)
  manifest      tools/build_manifest.py --check
  sync-shared   tools/sync_shared.py --check
  rename-map    tools/rename_map_check.py
  strings       tools/strings_check.py       every string key a script asks for (.t("<key>")) is in the vi and en tables
  tests         python -m unittest discover tools/tests (skip with --no-tests)
  tests:<name>  the same for plugins/<name>/tests/test_*.py of every plugin that has tests
                A skipped test is never silent: one "[SKIP] <step> <test>: <reason>" line per reason.
  privacy       tools/scan_terms.py on the repository with the word list from --terms or $AI_SKILLS_TERMS
                (the list lives outside the repository); no list = SKIP, or FAIL with --require-terms
  hooks         only with --require-terms, in a git clone: core.hooksPath must be tools/githooks and (macOS /
                Linux) the 3 hooks executable; not a git clone or no git = SKIP with the reason
  claude        claude plugin validate on the marketplace and each plugin, only with --with-claude
--release: the check before a release (RELEASING.md): readme --strict, tag --require.
Log: the full output of every step goes to a file (--log <file>; default qkit-check.log in the temporary folder of
the machine, overwritten on each run; --no-log writes nothing). The screen shows one verdict line per step and, for a
test step, the name of EVERY failed case ("[FAIL] tests  FAIL: test_x (module.Class.test_x)"), never the whole output.
Exit code 0 only when no step failed. Do not commit on a non-zero exit code.
"""
import argparse
import os
import re
import shutil
import subprocess
import sys
import tempfile

TOOLS = os.path.dirname(os.path.abspath(__file__))
STEPS = [
    ("frontmatter", ["frontmatter_check.py"]),
    ("budget", ["budget_check.py"]),
    ("layout", ["layout_check.py"]),
    ("eol", ["eol_check.py"]),
    ("rules", ["rules_check.py"]),
    ("versions", ["version_check.py"]),
    ("manifest", ["build_manifest.py", "--check"]),
    ("sync-shared", ["sync_shared.py", "--check"]),
    ("rename-map", ["rename_map_check.py"]),
    ("strings", ["strings_check.py"]),
    ("refs", ["refs_check.py"]),
    ("readme", ["readme_check.py"]),
    ("tag", ["tag_check.py"]),
]
RELEASE_ARGS = {"readme": ["--strict"], "rules": ["--strict"], "tag": ["--require"]}


# `git rev-parse --local-env-vars`: git sets some of them for a hook (GIT_DIR in a worktree). Left in place, the git
# commands of the tests would work on this clone, not on their throw-away repositories: they changed its config and branch.
GIT_LOCAL = ("GIT_ALTERNATE_OBJECT_DIRECTORIES", "GIT_CONFIG", "GIT_CONFIG_PARAMETERS", "GIT_CONFIG_COUNT",
             "GIT_OBJECT_DIRECTORY", "GIT_DIR", "GIT_WORK_TREE", "GIT_IMPLICIT_WORK_TREE", "GIT_GRAFT_FILE",
             "GIT_INDEX_FILE", "GIT_NO_REPLACE_OBJECTS", "GIT_REPLACE_REF_BASE", "GIT_PREFIX", "GIT_SHALLOW_FILE",
             "GIT_COMMON_DIR")


def run(cmd, cwd):
    env = {k: v for k, v in os.environ.items() if k not in GIT_LOCAL}
    env["PYTHONUTF8"] = "1"
    env["PYTHONIOENCODING"] = "utf-8"
    env["PYTHONDONTWRITEBYTECODE"] = "1"  # child processes started by tests write no __pycache__
    proc = subprocess.run(cmd, cwd=cwd, env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
    return proc.returncode, proc.stdout.decode("utf-8", errors="replace")


def last_line(text):
    lines = [l for l in text.strip().splitlines() if l.strip()]
    return lines[-1] if lines else ""


def test_verdict(text):
    """The last "OK ..." / "FAILED ..." line of unittest (a test may print its own lines after it)."""
    lines = [l.strip() for l in text.splitlines() if re.match(r"^(OK|FAILED)\b", l.strip())]
    return lines[-1] if lines else last_line(text)


SKIPPED = re.compile(r"^(\w+) \(([\w.]+)\).*\bskipped '(.*)'\s*$")
TEST_NAME = re.compile(r"^(\w+) \(([\w.]+)\)\s*$")          # unittest -v: a test with a docstring
DOC_SKIPPED = re.compile(r"\.\.\. skipped '(.*)'\s*$")          # ... and its docstring line on the next line
SKIP_TOTAL = re.compile(r"\bskipped=(\d+)")


def test_name(m):
    return m.group(2) if m.group(2).endswith("." + m.group(1)) else "%s.%s" % (m.group(2), m.group(1))


def skipped_tests(text):
    """[(first test, count, reason)] from the output of unittest -v, one entry per distinct reason.
    A test with a docstring prints its name on one line and "<docstring> ... skipped '<reason>'" on the next.
    When the verdict line counts more skipped tests than were read, one more entry says so."""
    found = {}
    named = None
    read = 0
    for line in text.splitlines():
        line = line.strip()
        m = SKIPPED.match(line)
        if m:
            name, why = test_name(m), m.group(3)
        else:
            d = DOC_SKIPPED.search(line)
            n = TEST_NAME.match(line)
            if n:
                named = test_name(n)
                continue
            if not (d and named):
                named = None
                continue
            name, why = named, d.group(1)
        named = None
        read += 1
        first, count = found.get(why, (name, 0))
        found[why] = (first, count + 1)
    out = [(first, count, reason) for reason, (first, count) in found.items()]
    total = SKIP_TOTAL.search(test_verdict(text))
    if total and int(total.group(1)) > read:
        out.append(("%d test(s)" % (int(total.group(1)) - read), 1, "reason not read from the unittest output"))
    return out


CASE_FAILED = re.compile(r"^(FAIL|ERROR|UNEXPECTED SUCCESS): \w+ \([\w.]+\)( \(.*\))?$")   # name (module.Class.name) [(subtest)]


def failed_cases(text):
    """["FAIL: test_x (mod.Class.test_x)", ...] from the summary section of unittest output, in order, each once.
    A subTest keeps its parameters in the name; a broken import or set-up shows as ERROR: with its own name."""
    seen, out = set(), []
    for line in text.splitlines():
        m = CASE_FAILED.match(line.strip())
        if m and line.strip() not in seen:
            seen.add(line.strip())
            out.append(line.strip())
    return out


def default_log():
    return os.environ.get("QKIT_CHECK_LOG") or os.path.join(tempfile.gettempdir(), "qkit-check.log")


def write_log(path, results, summary):
    """Writes the full output of every step to path (UTF-8, LF). Returns None, or the reason it was not written."""
    try:
        folder = os.path.dirname(os.path.abspath(path))
        os.makedirs(folder, exist_ok=True)
        with open(path, "w", encoding="utf-8", newline="\n") as handle:
            for name, code, out in results:
                status = "SKIP" if code is None else ("ok" if code == 0 else "FAIL")
                handle.write("===== %s [%s] =====\n%s\n\n" % (name, status, out.replace("\r\n", "\n").rstrip()))
            handle.write(summary + "\n")
    except OSError as exc:
        return exc.strerror or exc.__class__.__name__
    return None


HOOKS = ("pre-commit", "commit-msg", "pre-push")


def hooks_step(root):
    """(code, text): 0 when the git hooks of tools/githooks are on, 1 when not, None (skip) outside a clone."""
    git = shutil.which("git")
    if not git:
        return None, "hooks: SKIP - git not found"
    code, out = run([git, "-C", root, "rev-parse", "--show-toplevel"], root)
    top = out.strip().splitlines()[-1] if out.strip() else ""
    if code != 0 or os.path.normcase(os.path.abspath(top)) != os.path.normcase(os.path.abspath(root)):
        return None, "hooks: SKIP - not a git clone"
    _code, out = run([git, "-C", root, "config", "core.hooksPath"], root)
    value = out.strip().replace("\\", "/").rstrip("/")
    if value != "tools/githooks":
        # the value is not printed: it can be a machine path (a global setting), and this line can reach a CI log
        return 1, ("hooks: FAIL - git config core.hooksPath is %s, not tools/githooks; run "
                   "'git config core.hooksPath tools/githooks', do not push" % ("another folder" if value else "not set"))
    if os.name != "nt":
        idle = [h for h in HOOKS if not os.access(os.path.join(root, "tools", "githooks", h), os.X_OK)]
        if idle:
            return 1, "hooks: FAIL - not executable: %s (chmod +x)" % ", ".join(idle)
    return 0, "hooks: OK - core.hooksPath tools/githooks"


def test_folders(root):
    """[(step name, folder)]: tools/tests, then plugins/<name>/tests of every plugin that has test_*.py."""
    out = [("tests", os.path.join(root, "tools", "tests"))]
    plugins = os.path.join(root, "plugins")
    for name in sorted(os.listdir(plugins)) if os.path.isdir(plugins) else []:
        folder = os.path.join(plugins, name, "tests")
        if os.path.isdir(folder) and any(n.startswith("test_") and n.endswith(".py") for n in os.listdir(folder)):
            out.append(("tests:" + name, folder))
    return out


def main(argv=None):
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    parser = argparse.ArgumentParser(description="Run every repository check.")
    parser.add_argument("--root", default=os.path.dirname(TOOLS))
    parser.add_argument("--no-tests", action="store_true")
    parser.add_argument("--terms", default=os.environ.get("AI_SKILLS_TERMS", ""))
    parser.add_argument("--require-terms", action="store_true")
    parser.add_argument("--with-claude", action="store_true")
    parser.add_argument("--release", action="store_true", help="before a release: readme --strict, tag --require")
    parser.add_argument("--tag", action="append", default=[], help="release tag to check (default: tags on HEAD)")
    parser.add_argument("-v", "--verbose", action="store_true", help="print the full output of every step")
    parser.add_argument("--log", default=None, help="file for the full output of every step (default: see above)")
    parser.add_argument("--no-log", action="store_true", help="write no log file")
    args = parser.parse_args(argv)
    root = os.path.abspath(args.root)
    py = [sys.executable, "-I", "-B"]
    results = []

    for name, cmd in STEPS:
        extra = RELEASE_ARGS.get(name, []) if args.release else []
        if name == "tag":
            extra = extra + [x for tag in args.tag for x in ("--tag", tag)]
        code, out = run(py + [os.path.join(TOOLS, cmd[0])] + cmd[1:] + extra + ["--root", root], root)
        results.append((name, code, out))

    if not args.no_tests:
        for name, folder in test_folders(root):
            code, out = run(py + ["-m", "unittest", "discover", "-v", "-s", folder, "-p", "test_*.py"], root)
            results.append((name, code, out))

    if args.terms and os.path.isfile(args.terms):
        code, out = run(py + [os.path.join(TOOLS, "scan_terms.py"), root, "--terms", args.terms], root)
        results.append(("privacy", code, out))
    elif args.require_terms:
        results.append(("privacy", 1, "privacy: FAIL - no word list (--terms or AI_SKILLS_TERMS); do not commit"))
    else:
        results.append(("privacy", None, "privacy: SKIP - no word list given"))
    if args.require_terms:
        code, out = hooks_step(root)
        results.append(("hooks", code, out))

    if args.with_claude:
        claude = shutil.which("claude")
        if not claude:
            results.append(("claude", 1, "claude: FAIL - the claude command is not on PATH"))
        else:
            targets = [root] + [os.path.join(root, "plugins", n) for n in sorted(os.listdir(os.path.join(root, "plugins")))]
            bad, lines = 0, []
            for t in targets:
                code, out = run([claude, "plugin", "validate", t], root)
                bad += code != 0
                lines.append("%s: exit %d" % (os.path.relpath(t, root), code))
                if code != 0 or args.verbose:
                    lines.append(out.strip())
            results.append(("claude", 1 if bad else 0, "\n".join(lines) + "\nclaude: %s" % ("FAIL" if bad else "OK")))

    failed = 0
    for name, code, out in results:
        is_test = name == "tests" or name.startswith("tests:")
        cases = failed_cases(out) if is_test and code not in (0, None) else []
        # a failed test step prints its case names, not its whole output (the log has the whole output)
        if args.verbose or (code not in (0, None) and not is_test):
            print(out.rstrip())
        status = "SKIP" if code is None else ("ok" if code == 0 else "FAIL")
        failed += code not in (0, None)
        print("[%-4s] %-12s %s" % (status, name, test_verdict(out) if is_test else last_line(out)))
        for case in cases:
            print("[FAIL] %-12s %s" % (name, case))
        if is_test and code not in (0, None) and not cases:
            print("[FAIL] %-12s no failed case read from the output; see the log" % name)
        if is_test:
            for first, count, reason in skipped_tests(out):
                more = " (+%d more)" % (count - 1) if count > 1 else ""
                print("[SKIP] %-12s %s%s: %s" % (name, first, more, reason))
    summary = "check: %s (%d step(s), %d failed)" % ("FAIL" if failed else "OK", len(results), failed)
    if not args.no_log:
        path = args.log or default_log()
        why = write_log(path, results, summary)
        print("log: %s" % (path if why is None else "not written (%s)" % why))
    print(summary)
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
