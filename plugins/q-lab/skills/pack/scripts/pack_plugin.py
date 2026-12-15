#!/usr/bin/env python3
"""pack_plugin.py - check a plugin folder and build one reproducible zip with SHA256SUMS.txt; verify a zip.

Usage:
  python pack_plugin.py build PLUGIN_DIR [--out DIR] [--replace] [--apply] [--json]
      checks P1-P5 first; nothing is written when one fails (exit 1, one REFUSED line each). Without --apply it only
      says what it would write. Writes DIR/<name>-v<version>.zip (folder <name>-v<version>/ inside) and
      DIR/SHA256SUMS.txt ("<sha256>  <zip name>" for every zip in DIR, sorted). Default DIR: ./dist.
      The same files give the same zip, byte for byte (fixed time stamp, order, attributes).
  python pack_plugin.py verify ZIP [--json]
      reads the zip only: safe member names, one top folder named like the zip, plugin.json version equal to the
      zip name, no forbidden file, MANIFEST.json (when present) matches every file, SHA256SUMS.txt next to the zip
      (when present) holds the zip's SHA-256. Exit 0 = all pass, 1 = a check failed, 2 = unreadable input.
Checks before building: P1 .claude-plugin/plugin.json with a kebab-case name and a SemVer version; P2 no forbidden file
(secret, key, log, local file), no symbolic link; P3 every skills/<x>/SKILL.md has a frontmatter name equal to its
folder and a description; P4 MANIFEST.json (when present) lists the same version and the same SHA-256 for every file and
no file is missing from it; P5 no private key or token in a text file (value not shown).
Standard library only. Nothing is installed, uploaded or sent.
"""
import argparse
import fnmatch
import hashlib
import io
import json
import os
import re
import sys
import zipfile

FORBIDDEN = [".env", ".env.*", "*.pem", "*.key", "*.p12", "*.pfx", "id_rsa*", "id_ed25519*", "*.kdbx",
             "*.local.txt", "*.local.json", "*.log", ".ds_store", "thumbs.db", "desktop.ini"]
SKIP_DIRS = {".git", "__pycache__", ".probe", "dist", "node_modules"}
ZIP_TIME = (1980, 1, 1, 0, 0, 0)
NAME_RX = re.compile(r"^[a-z0-9]+(-[a-z0-9]+)*$")
SEMVER = re.compile(r"^\d+\.\d+\.\d+([-+][\w.]+)?$")
SECRET_RX = [re.compile(p) for p in (
    r"-----BEGIN (RSA |EC |OPENSSH |DSA |PGP )?PRIVATE KEY-----", r"\bAKIA[0-9A-Z]{16}\b",
    r"\bgh[pousr]_[A-Za-z0-9]{36,}\b", r"\bsk-[A-Za-z0-9_-]{20,}", r"\bxox[baprs]-[A-Za-z0-9-]{10,}")]
TEXT_EXT = (".md", ".py", ".json", ".txt", ".yml", ".yaml", ".sh", ".ps1", ".cmd", ".bat", ".js", ".ts", ".html", ".toml")


def sha256(data):
    return hashlib.sha256(data).hexdigest()


def forbidden(name):
    return any(fnmatch.fnmatch(name.lower(), pat) for pat in FORBIDDEN)


def walk(folder):
    """[(relative "/" path, full path)] sorted; skips SKIP_DIRS and *.pyc."""
    out = []
    for current, dirs, files in os.walk(folder):
        dirs[:] = sorted(d for d in dirs if d not in SKIP_DIRS)
        for d in list(dirs):
            if os.path.islink(os.path.join(current, d)):
                out.append((os.path.relpath(os.path.join(current, d), folder).replace(os.sep, "/"),
                            os.path.join(current, d)))
                dirs.remove(d)
        for name in sorted(files):
            if not name.endswith(".pyc"):
                full = os.path.join(current, name)
                out.append((os.path.relpath(full, folder).replace(os.sep, "/"), full))
    return sorted(out)


def frontmatter(text):
    m = re.match(r"^---\r?\n(.*?)\r?\n---", text, re.DOTALL)
    if not m:
        return None
    data = {}
    for line in m.group(1).splitlines():
        k = re.match(r"^([A-Za-z][\w-]*):\s*(.*)$", line)
        if k:
            data[k.group(1)] = k.group(2).strip().strip("\"'")
    return data


def check_plugin(folder):
    """(refusals, plugin name, version, files) for a plugin folder."""
    refused, name, version = [], None, None
    files = walk(folder)
    manifest = os.path.join(folder, ".claude-plugin", "plugin.json")
    try:
        with open(manifest, encoding="utf-8") as handle:
            meta = json.load(handle)
        name, version = str(meta.get("name") or ""), str(meta.get("version") or "")
        if not NAME_RX.match(name):
            refused.append("P1 plugin.json name %r must be lower case letters, digits and hyphens" % name)
        if not SEMVER.match(version):
            refused.append("P1 plugin.json version %r must be MAJOR.MINOR.PATCH" % version)
    except (OSError, ValueError):
        refused.append("P1 .claude-plugin/plugin.json is missing or not valid JSON; a folder without it is no plugin")
    for rel, full in files:
        if os.path.islink(full):
            refused.append("P2 %s is a symbolic link; copy the file instead" % rel)
        elif forbidden(os.path.basename(rel)):
            refused.append("P2 %s must not ship (secret, key, log or local file)" % rel)
        elif rel.endswith(TEXT_EXT):
            with open(full, "rb") as handle:
                text = handle.read().decode("utf-8", "replace")
            if any(rx.search(text) for rx in SECRET_RX):
                refused.append("P5 %s looks like it holds a secret; value not shown" % rel)
    skills = os.path.join(folder, "skills")
    for entry in sorted(os.listdir(skills)) if os.path.isdir(skills) else []:
        path = os.path.join(skills, entry, "SKILL.md")
        if os.path.isdir(os.path.join(skills, entry)) and not os.path.isfile(path):
            refused.append("P3 skills/%s has no SKILL.md" % entry)
        elif os.path.isfile(path):
            with open(path, encoding="utf-8", errors="replace") as handle:
                fm = frontmatter(handle.read())
            if not fm or fm.get("name") != entry or not fm.get("description"):
                refused.append("P3 skills/%s/SKILL.md needs a frontmatter with name %s and a description" % (entry, entry))
    mpath = os.path.join(folder, "MANIFEST.json")
    if os.path.isfile(mpath):
        try:
            with open(mpath, encoding="utf-8") as handle:
                man = json.load(handle)
            listed = man.get("files") or {}
            if man.get("version") != version:
                refused.append("P4 MANIFEST.json version %r differs from plugin.json %r" % (man.get("version"), version))
            actual = {rel: full for rel, full in files if rel != "MANIFEST.json" and not os.path.islink(full)}
            for rel in sorted(set(listed) | set(actual)):
                if rel not in actual:
                    refused.append("P4 MANIFEST.json lists %s but the file is missing" % rel)
                elif rel not in listed:
                    refused.append("P4 %s is not listed in MANIFEST.json (a stray file would ship unchecked)" % rel)
                else:
                    with open(actual[rel], "rb") as handle:
                        if sha256(handle.read()) != listed[rel].get("sha256"):
                            refused.append("P4 %s differs from MANIFEST.json; regenerate the manifest" % rel)
        except (OSError, ValueError, AttributeError):
            refused.append("P4 MANIFEST.json is not valid")
    return refused, name, version, files


def build_zip(files, top):
    """The zip as bytes: fixed time stamp, order and attributes, so the same files give the same bytes."""
    buffer = io.BytesIO()
    with zipfile.ZipFile(buffer, "w", zipfile.ZIP_DEFLATED, compresslevel=9) as z:
        for rel, full in files:
            info = zipfile.ZipInfo("%s/%s" % (top, rel), ZIP_TIME)
            info.compress_type = zipfile.ZIP_DEFLATED
            info.external_attr = 0o644 << 16
            info.create_system = 3
            with open(full, "rb") as handle:
                z.writestr(info, handle.read(), zipfile.ZIP_DEFLATED, 9)
    return buffer.getvalue()


def cmd_build(args):
    folder = os.path.abspath(args.plugin)
    if not os.path.isdir(folder):
        print("ERROR not a folder: %s; give the plugin folder" % args.plugin)
        return 2
    refused, name, version, files = check_plugin(folder)
    if refused:
        for line in refused:
            print("REFUSED " + line)
        print("pack_plugin: REFUSED (%d problem(s)); nothing written" % len(refused))
        return 1
    top = "%s-v%s" % (name, version)
    out = os.path.abspath(args.out or "dist")
    if os.path.normcase(out).startswith(os.path.normcase(folder) + os.sep) and not os.path.basename(out) == "dist":
        print("ERROR --out must be outside the plugin folder (or a folder named dist)")
        return 2
    zpath = os.path.join(out, top + ".zip")
    tmp = zpath + ".tmp"
    data = build_zip(files, top)
    digest = sha256(data)
    state = "new"
    if os.path.exists(zpath):
        with open(zpath, "rb") as handle:
            same = handle.read() == data
        state = "unchanged" if same else "differs"
        if not same and not args.replace:
            print("REFUSED %s exists and differs; add --replace to overwrite it" % zpath)
            return 1
    if args.apply:
        os.makedirs(out, exist_ok=True)
        if state != "unchanged":
            with open(tmp, "wb") as handle:
                handle.write(data)
            os.replace(tmp, zpath)
        sums = []
        for entry in sorted(os.listdir(out)):
            if entry.endswith(".zip"):
                with open(os.path.join(out, entry), "rb") as handle:
                    sums.append("%s  %s" % (sha256(handle.read()), entry))
        with open(os.path.join(out, "SHA256SUMS.txt"), "w", encoding="utf-8", newline="\n") as handle:
            handle.write("\n".join(sums) + "\n")
    if args.json:
        print(json.dumps({"result": "WRITTEN" if args.apply else "DRY RUN", "zip": zpath, "files": len(files),
                          "bytes": len(data), "sha256": digest, "state": state}))
    else:
        print("pack_plugin: %s %s (%d file(s), %d bytes, SHA-256 %s, %s)" % (
            "WRITTEN" if args.apply else "DRY RUN (nothing written)", zpath.replace(os.sep, "/"), len(files), len(data),
            digest[:12], state))
        if not args.apply:
            print("to write: repeat the command with --apply")
    return 0


def cmd_verify(args):
    path = os.path.abspath(args.zip)
    results = []

    def check(code, ok, text):
        results.append((code, ok, text))
    try:
        with open(path, "rb") as handle:
            raw = handle.read()
        z = zipfile.ZipFile(path)
    except (OSError, zipfile.BadZipFile) as exc:
        print("ERROR cannot read %s (%s)" % (args.zip, exc.__class__.__name__))
        return 2
    stem = os.path.splitext(os.path.basename(path))[0]
    names = [n for n in z.namelist() if not n.endswith("/")]
    unsafe = [n for n in names if n.startswith(("/", "\\")) or ".." in n.split("/") or (len(n) > 1 and n[1] == ":")]
    check("V1", not unsafe, "member names stay inside the zip" + (": %s" % unsafe[0] if unsafe else ""))
    tops = {n.split("/")[0] for n in names}
    check("V2", tops == {stem}, "one top folder named %s" % stem)
    bad = [n for n in names if forbidden(os.path.basename(n))]
    check("V3", not bad, "no forbidden file" + (": %s" % bad[0] if bad else ""))
    version = stem.rsplit("-v", 1)[-1] if "-v" in stem else ""
    meta = None
    try:
        meta = json.loads(z.read("%s/.claude-plugin/plugin.json" % stem).decode("utf-8"))
    except (KeyError, ValueError):
        pass
    check("V4", bool(meta) and str(meta.get("version")) == version and "%s-v%s" % (meta.get("name"), version) == stem,
          "plugin.json name and version match the zip name")
    mkey = "%s/MANIFEST.json" % stem
    if mkey in z.namelist():
        try:
            listed = json.loads(z.read(mkey).decode("utf-8")).get("files") or {}
            wrong = [r for r, v in listed.items() if "%s/%s" % (stem, r) not in z.namelist()
                     or sha256(z.read("%s/%s" % (stem, r))) != v.get("sha256")]
            extra = [n for n in names if n != mkey and n[len(stem) + 1:] not in listed]
            check("V5", not wrong and not extra, "MANIFEST.json matches every file" + (
                ": %s" % (wrong or extra)[0] if wrong or extra else ""))
        except (ValueError, AttributeError):
            check("V5", False, "MANIFEST.json is not valid")
    sums = os.path.join(os.path.dirname(path), "SHA256SUMS.txt")
    if os.path.isfile(sums):
        with open(sums, encoding="utf-8") as handle:
            want = {l.split("  ", 1)[1].strip(): l.split("  ", 1)[0] for l in handle.read().splitlines() if "  " in l}
        check("V6", want.get(os.path.basename(path)) == sha256(raw), "SHA256SUMS.txt holds the SHA-256 of the zip")
    failed = [r for r in results if not r[1]]
    if args.json:
        print(json.dumps({"result": "FAIL" if failed else "OK", "checks": [{"code": c, "ok": o, "text": t}
                                                                           for c, o, t in results]}))
    else:
        print("pack_plugin verify: %s (%d of %d check(s) passed)" % ("FAIL" if failed else "OK", len(results) - len(failed),
                                                                    len(results)))
        for code, ok, text in results:
            print("%s %s %s" % ("PASS" if ok else "FAIL", code, text))
    return 1 if failed else 0


def main(argv=None):
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    sub = parser.add_subparsers(dest="command", required=True)
    b = sub.add_parser("build")
    b.add_argument("plugin")
    b.add_argument("--out")
    b.add_argument("--replace", action="store_true")
    b.add_argument("--apply", action="store_true")
    b.add_argument("--json", action="store_true")
    v = sub.add_parser("verify")
    v.add_argument("zip")
    v.add_argument("--json", action="store_true")
    args = parser.parse_args(argv)
    return cmd_build(args) if args.command == "build" else cmd_verify(args)


if __name__ == "__main__":
    sys.exit(main())
