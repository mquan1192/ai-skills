"""preload.py - flow.py preload: how much text the project makes Claude Code load at the start of every turn.

Read-only. Measures, in bytes:
  CLAUDE.md                     the project's main rules file (root, else .claude/CLAUDE.md)
  every @import in it           "@path" outside code (``` blocks and `inline code`), relative to the importing
                                file, followed up to 5 levels deep; a path outside the project (or "~/...") is listed
                                as "outside, not measured"; a missing file as "missing"
  .claude/rules/**/*.md         only the files WITHOUT a "paths:" key in their front matter (those load always;
                                a file with "paths:" loads only after a matching file was read)
Limits from .workflow/workflow.config.json, key "preload" (KB = 1024 bytes):
  claude_md_warn_kb 26 - claude_md_max_kb 30 - total_max_kb 40
Line limits per file that always loads (0 or missing = off, so a config without these keys behaves as before 3.1.0):
  claude_md_max_lines 0 (CLAUDE.md) - import_max_lines 0 (every @import file) - rule_max_lines 0 (every rule
  without "paths:"). A line count is the number of lines of the file; a file above its limit is a FAIL.
Output: one line per file (bytes, kind, path), then the totals and one result line:
  preload: OK | WARN (CLAUDE.md above claude_md_warn_kb) | FAIL (CLAUDE.md above claude_md_max_kb, total above
  total_max_kb, or a file above a line limit - each such file is named with its line count). Exit code 0 for OK
  and WARN, 1 for FAIL.
How Claude Code loads "paths:" rules was checked on one Claude Code version only; check yours with /context.
"""
import os
import re

from . import core

MAX_DEPTH = 5
IMPORT_RE = re.compile(r"(?:^|(?<=\s))@([^\s`'\"<>()\[\]]+)")
DEFAULT_LIMITS = (("claude_md_warn_kb", 26), ("claude_md_max_kb", 30), ("total_max_kb", 40))
# kind of a measured row -> line-limit key; the default 0 = no line check (old behaviour)
LINE_KEYS = (("CLAUDE.md", "claude_md_max_lines"), ("import", "import_max_lines"), ("rule", "rule_max_lines"))
DEFAULT_LINE_LIMIT = 0


def strip_code(text):
    """Text without fenced code blocks and inline code spans (imports there do not count)."""
    out, fence = [], None
    for line in text.splitlines():
        mark = re.match(r"^\s*(```+|~~~+)", line)
        if mark:
            kind = mark.group(1)[:3]
            fence = None if fence == kind else (fence or kind)
            continue
        if fence is None:
            out.append(re.sub(r"`[^`]*`", "", line))
    return "\n".join(out)


def imports_of(text):
    found = []
    for name in IMPORT_RE.findall(strip_code(text)):
        name = name.rstrip(".,;:")
        if name and name not in found:
            found.append(name)
    return found


def has_paths_key(text):
    """True when the file starts with a YAML front matter that has a top-level "paths:" key."""
    m = re.match(r"^\ufeff?---\r?\n(.*?)\r?\n---\s*(\r?\n|$)", text, re.S)
    return bool(m) and re.search(r"(?m)^paths\s*:", m.group(1)) is not None


def read_text(path):
    with open(path, "rb") as handle:
        data = handle.read()
    return len(data), data.decode("utf-8", "replace")


def inside(root, path):
    try:
        real_root = os.path.normcase(os.path.realpath(root))
        real = os.path.normcase(os.path.realpath(path))
    except (OSError, ValueError):
        return False
    return real == real_root or real.startswith(real_root.rstrip("\\/") + os.sep)


def rel(root, path):
    return os.path.relpath(path, root).replace("\\", "/")


def measure(root):
    """List of (bytes or None, kind, relative path) and the CLAUDE.md size (0 when missing)."""
    rows, seen = [], set()
    main = None
    for cand in ("CLAUDE.md", ".claude/CLAUDE.md"):
        p = os.path.join(root, *cand.split("/"))
        if os.path.isfile(p):
            main = p
            break
    claude_size = 0

    def visit(path, depth):
        key = os.path.normcase(os.path.realpath(path))
        if key in seen:
            return
        seen.add(key)
        size, text = read_text(path)
        rows.append((size, "import" if depth else "CLAUDE.md", rel(root, path)))
        if depth >= MAX_DEPTH:
            return
        for name in imports_of(text):
            if name.startswith("~") or os.path.isabs(name) or re.match(r"^[A-Za-z]:", name):
                rows.append((None, "outside, not measured", name))
                continue
            target = os.path.normpath(os.path.join(os.path.dirname(path), name))
            if not inside(root, target):
                rows.append((None, "outside, not measured", name))
            elif not os.path.isfile(target):
                rows.append((None, "missing", rel(root, target)))
            else:
                visit(target, depth + 1)

    if main:
        claude_size = os.path.getsize(main)
        visit(main, 0)
    rules = os.path.join(root, ".claude", "rules")
    if os.path.isdir(rules) and inside(root, rules):
        for entry in core.path_list("under", rules):      # the one file-listing routine; a link below -> REFUSED
            if not entry.rel.lower().endswith(".md"):
                continue
            path = entry.full
            size, text = read_text(path)
            key = os.path.normcase(os.path.realpath(path))
            if has_paths_key(text):
                rows.append((None, "rule with paths:, not counted", rel(root, path)))
            elif key not in seen:
                seen.add(key)
                rows.append((size, "rule", rel(root, path)))
    return rows, claude_size


def limits(p):
    return dict((key, p.number("preload", key, default) * 1024) for key, default in DEFAULT_LIMITS)


def line_limits(p):
    """{row kind: max lines} for the line limits that are on. A key that is missing, empty or 0 is off; anything that
    is not a whole number of at least 0 is REFUSED (as the other limits)."""
    group = p.get("preload")
    out = {}
    for kind, key in LINE_KEYS:
        value = core.prop(group, key) if group else None
        if value is None or core.s(value) == "":
            number = DEFAULT_LINE_LIMIT
        else:
            try:
                if isinstance(value, bool):
                    raise ValueError("bool")
                number = float(core.s(value))
                if number != int(number) or number < 0:
                    raise ValueError("not a whole number >= 0")
                number = int(number)
            except (ValueError, OverflowError):
                core.refuse("%s: preload.%s must be a whole number of lines, 0 or more (0 = off)."
                            % (core.CFG_REL, key))
        if number:
            out[kind] = number
    return out


def count_lines(path):
    """Number of lines of a file: the last line counts even without a final newline; an empty file has 0."""
    with open(path, "rb") as handle:
        data = handle.read()
    return len(data.decode("utf-8", "replace").splitlines())


def lines_above(root, rows, line_max):
    """[(relative path, lines, limit)] for the measured files above their line limit, in the order of the rows."""
    over = []
    for size, kind, path in rows:
        limit = line_max.get(kind)
        if size is None or not limit:
            continue
        lines = count_lines(os.path.join(root, *path.split("/")))
        if lines > limit:
            over.append((path, lines, limit))
    return over


def preload(p):
    hint = p.old_schema_hint()
    if hint:
        core.out(hint)
    rows, claude_size = measure(p.root)
    lim = limits(p)
    line_max = line_limits(p)
    total = sum(size for size, _k, _p in rows if size)
    for size, kind, path in rows:
        core.out("%8s  %-30s %s" % (size if size is not None else "-", kind, path))
    core.out("CLAUDE.md %d bytes (warn %d, max %d) - loaded every turn %d bytes (max %d)"
             % (claude_size, lim["claude_md_warn_kb"], lim["claude_md_max_kb"], total, lim["total_max_kb"]))
    problems = []
    if claude_size > lim["claude_md_max_kb"]:
        problems.append("CLAUDE.md above claude_md_max_kb")
    if total > lim["total_max_kb"]:
        problems.append("total above total_max_kb")
    over = lines_above(p.root, rows, line_max)
    for path, lines, limit in over:
        core.out("lines: %d (max %d)  %s" % (lines, limit, path))
    if over:
        problems.append("%d file(s) above a line limit: %s" % (len(over), ", ".join(
            "%s %d > %d" % (path, lines, limit) for path, lines, limit in over)))
    if problems:
        core.out("preload: FAIL - " + "; ".join(problems) + ". Move detail into a skill or reference file, or give "
                 "a rule a paths: list.")
        return 1
    if claude_size > lim["claude_md_warn_kb"]:
        core.out("preload: WARN - CLAUDE.md above claude_md_warn_kb.")
        return 0
    core.out("preload: OK")
    return 0
