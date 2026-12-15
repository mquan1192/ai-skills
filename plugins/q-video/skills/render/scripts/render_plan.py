#!/usr/bin/env python3
"""render_plan.py - plan, and with --run perform, "HTML scenes -> PNG frames -> MP4" with an installed Edge / Chrome (headless) + ffmpeg.

Usage: python render_plan.py SCENE.html [SCENE2.html ...] [--duration S | --durations S1,S2,...] [--fps N]
                             [--width W] [--height H] [--work DIR] [--out FILE.mp4] [--audio FILE]
                             [--browser PATH] [--ffmpeg PATH] [--no-sandbox] [--run] [--json]
  Scene contract (references/scene-contract.md): the scene draws its own state from the URL query ?t=<seconds>;
  one Chromium call takes one frame at t = frame / fps, so a scene is a pure function of time.
  Without --run the script only checks the scenes and prints the commands (the first Chromium command, how many
  more follow, the ffmpeg command); it starts nothing and writes nothing.
  --browser (alias --chrome) / --ffmpeg   program paths. Browser default: an installed Edge or Chrome (standard
                        install folders, then PATH); none found = exit code 3. ffmpeg default: PATH. Never downloaded.
  --run                 take every frame (check its PNG size), then encode; ffmpeg never overwrites (-n)
  The network is switched off for Chromium (every host name fails to resolve) and external URLs in a scene are a FAIL.
Exit code: 0 = planned / done, 1 = a scene FAIL or a command failed, 2 = bad arguments or ffmpeg missing with --run,
3 = no Edge or Chrome found.
Standard library only.
"""
import argparse
import json
import os
import pathlib
import re
import shutil
import struct
import subprocess
import sys
import tempfile

BROWSER_NAMES = ("msedge", "microsoft-edge", "google-chrome", "chrome", "chromium", "chromium-browser")
STANDARD_PATHS = (
    r"%PROGRAMFILES(X86)%\Microsoft\Edge\Application\msedge.exe",
    r"%PROGRAMFILES%\Microsoft\Edge\Application\msedge.exe",
    r"%PROGRAMFILES%\Google\Chrome\Application\chrome.exe",
    r"%PROGRAMFILES(X86)%\Google\Chrome\Application\chrome.exe",
    r"%LOCALAPPDATA%\Google\Chrome\Application\chrome.exe",
    "/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge",
    "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
    "/usr/bin/microsoft-edge", "/usr/bin/google-chrome", "/usr/bin/chromium", "/usr/bin/chromium-browser",
)
NO_BROWSER_HELP = ("no Edge or Chrome found; install Microsoft Edge or Google Chrome, or pass --browser <path of msedge.exe / chrome>"
                   " (checked: --browser, the standard install folders, PATH)")
EXTERNAL_RX = re.compile(r"""(?:\b(?:src|href|poster|action)\s*=\s*["']?\s*(?:https?:)?//|url\(\s*["']?\s*(?:https?:)?//|@import\s+(?:url\()?\s*["']?\s*(?:https?:)?//)""", re.IGNORECASE)
TIME_RX = re.compile(r"URLSearchParams|location\.(?:search|hash|href)", re.IGNORECASE)


def check_scene(path):
    """List of (level, code, message) for one scene file."""
    try:
        with open(path, "r", encoding="utf-8-sig") as handle:
            text = handle.read()
    except (OSError, UnicodeDecodeError) as exc:
        return [("FAIL", "R01", "cannot read the scene (%s); give an existing UTF-8 HTML file" % exc.__class__.__name__)]
    out = []
    if EXTERNAL_RX.search(text):
        out.append(("FAIL", "R03", "the scene loads something from the network (http:// or https:// or //host); copy the asset next to the scene and use a relative path"))
    if not TIME_RX.search(text):
        out.append(("CHECK", "R04", "the scene never reads ?t= from the URL; every frame will look the same unless the scene is static"))
    return out


def frame_plan(scenes, durations, fps):
    """List of (scene index, frame number from 1, local time in seconds)."""
    frames, n = [], 0
    for i, dur in enumerate(durations):
        for k in range(int(round(dur * fps))):
            n += 1
            frames.append((i, n, k / float(fps)))
    return frames


def chrome_argv(chrome, scene, t, n, fps, width, height, png, no_sandbox, profile):
    url = pathlib.Path(os.path.abspath(scene)).as_uri() + "?t=%.4f&frame=%d&fps=%d" % (t, n, fps)
    argv = [chrome, "--headless", "--disable-gpu", "--no-first-run", "--user-data-dir=" + profile,
            "--hide-scrollbars", "--force-device-scale-factor=1",
            "--window-size=%d,%d" % (width, height), "--virtual-time-budget=600",
            "--host-resolver-rules=MAP * ~NOTFOUND", "--screenshot=" + png]
    if no_sandbox:
        argv.insert(2, "--no-sandbox")
    return argv + [url]


def ffmpeg_argv(ffmpeg, work, fps, audio, out):
    argv = [ffmpeg, "-hide_banner", "-loglevel", "error", "-n", "-framerate", str(fps), "-i", os.path.join(work, "f_%06d.png")]
    if audio:
        argv += ["-i", audio]
    argv += ["-c:v", "libx264", "-pix_fmt", "yuv420p", "-r", str(fps)]
    if audio:
        argv += ["-c:a", "aac", "-shortest"]
    return argv + [out]


def quote(argv):
    return subprocess.list2cmdline(argv) if os.name == "nt" else " ".join(
        a if a and all(c.isalnum() or c in "-_./:=+,@%*~&?" for c in a) else "'" + a.replace("'", "'\\''") + "'" for a in argv)


def png_size(path):
    with open(path, "rb") as handle:
        head = handle.read(24)
    if head[:8] != b"\x89PNG\r\n\x1a\n":
        return None
    return struct.unpack(">II", head[16:24])


def find_program(given, names):
    if given:
        return given if os.path.isfile(given) else shutil.which(given)
    for name in names:
        found = shutil.which(name)
        if found:
            return found
    return None


def find_browser(given=None):
    """Path of an installed Edge / Chrome: --browser first, then the standard install paths, then PATH; None if none."""
    if given:
        return given if os.path.isfile(given) else shutil.which(given)
    for raw in STANDARD_PATHS:
        path = os.path.expandvars(raw)
        if "%" not in path and os.path.isfile(path):
            return path
    return find_program(None, BROWSER_NAMES)


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("scenes", nargs="+")
    ap.add_argument("--duration", type=float, default=3.0)
    ap.add_argument("--durations")
    ap.add_argument("--fps", type=int, default=30)
    ap.add_argument("--width", type=int, default=1280)
    ap.add_argument("--height", type=int, default=720)
    ap.add_argument("--work", default="render-frames")
    ap.add_argument("--out", default="video.mp4")
    ap.add_argument("--audio")
    ap.add_argument("--browser", "--chrome", dest="browser")
    ap.add_argument("--ffmpeg")
    ap.add_argument("--no-sandbox", action="store_true")
    ap.add_argument("--run", action="store_true")
    ap.add_argument("--json", action="store_true")
    args = ap.parse_args(argv)
    problems = []
    if not 1 <= args.fps <= 120:
        problems.append("--fps must be between 1 and 120")
    if args.width < 16 or args.height < 16 or args.width % 2 or args.height % 2:
        problems.append("--width and --height must be even numbers of at least 16 (H.264 yuv420p needs even sizes)")
    durations = [args.duration] * len(args.scenes)
    if args.durations:
        try:
            durations = [float(x) for x in args.durations.split(",")]
        except ValueError:
            problems.append("--durations must be numbers separated by commas, for example 3,2.5")
        if len(durations) != len(args.scenes):
            problems.append("--durations has %d value(s) for %d scene(s); give one per scene" % (len(durations), len(args.scenes)))
    if any(d <= 0 for d in durations):
        problems.append("every duration must be more than 0 seconds")
    if problems:
        print("render_plan: bad arguments: " + "; ".join(problems))
        return 2
    findings = []
    for scene in args.scenes:
        for level, code, msg in check_scene(scene):
            findings.append((level, code, scene, msg))
    fails = [f for f in findings if f[0] == "FAIL"]
    frames = frame_plan(args.scenes, durations, args.fps)
    chrome = find_browser(args.browser)
    if not chrome:
        print("render_plan: " + NO_BROWSER_HELP)
        return 3
    profile = os.path.join(tempfile.gettempdir(), "q-video-profile-NEW")
    ffmpeg = find_program(args.ffmpeg, ("ffmpeg",))
    total = sum(durations)
    head = "render_plan: %s (%d scene(s), %d frame(s), %.1f s at %d fps, %dx%d; %d FAIL, %d CHECK)" % (
        "FAIL" if fails else ("RUN" if args.run else "PLAN, nothing runs without --run"), len(args.scenes), len(frames), total,
        args.fps, args.width, args.height, len(fails), len(findings) - len(fails))
    work = os.path.abspath(args.work)
    pngs = [os.path.join(work, "f_%06d.png" % n) for _i, n, _t in frames]
    commands = [chrome_argv(chrome, args.scenes[i], t, n, args.fps, args.width, args.height, pngs[n - 1], args.no_sandbox, profile)
                for i, n, t in frames]
    final = ffmpeg_argv(ffmpeg or "<ffmpeg>", work, args.fps, args.audio, args.out)
    if args.json:
        print(json.dumps({"result": "FAIL" if fails else ("RUN" if args.run else "PLAN"), "frames": len(frames),
                          "findings": [{"level": a, "code": b, "scene": c, "message": d} for a, b, c, d in findings],
                          "chrome": chrome, "ffmpeg": ffmpeg, "first_chrome_command": commands[0] if commands else None,
                          "ffmpeg_command": final}, ensure_ascii=False))
    else:
        print(head)
        for level, code, scene, msg in findings[:20]:
            print("%s %s %s: %s" % (level, code, scene, msg))
        if commands:
            print(quote(commands[0]))
            if len(commands) > 1:
                print("# ... %d more Chromium commands, same form; ?t= and the PNG name change" % (len(commands) - 1))
        print(quote(final))
        if not ffmpeg:
            print("CHECK R05 ffmpeg not found; pass --ffmpeg <path> or put it on PATH (never downloaded by this script)")
    if fails:
        return 1
    if not args.run:
        return 0
    if not ffmpeg:
        print("render_plan: --run needs ffmpeg; see CHECK R05 above")
        return 2
    if os.path.exists(args.out):
        print("render_plan: %s already exists; choose another --out (ffmpeg never overwrites)" % args.out)
        return 1
    os.makedirs(args.work, exist_ok=True)
    profile_dir = tempfile.mkdtemp(prefix="q-video-profile-")
    try:
        return run_all(frames, commands, pngs, final, args, profile_dir, profile)
    finally:
        shutil.rmtree(profile_dir, ignore_errors=True)


def run_all(frames, commands, pngs, final, args, profile_dir, profile):
    for (i, n, _t), cmd, png in zip(frames, commands, pngs):
        cmd = ["--user-data-dir=" + profile_dir if a == "--user-data-dir=" + profile else a for a in cmd]
        try:
            code = subprocess.call(cmd, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, timeout=60)
        except subprocess.TimeoutExpired:
            print("render_plan: the browser did not finish frame %d in 60 s; try another --browser or --no-sandbox" % n)
            return 1
        if code != 0 or not os.path.isfile(png):
            print("render_plan: Chromium failed on frame %d (exit %d); try --no-sandbox if it runs as root or in a container" % (n, code))
            return 1
        size = png_size(png)
        if size != (args.width, args.height):
            print("render_plan: frame %d is %s, expected %dx%d; the window size was not honoured" % (n, "x".join(map(str, size)) if size else "not a PNG", args.width, args.height))
            return 1
    code = subprocess.call(final)
    if code != 0:
        print("render_plan: ffmpeg exited with %d" % code)
        return 1
    print("render_plan: done; %s (frames kept in %s; delete the folder when you no longer need it)" % (args.out, args.work))
    return 0


if __name__ == "__main__":
    sys.exit(main())
