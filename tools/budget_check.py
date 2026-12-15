#!/usr/bin/env python3
"""budget_check.py - static token budget of every plugin (limits in tools/budget.json).

Usage: python tools/budget_check.py [--root <repo>] [--budget <file>] [--plugin <plugin folder> ...] [-q]

Measured layers (characters = Unicode code points, bytes = UTF-8 bytes):
  description     each skill: target / max characters; sum per plugin; sum of all plugins. The sums count only
                  the skills the model may call: a skill with "disable-model-invocation: true" is called by the
                  user alone, and Claude Code does not load its description (owner's /context, 2026-12-07: a
                  session with --plugin-dir plugins/q-kb listed kb-engine and kb-search (2.2 names), not kb-request or
                  kb-update). Its own target / max still apply; it is listed as "manual" in the result line
                  A "when_to_use" key counts in the sums too (Claude Code adds it after the description in the
                  skill listing); the per-skill target / max apply to the description alone (3.0.0)
  rules           text that is always loaded (CLAUDE.md fragment, rules/*.md) per plugin; sum of all;
                  a line that pulls in a file with "@path" is an error
  skill_body      each SKILL.md: target / max lines and bytes
  references      each file under skills/*/references/: max bytes; a table of contents when longer than
                  toc_after_lines; no sub-folders deeper than max_depth. A folder in references.exempt
                  ("folder" = <plugin>/skills/<skill>/references/<sub>/, "max_depth", "reason") skips the size and
                  table-of-contents limits and allows its own depth; every entry needs a reason
  size            number of plugins and of skills (all, manual ones included): max_plugins / max_skills; at the
                  cap a new skill or plugin replaces or merges one (docs/maintainers/STANDARDS.md)
  paths           named reading paths from budget.json ("paths": {"<plugin>": [{"name", "files"}]}): sum of bytes
Hook output is not static and is tested by each plugin's hook tests.
Exit code: 0 = within every max (warnings allowed), 1 = at least one max exceeded.
"""
import argparse
import fnmatch
import os
import re
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import repo_lib  # noqa: E402

TOC = re.compile(r"^#+\s*(table of contents|contents|mục lục|目次)\s*$", re.IGNORECASE | re.MULTILINE)
AT_INCLUDE = re.compile(r"^\s*@[\w./\\-]+\s*$", re.MULTILINE)


def has_toc(text):
    head = "\n".join(text.splitlines()[:60])
    return bool(TOC.search(head)) or head.count("](#") >= 3


def rule_files(folder, patterns):
    out = []
    for rel in repo_lib.walk_files(folder):
        if any(fnmatch.fnmatch(rel, p) for p in patterns):
            out.append(rel)
    return out


def check_plugin(rep, budget, plugin, folder, totals):
    d, r, s, ref = budget["description"], budget["rules"], budget["skill_body"], budget["references"]
    desc_sum = manual_sum = 0
    for name, skill in repo_lib.skill_dirs(folder):
        path = os.path.join(skill, "SKILL.md")
        raw = open(path, "rb").read()
        text = raw.decode("utf-8-sig")
        data, _body, error = repo_lib.split_frontmatter(text)
        where = "%s/skills/%s/SKILL.md" % (plugin, name)
        if not error and isinstance(data.get("description"), str):
            n = len(data["description"])
            wtu = data.get("when_to_use")
            loaded = n + (len(wtu) if isinstance(wtu, str) else 0)   # Claude Code appends when_to_use to the listing
            if data.get("disable-model-invocation") is True:
                manual_sum += loaded     # never loaded: not part of the always-on sums
            else:
                desc_sum += loaded
            if n > d["max_chars"]:
                rep.error("%s: description %d characters > max %d" % (where, n, d["max_chars"]))
            elif n > d["target_chars"]:
                rep.warn("%s: description %d characters > target %d" % (where, n, d["target_chars"]))
        lines = text.count("\n") + (0 if text.endswith("\n") else 1)
        if lines > s["max_lines"] or len(raw) > s["max_bytes"]:
            rep.error("%s: %d lines / %d bytes > max %d lines / %d bytes" % (
                where, lines, len(raw), s["max_lines"], s["max_bytes"]))
        elif lines > s["target_lines"] or len(raw) > s["target_bytes"]:
            rep.warn("%s: %d lines / %d bytes > target %d lines / %d bytes" % (
                where, lines, len(raw), s["target_lines"], s["target_bytes"]))
        refs = os.path.join(skill, "references")
        for rel in (repo_lib.walk_files(refs) if os.path.isdir(refs) else []):
            rwhere = "%s/skills/%s/references/%s" % (plugin, name, rel)
            exempt = next((e for e in ref.get("exempt", ()) if rwhere.startswith(e["folder"])), None)
            if exempt:
                if rel.count("/") >= exempt["max_depth"]:
                    rep.error("%s: references deeper than %d level" % (rwhere, exempt["max_depth"]))
                continue
            if rel.count("/") >= ref["max_depth"]:
                rep.error("%s: references deeper than %d level" % (rwhere, ref["max_depth"]))
            rraw = open(os.path.join(refs, *rel.split("/")), "rb").read()
            if len(rraw) > ref["max_bytes"]:
                rep.error("%s: %d bytes > max %d" % (rwhere, len(rraw), ref["max_bytes"]))
            if rel.endswith(".md"):
                rtext = rraw.decode("utf-8-sig", errors="replace")
                if rtext.count("\n") > ref["toc_after_lines"] and not has_toc(rtext):
                    rep.error("%s: over %d lines without a table of contents" % (rwhere, ref["toc_after_lines"]))
    if desc_sum > d["max_chars_per_plugin"]:
        rep.error("%s: descriptions %d characters > max %d per plugin" % (plugin, desc_sum, d["max_chars_per_plugin"]))
    rule_sum = 0
    for rel in rule_files(folder, r["files"]):
        text = repo_lib.read_text(os.path.join(folder, *rel.split("/")))
        rule_sum += len(text)
        if AT_INCLUDE.search(text):
            rep.error("%s/%s: always-loaded text pulls in a file with @" % (plugin, rel))
    if rule_sum > r["max_chars_per_plugin"]:
        rep.error("%s: always-loaded rules %d characters > max %d per plugin" % (plugin, rule_sum, r["max_chars_per_plugin"]))
    for item in budget.get("paths", {}).get(plugin, []):
        size = 0
        for rel in item.get("files", []):
            p = os.path.join(folder, *rel.split("/"))
            if not os.path.isfile(p):
                rep.error("%s: path %r lists a missing file %s" % (plugin, item.get("name"), rel))
                continue
            size += os.path.getsize(p)
        if size > budget["path"]["max_bytes"]:
            rep.error("%s: path %r %d bytes > max %d" % (plugin, item.get("name"), size, budget["path"]["max_bytes"]))
    totals.append((plugin, desc_sum, rule_sum, manual_sum))


def run(root, budget_file=None, plugin_folders=None, quiet=False):
    rep = repo_lib.Report("budget")
    budget = repo_lib.read_json(budget_file or os.path.join(repo_lib.TOOLS, "budget.json"))
    if plugin_folders:
        plugins = [(os.path.basename(os.path.normpath(p)), os.path.abspath(p)) for p in plugin_folders]
    else:
        plugins = repo_lib.plugin_dirs(root)
    for e in budget["references"].get("exempt", ()):
        folder = str(e.get("folder", ""))
        if "/references/" not in folder or not folder.endswith("/") or not str(e.get("reason", "")).strip() \
                or not isinstance(e.get("max_depth"), int):
            rep.error("budget.json: references.exempt entry %r needs folder (…/references/<sub>/), max_depth and a reason"
                      % e.get("folder"))
    totals = []
    for plugin, folder in plugins:
        check_plugin(rep, budget, plugin, folder, totals)
    all_desc = sum(t[1] for t in totals)
    all_rule = sum(t[2] for t in totals)
    a = budget["always_on_all"]
    if all_desc > a["max_description_chars"]:
        rep.error("all plugins: descriptions %d characters > max %d" % (all_desc, a["max_description_chars"]))
    if all_rule > a["max_rule_chars"]:
        rep.error("all plugins: always-loaded rules %d characters > max %d" % (all_rule, a["max_rule_chars"]))
    all_manual = sum(t[3] for t in totals)
    size = budget.get("size") or {}
    skills = sum(len(repo_lib.skill_dirs(folder)) for _plugin, folder in plugins)
    if size.get("max_plugins") is not None and len(plugins) > size["max_plugins"]:
        rep.error("all plugins: %d plugins > max %d; merge or drop one before adding one" % (len(plugins), size["max_plugins"]))
    if size.get("max_skills") is not None and skills > size["max_skills"]:
        rep.error("all plugins: %d skills > max %d; a new skill must replace or merge one" % (skills, size["max_skills"]))
    detail = ", ".join("%s %d+%d" % t[:3] for t in totals)
    return rep.finish(quiet, "always on: %d description + %d rule characters (%s); manual skills, not counted: %d "
                             "characters; %d plugin(s), %d skill(s)" % (all_desc, all_rule, detail or "no plugin",
                                                                       all_manual, len(plugins), skills))


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("--root", default=None)
    parser.add_argument("--budget", default=None)
    parser.add_argument("--plugin", action="append", default=[])
    parser.add_argument("-q", "--quiet", action="store_true")
    args = parser.parse_args(argv)
    return run(repo_lib.repo_root(args.root), args.budget, args.plugin, args.quiet)


if __name__ == "__main__":
    sys.exit(main())
