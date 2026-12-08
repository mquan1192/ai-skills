#!/usr/bin/env python3
"""tag_check.py - a release tag names the version the repository holds.

Usage: python tools/tag_check.py [--root <repo>] [--tag <tag> ...] [--require] [-q]

Tags read: every --tag; else, in a CI tag build, $GITHUB_REF_NAME (when $GITHUB_REF_TYPE is "tag"); else, in a git
clone, the tags on HEAD (git tag --points-at HEAD). Forms (docs/maintainers/RELEASING.md):
  v<x.y.z>            the bundle: equals metadata.version of .claude-plugin/marketplace.json
  <plugin>--v<x.y.z>  one plugin, as `claude plugin tag` makes it: the plugin exists and its plugin.json version
                      equals x.y.z (one version for the bundle, so also metadata.version)
  <plugin>-v<x.y.z>   the form before 2.2.0: an error for 2.2.0 and later (use <plugin>--v<x.y.z>), else a warning
Any other tag is a warning (not a release tag). No tag found: OK, or an error with --require (tools/check.py
--release). Exit code: 0 = every release tag matches, 1 = a mismatch, or no tag with --require.
"""
import argparse
import os
import re
import shutil
import subprocess
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import repo_lib  # noqa: E402

BUNDLE = re.compile(r"^v(\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?)$")
PLUGIN = re.compile(r"^([a-z0-9][a-z0-9-]*?)--v(\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?)$")
OLD = re.compile(r"^([a-z0-9][a-z0-9-]*?)-v(\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?)$")


def head_tags(root):
    """(tags, where) from the CI environment or git; ([], reason) when there is none to read."""
    if os.environ.get("GITHUB_REF_TYPE") == "tag" and os.environ.get("GITHUB_REF_NAME"):
        return [os.environ["GITHUB_REF_NAME"]], "GITHUB_REF_NAME"
    git = shutil.which("git")
    if not git:
        return [], "git not found"
    top = subprocess.run([git, "-C", root, "rev-parse", "--show-toplevel"], stdout=subprocess.PIPE,
                         stderr=subprocess.PIPE)
    top_dir = top.stdout.decode("utf-8", "replace").strip()
    if top.returncode != 0 or os.path.normcase(os.path.abspath(top_dir)) != os.path.normcase(os.path.abspath(root)):
        return [], "not a git clone"          # a folder inside another repository is not this repository
    proc = subprocess.run([git, "-C", root, "tag", "--points-at", "HEAD"], stdout=subprocess.PIPE,
                          stderr=subprocess.PIPE)
    if proc.returncode != 0:
        return [], "no HEAD"
    return [t.strip() for t in proc.stdout.decode("utf-8", "replace").splitlines() if t.strip()], "git tags on HEAD"


def versions(root):
    data = repo_lib.read_json(os.path.join(root, ".claude-plugin", "marketplace.json"))
    bundle = (data.get("metadata") or {}).get("version")
    plugins = {}
    for name, folder in repo_lib.plugin_dirs(root):
        plugins[name] = repo_lib.read_json(os.path.join(folder, ".claude-plugin", "plugin.json")).get("version")
    return bundle, plugins


def check_tag(rep, tag, bundle, plugins):
    """True when the tag is a release tag (any form)."""
    m = BUNDLE.match(tag)
    if m:
        if m.group(1) != bundle:
            rep.error("tag %s: the bundle version is %s (marketplace.json metadata.version); tag v%s or change the "
                      "version" % (tag, bundle, bundle))
        return True
    m = PLUGIN.match(tag)
    if m:
        name, ver = m.groups()
        if name not in plugins:
            rep.error("tag %s: no plugin %r in plugins/" % (tag, name))
        elif ver != plugins[name]:
            rep.error("tag %s: plugins/%s/.claude-plugin/plugin.json says %s" % (tag, name, plugins[name]))
        elif ver != bundle:
            rep.error("tag %s: the bundle version is %s; every plugin takes it (tools/version_check.py)" % (tag, bundle))
        return True
    m = OLD.match(tag)
    if m and m.group(1) in plugins:
        name, ver = m.groups()
        if (repo_lib.semver_tuple(ver) or (0, 0, 0)) >= (2, 2, 0):
            rep.error("tag %s: old form; from 2.2.0 a plugin tag is %s--v%s (claude plugin tag)" % (tag, name, ver))
        else:
            rep.warn("tag %s: old form of a release before 2.2.0, not compared" % tag)
        return True
    rep.warn("tag %s: not a release tag (v<x.y.z> or <plugin>--v<x.y.z>), not compared" % tag)
    return False


def run(root, tags=None, require=False, quiet=False):
    rep = repo_lib.Report("tag")
    where = "--tag"
    if not tags:
        tags, where = head_tags(root)
    try:
        bundle, plugins = versions(root)
    except (OSError, ValueError) as exc:
        rep.error("marketplace.json or a plugin.json not readable: %s" % exc)
        return rep.finish(quiet)
    found = sum(1 for tag in tags if check_tag(rep, tag, bundle, plugins))
    if not found and require:
        rep.error("no release tag (%s); a release needs v%s on the release commit" % (where, bundle))
    summary = ("%d release tag(s) from %s, version %s" % (found, where, bundle)) if found else (
        "no release tag (%s)" % where)
    return rep.finish(quiet, summary)


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("--root", default=None)
    parser.add_argument("--tag", action="append", default=[])
    parser.add_argument("--require", action="store_true", help="no release tag is an error (release)")
    parser.add_argument("-q", "--quiet", action="store_true")
    args = parser.parse_args(argv)
    return run(repo_lib.repo_root(args.root), args.tag, args.require, args.quiet)


if __name__ == "__main__":
    sys.exit(main())
