"""Red proof of tests/test_cut.py: every mutant of cutlist_check.py and cut_commands.py must make the tests FAIL.

Run from the repository root:  python -I -B plugins/q-video/tests/red_proof_cutlist_check.py [--only NAME ...]
"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import _redproof as r  # noqa: E402

CHECK = os.path.join("skills", "cut", "scripts", "cutlist_check.py")
COMMANDS = os.path.join("skills", "cut", "scripts", "cut_commands.py")
M = {
    "no-source-exists-check": (CHECK, [r.off("        if not os.path.isfile(path) and path not in seen_missing:")]),
    "no-in-before-out-check": (CHECK, [r.off('        if cut["end"] <= cut["start"]:')]),
    "no-overlap-check": (CHECK, [r.off('            if b["start"] < a["end"]:')]),
    "touching-cuts-flagged": (CHECK, [('if b["start"] < a["end"]:', 'if b["start"] <= a["end"]:')]),
    "overlap-across-sources": (CHECK, [('by_source.setdefault(resolve(base_dir, cut["source"]), [])', 'by_source.setdefault("one", [])')]),
    "no-timecode-range-check": (CHECK, [r.off("    if mins is not None and (secs >= 60 or (hours is not None and int(mins) >= 60)):")]),
    "no-timecode-format-check": (CHECK, [r.off("    if not m:")]),
    "no-field-count-check": (CHECK, [r.off("        if len(parts) < 3 or len(parts) > 4 or not parts[0]:")]),
    "no-timecode-error-report": (CHECK, [r.off("        if bad:")]),
    "exit-code-always-0": (CHECK, [("    return 1 if fails else 0", "    return 0")]),
    "commands-accept-bad-list": (COMMANDS, [r.off('    if any(f[0] == "FAIL" for f in findings) or not cuts:')]),
    "commands-run-without-flag": (COMMANDS, [("    if not args.run:\n        return 0", "    if False:\n        return 0")]),
    "commands-overwrite": (COMMANDS, [('"-hide_banner", "-loglevel", "error", "-n", "-ss"', '"-hide_banner", "-loglevel", "error", "-ss"')]),
    "commands-no-concat": (COMMANDS, [("    if len(names) == 1:", "    if True:")]),
    "commands-wrong-duration": (COMMANDS, [('"%.3f" % (cut["end"] - cut["start"])', '"%.3f" % cut["end"]')]),
    "commands-copy-ignored": (COMMANDS, [('["-c", "copy", "-avoid_negative_ts", "make_zero"] if copy else', '[] if copy else')]),
    "no-ffmpeg-exit-2": (COMMANDS, [("        return 2\n    commands, concat", "        return 0\n    commands, concat")]),
}
if __name__ == "__main__":
    # one red proof file, two scripts: run each group against the same test file
    import _redproof
    groups = {}
    for name, (script, edits) in M.items():
        groups.setdefault(script, {})[name] = edits
    code = 0
    for script, mutants in groups.items():
        code = max(code, r.main(script, "test_cut.py", mutants))
    sys.exit(code)
