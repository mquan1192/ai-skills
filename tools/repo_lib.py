"""Helpers shared by the maintainer tools in tools/ (not shipped in any plugin).

Standard library only, Python 3.8+. Every tool adds its own folder to sys.path, because ``python -I``
does not put the script folder on the import path.
"""
import json
import os
import re

TOOLS = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(TOOLS)
SEMVER = re.compile(r"^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)(?:-[0-9A-Za-z.-]+)?$")
SKIP_DIRS = ("__pycache__", ".git")


def repo_root(arg=None):
    return os.path.abspath(arg) if arg else ROOT


def read_text(path):
    with open(path, "rb") as handle:
        return handle.read().decode("utf-8-sig")


def read_json(path):
    return json.loads(read_text(path))


def plugin_name(folder):
    """Name from <folder>/.claude-plugin/plugin.json, else the folder name."""
    path = os.path.join(folder, ".claude-plugin", "plugin.json")
    try:
        name = read_json(path).get("name")
    except (OSError, ValueError, AttributeError):
        name = None
    return name if isinstance(name, str) and name else os.path.basename(os.path.normpath(folder))


def plugin_dirs(root):
    """[(name, absolute folder)] of plugins/<name>/ that hold .claude-plugin/plugin.json, sorted."""
    base = os.path.join(root, "plugins")
    if not os.path.isdir(base):
        return []
    out = []
    for name in sorted(os.listdir(base)):
        folder = os.path.join(base, name)
        if os.path.isfile(os.path.join(folder, ".claude-plugin", "plugin.json")):
            out.append((name, folder))
    return out


def skill_dirs(plugin_folder):
    """[(skill folder name, absolute folder)] of skills/<name>/SKILL.md, sorted."""
    base = os.path.join(plugin_folder, "skills")
    if not os.path.isdir(base):
        return []
    return [(n, os.path.join(base, n)) for n in sorted(os.listdir(base))
            if os.path.isfile(os.path.join(base, n, "SKILL.md"))]


def walk_files(folder):
    """Relative paths ("/" separators) of every file under folder, sorted; skips __pycache__, .git, *.pyc."""
    out = []
    for current, dirs, files in os.walk(folder):
        dirs[:] = sorted(d for d in dirs if d not in SKIP_DIRS)
        for name in files:
            if name.endswith(".pyc"):
                continue
            out.append(os.path.relpath(os.path.join(current, name), folder).replace(os.sep, "/"))
    return sorted(out)


def split_frontmatter(text):
    """(frontmatter dict, body text, error or None). Minimal YAML: 'key: value' lines, quoted or plain
    scalars, true/false; an indented block under a key is kept as raw text."""
    lines = text.split("\n")
    if not lines or lines[0].strip() != "---":
        return None, text, "no frontmatter (first line must be ---)"
    end = None
    for i in range(1, len(lines)):
        if lines[i].strip() == "---":
            end = i
            break
    if end is None:
        return None, text, "frontmatter has no closing ---"
    data = {}
    key = None
    for raw in lines[1:end]:
        line = raw.rstrip("\r")
        if not line.strip() or line.lstrip().startswith("#"):
            continue
        if line[0] in " \t" and key:
            data[key] = (data[key] + "\n" if data[key] else "") + line.strip()
            continue
        m = re.match(r"^([A-Za-z][\w-]*):\s?(.*)$", line)
        if not m:
            return None, text, "frontmatter line not understood: %s" % line[:40]
        key, value = m.group(1), m.group(2).strip()
        if key in data:
            return None, text, "frontmatter key twice: %s" % key
        data[key] = parse_scalar(value)
    body = "\n".join(lines[end + 1:])
    return data, body, None


def parse_scalar(value):
    if len(value) >= 2 and value[0] == value[-1] and value[0] in "\"'":
        inner = value[1:-1]
        if value[0] == '"':
            inner = inner.replace('\\"', '"').replace("\\\\", "\\")
        else:
            inner = inner.replace("''", "'")
        return inner
    if value in ("true", "false"):
        return value == "true"
    return value


def changelog_version(path):
    """First version heading of a CHANGELOG.md: '## [1.2.3]' or '## 1.2.3'; None when there is none."""
    if not os.path.isfile(path):
        return None
    for line in read_text(path).splitlines():
        m = re.match(r"^##\s+\[?(\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?)\]?", line)
        if m:
            return m.group(1)
    return None


def semver_tuple(v):
    m = SEMVER.match(v or "")
    if not m:
        return None
    return tuple(int(x) for x in m.groups()[:3])


class Report(object):
    """Collects ERROR / WARN lines of one check; prints them and a one-line verdict."""

    def __init__(self, name):
        self.name = name
        self.errors = []
        self.warnings = []

    def error(self, text):
        self.errors.append(text)

    def warn(self, text):
        self.warnings.append(text)

    def finish(self, quiet=False, summary=""):
        if not quiet:
            for text in self.errors:
                print("ERROR %s" % text)
            for text in self.warnings:
                print("WARN  %s" % text)
        verdict = "FAIL" if self.errors else "OK"
        print("%s: %s (%d error(s), %d warning(s))%s" % (
            self.name, verdict, len(self.errors), len(self.warnings), (" - " + summary) if summary else ""))
        return 1 if self.errors else 0
