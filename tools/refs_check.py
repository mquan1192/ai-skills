#!/usr/bin/env python3
"""refs_check.py - the files and commands a SKILL.md names exist in the plugin.

Usage: python tools/refs_check.py [--root <repo>] [-q]

Read in every plugins/<name>/skills/<skill>/SKILL.md: inline code, fenced code lines, Markdown link targets and the
Bash(...) entries of allowed-tools. Checked:
  path     a path whose first folder exists in the skill folder or the plugin folder (references/, scripts/,
           setup/, templates/, ...), a Markdown link target, or a path after a placeholder (<skill dir>,
           <this skill's base directory>, ${CLAUDE_PLUGIN_ROOT}, <plugin>) must name an existing file or folder.
           A skill-relative path of another skill of the same plugin counts when that skill is named on the
           same line ("/flow-card `references/card-flow.md`"). A path under an install folder (.workflow/scripts/, .qkb/engine/, ...) is checked against the plugin
           folder it is copied from (INSTALLED below). Other paths are project files and are not checked.
  command  "<script>.py <word>": when the script (or a package next to it) defines argparse sub-commands, <word>
           must be one of its string constants, so a renamed or removed sub-command is found.
Not checked: names with a placeholder left (<card>, *, YYYY), bare file names without a folder, URLs.
Every error line gives file:line, the reference and what to change. Exit code: 0 = all found, 1 = a missing one.
"""
import argparse
import ast
import os
import re
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import repo_lib  # noqa: E402

# install folder in a project -> (plugin it comes from, folders of that plugin it is copied from); keep in line with
# the engine_files() / script_files() / hook_files() lists of plugins/q-kb/setup/install.py and plugins/q-flow/setup/install.py
INSTALLED = (
    (".workflow/scripts/", "q-flow", ("scripts/",)),
    (".workflow/hooks/lib/", "q-flow", ("lib/",)),
    (".workflow/hooks/i18n/", "q-flow", ("i18n/",)),
    (".workflow/hooks/", "q-flow", ("hooks/",)),
    (".qkb/engine/scripts/", "q-kb", ("engine/scripts/", "scripts/")),
    (".qkb/engine/hooks/", "q-kb", ("hooks/",)),
    (".qkb/engine/templates/", "q-kb", ("templates/",)),
    (".qkb/engine/lib/", "q-kb", ("lib/",)),
    (".qkb/engine/i18n/", "q-kb", ("i18n/",)),
    (".qkb/engine/", "q-kb", ("engine/",)),
)
PLACEHOLDERS = (
    ('"<skill dir>"', "@SKILL"), ("<skill dir>", "@SKILL"), ("<this skill's base directory>", "@SKILL"),
    ("${CLAUDE_PLUGIN_ROOT}", "@PLUGIN"), ("$CLAUDE_PLUGIN_ROOT", "@PLUGIN"), ("<plugin>", "@PLUGIN"),
)
EXTS = (".py", ".md", ".json", ".sh", ".txt", ".yaml", ".yml", ".csv", ".html", ".svg", ".css", ".js")
WORD = re.compile(r"^[a-z][a-z0-9_-]*$")
INLINE = re.compile(r"(`+)(.+?)\1")
LINK = re.compile(r"\]\(([^)\s]+)\)")
BASH = re.compile(r"Bash\(([^)]*)\)")


def normalise(text):
    for old, new in PLACEHOLDERS:
        text = text.replace(old, new)
    return text


def tokens(text):
    for raw in re.split(r"[\s\"'=,;|]+", text):
        tok = raw.lstrip("([`").rstrip(")]`.:,;")    # keep a leading "." (.workflow/...)
        if tok:
            yield tok


def is_path(tok):
    if tok.startswith(("http:", "https:", "#", "-")) or re.search(r"[<>*{}$|]|YYYY", tok.replace("@SKILL", "")
                                                                   .replace("@PLUGIN", "")):
        return False
    return "/" in tok or tok.lower().endswith(EXTS)


def spans(text):
    """(line number, text, kind) of every place a reference can sit: 'code', 'link', 'tool'."""
    out = []
    fence = None
    lines = text.split("\n")
    in_front = bool(lines) and lines[0].strip() == "---"
    for no, line in enumerate(lines, 1):
        if in_front:
            if no > 1 and line.strip() == "---":
                in_front = False
                continue
            for m in BASH.finditer(line):
                out.append((no, m.group(1), "tool"))
            continue
        m = re.match(r"^\s*(```+|~~~+)", line)
        if m:
            fence = None if fence == m.group(1)[0] else (fence or m.group(1)[0])
            continue
        if fence:
            out.append((no, line, "code"))
            continue
        for m in INLINE.finditer(line):
            out.append((no, m.group(2), "code"))
        for m in LINK.finditer(INLINE.sub("", line)):
            out.append((no, m.group(1), "link"))
    return out


class Plugins(object):
    def __init__(self, root):
        self.root = root
        self.folders = dict(repo_lib.plugin_dirs(root))
        self._subs = {}

    def resolve(self, tok, skill, plugin, link=False):
        """(path or None, checked): checked False when the reference is a project path left alone."""
        tok = tok.split("#")[0]
        if not tok:
            return None, False
        if tok.startswith("@SKILL/"):
            return os.path.normpath(os.path.join(skill, tok[7:])), True
        if tok.startswith("@PLUGIN/"):
            return os.path.normpath(os.path.join(plugin, tok[8:])), True
        for prefix, owner, sources in INSTALLED:
            if tok.startswith(prefix):
                base = self.folders.get(owner)
                if not base:
                    return None, False
                rest = tok[len(prefix):]
                tried = [os.path.normpath(os.path.join(base, src, rest)) for src in sources]
                return next((p for p in tried if os.path.exists(p)), tried[0]), True
        if tok.startswith((".", "/")) and not link:
            return None, False
        if link:
            return os.path.normpath(os.path.join(skill, tok)), True
        first = tok.split("/")[0]
        if "/" in tok:
            for base in (skill, plugin):
                if os.path.isdir(os.path.join(base, first)):
                    path = os.path.normpath(os.path.join(base, tok))
                    if os.path.exists(path) or base == plugin or not os.path.isdir(os.path.join(plugin, first)):
                        return path, True
        return None, False

    def subcommands(self, script):
        """String constants of the script and the packages next to it, when they define sub-commands; else None."""
        if script in self._subs:
            return self._subs[script]
        folder = os.path.dirname(script)
        files = [script]
        for name in sorted(os.listdir(folder)):
            pkg = os.path.join(folder, name)
            if os.path.isfile(os.path.join(pkg, "__init__.py")):
                files += [os.path.join(pkg, n) for n in sorted(os.listdir(pkg)) if n.endswith(".py")]
        consts, defines = set(), False
        for path in files:
            try:
                text = repo_lib.read_text(path)
                tree = ast.parse(text)
            except (OSError, SyntaxError, ValueError):
                continue
            defines = defines or "add_subparsers" in text
            for node in ast.walk(tree):
                if isinstance(node, ast.Constant) and isinstance(node.value, str):
                    consts.add(node.value)
        self._subs[script] = consts if defines else None
        return self._subs[script]


def check_skill(rep, plugins, plugin_name, plugin, skill_name, skill):
    path = os.path.join(skill, "SKILL.md")
    label = os.path.relpath(path, plugins.root).replace(os.sep, "/")
    text_all = repo_lib.read_text(path)
    lines = text_all.split("\n")
    others = [(n, f) for n, f in repo_lib.skill_dirs(plugin) if n != skill_name]
    count = 0
    for no, text, kind in spans(text_all):
        toks = list(tokens(normalise(text))) if kind != "link" else [text]
        for i, tok in enumerate(toks):
            if kind == "link" and (tok.startswith(("http:", "https:", "mailto:", "#")) or "<" in tok):
                break
            if kind != "link" and not is_path(tok):
                continue
            target, checked = plugins.resolve(tok, skill, plugin, link=(kind == "link"))
            if not checked:
                continue
            count += 1
            if not os.path.exists(target):
                target = other_skill(tok, lines[no - 1], others) or target
            if not os.path.exists(target):
                rep.error("%s:%d: %s names %s, which does not exist (%s); fix the path in SKILL.md or restore the "
                          "file" % (label, no, kind if kind != "code" else "reference", tok,
                                     os.path.relpath(target, plugins.root).replace(os.sep, "/")))
                continue
            if target.endswith(".py") and i + 1 < len(toks):
                word = toks[i + 1]
                if word.endswith(":*"):
                    word = word[:-2]
                subs = plugins.subcommands(target) if WORD.match(word) else None
                if subs is not None and word not in subs:
                    rep.error("%s:%d: command %s %s: the script has no sub-command %r; use one it defines "
                              "(%s --help) or fix SKILL.md" % (label, no, os.path.basename(target), word, word,
                                                                os.path.basename(target)))
    return count


def other_skill(tok, line, others):
    """A skill-relative path of another skill of the plugin, named on the same line ("/flow-card" or
    "`flow-card`"): the path in that skill, when it exists there."""
    for name, folder in others:
        if re.search(r"(/|`)%s\b" % re.escape(name), line):
            path = os.path.normpath(os.path.join(folder, tok))
            if os.path.exists(path):
                return path
    return None


def run(root, quiet=False):
    rep = repo_lib.Report("refs")
    plugins = Plugins(root)
    skills = refs = 0
    for plugin_name, plugin in sorted(plugins.folders.items()):
        for skill_name, skill in repo_lib.skill_dirs(plugin):
            skills += 1
            refs += check_skill(rep, plugins, plugin_name, plugin, skill_name, skill)
    return rep.finish(quiet, "%d reference(s) in %d SKILL.md" % (refs, skills))


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("--root", default=None)
    parser.add_argument("-q", "--quiet", action="store_true")
    args = parser.parse_args(argv)
    return run(repo_lib.repo_root(args.root), args.quiet)


if __name__ == "__main__":
    sys.exit(main())
