"""Red proof of tests/test_render.py: every mutant of render_plan.py must make the tests FAIL, the exit-code-3 path
(no Edge or Chrome found) included.

Run from the repository root:  python -I -B plugins/q-video/tests/red_proof_render_plan.py [--only NAME ...]
"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import _redproof as r  # noqa: E402

SCRIPT = os.path.join("skills", "render", "scripts", "render_plan.py")
M = {
    "no-browser-exit-3-becomes-0": [('        print("render_plan: " + NO_BROWSER_HELP)\n        return 3', '        print("render_plan: " + NO_BROWSER_HELP)\n        return 0')],
    "no-browser-exit-3-becomes-2": [('        print("render_plan: " + NO_BROWSER_HELP)\n        return 3', '        print("render_plan: " + NO_BROWSER_HELP)\n        return 2')],
    "no-browser-check-removed": [r.off("    if not chrome:")],
    "no-browser-help-message": [('print("render_plan: " + NO_BROWSER_HELP)', 'print("render_plan: failed")')],
    "standard-paths-ignored": [r.off('        if "%" not in path and os.path.isfile(path):')],
    "path-lookup-ignored": [("    return find_program(None, BROWSER_NAMES)", "    return None")],
    "browser-option-ignored": [("    if given:\n        return given if os.path.isfile(given) else shutil.which(given)\n    for raw", "    if False:\n        return given\n    for raw")],
    "no-external-url-check": [r.off("    if EXTERNAL_RX.search(text):")],
    "no-time-param-check": [r.off("    if not TIME_RX.search(text):")],
    "no-fps-range-check": [r.off("    if not 1 <= args.fps <= 120:")],
    "no-even-size-check": [(" or args.width % 2 or args.height % 2", "")],
    "no-duration-count-check": [r.off("        if len(durations) != len(args.scenes):")],
    "no-positive-duration-check": [r.off("    if any(d <= 0 for d in durations):")],
    "wrong-frame-count": [("range(int(round(dur * fps)))", "range(int(round(dur * fps)) + 1)")],
    "scene-fail-ignored": [("    if fails:\n        return 1\n    if not args.run:", "    if False:\n        return 1\n    if not args.run:")],
    "run-without-flag": [("    if not args.run:\n        return 0\n    if not ffmpeg:", "    if False:\n        return 0\n    if not ffmpeg:")],
    "no-ffmpeg-exit-2-becomes-0": [('see CHECK R05 above")\n        return 2', 'see CHECK R05 above")\n        return 0')],
    "no-headless-flag": [('[chrome, "--headless", "--disable-gpu"', '[chrome, "--disable-gpu"')],
    "no-disable-gpu-flag": [('"--headless", "--disable-gpu", "--no-first-run"', '"--headless", "--no-first-run"')],
    "no-first-run-flag": [('"--no-first-run", "--user-data-dir="', '"--user-data-dir="')],
    "no-user-data-dir": [('"--no-first-run", "--user-data-dir=" + profile,', '"--no-first-run",')],
    "network-not-blocked": [('"--host-resolver-rules=MAP * ~NOTFOUND", ', "")],
    "no-overwrite-guard-in-ffmpeg": [('"error", "-n", "-framerate"', '"error", "-y", "-framerate"')],
    "even-yuv420p-dropped": [('"-pix_fmt", "yuv420p", ', "")],
}
if __name__ == "__main__":
    sys.exit(r.main(SCRIPT, "test_render.py", M))
