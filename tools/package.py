#!/usr/bin/env python3
"""package.py - one zip per plugin for people who install without the plugin system, plus SHA256SUMS.txt.

Usage:
  python tools/package.py [--root <repo>] [--out <folder>] [--plugin <name> ...] [--all]
                          [--portable <python-embed zip> --portable-sha256 <sha256 of that zip>]
                          [--qexe <q.exe build>]

Each plugin in plugins/ becomes <out>/<plugin>-v<version>.zip (default out: <repo>/dist); the zip holds one folder
<plugin>-v<version>/ with the plugin files, so `python setup/install.py --target <project>` runs from that folder.
--all also writes <out>/qkit-v<version>.zip with the whole repository (without .git, dist, __pycache__, .probe).
<out>/SHA256SUMS.txt lists "<sha256>  <zip name>" for every zip in <out>, sorted by name.

--qexe (3.0.1) puts the Go router build into the q-core zip as go/bin/q.exe (and into the --all zip as
plugins/q-core/go/bin/q.exe); it is never committed (go/bin is ignored). Its SHA-256 must be one of QEXE_SHA256 in
plugins/q-core/lib/aiskills/gorouter.py, else nothing is written. SHA256SUMS.txt then also lists
"<sha256>  q-core-v<version>/go/bin/q.exe", the path after unpacking the q-core zip next to it.

--portable also writes ONE bundle <out>/qkit-v<version>-portable.zip (Windows x64), folder
qkit-v<version>-portable/ with:
  python/                  the files of the official Windows embeddable Python zip, unchanged (3.10+, SQLite FTS5)
  <plugin>-v<version>.zip  the plugin zips of this run, byte for byte the same as the ones next to the bundle
  SHA256SUMS.txt           the SHA-256 of those plugin zips (install_all.py checks them before unpacking)
  install-all.cmd          starts install_all.py with python/python.exe; sets AI_SKILLS_PYTHON when it is not set
  install_all.py           from tools/portable/: installs all or some plugins into a project, dry run first
  PORTABLE.txt             how to use it; the version and SHA-256 of the embeddable zip
  THIRD-PARTY-NOTICES.txt  the Python licence (PSF; full text python/LICENSE.txt) and where the files come from
(Up to the first 2.1.0 build --portable wrote one <plugin>-v<version>-portable.zip per plugin; the bundle replaces
them.) Nothing is installed and no admin rights are needed. The embeddable zip must match --portable-sha256 (taken from
python.org or from the signed download), hold python.exe, python3NN.dll (NN >= 10), python3NN._pth, sqlite3.dll
and _sqlite3.pyd at its top level, and no path that leaves the folder. On Windows python.exe is also started once
from a temporary copy to check the version and FTS5; elsewhere that check is skipped and said so.

Before writing, every plugin is checked and nothing is written when one check fails (exit 1, one REFUSED line each):
- MANIFEST.json exists, its version equals .claude-plugin/plugin.json, and every file matches its SHA-256;
- no file in the plugin folder is missing from MANIFEST.json (a stray file would ship unchecked);
- no forbidden file (secrets, keys, local word lists, logs, OS files): see FORBIDDEN;
- the plugin has .claude-plugin/plugin.json (the plugin system reads it; a folder without it is no plugin).
File contents are never printed. Run it again on the same files: the zips are the same byte for byte (fixed
time stamp, fixed order, fixed attributes, fixed compression).
Standard library only; no network. Exit 0 OK, 1 refused, 2 usage error.
"""
import argparse
import fnmatch
import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import zipfile

# Names (matched against every path part, case-insensitive) that never go into a zip.
FORBIDDEN = [
    ".env", ".env.*", "*.pem", "*.key", "*.p12", "*.pfx", "id_rsa*", "id_ed25519*", "*.kdbx",
    "*.local.txt", "*.local.json", "*.log", ".ds_store", "thumbs.db", "desktop.ini", ".probe", "dist",
]
SKIP_DIRS = {".git", "__pycache__"}
SKIP_ALL = {".git", "__pycache__", ".probe", "dist"}
ZIP_TIME = (1980, 1, 1, 0, 0, 0)
EMBED_DLL = re.compile(r"^python3(\d+)\.dll$", re.IGNORECASE)
EMBED_NEED = ("python.exe", "sqlite3.dll", "_sqlite3.pyd")
MIN_PORTABLE_MINOR = 10
FTS5_PROBE = ("import sqlite3,sys\n"
              "c=sqlite3.connect(':memory:')\n"
              "c.execute('CREATE VIRTUAL TABLE t USING fts5(x)')\n"
              "print('%d.%d.%d %s' % (sys.version_info[:3] + (sqlite3.sqlite_version,)))\n")
BUNDLE_CMD = (
    "@echo off\r\n"
    "rem Installs the plugins of this folder into a project with the Python in the python folder next to this file.\r\n"
    "rem Nothing is installed on the machine and no admin rights are needed. Examples:\r\n"
    "rem   install-all.cmd --target \"<project folder>\"            dry run, all plugins\r\n"
    "rem   install-all.cmd --target \"<project folder>\" q-kb q-flow    dry run, two plugins\r\n"
    "rem   add --apply to write; --uninstall --apply removes; --list shows the plugins\r\n"
    "setlocal\r\n"
    "if not defined AI_SKILLS_PYTHON set \"AI_SKILLS_PYTHON=%~dp0python\\python.exe\"\r\n"
    "\"%~dp0python\\python.exe\" -I -B \"%~dp0install_all.py\" %*\r\n"
    "exit /b %ERRORLEVEL%\r\n")
BUNDLE_TXT = """Q Kit {version} - portable bundle (Windows x64)

This folder holds an official Python {python} (Windows embeddable package from python.org, SQLite {sqlite} with
FTS5) and the plugin zips {zips}.
The plugin zips are the same files as the single zips of the release (SHA256SUMS.txt). Nothing is installed on
the machine and no admin rights are needed.

Install into a project (a dry run first; nothing is written without --apply):
  install-all.cmd --target <project folder>                 all plugins
  install-all.cmd --target <project folder> q-kb q-flow     only some plugins
  install-all.cmd --target <project folder> --apply         write
  install-all.cmd --target <project folder> --uninstall --apply
With one plugin name, other options go to that plugin's installer unchanged, for example
  install-all.cmd --target <project folder> q-flow --mode team --init-data
q-write has no installer: its two skill folders (edit, digest) are copied into <project>\\.claude\\skills\\.

Keep this folder where it is: the project then starts python\\python.exe from here. To use the same Python for
the hooks and in a new terminal, set it for your user (no admin rights):
  setx AI_SKILLS_PYTHON "<this folder>\\python\\python.exe"
The hooks also need bash (Git for Windows); see the README of the repository, section on requirements.

Embeddable zip: {embed}
SHA-256: {sha}
"""
NOTICES_TXT = """Third-party software in this bundle

python/
  The files of the Windows embeddable package of Python {python} from python.org, unchanged:
  {embed}, SHA-256 {sha}.
  Python is distributed under the PSF License Agreement (Python Software Foundation). The full licence text, with
  the licences of the components built into this Python (for example SQLite {sqlite}), is in python/LICENSE.txt.
  Copyright (c) 2001 Python Software Foundation; All Rights Reserved.

Third-party software inside a plugin zip is listed in the THIRD-PARTY-NOTICES.md of that zip. In the q-core zip, go/bin/q.exe
contains the Go standard library (BSD licence; the full text is in that file).

Everything else in this bundle (the plugin zips, install-all.cmd, install_all.py, PORTABLE.txt) is part of
Q Kit and under the licence in the LICENSE file of each plugin.
"""


def walk(folder, skip_dirs):
    """Relative "/" paths of every file under folder, sorted; skip_dirs and *.pyc are left out."""
    out = []
    for current, dirs, files in os.walk(folder):
        dirs[:] = sorted(d for d in dirs if d not in skip_dirs)
        for name in files:
            if not name.endswith(".pyc"):
                out.append(os.path.relpath(os.path.join(current, name), folder).replace(os.sep, "/"))
    return sorted(out)


def out_inside(out, root):
    """Path of out relative to root ("a/b") when out is inside root, else None (also on another drive)."""
    try:
        rel = os.path.relpath(os.path.abspath(out), os.path.abspath(root))
    except ValueError:
        return None
    if rel == os.curdir or rel == os.pardir or rel.startswith(os.pardir + os.sep) or os.path.isabs(rel):
        return None
    return rel.replace(os.sep, "/")


def forbidden(rel):
    for part in rel.lower().split("/"):
        for pattern in FORBIDDEN:
            if fnmatch.fnmatchcase(part, pattern):
                return pattern
    return None


def sha256(path):
    h = hashlib.sha256()
    with open(path, "rb") as handle:
        for block in iter(lambda: handle.read(1 << 16), b""):
            h.update(block)
    return h.hexdigest()


def read_json(path):
    with open(path, encoding="utf-8") as handle:
        return json.load(handle)


def check_plugin(folder, name):
    """(version, files, problems) for one plugin folder."""
    problems = []
    mpath = os.path.join(folder, "MANIFEST.json")
    ppath = os.path.join(folder, ".claude-plugin", "plugin.json")
    try:
        manifest = read_json(mpath)
    except (OSError, ValueError) as exc:
        return None, [], ["%s: MANIFEST.json missing or unreadable (%s); run tools/build_manifest.py --write"
                          % (name, type(exc).__name__)]
    try:
        pversion = read_json(ppath).get("version")
    except (OSError, ValueError) as exc:
        pversion = None
        problems.append("%s: .claude-plugin/plugin.json missing or unreadable (%s)" % (name, type(exc).__name__))
    version = manifest.get("version")
    if not isinstance(version, str) or not version:
        problems.append("%s: MANIFEST.json has no version" % name)
    elif pversion is not None and pversion != version:
        problems.append("%s: MANIFEST.json version %s differs from plugin.json %s" % (name, version, pversion))
    listed = manifest.get("files") or {}
    present = walk(folder, SKIP_DIRS)
    for rel in present:
        why = forbidden(rel)
        if why:
            problems.append("%s: %s: forbidden file (%s)" % (name, rel, why))
        elif rel != "MANIFEST.json" and rel not in listed:
            problems.append("%s: %s: not in MANIFEST.json" % (name, rel))
    for rel in sorted(listed):
        path = os.path.join(folder, *rel.split("/"))
        if not os.path.isfile(path):
            problems.append("%s: %s: listed in MANIFEST.json but missing" % (name, rel))
        elif sha256(path) != (listed[rel] or {}).get("sha256"):
            problems.append("%s: %s: changed since MANIFEST.json; run tools/build_manifest.py --write" % (name, rel))
    return version, present, problems


def read_embed(path, want_sha):
    """(entries {name: bytes}, info {python, sqlite, minor, note}, problems) of a Windows embeddable Python zip."""
    entries, info = {}, {"python": "?", "sqlite": "?"}
    try:
        got = sha256(path)
    except OSError as exc:
        return {}, info, ["--portable: cannot read %s (%s)" % (path, type(exc).__name__)]
    if got != (want_sha or "").strip().lower():
        return {}, info, ["--portable: SHA-256 of %s is %s, not the --portable-sha256 value; nothing used"
                          % (os.path.basename(path), got)]
    problems = []
    try:
        with zipfile.ZipFile(path) as archive:
            for item in archive.infolist():
                name = item.filename
                if name.endswith("/"):
                    continue
                parts = name.split("/")
                if name.startswith("/") or "\\" in name or ":" in name or ".." in parts or "" in parts:
                    problems.append("--portable: unsafe name in the embeddable zip: %r" % name)
                    continue
                if forbidden(name):
                    problems.append("--portable: forbidden file in the embeddable zip: %r" % name)
                    continue
                entries[name] = archive.read(item)
    except (OSError, zipfile.BadZipFile) as exc:
        return {}, info, ["--portable: %s is not a readable zip (%s)" % (path, type(exc).__name__)]
    top = set(n.lower() for n in entries if "/" not in n)
    minors = [int(m.group(1)) for m in (EMBED_DLL.match(n) for n in sorted(top)) if m]
    if len(minors) != 1:
        problems.append("--portable: expected one python3NN.dll at the top of the embeddable zip")
    else:
        info["minor"] = minors[0]
        if minors[0] < MIN_PORTABLE_MINOR:
            problems.append("--portable: Python 3.%d is too old; 3.%d or later is needed"
                            % (minors[0], MIN_PORTABLE_MINOR))
        if "python3%d._pth" % minors[0] not in top:
            problems.append("--portable: python3%d._pth missing (not an embeddable package?)" % minors[0])
    for need in EMBED_NEED:
        if need not in top:
            problems.append("--portable: %s missing in the embeddable zip" % need)
    if problems:
        return {}, info, problems
    if os.name == "nt":
        info.update(probe_embed(entries))
        if info.get("error"):
            return {}, info, ["--portable: " + info["error"]]
    else:
        info["note"] = "Python version and FTS5 not checked (python.exe runs only on Windows)"
    return entries, info, []


def probe_embed(entries):
    """Start python.exe once from a temporary copy: {python, sqlite} or {error}."""
    tmp = tempfile.mkdtemp(prefix="package-embed-")
    try:
        for name, data in entries.items():
            dest = os.path.join(tmp, *name.split("/"))
            os.makedirs(os.path.dirname(dest), exist_ok=True)
            with open(dest, "wb") as handle:
                handle.write(data)
        try:
            proc = subprocess.run([os.path.join(tmp, "python.exe"), "-I", "-S", "-B", "-c", FTS5_PROBE],
                                  capture_output=True, timeout=60, stdin=subprocess.DEVNULL, cwd=tmp)
        except (OSError, subprocess.SubprocessError) as exc:
            return {"error": "python.exe of the embeddable zip did not start (%s)" % type(exc).__name__}
        words = proc.stdout.decode("ascii", "replace").split()
        if proc.returncode != 0 or len(words) != 2:
            return {"error": "python.exe of the embeddable zip has no SQLite FTS5 (exit %d)" % proc.returncode}
        return {"python": words[0], "sqlite": words[1]}
    finally:
        shutil.rmtree(tmp, ignore_errors=True)


def bundle_extra(out, plugin_zips, embed, info, embed_name, embed_sha, install_all):
    """{relative name: bytes} of the portable bundle; plugin_zips = the zip names just written to <out>."""
    extra = dict(("python/" + n, data) for n, data in embed.items())
    sums = []
    for name in sorted(plugin_zips):
        with open(os.path.join(out, name), "rb") as handle:
            data = handle.read()
        extra[name] = data
        sums.append("%s  %s\n" % (hashlib.sha256(data).hexdigest(), name))
    extra["SHA256SUMS.txt"] = "".join(sums).encode("utf-8")
    extra["install-all.cmd"] = BUNDLE_CMD.encode("ascii")
    with open(install_all, "rb") as handle:
        extra["install_all.py"] = handle.read()
    version = plugin_zips[0][:-4].rsplit("-v", 1)[1]
    fields = dict(version=version, python=info.get("python", "?"), sqlite=info.get("sqlite", "?"),
                  embed=embed_name, sha=embed_sha, zips=", ".join(sorted(plugin_zips)))
    extra["PORTABLE.txt"] = BUNDLE_TXT.format(**fields).replace("\n", "\r\n").encode("utf-8")
    extra["THIRD-PARTY-NOTICES.txt"] = NOTICES_TXT.format(**fields).replace("\n", "\r\n").encode("utf-8")
    return extra


def write_zip(dest, base, files, prefix, extra=None):
    """Deterministic zip: sorted names, fixed time, mode 0644, deflate level 9. extra = {name: bytes}."""
    tmp = dest + ".tmp"
    items = [(rel, None) for rel in files] + list((extra or {}).items())
    with zipfile.ZipFile(tmp, "w") as archive:
        for rel, data in sorted(items, key=lambda pair: pair[0]):
            info = zipfile.ZipInfo(prefix + "/" + rel, date_time=ZIP_TIME)
            info.compress_type = zipfile.ZIP_DEFLATED
            info.create_system = 3
            info.external_attr = (0o100644 & 0xFFFF) << 16
            if data is None:
                with open(os.path.join(base, *rel.split("/")), "rb") as handle:
                    data = handle.read()
            archive.writestr(info, data, compress_type=zipfile.ZIP_DEFLATED, compresslevel=9)
    os.replace(tmp, dest)


def write_sums(out, extra_line=None):
    names = sorted(n for n in os.listdir(out) if n.endswith(".zip"))
    lines = ["%s  %s\n" % (sha256(os.path.join(out, n)), n) for n in names] + ([extra_line] if extra_line else [])
    with open(os.path.join(out, "SHA256SUMS.txt"), "w", encoding="utf-8", newline="\n") as handle:
        handle.write("".join(lines))
    return len(names)


QCORE = "q-core"
QEXE_REL = "go/bin/q.exe"


def read_qexe(root, path, names):
    """((sha256, bytes), problems) of the --qexe build, checked against QEXE_SHA256 of q-core's gorouter.py."""
    if QCORE not in names:
        return None, ["--qexe: the q-core plugin is not part of this run"]
    known = {}
    src = os.path.join(root, "plugins", QCORE, "lib", "aiskills", "gorouter.py")
    try:
        with open(src, encoding="utf-8") as handle:
            text = handle.read()
        block = re.search(r"QEXE_SHA256 = \{(.*?)\n\}", text, re.S)
        known = set(re.findall(r'"([0-9a-f]{64})"', block.group(1))) if block else set()
    except OSError as exc:
        return None, ["--qexe: cannot read %s (%s)" % (src, type(exc).__name__)]
    try:
        with open(path, "rb") as handle:
            data = handle.read()
    except OSError as exc:
        return None, ["--qexe: cannot read %s (%s)" % (path, type(exc).__name__)]
    digest = hashlib.sha256(data).hexdigest()
    if digest not in known:
        return None, ["--qexe: SHA-256 %s is not in QEXE_SHA256 of q-core lib/aiskills/gorouter.py" % digest]
    return (digest, data), []


def main(argv=None):
    parser = argparse.ArgumentParser(description="One zip per plugin + SHA256SUMS.txt")
    parser.add_argument("--root", default=os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
    parser.add_argument("--out", default="")
    parser.add_argument("--plugin", action="append", default=[])
    parser.add_argument("--all", action="store_true", help="also zip the whole repository")
    parser.add_argument("--portable", help="Windows embeddable Python zip: also write qkit-v<version>-portable.zip")
    parser.add_argument("--portable-sha256", help="expected SHA-256 of the --portable zip (required with it)")
    parser.add_argument("--qexe", help="q.exe build of plugins/q-core/go: goes into the q-core zip as go/bin/q.exe")
    try:
        args = parser.parse_args(argv)
    except SystemExit as exc:
        return 2 if exc.code else 0
    root = os.path.abspath(args.root)
    pdir = os.path.join(root, "plugins")
    if not os.path.isdir(pdir):
        print("package: no plugins/ folder in %s" % root)
        return 2
    names = sorted(n for n in os.listdir(pdir) if os.path.isdir(os.path.join(pdir, n)))
    for n in args.plugin:
        if n not in names:
            print("package: unknown plugin '%s' (have: %s)" % (n, ", ".join(names)))
            return 2
    if args.plugin:
        names = sorted(set(args.plugin))
    out = os.path.abspath(args.out) if args.out else os.path.join(root, "dist")
    if bool(args.portable) != bool(args.portable_sha256):
        print("package: --portable and --portable-sha256 go together")
        return 2

    jobs, problems = [], []
    qexe = None
    if args.qexe:
        qexe, bad = read_qexe(root, os.path.abspath(args.qexe), names)
        problems += bad
    licence = os.path.join(root, "LICENSE")
    if not os.path.isfile(licence):
        problems.append("repository: LICENSE missing; every plugin zip carries the repository LICENSE")
    for n in names:
        folder = os.path.join(pdir, n)
        version, files, bad = check_plugin(folder, n)
        problems += bad
        extra = None
        if "LICENSE" not in files and os.path.isfile(licence):
            # The plugins have no LICENSE of their own; the licence travels with each zip (Apache 2.0, section 4a).
            with open(licence, "rb") as handle:
                extra = {"LICENSE": handle.read()}
        if n == QCORE and qexe:
            extra = dict(extra or {}, **{QEXE_REL: qexe[1]})
        jobs.append(("%s-v%s" % (n, version), folder, files, extra))
    if args.all:
        versions = sorted({j[0].rsplit("-v", 1)[1] for j in jobs})
        if len(versions) != 1:
            problems.append("--all: plugins have different versions (%s); one repository version is needed"
                            % ", ".join(versions))
        files = walk(root, SKIP_ALL)
        rel_out = out_inside(out, root)
        if rel_out:
            files = [f for f in files if not (f + "/").startswith(rel_out + "/")]
        for rel in files:
            why = forbidden(rel)
            if why:
                problems.append("repository: %s: forbidden file (%s)" % (rel, why))
        jobs.append(("qkit-v%s" % (versions[0] if versions else "0"), root, files,
                     {"plugins/%s/%s" % (QCORE, QEXE_REL): qexe[1]} if qexe else None))
    bundle = None
    if args.portable:
        embed, info, bad = read_embed(os.path.abspath(args.portable), args.portable_sha256)
        problems += bad
        versions = sorted({j[0].rsplit("-v", 1)[1] for j in jobs[:len(names)]})
        if len(versions) != 1:
            problems.append("--portable: plugins have different versions (%s); one bundle version is needed"
                            % ", ".join(versions))
        install_all = os.path.join(root, "tools", "portable", "install_all.py")
        if not os.path.isfile(install_all):
            problems.append("--portable: tools/portable/install_all.py missing")
        if not problems:
            bundle = ("qkit-v%s-portable" % versions[0], embed, info, install_all)
            if info.get("note"):
                print("package: --portable: " + info["note"])
    if problems:
        for p in problems:
            print("REFUSED: " + p)
        print("package: REFUSED (%d problem(s)); nothing written" % len(problems))
        return 1

    os.makedirs(out, exist_ok=True)
    for prefix, base, files, extra in jobs:
        dest = os.path.join(out, prefix + ".zip")
        write_zip(dest, base, files, prefix, extra)
        print("package: %s.zip  %d file(s)  %d bytes  sha256 %s" % (prefix, len(files) + len(extra or {}),
                                                                      os.path.getsize(dest), sha256(dest)))
    if bundle:
        prefix, embed, info, install_all = bundle
        plugin_zips = [j[0] + ".zip" for j in jobs[:len(names)]]
        extra = bundle_extra(out, plugin_zips, embed, info, os.path.basename(args.portable),
                             args.portable_sha256.strip().lower(), install_all)
        dest = os.path.join(out, prefix + ".zip")
        write_zip(dest, out, [], prefix, extra)
        jobs.append((prefix, out, [], extra))
        print("package: %s.zip  %d file(s)  %d bytes  sha256 %s" % (prefix, len(extra), os.path.getsize(dest),
                                                                      sha256(dest)))
    qline = None
    if qexe:
        qline = "%s  %s/%s\n" % (qexe[0], [j[0] for j in jobs if j[0].startswith(QCORE + "-v")][0], QEXE_REL)
    count = write_sums(out, qline)
    print("package: OK - %d zip(s), SHA256SUMS.txt lists %d" % (len(jobs), count))
    return 0


if __name__ == "__main__":
    sys.exit(main())
