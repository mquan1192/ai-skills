#!/usr/bin/env python3
"""cut_commands.py - print the ffmpeg commands for a checked cut list; runs them only with --run.

Usage: python cut_commands.py CUTLIST.txt [--out-dir DIR] [--final NAME.mp4] [--copy] [--ffmpeg PATH]
                              [--base-dir DIR] [--run] [--json]
  Reads the cut list (format: references/cutlist-format.md), refuses it when cutlist_check finds a FAIL, then prints
  one ffmpeg command per cut and one concat command. Nothing runs and nothing is written without --run.
  --copy      stream copy (fast, but a cut starts at the nearest keyframe); default re-encodes (H.264 + AAC)
  --out-dir   folder for the cut parts, concat.txt and the final file (default: cuts)
  --ffmpeg    path of ffmpeg; default: ffmpeg found on PATH. Never downloaded, never installed.
  --run       create --out-dir, write concat.txt, run the commands one by one; ffmpeg never overwrites (-n)
Exit code: 0 = printed / done, 1 = the cut list has a FAIL or an ffmpeg command failed, 2 = bad arguments or no ffmpeg.
Standard library only.
"""
import argparse
import json
import os
import shutil
import subprocess
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import cutlist_check  # noqa: E402


def quote(argv):
    return subprocess.list2cmdline(argv) if os.name == "nt" else " ".join(
        a if a and all(c.isalnum() or c in "-_./:=+,@%" for c in a) else "'" + a.replace("'", "'\\''") + "'" for a in argv)


def build(cuts, base_dir, out_dir, final, copy, ffmpeg):
    """(commands, concat_lines): each command is an argv list."""
    commands, names = [], []
    for i, cut in enumerate(cuts, 1):
        name = "cut_%03d.mp4" % i
        names.append(name)
        argv = [ffmpeg, "-hide_banner", "-loglevel", "error", "-n", "-ss", cutlist_check.format_timecode(cut["start"]), "-i",
                os.path.join(base_dir, cut["source"]), "-t", "%.3f" % (cut["end"] - cut["start"])]
        argv += ["-c", "copy", "-avoid_negative_ts", "make_zero"] if copy else ["-c:v", "libx264", "-c:a", "aac"]
        commands.append(argv + [os.path.join(out_dir, name)])
    concat = ["file '%s'" % n for n in names]
    if len(names) == 1:
        commands[0][-1] = os.path.join(out_dir, final)
        return commands, []
    commands.append([ffmpeg, "-hide_banner", "-loglevel", "error", "-n", "-f", "concat", "-safe", "0", "-i", os.path.join(out_dir, "concat.txt"),
                     "-c", "copy", os.path.join(out_dir, final)])
    return commands, concat


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("file")
    ap.add_argument("--out-dir", default="cuts")
    ap.add_argument("--final", default="final.mp4")
    ap.add_argument("--copy", action="store_true")
    ap.add_argument("--ffmpeg")
    ap.add_argument("--base-dir")
    ap.add_argument("--run", action="store_true")
    ap.add_argument("--json", action="store_true")
    args = ap.parse_args(argv)
    try:
        with open(args.file, "r", encoding="utf-8-sig") as handle:
            text = handle.read()
    except (OSError, UnicodeDecodeError) as exc:
        print("cut_commands: cannot read %s (%s); give an existing UTF-8 cut list" % (args.file, exc.__class__.__name__))
        return 2
    base = args.base_dir or os.path.dirname(os.path.abspath(args.file))
    cuts, errors = cutlist_check.parse_cutlist(text)
    findings = errors + cutlist_check.check(cuts, base)
    if any(f[0] == "FAIL" for f in findings) or not cuts:
        print("cut_commands: REFUSED (the cut list has %d FAIL); run cutlist_check.py on it and fix them first" % max(1, len(findings)))
        for f in sorted(findings, key=lambda f: f[2])[:10]:
            print("%s %s line %d: %s" % f)
        return 1
    ffmpeg = args.ffmpeg or shutil.which("ffmpeg")
    if args.run and not (ffmpeg and (os.path.isfile(ffmpeg) or shutil.which(ffmpeg))):
        print("cut_commands: ffmpeg not found; pass --ffmpeg <path> or put ffmpeg on PATH")
        return 2
    commands, concat = build(cuts, base, args.out_dir, args.final, args.copy, ffmpeg or "ffmpeg")
    mode = "stream copy" if args.copy else "re-encode H.264/AAC"
    if args.json:
        print(json.dumps({"result": "RUN" if args.run else "PLAN", "cuts": len(cuts), "mode": mode, "commands": commands,
                          "concat_txt": concat}, ensure_ascii=False))
    else:
        print("cut_commands: %s (%d cut(s), %s, %d command(s); ffmpeg %s)" % (
            "RUN" if args.run else "PLAN, nothing runs without --run", len(cuts), mode, len(commands), ffmpeg or "not found (pass --ffmpeg)"))
        for c in commands:
            print(quote(c))
        if concat:
            print("# %s/concat.txt:" % args.out_dir)
            print("\n".join("#   " + l for l in concat))
    if not args.run:
        return 0
    os.makedirs(args.out_dir, exist_ok=True)
    if concat:
        with open(os.path.join(args.out_dir, "concat.txt"), "w", encoding="utf-8", newline="\n") as handle:
            handle.write("\n".join(concat) + "\n")
    for c in commands:
        code = subprocess.call(c)
        if code != 0:
            print("cut_commands: ffmpeg exited with %d on: %s" % (code, quote(c)))
            return 1
    print("cut_commands: done; final file %s" % os.path.join(args.out_dir, args.final))
    return 0


if __name__ == "__main__":
    sys.exit(main())
