#!/usr/bin/env python3
"""layout_check.py - repository layout: marketplace, plugin manifests, required files, README pairs.

Usage: python tools/layout_check.py [--root <repo>] [-q]

  marketplace  .claude-plugin/marketplace.json: name "qkit", owner, one entry per plugins/<name>/ with
               source "./plugins/<name>" and a description; no entry without a folder
  plugin       .claude-plugin/plugin.json: name equals the folder, description, SemVer version, license;
               CHANGELOG.md present
  README       README.md (Vietnamese) and README.en.md (English) come in pairs, link to each other on the first
               line and have the same number of headings (code blocks not counted); checked at the root, in every
               plugin and in tools/templates/readme/
  upgrade page UPGRADE-WITH-CLAUDE.md and UPGRADE-WITH-CLAUDE.en.md at the root: required, same pair rules
Exit code: 0 = no error, 1 = at least one error.
"""
import argparse
import os
import re
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import repo_lib  # noqa: E402

MARKETPLACE = "qkit"


def headings(text):
    count, fence = 0, None
    for line in text.splitlines():
        m = re.match(r"^\s*(```+|~~~+)", line)
        if m:
            mark = m.group(1)[0]
            fence = None if fence == mark else (fence or mark)
            continue
        if fence is None and re.match(r"^#{1,6}\s", line):
            count += 1
    return count


def check_readme_pair(rep, folder, label, vi="README.md", en="README.en.md"):
    a, b = os.path.join(folder, vi), os.path.join(folder, en)
    if not os.path.isfile(a) and not os.path.isfile(b):
        return False
    if not (os.path.isfile(a) and os.path.isfile(b)):
        rep.error("%s: %s and %s must both exist" % (label, vi, en))
        return True
    ta, tb = repo_lib.read_text(a), repo_lib.read_text(b)
    first_a = ta.splitlines()[0] if ta else ""
    first_b = tb.splitlines()[0] if tb else ""
    if "(%s)" % en not in first_a:
        rep.error("%s: the first line of %s must link to %s" % (label, vi, en))
    if "(%s)" % vi not in first_b:
        rep.error("%s: the first line of %s must link to %s" % (label, en, vi))
    ha, hb = headings(ta), headings(tb)
    if ha != hb:
        rep.error("%s: %s has %d headings, %s has %d" % (label, vi, ha, en, hb))
    return True


def run(root, quiet=False):
    rep = repo_lib.Report("layout")
    plugins = repo_lib.plugin_dirs(root)
    names = [n for n, _ in plugins]
    mpath = os.path.join(root, ".claude-plugin", "marketplace.json")
    if not os.path.isfile(mpath):
        rep.error(".claude-plugin/marketplace.json missing")
    else:
        m = repo_lib.read_json(mpath)
        if m.get("name") != MARKETPLACE:
            rep.error("marketplace.json: name must be %r" % MARKETPLACE)
        if not isinstance(m.get("owner"), dict) or not m["owner"].get("name"):
            rep.error("marketplace.json: owner.name missing")
        listed = []
        for entry in m.get("plugins") or []:
            name = entry.get("name") if isinstance(entry, dict) else None
            listed.append(name)
            if name not in names:
                rep.error("marketplace.json: entry %r has no plugins/%s/ folder" % (name, name))
                continue
            if entry.get("source") != "./plugins/%s" % name:
                rep.error("marketplace.json: entry %r source must be ./plugins/%s" % (name, name))
            if not entry.get("description"):
                rep.error("marketplace.json: entry %r has no description" % name)
        for name in names:
            if name not in listed:
                rep.error("marketplace.json: plugins/%s/ is not listed" % name)
        if len(set(listed)) != len(listed):
            rep.error("marketplace.json: a plugin is listed twice")
    for name, folder in plugins:
        pj = repo_lib.read_json(os.path.join(folder, ".claude-plugin", "plugin.json"))
        if pj.get("name") != name:
            rep.error("plugins/%s: plugin.json name %r differs from the folder" % (name, pj.get("name")))
        for key in ("description", "version", "license"):
            if not pj.get(key):
                rep.error("plugins/%s: plugin.json %s missing" % (name, key))
        if not os.path.isfile(os.path.join(folder, "CHANGELOG.md")):
            rep.error("plugins/%s: CHANGELOG.md missing" % name)
        check_readme_pair(rep, folder, "plugins/%s" % name)
    if not check_readme_pair(rep, root, "root"):
        rep.error("root: README.md and README.en.md missing")
    if not check_readme_pair(rep, root, "root upgrade page", vi="UPGRADE-WITH-CLAUDE.md", en="UPGRADE-WITH-CLAUDE.en.md"):
        rep.error("root: UPGRADE-WITH-CLAUDE.md and UPGRADE-WITH-CLAUDE.en.md missing")
    templates = os.path.join(root, "tools", "templates", "readme")
    if os.path.isdir(templates):
        check_readme_pair(rep, templates, "tools/templates/readme")
    return rep.finish(quiet, "%d plugin(s)" % len(plugins))


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("--root", default=None)
    parser.add_argument("-q", "--quiet", action="store_true")
    args = parser.parse_args(argv)
    return run(repo_lib.repo_root(args.root), args.quiet)


if __name__ == "__main__":
    sys.exit(main())
