#!/usr/bin/env python3
"""version_check.py - the version of each plugin is the same in its three places.

Usage: python tools/version_check.py [--root <repo>] [-q]

Places: .claude-plugin/plugin.json "version", MANIFEST.json "version", first version heading of CHANGELOG.md
("## [x.y.z]" or "## x.y.z"). The version is SemVer. The plugin entries of .claude-plugin/marketplace.json
carry no "version": the plugin manifest is the one place for it.
Exit code: 0 = all match, 1 = a difference or a missing place.
"""
import argparse
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import repo_lib  # noqa: E402


def run(root, quiet=False):
    rep = repo_lib.Report("versions")
    plugins = repo_lib.plugin_dirs(root)
    seen = []
    for name, folder in plugins:
        pj = repo_lib.read_json(os.path.join(folder, ".claude-plugin", "plugin.json")).get("version")
        mpath = os.path.join(folder, "MANIFEST.json")
        mj = repo_lib.read_json(mpath).get("version") if os.path.isfile(mpath) else None
        cl = repo_lib.changelog_version(os.path.join(folder, "CHANGELOG.md"))
        if not repo_lib.semver_tuple(pj):
            rep.error("%s: plugin.json version %r is not SemVer" % (name, pj))
        if mj != pj:
            rep.error("%s: MANIFEST.json version %r != plugin.json %r" % (name, mj, pj))
        if cl != pj:
            rep.error("%s: CHANGELOG.md version %r != plugin.json %r" % (name, cl, pj))
        seen.append("%s %s" % (name, pj))
    mpath = os.path.join(root, ".claude-plugin", "marketplace.json")
    if os.path.isfile(mpath):
        for entry in repo_lib.read_json(mpath).get("plugins") or []:
            if isinstance(entry, dict) and "version" in entry:
                rep.error("marketplace.json: entry %r has a version; keep it only in plugin.json" % entry.get("name"))
    return rep.finish(quiet, ", ".join(seen) or "no plugin")


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("--root", default=None)
    parser.add_argument("-q", "--quiet", action="store_true")
    args = parser.parse_args(argv)
    return run(repo_lib.repo_root(args.root), args.quiet)


if __name__ == "__main__":
    sys.exit(main())
