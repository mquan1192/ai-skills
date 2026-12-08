#!/usr/bin/env python3
"""sync_shared.py - copy the shared files of shared/ into each plugin, or check that the copies match.

Usage:
  python tools/sync_shared.py --check [--root <repo>]   (default; writes nothing)
  python tools/sync_shared.py --write [--root <repo>]
  ... [--only <src>]   only the map entries whose src is <src> (repeatable), e.g. --only aiskills: a card that may
                       write the lib/aiskills copies but not hooks/run-hook.sh (a protected path) syncs just those

The map is shared/sync-map.json: {"plugins": [...], "files": [{"src", "dest", "plugins"?}], "extra": [{"src", "dest"}]};
src is a file or a folder under shared/; in "files" dest is relative to plugins/<name>/, in "extra" to the
repository root (the folder two levels above dest must exist). A folder is copied whole; files in the destination
folder that the source does not have count as a difference (--write removes them).
--check compares SHA-256 and exits 1 on any difference. No symlinks: git on Windows turns them into text files.
"""
import argparse
import hashlib
import os
import shutil
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import repo_lib  # noqa: E402


def sha(path):
    with open(path, "rb") as handle:
        return hashlib.sha256(handle.read()).hexdigest()


def pairs(root, only=None):
    """[(plugin, source abs, destination abs, relative label)] for every file the map covers,
    plus (plugin, None, destination abs, label) for extra files in a destination folder.
    only: a set of src values; other map entries are left out."""
    shared = os.path.join(root, "shared")
    smap = repo_lib.read_json(os.path.join(shared, "sync-map.json"))
    jobs = []  # (owner folder that must exist, source, destination base, label prefix)
    for item in smap.get("files", []):
        if only and item["src"] not in only:
            continue
        for plugin in item.get("plugins") or smap["plugins"]:
            jobs.append((os.path.join(root, "plugins", plugin), item["src"],
                         os.path.join(root, "plugins", plugin, *item["dest"].split("/")),
                         "plugins/%s/%s" % (plugin, item["dest"])))
    for item in smap.get("extra", []):
        if only and item["src"] not in only:
            continue
        dest = os.path.join(root, *item["dest"].split("/"))
        jobs.append((os.path.dirname(os.path.dirname(dest)), item["src"], dest, item["dest"]))
    out = []
    for owner, src_rel, base, label in jobs:
        src = os.path.join(shared, *src_rel.split("/"))
        if os.path.isdir(src):
            have = set(repo_lib.walk_files(src))
            for rel in sorted(have):
                out.append((owner, os.path.join(src, *rel.split("/")), os.path.join(base, *rel.split("/")),
                            "%s/%s" % (label, rel)))
            if os.path.isdir(base):
                for rel in repo_lib.walk_files(base):
                    if rel not in have:
                        out.append((owner, None, os.path.join(base, *rel.split("/")), "%s/%s" % (label, rel)))
        else:
            out.append((owner, src, base, label))
    return out


def run(root, write=False, quiet=False, only=None):
    rep = repo_lib.Report("sync-shared")
    items = pairs(root, set(only or []))
    if only and not items:
        rep.error("--only %s: no entry of shared/sync-map.json has that src" % ", ".join(only))
    changed = 0
    for owner, src, dest, label in items:
        if not os.path.isdir(owner):
            rep.error("%s: target folder missing" % os.path.relpath(owner, root).replace(os.sep, "/"))
            continue
        if src is None:
            if write:
                os.remove(dest)
                changed += 1
            else:
                rep.error("extra file in a shared copy: %s" % label)
            continue
        if os.path.isfile(dest) and sha(dest) == sha(src):
            continue
        if write:
            os.makedirs(os.path.dirname(dest), exist_ok=True)
            shutil.copyfile(src, dest)
            changed += 1
        else:
            rep.error("%s: %s" % ("missing" if not os.path.isfile(dest) else "differs from shared/", label))
    return rep.finish(quiet, "%d copies %s" % (len(items), ("updated: %d" % changed) if write else "checked"))


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--check", action="store_true")
    mode.add_argument("--write", action="store_true")
    parser.add_argument("--root", default=None)
    parser.add_argument("-q", "--quiet", action="store_true")
    parser.add_argument("--only", action="append", default=[], metavar="SRC")
    args = parser.parse_args(argv)
    return run(repo_lib.repo_root(args.root), args.write, args.quiet, args.only)


if __name__ == "__main__":
    sys.exit(main())
