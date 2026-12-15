"""Red proof for tests/test_style_remind.py: each mutant of hooks/style_remind.py must make tests FAIL.

Run from the plugin folder: python -I -B tests/red_proof_style_remind.py
Each mutant is a copy of the plugin in a temporary folder with one change in the hook:
  substring   keywords match as plain text again (v1 behaviour: "chat" finds "chatbot")
  every-turn  the once-per-session check (prompt) and the once-per-file check (file) are removed
  no-compact  a compact no longer starts the reminders again
  no-shell    Bash / PowerShell commands are ignored again (2.2.0 behaviour)
  no-fresh    a shell command that only names an old file also reminds
  no-limit    lines are no longer cut at 160 characters and the tables are not checked for length
  fixed-vi    the language setting is ignored (always vi)
  shared-dir  the state folder is the same for every user again (<temp>/ai-skills/writing-style)
  any-owner   the owner check of the state folder is removed
  follow-link a symlink in place of the state folder is followed
  guess-tmp   the state is written through a guessable temp name (no O_EXCL)
Exit code 0 when every mutant fails at least one test and the real hook passes them all.
"""
import os
import shutil
import subprocess
import sys
import tempfile

PLUGIN = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
MUTANTS = {
    "substring": [("    if _CJK.search(k):\n", "    if True:\n")],
    "every-turn": [("        if repeat_mode(settings, PROMPT_REPEAT) == \"session\" and seen.get(\"prompt\"):\n"
                    "            return \"\"\n", ""),
                   ("        docs = [d for d in docs if file_key(d[0]) not in done]\n", "        docs = list(docs)\n")],
    "no-compact": [("                state.forget(sid)\n", "                pass\n")],
    "no-shell": [('SHELL_TOOLS = ("Bash", "PowerShell")', "SHELL_TOOLS = ()")],
    "no-fresh": [("and now - info.st_mtime <= FRESH_SECONDS", "and now > 0")],
    "no-limit": [("    return line if len(line) <= MAX_LINE else", "    return line if True else"),
                 ("MAX_LINE = 160", "MAX_LINE = 100000")],
    "fixed-vi": [("        language = config.resolve_language(cfg[\"language\"], prompt)\n",
                  "        language = \"vi\"\n")],
    "shared-dir": [('"ai-skills-" + user_tag()', '"ai-skills"')],
    "any-owner": [("    if uid is not None and info.st_uid != uid:\n", "    if False:\n")],
    "follow-link": [("    if stat.S_ISLNK(info.st_mode) or not stat.S_ISDIR(info.st_mode):\n",
                     "    if not os.path.isdir(path):\n")],
    "guess-tmp": [('        handle, tmp = tempfile.mkstemp(dir=self.folder, prefix=".state-", suffix=".tmp")',
                   '        tmp = self.path + ".%d.tmp" % os.getpid()\n'
                   '        handle = os.open(tmp, os.O_WRONLY | os.O_CREAT | os.O_TRUNC)')],
}
NEEDS_SYMLINK = ("follow-link", "guess-tmp")


def can_symlink():
    tmp = tempfile.mkdtemp(prefix="ws-link-")
    try:
        os.symlink(tmp, os.path.join(tmp, "link"), target_is_directory=True)
        return True
    except (OSError, NotImplementedError, AttributeError):
        return False
    finally:
        shutil.rmtree(tmp, True)


def run_tests(folder):
    proc = subprocess.run([sys.executable, "-I", "-B", os.path.join("tests", "test_style_remind.py")],
                          cwd=folder, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, timeout=300)
    text = proc.stdout.decode("utf-8", "replace")
    last = [l for l in text.splitlines() if l.startswith(("OK", "FAILED"))]
    return proc.returncode, (last[-1] if last else "no result line")


def main():
    ok = True
    code, line = run_tests(PLUGIN)
    print("real hook: %s" % line)
    ok = ok and code == 0
    links = can_symlink()
    for name, edits in MUTANTS.items():
        if name in NEEDS_SYMLINK and not links:
            print("[SKIP] mutant %s: cannot create a symlink on this machine" % name)
            continue
        tmp = tempfile.mkdtemp(prefix="ws-red-")
        try:
            copy = os.path.join(tmp, "plugin")
            shutil.copytree(PLUGIN, copy, ignore=shutil.ignore_patterns("__pycache__"))
            path = os.path.join(copy, "hooks", "style_remind.py")
            with open(path, encoding="utf-8") as handle:
                source = handle.read()
            for old, new in edits:
                if old not in source:
                    print("mutant %s: pattern not found, mutant invalid" % name)
                    ok = False
                    break
                source = source.replace(old, new)
            else:
                with open(path, "w", encoding="utf-8") as handle:
                    handle.write(source)
                code, line = run_tests(copy)
                print("mutant %-10s: %s" % (name, line))
                ok = ok and code != 0
        finally:
            shutil.rmtree(tmp, True)
    print("red proof: %s" % ("PASS" if ok else "FAIL"))
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
