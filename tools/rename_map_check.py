#!/usr/bin/env python3
"""rename_map_check.py - check shared/rename-map.json (old name -> new name table).

Usage: python tools/rename_map_check.py [--root <repo>] [--map <file>] [-q]

  schema     "schema": 1, "since" SemVer, "entries" list
  rows       kind in KINDS; package is a plugin name or "*"; old non-empty; new string or null (null needs a note);
             redirect true / false (true only for kind "skill"); remove_in SemVer and later than "since"
  unique     one row per (kind, package, old)
  skills     a skill row whose plugin already has skills: the new name (or <plugin>:<skill>), followed through
             later rows of the same plugin whose old name it is (q-kb-search -> kb-search -> kb:search), exists as a
             skill folder of that plugin; a chain never loops;
             no old skill name is still a skill folder
  3.0 rename a plugin row (kb -> q-kb) names a plugin folder under its old or its new name. Until the folders are
             renamed (plugins/q-kb/ missing, plugins/kb/ present) a skill row "<old plugin>:<skill>" of that plugin
             names a skill folder that exists under the old plugin; after the rename the "skills" rule applies.
  due        a row whose remove_in is not later than the plugin's current version is reported: the redirect
             or old-name support must be removed in that release (and only then)
Exit code: 0 = no error, 1 = at least one error.
"""
import argparse
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import repo_lib  # noqa: E402

KINDS = ("plugin", "skill", "hook", "command", "script", "tool", "config", "marker", "doc")
PACKAGES = ("kb", "flow", "writing-style", "design", "review", "code",
            # the plugins of 3.0 (Q Kit); rows of a renamed plugin carry its new name
            "q-core", "q-kb", "q-flow", "q-write", "q-design", "q-review", "q-code", "q-lab", "q-motion", "q-video",
            "q-research")


def final_skill(rows, pkg, new):
    """The skill name a skill row leads to at last: follows rows of pkg whose old name is the current name.
    None when the chain loops."""
    nxt = dict((r.get("old"), r.get("new")) for r in rows if isinstance(r, dict) and r.get("kind") == "skill"
               and r.get("package") == pkg and isinstance(r.get("new"), str))
    seen = set()
    name = new
    while True:
        skill = name[len(pkg) + 1:] if name.startswith(pkg + ":") else name
        if skill in seen:
            return None
        seen.add(skill)
        if skill not in nxt or nxt[skill] == name:
            return skill
        name = nxt[skill]


def run(root, map_file=None, quiet=False):
    rep = repo_lib.Report("rename-map")
    path = map_file or os.path.join(root, "shared", "rename-map.json")
    try:
        data = repo_lib.read_json(path)
    except (OSError, ValueError) as exc:
        rep.error("cannot read the rename map: %s" % exc.__class__.__name__)
        return rep.finish(quiet)
    plugins = dict(repo_lib.plugin_dirs(root))
    if data.get("schema") != 1:
        rep.error("schema must be 1")
    since = repo_lib.semver_tuple(data.get("since"))
    if not since:
        rep.error("since must be SemVer")
    entries = data.get("entries")
    if not isinstance(entries, list) or not entries:
        rep.error("entries must be a non-empty list")
        return rep.finish(quiet)
    # plugin renames: new plugin name -> old plugin name (kb -> q-kb)
    renamed = dict((r.get("new"), r.get("old")) for r in entries if isinstance(r, dict) and r.get("kind") == "plugin"
                   and r.get("since") and isinstance(r.get("new"), str) and r.get("new") == r.get("package"))
    forward = dict((before, after) for after, before in renamed.items())
    waiting = 0
    seen = set()
    for n, row in enumerate(entries, 1):
        where = "row %d" % n
        if not isinstance(row, dict):
            rep.error("%s: not an object" % where)
            continue
        kind, pkg, old, new = row.get("kind"), row.get("package"), row.get("old"), row.get("new", "")
        if kind not in KINDS:
            rep.error("%s: unknown kind %r" % (where, kind))
        if pkg != "*" and pkg not in PACKAGES:
            rep.error("%s: unknown package %r" % (where, pkg))
        if not isinstance(old, str) or not old:
            rep.error("%s: old missing" % where)
        if new is None:
            if not row.get("note"):
                rep.error("%s: new is null without a note" % where)
        elif not isinstance(new, str) or not new:
            rep.error("%s: new must be a name or null" % where)
        if not isinstance(row.get("redirect"), bool):
            rep.error("%s: redirect must be true or false" % where)
        elif row["redirect"] and kind != "skill":
            rep.error("%s: only skill rows can have a redirect" % where)
        rin = repo_lib.semver_tuple(row.get("remove_in"))
        if not rin:
            rep.error("%s: remove_in must be SemVer" % where)
        elif since and rin <= since:
            rep.error("%s: remove_in must be later than since" % where)
        key = (kind, pkg, old)
        if key in seen:
            rep.error("%s: duplicate row %s %s %s" % (where, kind, pkg, old))
        seen.add(key)
        folder = plugins.get(pkg)
        if kind == "plugin" and row.get("since") and new in renamed and not (folder or plugins.get(old)):
            rep.error("%s: plugin %s: neither plugins/%s/ nor plugins/%s/ exists" % (where, old, old, new))
        before = renamed.get(pkg) if not folder else None
        if kind == "skill" and before and plugins.get(before) and isinstance(old, str):
            waiting += 1
            plugin, sep, skill = old.partition(":")
            names = [s for s, _ in repo_lib.skill_dirs(plugins[before])]
            if not sep or plugin != before:
                rep.error("%s: old name %s must be %s:<skill> (the plugin before the rename)" % (where, old, before))
            elif skill not in names:
                rep.error("%s: old skill %s not found in plugins/%s/skills/" % (where, old, before))
        if kind == "skill" and folder:
            skills = [s for s, _ in repo_lib.skill_dirs(folder)]
            if skills:
                skill = final_skill(entries, pkg, new) if new else new
                if new and skill is None:
                    rep.error("%s: the chain of skill names from %s loops" % (where, old))
                elif skill and skill not in skills:
                    rep.error("%s: new skill %s not found in plugins/%s/skills/" % (where, new, pkg))
                if old in skills:
                    rep.error("%s: old skill %s still exists in plugins/%s/skills/" % (where, old, pkg))
        # a row of a plugin renamed at 3.0 (kb -> q-kb) is due against the folder under the new name
        due_folder = folder or plugins.get(forward.get(pkg))
        if due_folder and rin:
            version = repo_lib.semver_tuple(
                repo_lib.read_json(os.path.join(due_folder, ".claude-plugin", "plugin.json")).get("version"))
            if version and version >= rin:
                rep.warn("%s: %s %s is due for removal in %s (plugin %s is at %s)" % (
                    where, kind, old, row.get("remove_in"), pkg, ".".join(map(str, version))))
    extra = "; %d skill row(s) wait for the plugin folder rename" % waiting if waiting else ""
    return rep.finish(quiet, "%d row(s)%s" % (len(entries), extra))


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("--root", default=None)
    parser.add_argument("--map", default=None)
    parser.add_argument("-q", "--quiet", action="store_true")
    args = parser.parse_args(argv)
    return run(repo_lib.repo_root(args.root), args.map, args.quiet)


if __name__ == "__main__":
    sys.exit(main())
