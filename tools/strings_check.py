#!/usr/bin/env python3
"""strings_check.py - every fixed text a script asks for by key is in the string tables.

Usage: python tools/strings_check.py [--root <repo>] [-q]

A hook, installer or helper prints its fixed lines with ``strings.t("kb.guard.search")``. A key that no table
holds does not break the script (``t`` returns the key itself), so the user would see "kb.guard.search" on the
screen and no test would fail. This check closes that gap:

  keys     every literal key of a ``.t("<key>")`` call in a .py file (the copies under lib/ and the tests excepted)
           is in the vi table AND in the en table of the tables that file may read: the i18n/ folders of its own
           plugin (or of shared/, or of tools/sample-plugin), shared/aiskills/i18n and shared/migrate/i18n
  dynamic  a call whose key is not a literal (a variable, a prefix + a variable) cannot be checked; it is
           counted in the summary line, never an error

Completeness of the tables themselves (vi and en hold the same keys) is tested in tools/tests/test_config_i18n.py.
Exit code: 0 = no error, 1 = at least one error.
"""
import argparse
import json
import os
import re
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import repo_lib  # noqa: E402

CALL = re.compile(r"\.t\(\s*(?:([\"'])([^\"'\n]*)\1(?=\s*[,)])|(\S[^,)]*))")   # literal key | anything else
KEY = re.compile(r"^[a-z][a-z0-9_]*(\.[a-z0-9_]+)+$")
LITERAL = re.compile(r"[\"']([a-z][a-z0-9_]*(?:\.[a-z0-9_]+)+)[\"']")
SKIP_DIRS = ("__pycache__", ".git", "lib", "tests", "node_modules")
REQUIRED = ("vi", "en")
SHARED_FOLDERS = (("shared", "aiskills", "i18n"), ("shared", "migrate", "i18n"))


def i18n_folders(base):
    """Every i18n/ folder under base that holds vi.json (lib/ copies excepted)."""
    out = []
    for folder, dirs, _files in os.walk(base):
        dirs[:] = sorted(d for d in dirs if d not in ("__pycache__", ".git", "lib"))
        if os.path.basename(folder) == "i18n" and os.path.isfile(os.path.join(folder, "vi.json")):
            out.append(folder)
    return out


def table_keys(folders, code):
    keys = set()
    for folder in folders:
        path = os.path.join(folder, code + ".json")
        if os.path.isfile(path):
            try:
                data = repo_lib.read_json(path)
            except ValueError:
                continue
            if isinstance(data, dict):
                keys.update(k for k in data if isinstance(k, str))
    return keys


def owner_of(root, rel):
    """The folder a script belongs to: plugins/<name>, tools/sample-plugin, or shared."""
    parts = rel.split("/")
    if parts[0] == "plugins" and len(parts) > 2:
        return "/".join(parts[:2])
    if parts[0] == "tools" and len(parts) > 2 and parts[1] == "sample-plugin":
        return "tools/sample-plugin"
    if parts[0] == "shared":
        return "shared"
    return None


def scripts(root):
    """[(relative path, owner)] of the .py files whose calls are checked."""
    out = []
    for top in ("plugins", "shared", os.path.join("tools", "sample-plugin")):
        base = os.path.join(root, top)
        for folder, dirs, files in os.walk(base):
            dirs[:] = sorted(d for d in dirs if d not in SKIP_DIRS)
            for name in sorted(files):
                if name.endswith(".py"):
                    rel = os.path.relpath(os.path.join(folder, name), root).replace(os.sep, "/")
                    owner = owner_of(root, rel)
                    if owner:
                        out.append((rel, owner))
    return out


def scan(root):
    """(problems, checked, dynamic): problems are 'path:line key  missing in vi / en'."""
    shared = [os.path.join(root, *p) for p in SHARED_FOLDERS if os.path.isdir(os.path.join(root, *p))]
    cache = {}
    problems, checked, dynamic = [], 0, 0
    for rel, owner in scripts(root):
        if owner not in cache:
            own = i18n_folders(os.path.join(root, *owner.split("/")))
            folders = own + [f for f in shared if f not in own]
            cache[owner] = dict((code, table_keys(folders, code)) for code in REQUIRED)
        tables = cache[owner]
        try:
            lines = repo_lib.read_text(os.path.join(root, *rel.split("/"))).splitlines()
        except (OSError, ValueError):
            continue
        for no, line in enumerate(lines, 1):
            if line.lstrip().startswith("#"):
                continue
            for m in CALL.finditer(line):
                if m.group(2) is not None:
                    keys = [m.group(2)]
                else:
                    # not a plain literal: a literal key inside ("a.b" if x else "c.d") is still checked
                    keys = LITERAL.findall(m.group(3))
                    if not keys:
                        dynamic += 1
                for key in keys:
                    if not KEY.match(key):
                        continue              # a dict.t("x")-like call that is not a string-table key
                    checked += 1
                    lacking = [code for code in REQUIRED if key not in tables[code]]
                    if lacking:
                        problems.append("%s:%d %s is not in the %s table" % (rel, no, key, " and ".join(lacking)))
    return problems, checked, dynamic


def main(argv=None):
    parser = argparse.ArgumentParser(description="Every string key a script asks for is in the string tables.")
    parser.add_argument("--root", default=None)
    parser.add_argument("-q", "--quiet", action="store_true")
    args = parser.parse_args(argv)
    root = repo_lib.repo_root(args.root)
    rep = repo_lib.Report("strings")
    problems, checked, dynamic = scan(root)
    for text in problems:
        rep.error(text)
    return rep.finish(args.quiet, "%d key(s) checked, %d call(s) with a variable key not checked" % (checked, dynamic))


if __name__ == "__main__":
    sys.exit(main())
