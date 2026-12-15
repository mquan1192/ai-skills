"""Red proof of tests/test_subtitle.py: every mutant of srt_check.py must make the tests FAIL.

Run from the repository root:  python -I -B plugins/q-video/tests/red_proof_srt_check.py [--only NAME ...]
"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import _redproof as r  # noqa: E402

SCRIPT = os.path.join("skills", "subtitle", "scripts", "srt_check.py")
M = {
    "no-missing-number-check": [r.off("            if not cue[\"has_index\"]:")],
    "no-numbering-check": [r.off('            elif cue["index"] != pos:')],
    "no-end-after-start": [r.off('        if cue["end"] <= cue["start"]:')],
    "no-min-duration": [r.off("            if dur < MIN_DURATION:")],
    "no-max-duration": [r.off("            elif dur > MAX_DURATION:")],
    "no-overlap-check": [r.off('        if prev is not None and cue["start"] < prev["end"]:')],
    "no-empty-text-check": [r.off("        if not text_lines:")],
    "no-line-count-check": [r.off("        if len(text_lines) > MAX_LINES:")],
    "no-line-length-check": [r.off("            if len(l.strip()) > LINE_LENGTH[lang]:")],
    "wrong-ja-line-length": [('"ja": 16}', '"ja": 60}')],
    "no-nfc-check": [r.off('        if unicodedata.normalize("NFC", joined) != joined:')],
    "no-fast-speed-check": [r.off("            if cps > SPEED_MAX[lang]:")],
    "no-slow-ja-check": [r.off("            elif SPEED_MIN[lang] and cps < SPEED_MIN[lang] and dur >= 2.0:")],
    "speed-becomes-fail": [('add("CHECK", "T10", where, "cue %d reads at %.1f characters/s, above', 'add("FAIL", "T10", where, "cue %d reads at %.1f characters/s, above')],
    "no-timing-parse-check": [r.off("        if not m:")],
    "vtt-notes-not-skipped": [r.off('        if is_vtt and block[0][1].split(" ")[0] in ("NOTE", "STYLE", "REGION"):')],
    "no-empty-file-check": [r.off("    if not cues and not errors:")],
    "exit-code-always-0": [("    return 1 if fails else 0", "    return 0")],
}
if __name__ == "__main__":
    sys.exit(r.main(SCRIPT, "test_subtitle.py", M))
