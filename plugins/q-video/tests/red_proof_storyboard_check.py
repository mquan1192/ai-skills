"""Red proof of tests/test_script.py: every mutant of storyboard_check.py must make the tests FAIL.

Run from the repository root:  python -I -B plugins/q-video/tests/red_proof_storyboard_check.py [--only NAME ...]
"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import _redproof as r  # noqa: E402

SCRIPT = os.path.join("skills", "script", "scripts", "storyboard_check.py")
M = {
    "no-scene-number-check": [r.off('        if sc["no"] != i:')],
    "no-duration-check": [r.off('        if sc["duration"] is None:')],
    "no-zero-duration-check": [r.off('        elif sc["duration"] <= 0:')],
    "no-narration-check": [r.off('        if sc["narration"] is None or not sc["narration"].strip():')],
    "no-empty-storyboard-check": [r.off("    if not scenes:")],
    "no-target-fail": [r.off("        if gap > TOLERANCE_FAIL:")],
    "no-target-check": [r.off("        elif gap > TOLERANCE_CHECK:")],
    "no-speed-check": [r.off('            if need > sc["duration"] * 1.10:')],
    "wrong-ja-speed": [('"ja": 300}', '"ja": 30000}')],
    "no-continuation-lines": [('last in ("narration", "onscreen") and cur is not None', 'last in ("narration",) and False')],
    "exit-code-always-0": [("    return 1 if fails else 0", "    return 0")],
    "unreadable-input-exit-0": [("        return 2\n    head, scenes", "        return 0\n    head, scenes")],
}
if __name__ == "__main__":
    sys.exit(r.main(SCRIPT, "test_script.py", M))
