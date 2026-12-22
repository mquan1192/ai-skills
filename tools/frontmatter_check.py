#!/usr/bin/env python3
"""frontmatter_check.py - check the frontmatter of every SKILL.md in plugins/*/skills/*/.

Usage: python tools/frontmatter_check.py [--root <repo>] [--plugin <plugin folder> ...] [-q]

Rules:
  name         required, equals the folder name, lower case + digits + hyphens, <= 64 characters
               (over 20 is a warning), no "claude" / "anthropic", starts with "<plugin>-"
               unless it is the only skill of the plugin and equals the plugin name.
               Plugins in SHORT_NAMES (a group of skills called /<plugin>:<skill>) use short names instead:
               the name must not start with "<plugin>-", because the folder installer adds that prefix
               (design: skill web, folder install design-web; kb: skill search, folder install kb-search; since
               2.3 every plugin). A plugin in MAIN_SKILL may also keep one skill named as the plugin.
  description  required, <= 1,024 characters, no "<" or ">", at least two parts split by " | ":
               Vietnamese first, English second (Japanese keywords may follow); no "only use in the ... session"
  booleans     disable-model-invocation, user-invocable, background are true / false
  other keys   allowed: see KNOWN; anything else is a warning
Exit code: 0 = no error, 1 = at least one error.
"""
import argparse
import os
import re
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import repo_lib  # noqa: E402

# the fields of the frontmatter table in the Claude Code skills reference (read 2026-12-22)
KNOWN = ("name", "description", "when_to_use", "argument-hint", "arguments", "disable-model-invocation",
         "user-invocable", "allowed-tools", "disallowed-tools", "model", "effort", "context", "agent",
         "background", "hooks", "paths", "shell", "metadata", "license", "compatibility")
BOOLEAN = ("disable-model-invocation", "user-invocable", "background")
SHORT_NAMES = ("q-design", "q-write", "q-review", "q-code", "q-kb", "q-flow",
               "q-core", "q-lab", "q-lang", "q-motion", "q-research", "q-stack", "q-video")
MAIN_SKILL = ("q-write",)   # short-name plugins whose main skill keeps the plugin name
NAME =re.compile(r"^[a-z0-9]+(-[a-z0-9]+)*$")
VI_LETTER = re.compile("[ăâđêôơưẠ-ỹ]", re.IGNORECASE)
SESSION_ONLY = re.compile(r"chỉ dùng trong phiên|only (use|for) (it )?in (the|a) .*session", re.IGNORECASE)


def check_skill(rep, plugin, skill_count, folder_name, path):
    rel = os.path.relpath(path, os.path.dirname(os.path.dirname(os.path.dirname(path)))).replace(os.sep, "/")
    where = "%s/%s" % (plugin, rel)
    data, _body, error = repo_lib.split_frontmatter(repo_lib.read_text(path))
    if error:
        rep.error("%s: %s" % (where, error))
        return
    name = data.get("name")
    if not isinstance(name, str) or not name:
        rep.error("%s: name missing" % where)
    else:
        if name != folder_name:
            rep.error("%s: name %r differs from the folder name" % (where, name))
        if not NAME.match(name) or len(name) > 64:
            rep.error("%s: name must be lower case letters, digits and hyphens, <= 64 characters" % where)
        elif len(name) > 20:
            rep.warn("%s: name longer than 20 characters" % where)
        if "claude" in name or "anthropic" in name:
            rep.error("%s: name must not contain claude / anthropic" % where)
        single = skill_count == 1 and name == plugin
        if plugin in SHORT_NAMES:
            if name.startswith(plugin + "-") or (name == plugin and plugin not in MAIN_SKILL):
                rep.error("%s: plugin %s uses short skill names: %r must not repeat the plugin name" % (
                    where, plugin, name))
        elif not single and not name.startswith(plugin + "-"):
            rep.error("%s: name must start with %s- (or be the plugin name for a one-skill plugin)" % (where, plugin))
    desc = data.get("description")
    if not isinstance(desc, str) or not desc.strip():
        rep.error("%s: description missing" % where)
    else:
        if len(desc) > 1024:
            rep.error("%s: description longer than 1,024 characters" % where)
        if "<" in desc or ">" in desc:
            rep.error("%s: description contains < or >" % where)
        parts = [p.strip() for p in desc.split(" | ")]
        if len(parts) < 2 or not all(parts[:2]):
            rep.error("%s: description needs a Vietnamese part and an English part split by ' | '" % where)
        else:
            if not VI_LETTER.search(parts[0]):
                rep.error("%s: the first part of description must be Vietnamese" % where)
            if VI_LETTER.search(parts[1]):
                rep.error("%s: the second part of description must be English" % where)
        if SESSION_ONLY.search(desc):
            rep.error("%s: description must not limit the skill to a session or a team role" % where)
    for key in BOOLEAN:
        if key in data and not isinstance(data[key], bool):
            rep.error("%s: %s must be true or false" % (where, key))
    for key in data:
        if key not in KNOWN:
            rep.warn("%s: unknown frontmatter key %s" % (where, key))


def run(root, plugin_folders=None, quiet=False):
    rep = repo_lib.Report("frontmatter")
    if plugin_folders:
        plugins = [(repo_lib.plugin_name(p), os.path.abspath(p)) for p in plugin_folders]
    else:
        plugins = repo_lib.plugin_dirs(root)
    count = 0
    for plugin, folder in plugins:
        skills = repo_lib.skill_dirs(folder)
        for name, skill in skills:
            check_skill(rep, plugin, len(skills), name, os.path.join(skill, "SKILL.md"))
            count += 1
    return rep.finish(quiet, "%d SKILL.md in %d plugin(s)" % (count, len(plugins)))


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("--root", default=None)
    parser.add_argument("--plugin", action="append", default=[])
    parser.add_argument("-q", "--quiet", action="store_true")
    args = parser.parse_args(argv)
    return run(repo_lib.repo_root(args.root), args.plugin, args.quiet)


if __name__ == "__main__":
    sys.exit(main())
