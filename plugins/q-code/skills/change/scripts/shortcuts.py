#!/usr/bin/env python3
"""shortcuts.py - list the deliberate shortcuts marked in code (skill change).

While changing code, every deliberate shortcut is marked with a comment
  shortcut: <what was skipped and why / follow-up>
This script finds those comments, lists them, and fails when one has no real reason
(fewer than 8 characters after "shortcut:"). Read-only: writes a file only with --full.

Standard library only, Python 3.8+, no network.

What counts: a line where "shortcut:" (any case) comes after a comment starter on the same line:
  #  //  /*  --  ;  <!--  %   anywhere before it; and * ' REM  at the start of the line (after spaces).
Text after "shortcut:" loses trailing comment closers (*/ and -->) before it is measured.
Limit (best effort): the starter is only looked for in the text before "shortcut:"; it is not checked
whether that starter sits inside a string. So a string that holds a "#" and then the marker is counted;
a string that holds the marker with no starter before it is not.

Usage:
  python shortcuts.py [PATHS ...] [--exclude GLOB ...] [--json] [--full FILE] [--ui vi|en]
  PATHS      files or folders (default ".").
  --exclude  skip files whose relative path (with /) matches the glob; repeatable.
  --json     machine-readable output (capped at 30,000 characters; "truncated": true when items were cut).
  --full     write the complete report to a NEW file (an existing file is never overwritten).
  --ui       message language, en (default) or vi.

Skipped: the folders .git, node_modules, __pycache__, .venv, venv, dist, build, target, .mypy_cache,
.pytest_cache; binary files (a NUL in the first 8 KB); files over 2 MB (counted as skipped).
Text is read as UTF-8 with errors replaced.

Examples:
  python shortcuts.py src
  python shortcuts.py . --exclude "tests/*" --json
Exit code: 0 = scan done and every shortcut has a reason (any count, also 0);
           1 = at least one shortcut without a reason; 2 = the command or an input cannot be used.
"""
import argparse
import fnmatch
import json
import os
import re
import sys

OUTPUT_CAP = 30000      # most characters printed per run
MAX_LINES = 40          # default terminal output: at most this many lines
MAX_BYTES = 4000        # ... and at most this many bytes
MAX_FILE = 2 * 1024 * 1024
MIN_REASON = 8
SKIP_DIRS = {".git", "node_modules", "__pycache__", ".venv", "venv", "dist", "build", "target",
             ".mypy_cache", ".pytest_cache"}
SCRIPT = "shortcuts.py"
MARK = re.compile(r"(?<![A-Za-z0-9_])shortcut:", re.IGNORECASE)
ANYWHERE = ("#", "//", "/*", "--", ";", "<!--", "%")

MSG = {
    "en": {
        "summary": "shortcuts: {found} found in {files} file(s); {bad} without a reason; "
                   "{scanned} file(s) scanned{skipped}",
        "skipped_part": ", {k} skipped",
        "item": "{path}:{line}: {text}",
        "problem": "{path}:{line}: no reason after \"shortcut:\" (rule: every shortcut says what was skipped "
                   "and why). Fix: say what was skipped and why, e.g. \"shortcut: no retry on timeout; add when "
                   "the queue exists\"",
        "rest": "... {n} more line(s). All of them: {cmd}",
        "rest_file": "... {n} more line(s). All of them are in {path}",
        "full_written": "full report: {path}",
        "err_path": "shortcuts: {path} does not exist (rule: every PATH must exist). Fix: give an existing file or folder",
        "err_exists": "shortcuts: --full {path} already exists (rule: never overwrite a file); nothing was written. "
                      "Fix: give a new file name",
        "err_write": "shortcuts: cannot write {path}: {why} (rule: --full needs a writable new file). "
                     "Fix: give a path in an existing folder",
    },
    "vi": {
        "summary": "shortcuts: tìm thấy {found} trong {files} file; {bad} thiếu lý do; "
                   "đã quét {scanned} file{skipped}",
        "skipped_part": ", bỏ qua {k}",
        "item": "{path}:{line}: {text}",
        "problem": "{path}:{line}: thiếu lý do sau \"shortcut:\" (quy tắc: mỗi lối tắt nêu đã bỏ qua gì và vì sao). "
                   "Sửa: nêu đã bỏ qua gì và vì sao, ví dụ \"shortcut: no retry on timeout; add when the queue "
                   "exists\"",
        "rest": "... còn {n} dòng. Xem hết: {cmd}",
        "rest_file": "... còn {n} dòng. Xem hết trong {path}",
        "full_written": "báo cáo đầy đủ: {path}",
        "err_path": "shortcuts: {path} không tồn tại (quy tắc: mọi PATH phải có thật). Sửa: đưa file hoặc thư mục có thật",
        "err_exists": "shortcuts: --full {path} đã có (quy tắc: không ghi đè file); chưa ghi gì. Sửa: đặt tên file mới",
        "err_write": "shortcuts: không ghi được {path}: {why} (quy tắc: --full cần một file mới ghi được). "
                     "Sửa: đưa đường dẫn trong thư mục đã có",
    },
}


def rel_path(path):
    try:
        rel = os.path.relpath(path)
    except ValueError:
        rel = os.path.abspath(path)
    return rel.replace("\\", "/")


def norm_glob(glob):
    glob = glob.replace("\\", "/")
    return glob[2:] if glob.startswith("./") else glob


def walk(paths, globs, stats):
    """Yield (relative path, text) for every text file to scan; count scanned / skipped in stats."""
    files = []
    for top in paths:
        if os.path.isdir(top):
            for root, dirs, names in os.walk(top):
                dirs[:] = sorted(d for d in dirs if d not in SKIP_DIRS)
                for name in sorted(names):
                    files.append(os.path.join(root, name))
        else:
            files.append(top)
    seen = set()
    for path in files:
        rel = rel_path(path)
        if rel in seen or any(fnmatch.fnmatch(rel, g) for g in globs):
            continue
        seen.add(rel)
        try:
            if os.path.getsize(path) > MAX_FILE:
                stats["skipped"] += 1
                continue
            with open(path, "rb") as handle:
                data = handle.read()
        except OSError:
            stats["skipped"] += 1
            continue
        if b"\0" in data[:8192]:
            stats["skipped"] += 1
            continue
        stats["scanned"] += 1
        yield rel, data.decode("utf-8", errors="replace")


def has_starter(prefix):
    """True when a comment starter stands before 'shortcut:' (see the docstring for the limit)."""
    start = prefix.lstrip()
    if start.startswith(("*", "'")) or start.upper().startswith("REM ") or start.upper() == "REM":
        return True
    return any(tok in prefix for tok in ANYWHERE)


def find_shortcut(line):
    """Return the reason text after 'shortcut:' (may be empty), or None when the line has no shortcut comment."""
    m = MARK.search(line)
    if not m or not has_starter(line[:m.start()]):
        return None
    reason = line[m.end():].strip()
    while True:
        if reason.endswith("*/"):
            reason = reason[:-2].rstrip()
        elif reason.endswith("-->"):
            reason = reason[:-3].rstrip()
        else:
            return reason


def quote(arg):
    return '"%s"' % arg if (not arg or re.search(r"[\s\"'*?<>|&;()]", arg)) else arg


def rest_command(argv):
    return "python %s %s --full %s" % (SCRIPT, " ".join(quote(a) for a in argv), "shortcuts_full.txt")


def json_text(report, next_cmd):
    """Dump the report; drop items from the end until it fits OUTPUT_CAP."""
    items = report["items"]
    report["truncated"], report["next"] = False, None
    text = json.dumps(report, ensure_ascii=False)
    if len(text) <= OUTPUT_CAP:
        return text
    lo, hi = 0, len(items)
    while lo < hi:
        mid = (lo + hi + 1) // 2
        trial = dict(report, items=items[:mid], truncated=True, next=next_cmd)
        if len(json.dumps(trial, ensure_ascii=False)) <= OUTPUT_CAP:
            lo = mid
        else:
            hi = mid - 1
    report["items"], report["truncated"], report["next"] = items[:lo], True, next_cmd
    return json.dumps(report, ensure_ascii=False)


def text_output(t, head, item_lines, args, argv):
    """Head lines first (summary is the first), then as many item lines as fit in MAX_LINES / MAX_BYTES."""
    lines = list(head)
    size = sum(len(l.encode("utf-8")) + 1 for l in lines)
    reserve = 2 if args.full else 1
    printed = 0
    for line in item_lines:
        line = line[:300] if not line.endswith(("\"",)) else line[:400]
        need = len(line.encode("utf-8")) + 1
        if len(lines) >= MAX_LINES - reserve or size + need > MAX_BYTES - 400:
            break
        lines.append(line)
        size += need
        printed += 1
    left = len(item_lines) - printed
    if left:
        if args.full:
            lines.append(t["rest_file"].format(n=left, path=args.full))
        else:
            lines.append(t["rest"].format(n=left, cmd=rest_command(argv)))
    if args.full:
        lines.append(t["full_written"].format(path=args.full))
    return "\n".join(lines)[:OUTPUT_CAP] + "\n"


def write_new(path, text):
    with open(path, "x", encoding="utf-8", newline="\n") as handle:
        handle.write(text)


def main(argv=None):
    argv = list(sys.argv[1:] if argv is None else argv)
    for stream in (sys.stdout, sys.stderr):
        try:
            stream.reconfigure(encoding="utf-8")
        except (AttributeError, ValueError):
            pass
    ap = argparse.ArgumentParser(description="List 'shortcut:' comments and check each has a reason.")
    ap.add_argument("paths", nargs="*", metavar="PATHS", help="files or folders (default .)")
    ap.add_argument("--exclude", action="append", default=[], metavar="GLOB",
                    help="skip files whose relative path matches (repeatable)")
    ap.add_argument("--json", action="store_true", help="machine-readable output")
    ap.add_argument("--full", metavar="FILE", help="write the complete report to a new FILE")
    ap.add_argument("--ui", choices=("en", "vi"), default="en", help="message language (default en)")
    args = ap.parse_args(argv)
    t = MSG[args.ui]
    paths = args.paths or ["."]
    for path in paths:
        if not os.path.exists(path):
            sys.stderr.write(t["err_path"].format(path=path) + "\n")
            return 2
    if args.full and os.path.exists(args.full):
        sys.stderr.write(t["err_exists"].format(path=args.full) + "\n")
        return 2
    globs = [norm_glob(g) for g in args.exclude]
    stats = {"scanned": 0, "skipped": 0}
    found = []
    for rel, text in walk(paths, globs, stats):
        for number, line in enumerate(text.split("\n"), 1):
            if "shortcut:" not in line.lower():
                continue
            reason = find_shortcut(line)
            if reason is not None:
                found.append({"path": rel, "line": number, "text": ("shortcut: " + reason)[:120],
                              "has_reason": len(reason) >= MIN_REASON})
    bad = [i for i in found if not i["has_reason"]]
    good = [i for i in found if i["has_reason"]]
    files = len({i["path"] for i in found})
    skipped = t["skipped_part"].format(k=stats["skipped"]) if stats["skipped"] else ""
    summary = t["summary"].format(found=len(found), files=files, bad=len(bad), scanned=stats["scanned"],
                                  skipped=skipped)
    item_lines = [t["problem"].format(**i) for i in bad] + [t["item"].format(**i) for i in good]
    head = [summary]
    report = {"summary": summary, "result": "FAIL" if bad else "PASS",
              "counts": {"found": len(found), "files_with_shortcuts": files, "without_reason": len(bad),
                         "scanned": stats["scanned"], "skipped": stats["skipped"]},
              "items": bad + good}
    try:
        if args.full:
            if args.json:
                write_new(args.full, json.dumps(dict(report, truncated=False, next=None),
                                                ensure_ascii=False, indent=1) + "\n")
            else:
                write_new(args.full, "\n".join(head + item_lines) + "\n")
    except FileExistsError:
        sys.stderr.write(t["err_exists"].format(path=args.full) + "\n")
        return 2
    except OSError as exc:
        sys.stderr.write(t["err_write"].format(path=args.full, why=exc.strerror or exc) + "\n")
        return 2
    if args.json:
        sys.stdout.write(json_text(report, None if args.full else rest_command(argv)) + "\n")
    else:
        sys.stdout.write(text_output(t, head, item_lines, args, argv))
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
