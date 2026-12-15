#!/usr/bin/env python3
"""change_set.py - list what changed between two states of a code base, for a read-only code review
(skill code). Works with git or without it. Writes nothing unless a write option is given.

Standard library only, Python 3.8+, no network, no log.

Modes (give exactly one):
  --git [REV]            compare the work tree with REV (default HEAD) with read-only git commands:
                         diff --name-status -M, diff --numstat -M, ls-files --others (untracked = added).
                         Use --root DIR for the repository (default ".").
  --dirs OLD NEW         compare two folder trees by SHA-256 (OLD = a copy of the folder before the change).
                         Text files get +added / -removed line counts, binary files are marked (binary).
  --manifest OLD NEW     compare two manifests. A manifest is (a) text lines "<sha256>  <relative path>"
                         (hash "-" = removed; blank lines and lines starting with # are ignored), (b) JSON with a
                         "files" object {path: {"sha256": ...}}, or (c) a JSON object {path: sha256}.
                         No line counts in this mode (the old content is unknown).
  --snapshot DIR         build a manifest of DIR (format a) to keep as OLD for a later --manifest run.
                         Without --write FILE it is a dry run: nothing is written.
Skipped folders: .git, node_modules, __pycache__, .venv, venv, .mypy_cache, .pytest_cache; more with
--exclude GLOB (repeatable; fnmatch on the relative path written with "/").

Other options:
  --patch FILE           (modes --git and --dirs) write a unified diff of the text files to a new FILE
  --full FILE            write the complete item list (text) to a new FILE and print its path
  --json                 machine output (the whole text is cut at 30,000 characters: "truncated": true)
  --ui vi|en             message language (default en)
Item lines: "A path (+n)", "M path (+n -m)", "D path (-m)", "R old -> new (+n -m)", "(binary)" for binary files.
Default output: a summary line first, at most 40 lines and 4 KB; "... N more line(s). All of them: <command>".

Examples:
  python change_set.py --git
  python change_set.py --git main --root repo --full list.txt
  python change_set.py --dirs before after --exclude "*.log" --patch change.diff
  python change_set.py --snapshot project --write before.manifest
  python change_set.py --manifest before.manifest after.manifest --json
Exit code: 0 = the change set has at least one file; 1 = it is empty; 2 = the command or an input cannot be used.
"""
from __future__ import annotations

import argparse
import difflib
import fnmatch
import hashlib
import json
import os
import re
import subprocess
import sys

OUTPUT_CAP = 30000   # Claude Code cuts command output near this size
LINE_CAP = 40        # default terminal output: lines
BYTE_CAP = 4096      # default terminal output: bytes
EXIT_EMPTY = 1
SKIP_DIRS = (".git", "node_modules", "__pycache__", ".venv", "venv", ".mypy_cache", ".pytest_cache")
HASH_RX = re.compile(r"^[0-9a-fA-F]{64}$")

MSG = {
    "en": {
        "summary": "change_set: {n} file(s): {a} added, {m} changed, {d} removed{r}; +{plus} -{minus} lines; source {src}",
        "summary_nocount": "change_set: {n} file(s): {a} added, {m} changed, {d} removed{r}; no line counts (old content unknown); source {src}",
        "renamed": ", {r} renamed",
        "src_git": "git {rev}",
        "src_dirs": "dirs {old} -> {new}",
        "src_manifest": "manifests {old} -> {new}",
        "rest": "... {n} more line(s). All of them: {cmd}",
        "empty": "change_set: nothing changed between A and B (rule: exit 1 = empty change set). Fix: check the base / the two folders",
        "full_written": "full list: {path}",
        "patch_written": "patch: {path}",
        "snapshot_dry": "change_set: snapshot of {n} file(s) in {dir}; dry run, nothing written. To write: {cmd}",
        "snapshot_done": "change_set: snapshot of {n} file(s) in {dir}; manifest written: {path}",
        "err_mode": "change_set: give exactly one of --git, --dirs, --manifest, --snapshot (rule: one mode). Fix: choose one mode",
        "err_opt": "change_set: {opt} cannot be used with {mode} (rule: option and mode must fit). Fix: {fix}",
        "err_exists": "change_set: {opt} {path} already exists; nothing was written (rule: never overwrite). Fix: give a new file name",
        "err_write": "change_set: cannot write {path}: {why} (rule: write only a new file). Fix: give a new file name in a folder that exists",
        "err_dir": "change_set: {path} is not a folder (rule: --dirs and --snapshot need folders). Fix: give an existing folder",
        "err_git_missing": "change_set: git is not available or {path} is not a git work tree (rule: --git needs git). Fix: use --dirs OLD NEW (a copy of the folder before the change) or --manifest OLD NEW",
        "err_git_run": "change_set: git failed: {why} (rule: --git needs a valid REV). Fix: check REV (a commit that exists) or use --dirs OLD NEW",
        "err_rev": "change_set: REV {rev} cannot start with \"-\" (rule: REV is a revision, not an option). Fix: give a branch, tag or commit",
        "err_manifest": "change_set: manifest {path}: {why} (rule: three manifest formats). Fix: use lines \"<sha256>  <path>\", or JSON {{\"files\": {{path: {{\"sha256\": ...}}}}}}, or JSON {{path: sha256}}",
    },
    "vi": {
        "summary": "change_set: {n} file: {a} thêm, {m} sửa, {d} xóa{r}; +{plus} -{minus} dòng; nguồn {src}",
        "summary_nocount": "change_set: {n} file: {a} thêm, {m} sửa, {d} xóa{r}; không đếm dòng (không có nội dung cũ); nguồn {src}",
        "renamed": ", {r} đổi tên",
        "src_git": "git {rev}",
        "src_dirs": "thư mục {old} -> {new}",
        "src_manifest": "manifest {old} -> {new}",
        "rest": "... còn {n} dòng. Xem hết: {cmd}",
        "empty": "change_set: không có gì thay đổi giữa A và B (quy tắc: exit 1 = bộ thay đổi rỗng). Sửa: kiểm tra mốc gốc / hai thư mục",
        "full_written": "danh sách đầy đủ: {path}",
        "patch_written": "bản vá: {path}",
        "snapshot_dry": "change_set: ảnh chụp {n} file trong {dir}; chạy thử, chưa ghi gì. Để ghi: {cmd}",
        "snapshot_done": "change_set: ảnh chụp {n} file trong {dir}; đã ghi manifest: {path}",
        "err_mode": "change_set: chỉ được chọn đúng một trong --git, --dirs, --manifest, --snapshot (quy tắc: một chế độ). Sửa: chọn một chế độ",
        "err_opt": "change_set: không dùng {opt} với {mode} (quy tắc: tùy chọn phải hợp chế độ). Sửa: {fix}",
        "err_exists": "change_set: {opt} {path} đã có; chưa ghi gì (quy tắc: không ghi đè). Sửa: đặt tên file mới",
        "err_write": "change_set: không ghi được {path}: {why} (quy tắc: chỉ ghi file mới). Sửa: đặt tên file mới trong thư mục có sẵn",
        "err_dir": "change_set: {path} không phải thư mục (quy tắc: --dirs và --snapshot cần thư mục). Sửa: đưa thư mục có thật",
        "err_git_missing": "change_set: không có git hoặc {path} không phải work tree của git (quy tắc: --git cần git). Sửa: dùng --dirs OLD NEW (bản sao thư mục trước khi sửa) hoặc --manifest OLD NEW",
        "err_git_run": "change_set: git báo lỗi: {why} (quy tắc: --git cần REV hợp lệ). Sửa: kiểm tra REV (một commit có thật) hoặc dùng --dirs OLD NEW",
        "err_rev": "change_set: REV {rev} không được bắt đầu bằng \"-\" (quy tắc: REV là mốc phiên bản, không phải tùy chọn). Sửa: đưa tên nhánh, tag hoặc commit",
        "err_manifest": "change_set: manifest {path}: {why} (quy tắc: ba dạng manifest). Sửa: dùng dòng \"<sha256>  <path>\", hoặc JSON {{\"files\": {{path: {{\"sha256\": ...}}}}}}, hoặc JSON {{path: sha256}}",
    },
}


class Fail(Exception):
    """A usage or input problem; the text is the full message, the exit code is 2."""


# ---------------------------------------------------------------- files


def self_path():
    """Path of this script as the user can type it from the current folder (relative when possible)."""
    full = os.path.abspath(sys.argv[0] if sys.argv and sys.argv[0] else __file__)
    try:
        full = os.path.relpath(full)
    except ValueError:  # other drive on Windows
        pass
    return full.replace("\\", "/")

def sha256_of(path):
    h = hashlib.sha256()
    with open(path, "rb") as handle:
        for chunk in iter(lambda: handle.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def text_lines(path):
    """Lines (line ends kept) of a text file, or None when the file is binary (NUL in the first 8 KB, or not UTF-8)."""
    with open(path, "rb") as handle:
        data = handle.read()
    if b"\0" in data[:8192]:
        return None
    try:
        return data.decode("utf-8").splitlines(True)
    except UnicodeDecodeError:
        return None


def count_lines(old_lines, new_lines):
    """(added, removed) line counts between two lists of lines."""
    diff = list(difflib.unified_diff(old_lines, new_lines, "", "", n=0, lineterm=""))
    added = sum(1 for l in diff[2:] if l.startswith("+"))
    removed = sum(1 for l in diff[2:] if l.startswith("-"))
    return added, removed


def scan_tree(root, excludes):
    """{relative path with "/": full path} of the files of a folder tree, without the skipped folders."""
    found = {}
    for top, dirs, files in os.walk(root):
        dirs[:] = sorted(d for d in dirs if d not in SKIP_DIRS)
        for name in files:
            full = os.path.join(top, name)
            rel = os.path.relpath(full, root).replace(os.sep, "/")
            if any(fnmatch.fnmatch(rel, g) for g in excludes):
                continue
            if os.path.isfile(full):
                found[rel] = full
    return found


def make_item(status, path, added=None, removed=None, binary=False, old=None):
    return {"status": status, "path": path, "old_path": old, "added": added, "removed": removed, "binary": binary}


def refuse_existing(opt, path, t):
    if os.path.exists(path):
        raise Fail(t["err_exists"].format(opt=opt, path=path))


def write_new(opt, path, text, t):
    try:
        with open(path, "x", encoding="utf-8", newline="\n") as handle:
            handle.write(text)
    except FileExistsError:
        raise Fail(t["err_exists"].format(opt=opt, path=path))
    except OSError as exc:
        raise Fail(t["err_write"].format(path=path, why=exc.strerror or exc))


# ---------------------------------------------------------------- modes

def diff_dirs(old, new, excludes, t):
    for d in (old, new):
        if not os.path.isdir(d):
            raise Fail(t["err_dir"].format(path=d))
    a, b = scan_tree(old, excludes), scan_tree(new, excludes)
    items = []
    for p in sorted(set(a) | set(b)):
        if p in a and p in b:
            if sha256_of(a[p]) == sha256_of(b[p]):
                continue
            la, lb = text_lines(a[p]), text_lines(b[p])
            if la is None or lb is None:
                items.append(make_item("M", p, binary=True))
            else:
                plus, minus = count_lines(la, lb)
                items.append(make_item("M", p, plus, minus))
        elif p in b:
            lb = text_lines(b[p])
            items.append(make_item("A", p, binary=True) if lb is None else make_item("A", p, len(lb), None))
        else:
            la = text_lines(a[p])
            items.append(make_item("D", p, binary=True) if la is None else make_item("D", p, None, len(la)))
    return items, a, b


def norm_path(p):
    p = p.strip().replace("\\", "/")
    while p.startswith("./"):
        p = p[2:]
    return p


def load_manifest(path, t):
    """{path: sha256 lower case}; a path with hash "-" is left out (it is removed)."""
    def bad(why):
        return Fail(t["err_manifest"].format(path=path, why=why))
    try:
        with open(path, "rb") as handle:
            raw = handle.read().decode("utf-8-sig")
    except (OSError, UnicodeDecodeError) as exc:
        raise bad(getattr(exc, "strerror", None) or "not UTF-8 text")
    pairs = []
    if raw.lstrip().startswith("{"):
        try:
            data = json.loads(raw)
        except ValueError as exc:
            raise bad("invalid JSON (%s)" % exc)
        files = data.get("files") if isinstance(data.get("files"), dict) else data
        for key, val in files.items():
            h = val.get("sha256") if isinstance(val, dict) else val
            if not isinstance(h, str):
                raise bad("no sha256 for %s" % key)
            pairs.append((key, h))
    else:
        for no, line in enumerate(raw.splitlines(), 1):
            if not line.strip() or line.lstrip().startswith("#"):
                continue
            h, sep, name = line.partition("  ")
            if not sep or not name.strip():
                raise bad("line %d is not \"<sha256>  <path>\"" % no)
            pairs.append((name, h.strip()))
    out = {}
    for name, h in pairs:
        if h == "-":
            continue
        if not HASH_RX.match(h):
            raise bad("%s: not a SHA-256 hash" % name)
        out[norm_path(name)] = h.lower()
    return out


def diff_manifests(old_path, new_path, t):
    a, b = load_manifest(old_path, t), load_manifest(new_path, t)
    items = []
    for p in sorted(set(a) | set(b)):
        if p in a and p in b:
            if a[p] != b[p]:
                items.append(make_item("M", p))
        elif p in b:
            items.append(make_item("A", p))
        else:
            items.append(make_item("D", p))
    return items


def git_run(root, args, t):
    cmd = ["git", "-c", "core.quotepath=off", "-C", root] + args
    try:
        proc = subprocess.run(cmd, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=300)
    except (OSError, subprocess.SubprocessError):
        raise Fail(t["err_git_missing"].format(path=root))
    if proc.returncode != 0:
        why = proc.stderr.decode("utf-8", "replace").strip().splitlines()
        raise Fail(t["err_git_run"].format(why=why[0] if why else "exit %d" % proc.returncode))
    return proc.stdout


def diff_git(root, rev, t):
    if rev.startswith("-"):
        raise Fail(t["err_rev"].format(rev=rev))
    try:
        proc = subprocess.run(["git", "-C", root, "rev-parse", "--is-inside-work-tree"], stdin=subprocess.DEVNULL,
                              stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=60)
        ok = proc.returncode == 0 and proc.stdout.strip() == b"true"
    except (OSError, subprocess.SubprocessError):
        ok = False
    if not ok:
        raise Fail(t["err_git_missing"].format(path=root))
    status = git_run(root, ["diff", "--no-ext-diff", "--no-textconv", "--name-status", "-M", "-z", "--relative", rev, "--"], t).decode("utf-8", "replace").split("\0")
    nums = git_run(root, ["diff", "--no-ext-diff", "--no-textconv", "--numstat", "-M", "-z", "--relative", rev, "--"], t).decode("utf-8", "replace").split("\0")
    untracked = git_run(root, ["ls-files", "--others", "--exclude-standard", "-z"], t).decode("utf-8", "replace").split("\0")
    counts = {}   # new path -> (added, removed), or None for a binary file
    i = 0
    while i < len(nums):
        parts = nums[i].split("\t", 2)
        if len(parts) < 3:
            i += 1
            continue
        if parts[2] == "":
            path, step = nums[i + 2] if i + 2 < len(nums) else "", 3
        else:
            path, step = parts[2], 1
        counts[path] = None if parts[0] == "-" else (int(parts[0]), int(parts[1]))
        i += step
    items = []
    i = 0
    while i < len(status) and status[i]:
        code = status[i][0]
        if code in "RC":
            old, new = status[i + 1], status[i + 2]
            i += 3
        else:
            old, new = None, status[i + 1]
            i += 2
        c = counts.get(new)
        plus, minus, binary = (None, None, True) if c is None else (c[0], c[1], False)
        if code in "AC":
            items.append(make_item("A", new, None if binary else plus, None, binary))
        elif code == "D":
            items.append(make_item("D", new, None, None if binary else minus, binary))
        elif code == "R":
            items.append(make_item("R", new, plus, minus, binary, old))
        else:
            items.append(make_item("M", new, plus, minus, binary))
    tracked = {it["path"] for it in items}
    for p in untracked:
        full = os.path.join(root, p)
        if p and p not in tracked and os.path.isfile(full):
            lines = text_lines(full)
            items.append(make_item("A", p, binary=True) if lines is None else make_item("A", p, len(lines), None))
    return items


def snapshot_lines(directory, excludes, t):
    if not os.path.isdir(directory):
        raise Fail(t["err_dir"].format(path=directory))
    tree = scan_tree(directory, excludes)
    return ["%s  %s" % (sha256_of(tree[p]), p) for p in sorted(tree)]


# ---------------------------------------------------------------- patch

def unified(old_lines, new_lines, path, added=False, removed=False):
    head_a = "/dev/null" if added else "a/" + path
    head_b = "/dev/null" if removed else "b/" + path
    out = []
    for line in difflib.unified_diff(old_lines, new_lines, head_a, head_b, lineterm="\n"):
        if not line.endswith("\n"):
            line += "\n\\ No newline at end of file\n"
        out.append(line)
    return "".join(out)


def patch_dirs(items, a, b):
    parts = []
    for it in items:
        p = it["path"]
        if it["binary"]:
            parts.append("Binary file %s changed\n" % p)
            continue
        la = text_lines(a[p]) if p in a else []
        lb = text_lines(b[p]) if p in b else []
        parts.append("diff --change_set a/%s b/%s\n" % (p, p) + unified(la, lb, p, added=p not in a, removed=p not in b))
    return "".join(parts)


def patch_git(root, rev, items, t):
    raw = git_run(root, ["diff", "--no-ext-diff", "--no-textconv", "-M", "--no-color", "--relative", rev, "--"], t).decode("utf-8", "replace")
    out = []
    for line in raw.splitlines(True):
        m = re.match(r"^Binary files (.+) and (.+) differ$", line.rstrip("\r\n"))
        if m:
            name = m.group(2) if m.group(2) != "/dev/null" else m.group(1)
            line = "Binary file %s changed\n" % (name[2:] if name.startswith(("a/", "b/")) else name)
        out.append(line)
    text = "".join(out)
    for it in items:
        if it["status"] != "A" or ("b/%s\n" % it["path"]) in raw:
            continue
        if it["binary"]:
            text += "Binary file %s changed\n" % it["path"]
            continue
        lines = text_lines(os.path.join(root, it["path"]))
        if lines is not None:
            text += "diff --change_set a/%s b/%s\n" % (it["path"], it["path"]) + unified([], lines, it["path"], added=True)
    return text


# ---------------------------------------------------------------- output

def item_line(it):
    if it["binary"]:
        counts = "(binary)"
    elif it["added"] is not None and it["removed"] is not None:
        counts = "(+%d -%d)" % (it["added"], it["removed"])
    elif it["added"] is not None:
        counts = "(+%d)" % it["added"]
    elif it["removed"] is not None:
        counts = "(-%d)" % it["removed"]
    else:
        counts = ""
    name = "%s -> %s" % (it["old_path"], it["path"]) if it["status"] == "R" else it["path"]
    return ("%s %s %s" % (it["status"], name, counts)) if counts else ("%s %s" % (it["status"], name))


def quote(arg):
    return '"%s"' % arg.replace('"', '\\"') if re.search(r"[\s\"']", arg) else arg


def summarize(items, src, counted, t):
    def n(s):
        return sum(1 for i in items if i["status"] == s)
    ren = t["renamed"].format(r=n("R")) if n("R") else ""
    key = "summary" if counted else "summary_nocount"
    return t[key].format(n=len(items), a=n("A"), m=n("M"), d=n("D"), r=ren, src=src,
                         plus=sum(i["added"] or 0 for i in items), minus=sum(i["removed"] or 0 for i in items))


def size_of(lines):
    return sum(len(l.encode("utf-8")) + 1 for l in lines)


def render_text(summary, items, t, cmd, tail):
    lines = [item_line(i) for i in items]
    head = [summary]
    if len(head) + len(lines) + len(tail) <= LINE_CAP and size_of(head + lines + tail) <= BYTE_CAP:
        return head + lines + tail
    reserve = [t["rest"].format(n=len(lines), cmd=cmd)] + tail
    shown = []
    while len(shown) < len(lines):
        if len(head) + len(shown) + 1 + len(reserve) > LINE_CAP:
            break
        if size_of(head + shown + [lines[len(shown)]] + reserve) > BYTE_CAP:
            break
        shown.append(lines[len(shown)])
    return head + shown + [t["rest"].format(n=len(lines) - len(shown), cmd=cmd)] + tail


def render_json(summary, mode, items, extra):
    files = [dict(i) for i in items]
    data = {"summary": summary, "mode": mode, "total_files": len(items), "truncated": False, "files": files}
    data.update(extra)
    dump = lambda: json.dumps(data, ensure_ascii=False, separators=(",", ":"))
    limit = OUTPUT_CAP - 2   # room for the line end that print adds (two characters on Windows)
    text = dump()
    while len(text) > limit and files:
        data["truncated"] = True
        drop = max(1, (len(text) - limit) // max(1, len(text) // len(files)))
        del files[-drop:]
        text = dump()
    return text


# ---------------------------------------------------------------- main

class Parser(argparse.ArgumentParser):
    def error(self, message):
        self.exit(2, "change_set: %s (rule: command line). Fix: run with --help to see the options\n" % message)


def build_parser():
    ap = Parser(description="List what changed between two states of a code base (git or folders).")
    ap.add_argument("--git", nargs="?", const="HEAD", default=None, metavar="REV", help="compare the work tree with REV (default HEAD)")
    ap.add_argument("--root", default=".", help="repository folder for --git (default .)")
    ap.add_argument("--dirs", nargs=2, metavar=("OLD", "NEW"), help="compare two folders")
    ap.add_argument("--manifest", nargs=2, metavar=("OLD", "NEW"), help="compare two manifests")
    ap.add_argument("--snapshot", metavar="DIR", help="build a manifest of DIR (dry run without --write)")
    ap.add_argument("--write", metavar="FILE", help="with --snapshot: write the manifest to a new FILE")
    ap.add_argument("--exclude", action="append", default=[], metavar="GLOB", help="skip files matching GLOB (repeatable)")
    ap.add_argument("--patch", metavar="FILE", help="write a unified diff to a new FILE (--git, --dirs)")
    ap.add_argument("--full", metavar="FILE", help="write the complete item list to a new FILE")
    ap.add_argument("--json", action="store_true", help="machine-readable output")
    ap.add_argument("--ui", choices=("en", "vi"), default="en", help="message language (default en)")
    return ap


def run(args, argv, t):
    chosen = [m for m, on in (("git", args.git is not None), ("dirs", bool(args.dirs)),
                              ("manifest", bool(args.manifest)), ("snapshot", args.snapshot is not None)) if on]
    if len(chosen) != 1:
        raise Fail(t["err_mode"])
    mode = chosen[0]
    if args.patch and mode not in ("git", "dirs"):
        raise Fail(t["err_opt"].format(opt="--patch", mode="--" + mode, fix="use --patch only with --git or --dirs"))
    if args.write and mode != "snapshot":
        raise Fail(t["err_opt"].format(opt="--write", mode="--" + mode, fix="use --write only with --snapshot"))
    if args.full and mode == "snapshot":
        raise Fail(t["err_opt"].format(opt="--full", mode="--snapshot", fix="use --write FILE to keep the manifest"))
    for opt, path in (("--full", args.full), ("--patch", args.patch), ("--write", args.write)):
        if path:
            refuse_existing(opt, path, t)

    if mode == "snapshot":
        rows = snapshot_lines(args.snapshot, args.exclude, t)
        if args.write is None:
            cmd = "python " + quote(self_path()) + " " + " ".join(quote(a) for a in argv) + " --write manifest.txt"
            print(t["snapshot_dry"].format(n=len(rows), dir=args.snapshot, cmd=cmd))
        else:
            write_new("--write", args.write, "".join(r + "\n" for r in rows), t)
            print(t["snapshot_done"].format(n=len(rows), dir=args.snapshot, path=args.write))
        return 0

    a = b = None
    counted = True
    if mode == "git":
        items = diff_git(args.root, args.git, t)
        src = t["src_git"].format(rev=args.git)
    elif mode == "dirs":
        items, a, b = diff_dirs(args.dirs[0], args.dirs[1], args.exclude, t)
        src = t["src_dirs"].format(old=args.dirs[0], new=args.dirs[1])
    else:
        items = diff_manifests(args.manifest[0], args.manifest[1], t)
        src = t["src_manifest"].format(old=args.manifest[0], new=args.manifest[1])
        counted = False
    if not items:
        sys.stderr.write(t["empty"] + "\n")
        return EXIT_EMPTY
    items.sort(key=lambda i: i["path"])
    summary = summarize(items, src, counted, t)

    extra = {}
    notes = []
    if args.patch:
        text = patch_git(args.root, args.git, items, t) if mode == "git" else patch_dirs(items, a, b)
        write_new("--patch", args.patch, text, t)
        extra["patch_file"] = args.patch
        notes.append(t["patch_written"].format(path=args.patch))
    if args.full:
        write_new("--full", args.full, "\n".join([summary] + [item_line(i) for i in items]) + "\n", t)
        extra["full_file"] = args.full
        notes.append(t["full_written"].format(path=args.full))
        cmd = args.full
    else:
        cmd = "python " + quote(self_path()) + " " + " ".join(quote(x) for x in argv) + " --full change_set_full.txt"
    if args.json:
        out = render_json(summary, mode, items, extra)
        for n in notes:
            sys.stderr.write(n + "\n")
    else:
        out = "\n".join(render_text(summary, items, t, cmd, notes))
    print(out[:OUTPUT_CAP])
    return 0


def main(argv=None):
    argv = list(sys.argv[1:] if argv is None else argv)
    for stream in (sys.stdout, sys.stderr):
        try:
            stream.reconfigure(encoding="utf-8")
        except (AttributeError, ValueError):
            pass
    args = build_parser().parse_args(argv)
    t = MSG[args.ui]
    try:
        return run(args, argv, t)
    except Fail as exc:
        sys.stderr.write("%s\n" % exc)
        return 2


if __name__ == "__main__":
    sys.exit(main())
