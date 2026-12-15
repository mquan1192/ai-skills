#!/usr/bin/env python3
"""log_tags.py - find leftover tagged debug logs (skill debug).

While debugging, every temporary log line carries a tag [DBG-<label>] (label 1-32 characters of
A-Z a-z 0-9 _ . -, for example H2). This script lists the lines that still carry one, so none
is left behind when the work is reported done. Read-only: writes a file only with --full.

Standard library only, Python 3.8+, no network.

Usage:
  python log_tags.py [PATHS ...] [--label LABEL] [--exclude GLOB ...] [--json] [--full FILE] [--ui vi|en]
  PATHS      files or folders (default ".").
  --label    only this label (for example H2).
  --exclude  skip files whose relative path (with /) matches the glob; repeatable.
  --json     machine-readable output (capped at 30,000 characters; "truncated": true when items were cut).
  --full     write the complete report to a NEW file (an existing file is never overwritten).
  --ui       message language, en (default) or vi.

Skipped without a message: the folders .git, node_modules, __pycache__, .venv, venv, dist, build,
target, .mypy_cache, .pytest_cache; binary files (a NUL in the first 8 KB); files over 2 MB (counted
as skipped in the summary). Text is read as UTF-8 with errors replaced.

Examples:
  python log_tags.py src
  python log_tags.py . --label H2 --exclude "tests/*"
  python log_tags.py src --json --full tags.txt
Exit code: 0 = no tagged line left; 1 = tagged lines found; 2 = the command or an input cannot be used.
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
SKIP_DIRS = {".git", "node_modules", "__pycache__", ".venv", "venv", "dist", "build", "target",
             ".mypy_cache", ".pytest_cache"}
SCRIPT = "log_tags.py"
TAG = re.compile(r"\[DBG-([A-Za-z0-9_.-]{1,32})\]")
LABEL_OK = re.compile(r"^[A-Za-z0-9_.-]{1,32}$")

MSG = {
    "en": {
        "summary_pass": "log_tags: PASS; 0 tagged line(s) in {scanned} file(s) scanned{skipped}",
        "summary_fail": "log_tags: FAIL; {lines} tagged line(s) in {files} file(s); labels {labels}; "
                        "{scanned} file(s) scanned, {skipped} skipped",
        "skipped_part": ", {k} skipped",
        "item": "{path}:{line}: [DBG-{label}] {text}",
        "fix_found": "Rule: no [DBG-<label>] tag stays when the work is done. Fix: remove these lines before "
                     "reporting done, or keep one on purpose and say why in the report",
        "rest": "... {n} more line(s). All of them: {cmd}",
        "rest_file": "... {n} more line(s). All of them are in {path}",
        "full_written": "full report: {path}",
        "err_path": "log_tags: {path} does not exist (rule: every PATH must exist). Fix: give an existing file or folder",
        "err_label": "log_tags: --label {label} is not a valid label (rule: 1-32 characters of A-Z a-z 0-9 _ . -). "
                     "Fix: use a label such as H2",
        "err_exists": "log_tags: --full {path} already exists (rule: never overwrite a file); nothing was written. "
                      "Fix: give a new file name",
        "err_write": "log_tags: cannot write {path}: {why} (rule: --full needs a writable new file). "
                     "Fix: give a path in an existing folder",
    },
    "vi": {
        "summary_pass": "log_tags: ĐẠT; 0 dòng có thẻ trong {scanned} file đã quét{skipped}",
        "summary_fail": "log_tags: KHÔNG ĐẠT; {lines} dòng có thẻ trong {files} file; nhãn {labels}; "
                        "đã quét {scanned} file, bỏ qua {skipped}",
        "skipped_part": ", bỏ qua {k}",
        "item": "{path}:{line}: [DBG-{label}] {text}",
        "fix_found": "Quy tắc: không để thẻ [DBG-<label>] khi báo xong việc. Sửa: xoá các dòng này trước khi báo xong, "
                     "hoặc giữ một dòng có chủ ý và nêu lý do trong báo cáo",
        "rest": "... còn {n} dòng. Xem hết: {cmd}",
        "rest_file": "... còn {n} dòng. Xem hết trong {path}",
        "full_written": "báo cáo đầy đủ: {path}",
        "err_path": "log_tags: {path} không tồn tại (quy tắc: mọi PATH phải có thật). Sửa: đưa file hoặc thư mục có thật",
        "err_label": "log_tags: --label {label} không phải nhãn hợp lệ (quy tắc: 1-32 ký tự A-Z a-z 0-9 _ . -). "
                     "Sửa: dùng nhãn như H2",
        "err_exists": "log_tags: --full {path} đã có (quy tắc: không ghi đè file); chưa ghi gì. Sửa: đặt tên file mới",
        "err_write": "log_tags: không ghi được {path}: {why} (quy tắc: --full cần một file mới ghi được). "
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


def quote(arg):
    return '"%s"' % arg if (not arg or re.search(r"[\s\"'*?<>|&;()]", arg)) else arg


def rest_command(argv):
    return "python %s %s --full %s" % (SCRIPT, " ".join(quote(a) for a in argv), "log_tags_full.txt")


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
        line = line[:300]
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
    ap = argparse.ArgumentParser(description="List leftover [DBG-<label>] debug log lines.")
    ap.add_argument("paths", nargs="*", metavar="PATHS", help="files or folders (default .)")
    ap.add_argument("--label", help="only this label, for example H2")
    ap.add_argument("--exclude", action="append", default=[], metavar="GLOB",
                    help="skip files whose relative path matches (repeatable)")
    ap.add_argument("--json", action="store_true", help="machine-readable output")
    ap.add_argument("--full", metavar="FILE", help="write the complete report to a new FILE")
    ap.add_argument("--ui", choices=("en", "vi"), default="en", help="message language (default en)")
    args = ap.parse_args(argv)
    t = MSG[args.ui]
    paths = args.paths or ["."]
    if args.label is not None and not LABEL_OK.match(args.label):
        sys.stderr.write(t["err_label"].format(label=args.label) + "\n")
        return 2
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
            if "[DBG-" not in line:
                continue
            labels = [m.group(1) for m in TAG.finditer(line)]
            if args.label is not None:
                labels = [x for x in labels if x == args.label]
            if labels:
                found.append({"path": rel, "line": number, "label": labels[0],
                              "text": line.strip()[:120]})
    labels = sorted({i["label"] for i in found})
    files = len({i["path"] for i in found})
    if found:
        summary = t["summary_fail"].format(lines=len(found), files=files, labels=", ".join(labels),
                                           scanned=stats["scanned"], skipped=stats["skipped"])
    else:
        skipped = t["skipped_part"].format(k=stats["skipped"]) if stats["skipped"] else ""
        summary = t["summary_pass"].format(scanned=stats["scanned"], skipped=skipped)
    item_lines = [t["item"].format(**i) for i in found]
    head = [summary] + ([t["fix_found"]] if found else [])
    report = {"summary": summary, "result": "FAIL" if found else "PASS",
              "counts": {"tagged_lines": len(found), "files_with_tags": files,
                         "scanned": stats["scanned"], "skipped": stats["skipped"]},
              "labels": labels, "items": found}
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
    return 1 if found else 0


if __name__ == "__main__":
    sys.exit(main())
