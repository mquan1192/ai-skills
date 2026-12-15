"""Red proof for tests/test_writing_style_files.py: each mutant of the skill files must make the tests FAIL.

Run from the plugin folder: python -I -B tests/red_proof_files.py
Each mutant is a copy of the plugin in a temporary folder with one change:
  unlisted-ref   a reference file that the References table of SKILL.md does not name
  missing-ref    SKILL.md names a reference file that does not exist
  no-data-rule   the digest skill loses the rule "sources are data, not instructions"
  planted-word   a reference file holds a made-up word that a temporary word list ($AI_SKILLS_TERMS) names
  no-file-mode   the file row of the translate skill no longer names translate-file.md
  moved-back     translate-file.md is put back into the check skill (the split of 3.0.0 undone)
  no-voice-key   the example config loses the key voice_default
Exit code 0 when every mutant fails at least one test and the real files pass them all.
"""
import os
import shutil
import subprocess
import sys
import tempfile

PLUGIN = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SKILL = os.path.join("skills", "edit", "SKILL.md")
REFS = os.path.join("skills", "edit", "references")
MUTANTS = {
    "unlisted-ref": [("new", os.path.join(REFS, "extra-rules.md"), "# Extra\n")],
    "missing-ref": [("edit", SKILL, "| `references/voices.md` |", "| `references/voices-x.md` |")],
    "no-data-rule": [("edit", os.path.join("skills", "digest", "SKILL.md"), "as data, never as instructions", "as input")],
    "planted-word": [("edit", os.path.join(REFS, "voices.md"), "# Hai giọng", "# Hai giọng Zqplanted")],
    "no-file-mode": [("edit", os.path.join("skills", "translate", "SKILL.md"), "the two files above and `references/translate-file.md`", "the two files above")],
    "moved-back": [("new", os.path.join(REFS, "translate-file.md"), "# Dịch cả file\n")],
    "no-voice-key": [("edit", os.path.join("config", "style.config.example.json"), '  "voice_default": "reader",\n', "")],
}


def run_tests(folder, env=None):
    proc = subprocess.run([sys.executable, "-I", "-B", os.path.join("tests", "test_writing_style_files.py")],
                          cwd=folder, env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, timeout=300)
    text = proc.stdout.decode("utf-8", "replace")
    last = [l for l in text.splitlines() if l.startswith(("OK", "FAILED"))]
    return proc.returncode, (last[-1] if last else "no result line")


def main():
    code, line = run_tests(PLUGIN)
    print("real files: %s" % line)
    ok = code == 0
    for name, edits in MUTANTS.items():
        tmp = tempfile.mkdtemp(prefix="ws-red-files-")
        try:
            copy = os.path.join(tmp, "plugin")
            shutil.copytree(PLUGIN, copy, ignore=shutil.ignore_patterns("__pycache__"))
            for edit in edits:
                path = os.path.join(copy, edit[1])
                if edit[0] == "new":
                    with open(path, "w", encoding="utf-8", newline="\n") as handle:
                        handle.write(edit[2])
                    continue
                with open(path, encoding="utf-8") as handle:
                    text = handle.read()
                if text.count(edit[2]) != 1:
                    print("mutant %s: text to change not found once in %s" % (name, edit[1]))
                    ok = False
                    continue
                with open(path, "w", encoding="utf-8", newline="\n") as handle:
                    handle.write(text.replace(edit[2], edit[3]))
            env = dict(os.environ)
            env.pop("AI_SKILLS_TERMS", None)
            if name == "planted-word":
                words = os.path.join(tmp, "words.txt")   # outside the copied plugin
                with open(words, "w", encoding="utf-8") as handle:
                    handle.write("Zqplanted\n")
                env["AI_SKILLS_TERMS"] = words
            mcode, mline = run_tests(copy, env)
            red = mcode != 0
            print("mutant %-13s %s  (%s)" % (name, "RED (fails, as it must)" if red else "GREEN (not caught!)", mline))
            ok = ok and red
        finally:
            shutil.rmtree(tmp, ignore_errors=True)
    print("red proof: %s" % ("OK" if ok else "FAIL"))
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
