"""Red proof for tests/test_pptx_check.py: each mutant of scripts/pptx_check.py must make the tests FAIL.

Run from the plugin folder: python -I -B tests/red_proof_pptx_check.py
Each mutant is a copy of the plugin in a temporary folder with one change in the script:
  no-leftover   source-language text left in the translation is no longer reported
  no-notes      notes are not read (a translation without notes, or with source text in them, passes)
  no-font       a Japanese run without an East Asian font passes
  no-numbers    numbers are no longer compared
  leftover-ok   a LEFTOVER finding no longer fails the run (exit code 0)
Text mode (--text):
  t-no-floor    body text under the hard size floor is no longer an ERROR
  t-no-inherit  font size is read from the run only, not from the layout / master / deck default
  t-no-autofit  the autofit scale (fontScale) is ignored
  t-no-sample   sample text ("Click to add ...", lorem ipsum, ...) is no longer reported
  t-no-linelen  paragraph and title length is no longer checked
  t-cjk-width   a Japanese character counts 1 unit instead of 2
  t-no-dense    the text amount of a slide is no longer checked
  t-no-fit      the box-height estimate is gone
  t-no-empty    empty placeholders are no longer reported
  t-table-fit   a table is estimated for fit like a text box (all cells added up against the frame height)
Exit code 0 when every mutant fails at least one test and the real script passes them all.
"""
import os
import shutil
import subprocess
import sys
import tempfile

PLUGIN = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SCRIPT = os.path.join("skills", "edit", "scripts", "pptx_check.py")
MUTANTS = {
    "no-leftover": [("        if args.src != args.to and has_source_script(text, args.src):\n",
                     "        if False:\n")],
    "no-notes": [("                if rtype.endswith(NOTES_TYPE):\n", "                if False:\n")],
    "no-font": [("            if not face:\n", "            if False:\n")],
    "no-numbers": [("            if a != b" + ":\n", "            if False" + ":\n")],
    "leftover-ok": [('    return 1 if errors or (args.strict and checks) else 0\n',
                     '    return 1 if (errors and any(i["code"] != "LEFTOVER" for i in rep.items if i["level"] == "ERROR")) or (args.strict and checks) else 0\n')],
    "t-no-floor": [("                elif size < floor:\n", "                elif False:\n")],
    "t-no-inherit": [("            for src in (lst, lay_lst, mas_lst, style, default_style):\n", "            for src in ():\n")],
    "t-no-autofit": [('                scale = int(auto.get("fontScale", "100000")) / 100000.0\n', "                scale = 1.0\n")],
    "t-no-sample": [("                if any(r.search(text) for r in PLACEHOLDER_ERROR):\n", "                if False:\n")],
    "t-no-linelen": [("                if units(text) > limit:\n", "                if False:\n")],
    "t-cjk-width": [("    return sum(2 if wide(c) else 1 for c in text)\n", "    return len(text)\n")],
    "t-no-dense": [("        if body_units > args.max_slide:\n", "        if False:\n")],
    "t-no-fit": [("            if est is not None and est[0] > est[1] * 1.15:\n", "            if False:\n")],
    "t-table-fit": [('rec["grouped"] or rec["table"] or rec["wrap_none"]', 'rec["grouped"] or rec["wrap_none"]')],
    "t-no-empty": [('                if rec["ph"] and rec["kind"] in PH_NEEDS_CONTENT:\n', "                if False:\n")],
}


def run_tests(folder):
    proc = subprocess.run([sys.executable, "-I", "-B", os.path.join("tests", "test_pptx_check.py")],
                          cwd=folder, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, timeout=300)
    text = proc.stdout.decode("utf-8", "replace")
    last = [l for l in text.splitlines() if l.startswith(("OK", "FAILED"))]
    return proc.returncode, (last[-1] if last else "no result line")


def main():
    code, line = run_tests(PLUGIN)
    print("real script: %s" % line)
    ok = code == 0
    for name, edits in MUTANTS.items():
        tmp = tempfile.mkdtemp(prefix="ws-red-pptx-")
        try:
            copy = os.path.join(tmp, "plugin")
            shutil.copytree(PLUGIN, copy, ignore=shutil.ignore_patterns("__pycache__"))
            path = os.path.join(copy, SCRIPT)
            with open(path, encoding="utf-8") as handle:
                source = handle.read()
            for old, new in edits:
                if old not in source:
                    print("mutant %s: pattern not found, mutant invalid" % name)
                    ok = False
                source = source.replace(old, new)
            with open(path, "w", encoding="utf-8", newline="") as handle:
                handle.write(source)
            code, line = run_tests(copy)
            red = code != 0
            print("mutant %-13s %s  %s" % (name, "RED ok" if red else "NOT CAUGHT", line))
            ok = ok and red
        finally:
            shutil.rmtree(tmp, True)
    print("red proof pptx_check: %s" % ("OK" if ok else "FAILED"))
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())
