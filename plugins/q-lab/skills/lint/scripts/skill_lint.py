#!/usr/bin/env python3
"""skill_lint.py - read-only quality check of skills and plugins (SKILL.md, references, scripts, plugin.json).

Usage: python skill_lint.py PATH [--strict] [--json] [--out FILE] [--limit N] [--max-desc N] [--desc-warn N]
                            [--body-lines N] [--body-bytes N] [--budget N] [--forbid-name WORD ...]
  PATH     a skill folder (has SKILL.md), a plugin folder (has .claude-plugin/plugin.json or skills/), or a folder
           that holds skill folders (for example .claude/skills)
  --strict warnings count as errors (exit 1); use it before a release
  --json   same result as JSON; --out FILE writes the full list (JSON with --json); the screen shows 40 lines
Rules (code, level): the table is in references/lint-rules.md. Nothing is written except --out.
Exit code: 0 = no error, 1 = at least one error (or a warning with --strict), 2 = wrong arguments or unreadable PATH.
Standard library only, Python 3.8+. Own text; the rule ideas come from the public skill specification and from
the checks of other skill linters (see THIRD-PARTY-NOTICES.md of the plugin).
"""
# lint-ignore: QL24 (the patterns of the check, not a network call)
import argparse
import ast
import fnmatch
import json
import os
import re
import sys

SUMMARY_LINES = 40
MAX_CHARS = 30000
TEXT_EXT = (".md", ".py", ".json", ".txt", ".yml", ".yaml", ".sh", ".ps1", ".cmd", ".bat", ".js", ".ts", ".html",
            ".css", ".toml", ".csv")
FORBIDDEN = [".env", ".env.*", "*.pem", "*.key", "*.p12", "*.pfx", "id_rsa*", "id_ed25519*", "*.kdbx",
             "*.local.txt", "*.local.json", "*.log", ".ds_store", "thumbs.db", "desktop.ini"]
SKIP_DIRS = {".git", "__pycache__", "node_modules", ".probe", "dist"}
KNOWN_KEYS = ("name", "description", "argument-hint", "disable-model-invocation", "user-invocable", "allowed-tools",
              "license", "metadata", "compatibility", "model", "when_to_use", "paths", "effort", "context",
              "agent", "hooks", "shell", "version")
BOOLEAN_KEYS = ("disable-model-invocation", "user-invocable")
NAME_RX = re.compile(r"^[a-z0-9]+(-[a-z0-9]+)*$")
CUE_RX = re.compile(r"use (it )?(when|for|to|before|after)|when (the user|you|asked)|dùng (trước |sau )?(khi|để|cho)|"
                    r"khi (cần|người dùng)|"
                    r"使う|使用|とき|場合|用途", re.IGNORECASE)
SIDE_RX = re.compile(r"\b(publish|deploy|release|delete|remove|send|install|migrate|push|overwrite|upload)\b|"
                     r"xuất bản|phát hành|xóa|gửi|cài đặt|削除|公開|送信", re.IGNORECASE)
PLACEHOLDER_RX = re.compile(r"\b(TODO|FIXME|TBD|XXX)\b|\[(plugin|mode|job|constraint|what|when)\]|\[describe[^\]\n]*\]|"
                            r"<(replace|fill)[^>\n]*>|Lorem ipsum", re.IGNORECASE)
IGNORE_RX = re.compile(r"lint-ignore:\s*(QL\d+)")
SECRET_RX = [
    ("private key", re.compile(r"-----BEGIN (RSA |EC |OPENSSH |DSA |PGP )?PRIVATE KEY-----")),
    ("AWS access key id", re.compile(r"\bAKIA[0-9A-Z]{16}\b")),
    ("GitHub token", re.compile(r"\bgh[pousr]_[A-Za-z0-9]{36,}\b")),
    ("API key (sk-)", re.compile(r"\bsk-[A-Za-z0-9_-]{20,}")),
    ("Slack token", re.compile(r"\bxox[baprs]-[A-Za-z0-9-]{10,}")),
    ("assigned secret", re.compile(r"(?i)\b(password|passwd|secret|api[_-]?key|token)\b\s*[:=]\s*[\"'][^\"'\s]{8,}[\"']")),
]
PATH_RX = re.compile(r"[A-Za-z]:\\Users\\[^\\\s\"']+|/hom[e]/[a-z][\w.-]*/|/Use[r]s/[A-Za-z][\w.-]*/")
NET_RX = re.compile(r"\b(urllib\.request|http\.client|requests\.(get|post|put)|socket\.socket|urlopen|"
                    r"Invoke-WebRequest|Invoke-RestMethod|curl |wget )", re.IGNORECASE)
LINK_RX = re.compile(r"\]\(([^)\s#]+)(?:#[^)\s]*)?\)")
TICK_RX = re.compile(r"`((?:references|scripts|assets|templates|examples|evals)/[^`\s<>*{}$]+)`")
FENCE_RX = re.compile(r"^\s*(```|~~~)")


def read_text(path):
    with open(path, "rb") as handle:
        data = handle.read()
    return data.decode("utf-8", "replace"), data


def parse_scalar(value):
    if len(value) >= 2 and value[0] == value[-1] and value[0] in "\"'":
        inner = value[1:-1]
        return inner.replace('\\"', '"').replace("\\\\", "\\") if value[0] == '"' else inner.replace("''", "'")
    if value in ("true", "false"):
        return value == "true"
    return value


def split_frontmatter(text):
    """(dict, body, error). Minimal YAML: 'key: value', quoted or plain scalars, true / false, block scalars
    (| and >) and indented blocks (kept as raw text)."""
    lines = text.replace("\r\n", "\n").split("\n")
    if not lines or lines[0].strip() != "---":
        return None, text, "no frontmatter (the first line must be ---)"
    end = next((i for i in range(1, len(lines)) if lines[i].strip() == "---"), None)
    if end is None:
        return None, text, "frontmatter has no closing ---"
    data, key, block = {}, None, None
    for raw in lines[1:end]:
        if not raw.strip() or raw.lstrip().startswith("#"):
            continue
        if raw[0] in " \t" and key:
            data[key] = (data[key] + "\n" if data[key] else "") + raw.strip()
            continue
        m = re.match(r"^([A-Za-z][\w-]*):\s?(.*)$", raw)
        if not m:
            return None, text, "frontmatter line not understood: %s" % raw[:40]
        key, value = m.group(1), m.group(2).strip()
        if key in data:
            return None, text, "frontmatter key twice: %s" % key
        block = value in ("|", ">", "|-", ">-", "|+", ">+")
        data[key] = "" if block else parse_scalar(value)
    return data, "\n".join(lines[end + 1:]), None


class Findings(object):
    def __init__(self):
        self.items = []

    def add(self, code, level, where, message, fix):
        self.items.append({"code": code, "level": level, "where": where, "message": message, "fix": fix})


def walk(folder):
    out = []
    for current, dirs, files in os.walk(folder):
        dirs[:] = sorted(d for d in dirs if d not in SKIP_DIRS)
        for name in sorted(files):
            out.append(os.path.join(current, name))
    return out


def rel(path, base):
    return os.path.relpath(path, base).replace(os.sep, "/")


def find_skills(path):
    """[(skill folder)] for a skill folder, a plugin folder or a folder of skill folders (depth <= 3)."""
    if os.path.isfile(os.path.join(path, "SKILL.md")):
        return [path]
    found = []
    for current, dirs, files in os.walk(path):
        dirs[:] = sorted(d for d in dirs if d not in SKIP_DIRS and d != ".claude-plugin")
        if current != path and "SKILL.md" in files:
            found.append(current)
            dirs[:] = []
        if current[len(path):].count(os.sep) >= 3:
            dirs[:] = []
    return found


def check_frontmatter(f, skill, base, opts, ctx):
    where = rel(os.path.join(skill, "SKILL.md"), base)
    text, _raw = read_text(os.path.join(skill, "SKILL.md"))
    data, body, error = split_frontmatter(text)
    if error:
        f.add("QL01", "ERROR", where, error, "start the file with a frontmatter block: ---, name, description, ---")
        return None, text, ""
    name, folder = data.get("name"), os.path.basename(skill)
    if not isinstance(name, str) or not name:
        f.add("QL02", "ERROR", where, "name is missing", "add name: %s" % folder)
    else:
        if name != folder:
            f.add("QL02", "ERROR", where, "name %r differs from the folder name %r" % (name, folder),
                  "rename the folder or the name so they are equal")
        if not NAME_RX.match(name) or len(name) > 64:
            f.add("QL02", "ERROR", where, "name must be lower case letters, digits and single hyphens, up to 64 characters",
                  "for example: invoice-check")
        elif len(name) > 20:
            f.add("QL02", "WARN", where, "name is longer than 20 characters (%d)" % len(name), "shorten it")
        for word in ["claude", "anthropic"] + list(opts.forbid_name or []):
            if word.lower() in name.lower():
                f.add("QL02", "ERROR", where, "name contains the reserved word %r" % word, "choose another name")
    desc = data.get("description")
    if not isinstance(desc, str) or not desc.strip():
        f.add("QL03", "ERROR", where, "description is missing or empty", "say what the skill does and when to use it")
        desc = ""
    else:
        n = len(desc)
        if n > opts.max_desc:
            f.add("QL03", "ERROR", where, "description has %d characters, the limit is %d" % (n, opts.max_desc),
                  "shorten it; keep what and when, drop the steps")
        elif n > opts.desc_warn:
            f.add("QL03", "WARN", where, "description has %d characters, the target is %d" % (n, opts.desc_warn),
                  "shorten it")
        if n < 40:
            f.add("QL03", "WARN", where, "description is very short (%d characters)" % n,
                  "say what the skill does and when to use it")
        if "<" in desc or ">" in desc:
            f.add("QL03", "ERROR", where, "description contains < or >", "remove the angle brackets")
        if not CUE_RX.search(desc + " " + str(data.get("when_to_use", ""))):
            f.add("QL04", "WARN", where, "description has no when-to-use cue",
                  "add a sentence such as 'Use when ...' (or 'Dùng khi ...')")
    for key in BOOLEAN_KEYS:
        if key in data and not isinstance(data[key], bool):
            f.add("QL05", "ERROR", where, "%s must be true or false" % key, "write true or false without quotes")
    for key in data:
        if key not in KNOWN_KEYS:
            f.add("QL05", "WARN", where, "unknown frontmatter key %s" % key, "remove it or check the spelling")
    manual = data.get("disable-model-invocation") is True
    if not manual and SIDE_RX.search((name or "") + " " + desc):
        f.add("QL06", "WARN", where, "the name or description suggests a side effect but the skill can run by itself",
              "add disable-model-invocation: true if it publishes, deletes, sends or installs")
    tools = data.get("allowed-tools")
    if isinstance(tools, str) and re.search(r"(^|[\s,\[])Bash(\(\*\))?($|[\s,\]])", tools):
        f.add("QL07", "WARN", where, "allowed-tools lists Bash without a command pattern",
              "list the commands, for example Bash(python:*)")
    ctx["descriptions"].append((where, name, desc, manual))
    return data, text, body


def check_body(f, skill, base, opts, text, body):
    where = rel(os.path.join(skill, "SKILL.md"), base)
    lines, size = text.count("\n") + 1, len(text.encode("utf-8"))
    if lines > 500 or size > 20000:
        f.add("QL10", "ERROR", where, "SKILL.md has %d lines and %d bytes (limits 500 and 20000)" % (lines, size),
              "move detail into references/")
    elif lines > opts.body_lines or size > opts.body_bytes:
        f.add("QL10", "WARN", where, "SKILL.md has %d lines and %d bytes (target %d and %d)"
              % (lines, size, opts.body_lines, opts.body_bytes), "move detail into references/")
    fence, seen = None, set()
    for number, line in enumerate(body.split("\n"), 1):
        if FENCE_RX.match(line):
            mark = FENCE_RX.match(line).group(1)
            fence = None if fence == mark else (fence or mark)
            continue
        if fence:
            continue
        targets = [m.group(1) for m in LINK_RX.finditer(line)] + TICK_RX.findall(line)
        for target in targets:
            target = target.rstrip(".,;:")
            if re.match(r"^[a-z]+:", target) or target.startswith(("/", "#", "~")) or target in seen:
                continue
            seen.add(target)
            if not os.path.exists(os.path.join(skill, *target.split("/"))):
                f.add("QL11", "ERROR", where, "names a file that does not exist: %s" % target,
                      "create the file or correct the path")


def check_files(f, skill, base, opts, mention_text):
    pieces = []
    for path in walk(skill):
        name, where = os.path.basename(path), rel(path, base)
        part = rel(path, skill)
        if os.path.islink(path):
            f.add("QL21", "ERROR", where, "symbolic link", "copy the file instead of linking it")
            continue
        if any(fnmatch.fnmatch(name.lower(), pat) for pat in FORBIDDEN):
            f.add("QL21", "ERROR", where, "file that must not ship (secret, key, log or local file)",
                  "delete it and rotate the secret if it was real")
            continue
        if not name.lower().endswith(TEXT_EXT):
            continue
        text, raw = read_text(path)
        skip = set(IGNORE_RX.findall(text))
        if b"\r\n" in raw:
            f.add("QL20", "WARN", where, "CRLF line endings", "save the file with LF line endings")
        for label, rx in SECRET_RX:
            if rx.search(text):
                f.add("QL22", "ERROR", where, "looks like a secret (%s); the value is not shown" % label,
                      "remove it, use [MASKED], and rotate it if it was real")
                break
        if PATH_RX.search(text):
            f.add("QL23", "WARN", where, "contains a machine path (a user folder)", "use a relative path or a placeholder")
        if part.startswith("scripts/") and name.endswith(".py"):
            try:
                ast.parse(text)
            except SyntaxError as exc:
                f.add("QL25", "ERROR", where, "Python syntax error at line %s" % exc.lineno, "fix the syntax")
            if NET_RX.search(text) and "QL24" not in skip:
                f.add("QL24", "WARN", where, "the script calls the network or an outside program",
                      "a skill script should work offline; get the owner's agreement first")
        if part.startswith("references/"):
            if "/" in part[len("references/"):]:
                f.add("QL13", "WARN", where, "reference nested below references/ (depth more than one)",
                      "keep references one level deep")
            if len(raw) > 8192:
                f.add("QL13", "WARN", where, "reference has %d bytes (target 8192)" % len(raw), "split it")
            top = "\n".join(text.split("\n")[:40]).lower()
            if text.count("\n") > 100 and not re.search(r"table of contents|contents|mục lục|目次|\]\(#", top):
                f.add("QL13", "WARN", where, "long reference without a table of contents", "add one at the top")
        shown = "\n".join(l for l in text.split("\n") if not l.startswith("argument-hint:"))
        if name.endswith(".md") and PLACEHOLDER_RX.search(shown):
            f.add("QL14", "WARN", where, "unfinished placeholder text (%s)" % PLACEHOLDER_RX.search(shown).group(0)[:20],
                  "finish or delete it")
        if name.endswith(".md"):
            pieces.append(text)
    joined = "\n".join(pieces + [mention_text])
    for path in walk(skill):
        part = rel(path, skill)
        if part.split("/")[0] in ("references", "scripts", "assets") and "/" in part and not part.endswith(".pyc"):
            if os.path.basename(path) not in joined and part not in joined:
                f.add("QL12", "WARN", rel(path, base), "bundled file is not mentioned in the skill",
                      "name it in SKILL.md with the condition to read or run it, or delete it")


def check_plugin(f, path, opts):
    manifest = os.path.join(path, ".claude-plugin", "plugin.json")
    if not os.path.isfile(manifest):
        return False
    where = ".claude-plugin/plugin.json"
    try:
        data = json.loads(read_text(manifest)[0])
    except ValueError:
        f.add("QL30", "ERROR", where, "not valid JSON", "fix the JSON")
        return True
    for key in ("name", "description", "version"):
        if not data.get(key):
            f.add("QL30", "ERROR" if key == "name" else "WARN", where, "%s is missing" % key, "add %s" % key)
    if data.get("name") and not NAME_RX.match(str(data["name"])):
        f.add("QL30", "ERROR", where, "plugin name is not kebab-case", "use lower case letters, digits and hyphens")
    if data.get("version") and not re.match(r"^\d+\.\d+\.\d+([-+][\w.]+)?$", str(data["version"])):
        f.add("QL30", "WARN", where, "version %r is not SemVer" % data["version"], "use MAJOR.MINOR.PATCH")
    for folder in ("skills", "agents", "commands", "hooks"):
        if os.path.isdir(os.path.join(path, ".claude-plugin", folder)):
            f.add("QL31", "ERROR", ".claude-plugin/" + folder, "component folder inside .claude-plugin/",
                  "move it next to .claude-plugin/, at the plugin root")
    return True


def lint(path, opts):
    f, ctx = Findings(), {"descriptions": []}
    base = path if not os.path.isfile(os.path.join(path, "SKILL.md")) else os.path.dirname(path)
    is_plugin = check_plugin(f, path, opts)
    skills = find_skills(path)
    if not skills and not is_plugin:
        raise ValueError("no SKILL.md found under %s; give a skill folder, a plugin folder or a folder of skills" % path)
    names = {}
    for skill in skills:
        data, text, body = check_frontmatter(f, skill, base, opts, ctx)
        if data is None:
            continue
        check_body(f, skill, base, opts, text, body)
        check_files(f, skill, base, opts, text)
        key = str(data.get("name"))
        if key in names:
            f.add("QL32", "WARN", rel(skill, base), "same skill name as %s" % names[key], "rename one of them")
        names[key] = rel(skill, base)
    always = sum(len(d) for _w, _n, d, manual in ctx["descriptions"] if not manual)
    if opts.budget and always > opts.budget:
        f.add("QL33", "WARN", rel(path, base) if path != base else ".", "descriptions of skills the model may call add up to "
              "%d characters (budget %d)" % (always, opts.budget), "shorten descriptions or make a skill manual-only")
    return f.items, len(skills), always


def result(items, count, always, opts, shown):
    errors = [i for i in items if i["level"] == "ERROR" or (opts.strict and i["level"] == "WARN")]
    return {"result": "FAIL" if errors else "OK", "skills": count, "errors": len([i for i in items if i["level"] == "ERROR"]),
            "warnings": len([i for i in items if i["level"] == "WARN"]), "always_on_chars": always,
            "strict": bool(opts.strict), "total": len(items), "findings": shown, "truncated": len(shown) < len(items)}


def line(i):
    return "%s %s %s: %s; fix: %s" % (i["level"], i["code"], i["where"], i["message"], i["fix"])


def headline(data):
    return "skill_lint: %s (%d error(s), %d warning(s) in %d skill(s); descriptions the model may call: %d characters)" % (
        data["result"], data["errors"], data["warnings"], data["skills"], data["always_on_chars"])


def render(items, count, always, opts, argv_path):
    items = sorted(items, key=lambda i: (i["level"] != "ERROR", i["code"], i["where"]))
    if opts.json:
        shown = items[:max(0, opts.limit)]
        while True:
            data = result(items, count, always, opts, shown)
            if data["truncated"]:
                data["next"] = "python skill_lint.py %s --json --out FILE" % argv_path
            text = json.dumps(data, ensure_ascii=False)
            if len(text) <= MAX_CHARS or not shown:
                return text
            shown = shown[:len(shown) // 2]
    data = result(items, count, always, opts, items)
    tail = ["full report: %s" % opts.out] if opts.out else []
    room = max(0, min(opts.limit, SUMMARY_LINES - 2 - len(tail)))
    while True:
        shown = items[:room]
        out = [headline(data)] + [line(i) for i in shown]
        if len(shown) < len(items):
            out.append("%d more finding(s); next: python skill_lint.py %s --out FILE" % (len(items) - len(shown), argv_path))
        text = "\n".join(out + tail)
        if len(text) <= MAX_CHARS or room == 0:
            return text
        room //= 2


def main(argv=None):
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("path")
    parser.add_argument("--strict", action="store_true")
    parser.add_argument("--json", action="store_true")
    parser.add_argument("--out")
    parser.add_argument("--limit", type=int, default=20)
    parser.add_argument("--max-desc", type=int, default=1024)
    parser.add_argument("--desc-warn", type=int, default=500)
    parser.add_argument("--body-lines", type=int, default=150)
    parser.add_argument("--body-bytes", type=int, default=6144)
    parser.add_argument("--budget", type=int, default=0, help="warn when the model-callable descriptions add up to more")
    parser.add_argument("--forbid-name", action="append")
    opts = parser.parse_args(argv)
    if not os.path.isdir(opts.path):
        print("ERROR not a folder: %s; give a skill folder, a plugin folder or a folder of skills" % opts.path)
        return 2
    path = os.path.abspath(opts.path)
    try:
        items, count, always = lint(path, opts)
        if opts.out:
            ordered = sorted(items, key=lambda i: (i["level"] != "ERROR", i["code"], i["where"]))
            with open(opts.out, "w", encoding="utf-8", newline="\n") as handle:
                if opts.json:
                    handle.write(json.dumps(result(ordered, count, always, opts, ordered), ensure_ascii=False, indent=1) + "\n")
                else:
                    handle.write("\n".join([headline(result(ordered, count, always, opts, ordered))] +
                                           [line(i) for i in ordered]) + "\n")
    except (OSError, ValueError) as exc:
        print("ERROR %s" % exc)
        return 2
    print(render(items, count, always, opts, opts.path))
    bad = [i for i in items if i["level"] == "ERROR" or (opts.strict and i["level"] == "WARN")]
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
