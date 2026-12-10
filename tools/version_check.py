#!/usr/bin/env python3
"""version_check.py - one version for the whole bundle, the same in every place that holds it.

Usage: python tools/version_check.py [--root <repo>] [-q]

The bundle version is "metadata.version" of .claude-plugin/marketplace.json (SemVer). Every plugin carries the same
version in its three places: .claude-plugin/plugin.json "version", MANIFEST.json "version" and the first version
heading of CHANGELOG.md ("## [x.y.z]" or "## x.y.z"). A plugin that did not change still takes the new number at
release. The plugin entries of marketplace.json carry no "version": plugin.json is the place for it.
The root CHANGELOG.md (one row per release, links to the six plugin CHANGELOG files) starts with a heading of the
bundle version too.
Every error line says which file to change. Exit code: 0 = all match, 1 = a difference or a missing place.
"""
import argparse
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import repo_lib  # noqa: E402

MARKETPLACE = os.path.join(".claude-plugin", "marketplace.json")


def bundle_version(root):
    """(version or None, error or None) from marketplace.json metadata.version."""
    path = os.path.join(root, MARKETPLACE)
    if not os.path.isfile(path):
        return None, "marketplace.json missing: .claude-plugin/marketplace.json holds the bundle version"
    try:
        data = repo_lib.read_json(path)
    except ValueError:
        return None, "marketplace.json is not valid JSON"
    version = (data.get("metadata") or {}).get("version") if isinstance(data, dict) else None
    if not repo_lib.semver_tuple(version):
        return None, ("marketplace.json: metadata.version %r is not SemVer; set it to the bundle version, "
                      "for example \"2.2.0\"" % (version,))
    return version, None


def run(root, quiet=False):
    rep = repo_lib.Report("versions")
    bundle, problem = bundle_version(root)
    if problem:
        rep.error(problem)
    seen = []
    for name, folder in repo_lib.plugin_dirs(root):
        pj = repo_lib.read_json(os.path.join(folder, ".claude-plugin", "plugin.json")).get("version")
        mpath = os.path.join(folder, "MANIFEST.json")
        mj = repo_lib.read_json(mpath).get("version") if os.path.isfile(mpath) else None
        cl = repo_lib.changelog_version(os.path.join(folder, "CHANGELOG.md"))
        if not repo_lib.semver_tuple(pj):
            rep.error("%s: plugin.json version %r is not SemVer" % (name, pj))
        elif bundle and pj != bundle:
            rep.error("%s: plugin.json version %s != bundle %s (marketplace.json metadata.version); one version "
                      "for every plugin: set plugin.json, add the CHANGELOG.md heading, then build_manifest.py --write"
                      % (name, pj, bundle))
        if mj != pj:
            rep.error("%s: MANIFEST.json version %r != plugin.json %r; run python tools/build_manifest.py --write"
                      % (name, mj, pj))
        if cl != pj:
            rep.error("%s: CHANGELOG.md version %r != plugin.json %r; the first '## [x.y.z]' heading must be the "
                      "plugin version" % (name, cl, pj))
        seen.append(name)
    root_cl = os.path.join(root, "CHANGELOG.md")
    if not os.path.isfile(root_cl):
        rep.error("CHANGELOG.md missing at the repository root: add it with a '## [%s]' heading and one line per "
                  "plugin CHANGELOG" % (bundle or "x.y.z"))
    elif bundle and repo_lib.changelog_version(root_cl) != bundle:
        rep.error("CHANGELOG.md (root): first version heading %r != bundle %s; add a '## [%s]' section at the top"
                  % (repo_lib.changelog_version(root_cl), bundle, bundle))
    mpath = os.path.join(root, MARKETPLACE)
    if os.path.isfile(mpath):
        try:
            entries = repo_lib.read_json(mpath).get("plugins") or []
        except (ValueError, AttributeError):
            entries = []
        for entry in entries:
            if isinstance(entry, dict) and "version" in entry:
                rep.error("marketplace.json: entry %r has a version; keep it only in plugin.json" % entry.get("name"))
    summary = "bundle %s: %s" % (bundle or "?", ", ".join(seen) or "no plugin")
    return rep.finish(quiet, summary)


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("--root", default=None)
    parser.add_argument("-q", "--quiet", action="store_true")
    args = parser.parse_args(argv)
    return run(repo_lib.repo_root(args.root), args.quiet)


if __name__ == "__main__":
    sys.exit(main())
