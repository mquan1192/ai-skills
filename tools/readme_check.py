#!/usr/bin/env python3
"""readme_check.py - the root README says the same as marketplace.json: number of plugins, their names, the version.

Usage: python tools/readme_check.py [--root <repo>] [--strict] [-q]

Read: README.md and README.en.md at the repository root, against .claude-plugin/marketplace.json.
  names    every plugin of marketplace.json is named in each README as `name` (in backticks)
  count    a count of plugins written as a number before "gói" / "plugins" ("5 gói", "five plugins", "bốn gói")
           equals the number of plugins. Counts of something else take another noun ("4 zip gói", "4 plugin
           zips", "hai gói cả bộ" are not counts of plugins); "one / một" is never read as a count
  version  every bundle or plugin file name with a version (ai-skills-v<x.y.z>, <plugin>-v<x.y.z>) and every
           release tag (v<x.y.z>, <plugin>--v<x.y.z>) names the bundle version (metadata.version)
Without --strict a difference is a warning (exit 0): the README is rewritten after the plugins change. With
--strict (tools/check.py --release) it is an error (exit 1). Each line gives file:line and the value to write.
"""
import argparse
import os
import re
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import repo_lib  # noqa: E402

READMES = ("README.md", "README.en.md")
NUMBERS = {"hai": 2, "ba": 3, "bốn": 4, "năm": 5, "sáu": 6, "bảy": 7, "tám": 8, "chín": 9, "mười": 10,
           "two": 2, "three": 3, "four": 4, "five": 5, "six": 6, "seven": 7, "eight": 8, "nine": 9, "ten": 10}
COUNT = re.compile(r"(?i)(?<![\w.-])(\d+|%s)\s+(gói|plugins)\b(?!\s+(cả bộ|zip))" % "|".join(NUMBERS))
SEMVER = r"\d+\.\d+\.\d+(?![\d.]*\d)"   # x.y.z; a following "-portable.zip" is not part of it


def marketplace(root):
    data = repo_lib.read_json(os.path.join(root, ".claude-plugin", "marketplace.json"))
    names = [e.get("name") for e in data.get("plugins") or [] if isinstance(e, dict) and e.get("name")]
    return names, (data.get("metadata") or {}).get("version")


def check_file(rep, path, label, names, version, strict):
    say = rep.error if strict else rep.warn
    text = repo_lib.read_text(path)
    lines = text.splitlines()
    for name in names:
        if "`%s`" % name not in text:
            say("%s: plugin `%s` of marketplace.json is not named; add it (with backticks)" % (label, name))
    versioned = re.compile(r"(?<![\w.-])(ai-skills|%s)(--?)v(%s)" % ("|".join(map(re.escape, names)), SEMVER))
    bare_tag = re.compile(r"(?<![\w./-])v(%s)\b" % SEMVER)
    for no, line in enumerate(lines, 1):
        for m in COUNT.finditer(line):
            word = m.group(1).lower()
            n = int(word) if word.isdigit() else NUMBERS.get(word)
            if n is not None and n >= 2 and n != len(names):
                say("%s:%d: '%s' but marketplace.json has %d plugins; write %d (or use another noun if this is not "
                    "a count of plugins)" % (label, no, m.group(0), len(names), len(names)))
        for m in versioned.finditer(line):
            if version and m.group(3) != version:
                say("%s:%d: %s names version %s; the bundle version is %s" % (label, no, m.group(0), m.group(3),
                                                                              version))
        for m in bare_tag.finditer(line):
            if version and m.group(1) != version:
                say("%s:%d: tag v%s; the bundle version is %s" % (label, no, m.group(1), version))


def run(root, strict=False, quiet=False):
    rep = repo_lib.Report("readme")
    try:
        names, version = marketplace(root)
    except (OSError, ValueError) as exc:
        rep.error("marketplace.json not readable: %s" % exc)
        return rep.finish(quiet)
    if not repo_lib.semver_tuple(version):
        rep.error("marketplace.json: metadata.version %r is not SemVer (tools/version_check.py)" % (version,))
    for name in READMES:
        path = os.path.join(root, name)
        if not os.path.isfile(path):
            rep.error("%s missing" % name)
            continue
        check_file(rep, path, name, names, version, strict)
    return rep.finish(quiet, "%d plugin(s), version %s%s" % (len(names), version, "" if strict else
                                                             " (warnings only; --strict at release)"))


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("--root", default=None)
    parser.add_argument("--strict", action="store_true", help="a difference is an error (release)")
    parser.add_argument("-q", "--quiet", action="store_true")
    args = parser.parse_args(argv)
    return run(repo_lib.repo_root(args.root), args.strict, args.quiet)


if __name__ == "__main__":
    sys.exit(main())
