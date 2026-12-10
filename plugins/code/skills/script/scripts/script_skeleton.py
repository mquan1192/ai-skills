#!/usr/bin/env python3
"""script_skeleton.py - start a small Python script that follows the script contract, and check one (skill tool).

The contract (7 points) for a helper script:
  1 first output line is the summary, starting "<script name>: "; default output at most 40 lines and
    4 KB; cut items print "... N more line(s). All of them: <command with --full FILE>"
  2 --json (capped at 30,000 characters; "truncated": true when items were cut)
  3 exit 0 = pass, 1 = check failed, 2 = command or input unusable; no flag loosens the result
  4 every error names the rule and ends with "Fix: ..."
  5 a writing command is a dry run by default (--apply writes) and never overwrites a file
  6 --ui vi|en with the same message keys in both languages
  7 never more than 30,000 characters printed per run

Standard library only, Python 3.8+, no network.

Usage:
  python script_skeleton.py new NAME.py --kind read|write [--out DIR] [--apply] [--json] [--ui vi|en]
  python script_skeleton.py check SCRIPT.py [--json] [--full FILE] [--ui vi|en]

new     renders a skeleton that already follows the contract and RUNS (its placeholder work counts the
        lines of the text files it is given). NAME must match ^[a-z][a-z0-9_]*\\.py$. Without --apply it is
        a dry run: nothing is written. With --apply it writes DIR/NAME.py (default DIR is the current
        folder) and refuses to overwrite an existing file. --kind write adds --output FILE and --apply
        to the generated script (dry run by default).
check   static check of a Python script against the contract (it never runs the script):
          C1 output cap       OUTPUT_CAP, 30000 or 30_000 appears
          C2 --json           a "--json" option
          C3 exit code        a non-zero exit path (sys.exit / exit / SystemExit with a non-zero value or a variable)
          C4 Fix: hint        some message contains "Fix:"
          C5 dry run          a script that writes or deletes files has "--dry-run" or "--apply".
                              Exempt: a script whose only writes are open(..., "x") of a --full report file.
          C6 --full / more    a "--full" option or a "more" hint (warning only, does not fail)
        Limits: other languages are not read (check them by hand against the 7 points); a docstring does not count.

Examples:
  python script_skeleton.py new order_check.py --kind read --out tools
  python script_skeleton.py new stock_report.py --kind write --out tools --apply
  python script_skeleton.py check tools/order_check.py
Exit code: 0 = pass; 1 = a rule failed; 2 = the command or an input cannot be used.
"""
import argparse
import ast
import json
import os
import re
import sys

OUTPUT_CAP = 30000      # most characters printed per run
MAX_LINES = 40          # summary lines limit of the skeleton
NAME_RX = re.compile(r"^[a-z][a-z0-9_]*\.py$")
SCRIPT = "script_skeleton.py"

MSG = {
    "en": {
        "dry_run": "script_skeleton: dry run; would write {path} ({n} lines). To write: {cmd}",
        "written": "script_skeleton: wrote {path} ({n} lines)",
        "check_summary": "script_skeleton check: {result}; {failed} of 5 rule(s) failed; {warn}; {path}",
        "warn_one": "1 warning",
        "warn_many": "{n} warnings",
        "pass_line": "PASS {id} {name}",
        "c1_name": "output cap", "c2_name": "--json", "c3_name": "exit code",
        "c4_name": "Fix: hint", "c5_name": "dry run", "c6_name": "--full / more",
        "c1_fail": "FAIL C1 output cap: no OUTPUT_CAP or 30000 limit on printed output. Fix: define "
                   "OUTPUT_CAP = 30000 and cut printed output and --json items to it",
        "c2_fail": "FAIL C2 --json: no --json option. Fix: add a --json option that prints one JSON object "
                   "capped at OUTPUT_CAP",
        "c3_fail": "FAIL C3 exit code: no non-zero exit path. Fix: exit 1 when the check fails and 2 when the "
                   "input is unusable (sys.exit(code))",
        "c4_fail": "FAIL C4 Fix: hint: no message contains the text for the fix. Fix: end every error message "
                   "with \"Fix: <what to do>\"",
        "c5_fail": "FAIL C5 dry run: the script writes or deletes files but has no --dry-run or --apply option. "
                   "Fix: make writing a dry run by default and write only with --apply",
        "c6_warn": "WARN C6 --full / more: no --full option and no \"more\" hint. Fix (optional): add --full FILE "
                   "and print \"... N more line(s). All of them: <command>\" when output is cut",
        "full_written": "full report: {path}",
        "err_name": "script_skeleton: NAME {name} is not allowed (rule: NAME matches ^[a-z][a-z0-9_]*\\.py$). "
                    "Fix: use a name such as order_check.py",
        "err_exists": "script_skeleton: {path} already exists (rule: never overwrite a file); nothing was written. "
                      "Fix: give a new NAME or --out folder",
        "err_write": "script_skeleton: cannot write {path}: {why} (rule: the target must be writable). "
                     "Fix: give an --out folder you can write to",
        "err_not_py": "script_skeleton: {path} is not a Python file (rule: check reads .py only). "
                      "Fix: check other languages by hand against the 7 contract points",
        "err_read": "script_skeleton: cannot read {path}: {why} (rule: the script must be readable). "
                    "Fix: give an existing readable .py file",
        "err_syntax": "script_skeleton: {path} has a syntax error at line {line}: {why} (rule: check needs valid "
                      "Python). Fix: correct the syntax, or check other languages by hand against the 7 contract points",
        "err_full_exists": "script_skeleton: --full {path} already exists (rule: never overwrite a file); nothing "
                           "was written. Fix: give a new file name",
    },
    "vi": {
        "dry_run": "script_skeleton: chạy thử; sẽ ghi {path} ({n} dòng). Để ghi: {cmd}",
        "written": "script_skeleton: đã ghi {path} ({n} dòng)",
        "check_summary": "script_skeleton check: {result}; {failed} trên 5 quy tắc không đạt; {warn}; {path}",
        "warn_one": "1 cảnh báo",
        "warn_many": "{n} cảnh báo",
        "pass_line": "ĐẠT {id} {name}",
        "c1_name": "giới hạn output", "c2_name": "--json", "c3_name": "mã thoát",
        "c4_name": "gợi ý Fix:", "c5_name": "chạy thử", "c6_name": "--full / more",
        "c1_fail": "LỖI C1 giới hạn output: không có OUTPUT_CAP hay giới hạn 30000 cho output. Sửa: khai báo "
                   "OUTPUT_CAP = 30000 và cắt output cùng mục --json theo mức đó",
        "c2_fail": "LỖI C2 --json: thiếu tuỳ chọn --json. Sửa: thêm --json in một đối tượng JSON, cắt ở OUTPUT_CAP",
        "c3_fail": "LỖI C3 mã thoát: không có đường thoát khác 0. Sửa: thoát 1 khi kiểm tra không đạt và 2 khi "
                   "đầu vào không dùng được (sys.exit(code))",
        "c4_fail": "LỖI C4 gợi ý Fix:: không thông báo nào có chữ chỉ cách sửa. Sửa: kết thúc mỗi thông báo lỗi "
                   "bằng \"Fix: <việc cần làm>\"",
        "c5_fail": "LỖI C5 chạy thử: script ghi hoặc xoá file nhưng không có --dry-run hay --apply. "
                   "Sửa: mặc định chỉ chạy thử, chỉ ghi khi có --apply",
        "c6_warn": "CẢNH BÁO C6 --full / more: không có --full và không có gợi ý \"more\". Sửa (tuỳ chọn): thêm "
                   "--full FILE và in \"... N more line(s). All of them: <lệnh>\" khi output bị cắt",
        "full_written": "báo cáo đầy đủ: {path}",
        "err_name": "script_skeleton: NAME {name} không được dùng (quy tắc: NAME khớp ^[a-z][a-z0-9_]*\\.py$). "
                    "Sửa: dùng tên như order_check.py",
        "err_exists": "script_skeleton: {path} đã có (quy tắc: không ghi đè file); chưa ghi gì. "
                      "Sửa: đặt NAME hoặc thư mục --out khác",
        "err_write": "script_skeleton: không ghi được {path}: {why} (quy tắc: đích phải ghi được). "
                     "Sửa: đưa thư mục --out có quyền ghi",
        "err_not_py": "script_skeleton: {path} không phải file Python (quy tắc: check chỉ đọc .py). "
                      "Sửa: kiểm ngôn ngữ khác bằng tay theo 7 điểm của hợp đồng",
        "err_read": "script_skeleton: không đọc được {path}: {why} (quy tắc: script phải đọc được). "
                    "Sửa: đưa file .py có thật và đọc được",
        "err_syntax": "script_skeleton: {path} lỗi cú pháp ở dòng {line}: {why} (quy tắc: check cần Python hợp lệ). "
                      "Sửa: sửa cú pháp, hoặc kiểm ngôn ngữ khác bằng tay theo 7 điểm của hợp đồng",
        "err_full_exists": "script_skeleton: --full {path} đã có (quy tắc: không ghi đè file); chưa ghi gì. "
                           "Sửa: đặt tên file mới",
    },
}

def fail(t, key, **kw):
    """Print an error (every error names the rule and ends with 'Fix: ...') and return exit code 2."""
    sys.stderr.write(t[key].format(**kw) + "\n")
    return 2


def write_new(path, text):
    """Write a NEW file; an existing file raises FileExistsError (never overwrite)."""
    with open(path, "x", encoding="utf-8", newline="\n") as handle:
        handle.write(text)


# --------------------------------------------------------------------------------------------------
# The skeleton. Markers @@X@@ on their own line are replaced (or removed) by render().
# --------------------------------------------------------------------------------------------------
TEMPLATE = r'''#!/usr/bin/env python3
"""@@NAME@@ - TODO: one line that says what this script does.

Standard library only, Python 3.8+, no network.

Usage:
  python @@NAME@@ [PATHS ...] [--json] [--full FILE] [--ui vi|en]@@USAGE_W@@
  PATHS    files or folders (default "."); binary files and files over 2 MB are skipped.
  --json   machine-readable output (capped at 30,000 characters; "truncated": true when items were cut).
  --full   write the complete report to a NEW file (an existing file is never overwritten).
  --ui     message language, en (default) or vi.
@@DOC_W@@
Examples:
  python @@NAME@@ notes.txt
  python @@NAME@@ . --json
Exit code: 0 = pass; 1 = the check failed; 2 = the command or an input cannot be used.
"""
import argparse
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
SCRIPT = "@@NAME@@"

MSG = {
    "en": {
        "summary": "@@STEM@@: {result}; {items} item(s) from {files} file(s)",
        "item": "{path}: {text}",
        "rest": "... {n} more line(s). All of them: {cmd}",
        "rest_file": "... {n} more line(s). All of them are in {path}",
        "full_written": "full report: {path}",
        "err_path": "@@STEM@@: {path} does not exist (rule: every PATH must exist). Fix: give an existing file or folder",
        "err_exists": "@@STEM@@: {path} already exists (rule: never overwrite a file); nothing was written. "
                      "Fix: give a new file name",
        "err_write": "@@STEM@@: cannot write {path}: {why} (rule: the target must be a writable new file). "
                     "Fix: give a path in an existing folder",
@@MSG_W_EN@@
    },
    "vi": {
        "summary": "@@STEM@@: {result}; {items} mục từ {files} file",
        "item": "{path}: {text}",
        "rest": "... còn {n} dòng. Xem hết: {cmd}",
        "rest_file": "... còn {n} dòng. Xem hết trong {path}",
        "full_written": "báo cáo đầy đủ: {path}",
        "err_path": "@@STEM@@: {path} không tồn tại (quy tắc: mọi PATH phải có thật). Sửa: đưa file hoặc thư mục có thật",
        "err_exists": "@@STEM@@: {path} đã có (quy tắc: không ghi đè file); chưa ghi gì. Sửa: đặt tên file mới",
        "err_write": "@@STEM@@: không ghi được {path}: {why} (quy tắc: đích phải là file mới ghi được). "
                     "Sửa: đưa đường dẫn trong thư mục đã có",
@@MSG_W_VI@@
    },
}


def fail(t, key, **kw):
    """Print an error (every error names the rule and ends with 'Fix: ...') and return exit code 2."""
    sys.stderr.write(t[key].format(**kw) + "\n")
    return 2


def read_files(paths):
    """Yield (path, text) for every text file under PATHS."""
    files = []
    for top in paths:
        if os.path.isdir(top):
            for root, dirs, names in os.walk(top):
                dirs[:] = sorted(d for d in dirs if d not in SKIP_DIRS)
                files.extend(os.path.join(root, n) for n in sorted(names))
        else:
            files.append(top)
    for path in files:
        try:
            if os.path.getsize(path) > MAX_FILE:
                continue
            with open(path, "rb") as handle:
                data = handle.read()
        except OSError:
            continue
        if b"\0" in data[:8192]:
            continue
        yield path.replace("\\", "/"), data.decode("utf-8", errors="replace")


def work(files):
    """TODO: the real work goes here.

    files = list of (path, text). Return a list of items {"path", "text", "problem"}.
    One item with "problem": True makes the run FAIL (exit 1). The default only counts lines.
    """
    return [{"path": p, "text": "%d line(s)" % len(t.splitlines()), "problem": False} for p, t in files]


def quote(arg):
    return '"%s"' % arg if (not arg or re.search(r"[\s\"'*?<>|&;()]", arg)) else arg


def rest_command(argv):
    return "python %s %s --full %s" % (SCRIPT, " ".join(quote(a) for a in argv), "@@STEM@@_full.txt")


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
    """Head lines first (the summary is the first), then as many items as fit in MAX_LINES / MAX_BYTES."""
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
    """Write a NEW file; an existing file raises FileExistsError (never overwrite)."""
    with open(path, "x", encoding="utf-8", newline="\n") as handle:
        handle.write(text)


def main(argv=None):
    argv = list(sys.argv[1:] if argv is None else argv)
    for stream in (sys.stdout, sys.stderr):
        try:
            stream.reconfigure(encoding="utf-8")
        except (AttributeError, ValueError):
            pass
    ap = argparse.ArgumentParser(description="TODO: one line that says what this script does.")
    ap.add_argument("paths", nargs="*", metavar="PATHS", help="files or folders (default .)")
    ap.add_argument("--json", action="store_true", help="machine-readable output")
    ap.add_argument("--full", metavar="FILE", help="write the complete report to a new FILE")
    ap.add_argument("--ui", choices=("en", "vi"), default="en", help="message language (default en)")
@@ARG_W@@
    args = ap.parse_args(argv)
    t = MSG[args.ui]
    paths = args.paths or ["."]
    for path in paths:
        if not os.path.exists(path):
            return fail(t, "err_path", path=path)
    if args.full and os.path.exists(args.full):
        return fail(t, "err_exists", path=args.full)
@@PRE_W@@
    files = list(read_files(paths))
    items = work(files)
    failed = any(i["problem"] for i in items)
    summary = t["summary"].format(result="FAIL" if failed else "PASS", items=len(items), files=len(files))
    item_lines = [t["item"].format(**i) for i in items]
    head = [summary]
@@APPLY_W@@
    report = {"summary": summary, "result": "FAIL" if failed else "PASS", "items": items}
    try:
        if args.full:
            if args.json:
                write_new(args.full, json.dumps(dict(report, truncated=False, next=None),
                                                ensure_ascii=False, indent=1) + "\n")
            else:
                write_new(args.full, "\n".join(head + item_lines) + "\n")
    except FileExistsError:
        return fail(t, "err_exists", path=args.full)
    except OSError as exc:
        return fail(t, "err_write", path=args.full, why=exc.strerror or exc)
    if args.json:
        sys.stdout.write(json_text(report, None if args.full else rest_command(argv)) + "\n")
    else:
        sys.stdout.write(text_output(t, head, item_lines, args, argv))
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
'''

W_USAGE = " [--output FILE] [--apply]"
W_DOC = ("  --output file to write (default @@STEM@@_result.txt); an existing file is never overwritten.\n"
         "  --apply  write the file; without it the run is a dry run that writes nothing.\n")
W_MSG_EN = ('        "dry_run": "@@STEM@@: dry run; would write {target} ({n} lines). To write: {cmd}",\n'
            '        "written": "@@STEM@@: wrote {target} ({n} lines)",\n'
            '        "err_target": "@@STEM@@: {path} already exists (rule: never overwrite a file); nothing was written. "\n'
            '                      "Fix: give a new --output file name",')
W_MSG_VI = ('        "dry_run": "@@STEM@@: chạy thử; sẽ ghi {target} ({n} dòng). Để ghi: {cmd}",\n'
            '        "written": "@@STEM@@: đã ghi {target} ({n} dòng)",\n'
            '        "err_target": "@@STEM@@: {path} đã có (quy tắc: không ghi đè file); chưa ghi gì. "\n'
            '                      "Sửa: đặt tên --output mới",')
W_ARG = ('    ap.add_argument("--output", metavar="FILE", default="@@STEM@@_result.txt",\n'
         '                    help="file to write with --apply (default @@STEM@@_result.txt)")\n'
         '    ap.add_argument("--apply", action="store_true", help="write the file (default: dry run)")')
W_PRE = ('    if os.path.exists(args.output):\n'
         '        return fail(t, "err_target", path=args.output)')
W_APPLY = ('    content = "\\n".join(item_lines) + "\\n"\n'
           '    if args.apply:\n'
           '        try:\n'
           '            write_new(args.output, content)\n'
           '        except FileExistsError:\n'
           '            return fail(t, "err_target", path=args.output)\n'
           '        except OSError as exc:\n'
           '            return fail(t, "err_write", path=args.output, why=exc.strerror or exc)\n'
           '        head.append(t["written"].format(target=args.output, n=len(content.splitlines())))\n'
           '    else:\n'
           '        cmd = "python %s %s --apply" % (SCRIPT, " ".join(quote(a) for a in argv))\n'
           '        head.append(t["dry_run"].format(target=args.output, n=len(content.splitlines()), cmd=cmd))')


def render(name, kind):
    """Return the skeleton text for NAME (like order_check.py) and kind read|write."""
    stem = name[:-3]
    parts = {"USAGE_W": W_USAGE, "DOC_W": W_DOC, "MSG_W_EN": W_MSG_EN, "MSG_W_VI": W_MSG_VI,
             "ARG_W": W_ARG, "PRE_W": W_PRE, "APPLY_W": W_APPLY}
    text = TEMPLATE
    for key, value in parts.items():
        mark = "@@%s@@" % key
        if key == "USAGE_W":
            text = text.replace(mark, value if kind == "write" else "")
        elif kind == "write":
            text = text.replace(mark + "\n", value + "\n")
        else:
            text = text.replace(mark + "\n", "")
    return text.replace("@@NAME@@", name).replace("@@STEM@@", stem)


# --------------------------------------------------------------------------------------------------
# check
# --------------------------------------------------------------------------------------------------
MORE_HINT = re.compile(r"\bmore\b.{0,20}\b(line|item|result|row)|\{[a-z_]*\}\s+more\b", re.IGNORECASE)
WRITE_ATTRS = {"write_text", "write_bytes", "unlink", "rmtree", "move", "rename", "remove"}


def _docstring_ids(tree):
    ids = set()
    for node in ast.walk(tree):
        if isinstance(node, (ast.Module, ast.FunctionDef, ast.AsyncFunctionDef, ast.ClassDef)):
            body = node.body
            if body and isinstance(body[0], ast.Expr) and isinstance(body[0].value, ast.Constant) \
                    and isinstance(body[0].value.value, str):
                ids.add(id(body[0].value))
    return ids


def _open_mode(call):
    mode = None
    args = call.args
    if isinstance(call.func, ast.Attribute):      # Path(...).open("w")
        if args and isinstance(args[0], ast.Constant):
            mode = args[0].value
    elif len(args) > 1 and isinstance(args[1], ast.Constant):
        mode = args[1].value
    for kw in call.keywords:
        if kw.arg == "mode" and isinstance(kw.value, ast.Constant):
            mode = kw.value.value
    return mode if isinstance(mode, str) else None


def analyse(source):
    """Return a dict of facts about the script: strings, exits, writes."""
    tree = ast.parse(source)
    skip = _docstring_ids(tree)
    consts = [n.value for n in ast.walk(tree)
              if isinstance(n, ast.Constant) and isinstance(n.value, str) and id(n) not in skip]
    nonzero_exit = False
    writes = []                                    # list of mode strings; "" for non-open writers
    for node in ast.walk(tree):
        if not isinstance(node, ast.Call):
            continue
        func = node.func
        name = func.id if isinstance(func, ast.Name) else None
        attr = func.attr if isinstance(func, ast.Attribute) else None
        owner = func.value.id if isinstance(func, ast.Attribute) and isinstance(func.value, ast.Name) else None
        if name in ("exit", "quit", "SystemExit") or (owner == "sys" and attr == "exit"):
            if node.args:
                arg = node.args[0]
                if not isinstance(arg, ast.Constant) or arg.value not in (0, None, False):
                    nonzero_exit = True
        if name == "open" or attr == "open":
            mode = _open_mode(node)
            if mode and any(c in mode for c in "wax"):
                writes.append(mode)
        elif attr in WRITE_ATTRS and (attr in ("write_text", "write_bytes", "unlink")
                                      or owner in ("os", "shutil")):
            writes.append("")
    return {"consts": consts, "nonzero_exit": nonzero_exit, "writes": writes}


def run_rules(source):
    """Return a list of (id, status, key) with status PASS / FAIL / WARN."""
    facts = analyse(source)
    consts = facts["consts"]
    has = lambda flag: flag in consts               # noqa: E731
    rules = []
    rules.append(("C1", "PASS" if re.search(r"OUTPUT_CAP|30000|30_000", source) else "FAIL", "c1"))
    rules.append(("C2", "PASS" if has("--json") else "FAIL", "c2"))
    rules.append(("C3", "PASS" if facts["nonzero_exit"] else "FAIL", "c3"))
    rules.append(("C4", "PASS" if any("Fix:" in c for c in consts) else "FAIL", "c4"))
    writes = facts["writes"]
    only_report = bool(writes) and all(m and "x" in m for m in writes) and has("--full")
    ok5 = (not writes) or only_report or has("--dry-run") or has("--apply")
    rules.append(("C5", "PASS" if ok5 else "FAIL", "c5"))
    ok6 = has("--full") or any(MORE_HINT.search(c) for c in consts)
    rules.append(("C6", "PASS" if ok6 else "WARN", "c6"))
    return rules


def cmd_check(args, t):
    path = args.script
    if not path.lower().endswith(".py"):
        return fail(t, "err_not_py", path=path)
    if args.full and os.path.exists(args.full):
        return fail(t, "err_full_exists", path=args.full)
    try:
        with open(path, "rb") as handle:
            source = handle.read().decode("utf-8", errors="replace")
    except OSError as exc:
        return fail(t, "err_read", path=path, why=exc.strerror or exc)
    try:
        rules = run_rules(source)
    except SyntaxError as exc:
        return fail(t, "err_syntax", path=path, line=exc.lineno or 0, why=exc.msg)
    failed = sum(1 for r in rules if r[1] == "FAIL")
    warns = sum(1 for r in rules if r[1] == "WARN")
    result = "FAIL" if failed else "PASS"
    warn_text = t["warn_one"] if warns == 1 else t["warn_many"].format(n=warns)
    summary = t["check_summary"].format(result=result, failed=failed, warn=warn_text, path=path.replace("\\", "/"))
    lines = [summary]
    detail = []
    for rid, status, key in rules:
        low = rid.lower()
        if status == "PASS":
            msg = t["pass_line"].format(id=rid, name=t[low + "_name"])
        else:
            msg = t[low + ("_warn" if status == "WARN" else "_fail")]
        lines.append(msg)
        detail.append({"id": rid, "status": status, "message": msg})
    report = {"summary": summary, "result": result, "failed": failed, "warnings": warns, "rules": detail}
    try:
        if args.full:
            write_new(args.full, json.dumps(report, ensure_ascii=False, indent=1) + "\n"
                      if args.json else "\n".join(lines) + "\n")
    except FileExistsError:
        return fail(t, "err_full_exists", path=args.full)
    except OSError as exc:
        return fail(t, "err_write", path=args.full, why=exc.strerror or exc)
    if args.json:
        report["truncated"] = False
        sys.stdout.write(json.dumps(report, ensure_ascii=False)[:OUTPUT_CAP] + "\n")
    else:
        sys.stdout.write("\n".join(lines)[:OUTPUT_CAP] + "\n")
        if args.full:
            sys.stdout.write(t["full_written"].format(path=args.full) + "\n")
    return 1 if failed else 0


def cmd_new(args, t):
    name = args.name
    if not NAME_RX.match(name):
        return fail(t, "err_name", name=name)
    out = args.out or "."
    target = os.path.join(out, name).replace("\\", "/")
    if target.startswith("./"):
        target = target[2:]
    if os.path.exists(target):
        return fail(t, "err_exists", path=target)
    text = render(name, args.kind)
    count = len(text.splitlines())
    if args.apply:
        try:
            if out and not os.path.isdir(out):
                os.makedirs(out)
            write_new(target, text)
        except FileExistsError:
            return fail(t, "err_exists", path=target)
        except OSError as exc:
            return fail(t, "err_write", path=target, why=exc.strerror or exc)
        line = t["written"].format(path=target, n=count)
    else:
        cmd = "python %s new %s --kind %s%s --apply" % (SCRIPT, name, args.kind,
                                                      (" --out " + out) if args.out else "")
        line = t["dry_run"].format(path=target, n=count, cmd=cmd)
    if args.json:
        report = {"summary": line, "result": "PASS", "written": bool(args.apply), "path": target,
                  "lines": count, "truncated": False}
        sys.stdout.write(json.dumps(report, ensure_ascii=False)[:OUTPUT_CAP] + "\n")
    else:
        sys.stdout.write(line[:OUTPUT_CAP] + "\n")
    return 0


def main(argv=None):
    argv = list(sys.argv[1:] if argv is None else argv)
    for stream in (sys.stdout, sys.stderr):
        try:
            stream.reconfigure(encoding="utf-8")
        except (AttributeError, ValueError):
            pass
    ap = argparse.ArgumentParser(description="Start a script that follows the script contract, or check one.")
    sub = ap.add_subparsers(dest="cmd", required=True)
    common = argparse.ArgumentParser(add_help=False)
    common.add_argument("--json", action="store_true", help="machine-readable output")
    common.add_argument("--ui", choices=("en", "vi"), default="en", help="message language (default en)")
    p_new = sub.add_parser("new", parents=[common], help="render a skeleton (dry run unless --apply)")
    p_new.add_argument("name", metavar="NAME.py", help="script name, ^[a-z][a-z0-9_]*\\.py$")
    p_new.add_argument("--kind", required=True, choices=("read", "write"), help="read-only or writing script")
    p_new.add_argument("--out", metavar="DIR", help="folder to write into (default: current folder)")
    p_new.add_argument("--apply", action="store_true", help="write the file (default: dry run)")
    p_chk = sub.add_parser("check", parents=[common], help="check a Python script against the contract")
    p_chk.add_argument("script", metavar="SCRIPT.py", help="the Python script to check")
    p_chk.add_argument("--full", metavar="FILE", help="write the complete report to a new FILE")
    args = ap.parse_args(argv)
    t = MSG[args.ui]
    return cmd_new(args, t) if args.cmd == "new" else cmd_check(args, t)


if __name__ == "__main__":
    sys.exit(main())
