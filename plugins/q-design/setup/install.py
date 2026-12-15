#!/usr/bin/env python3
"""install.py - folder install of the design plugin (for machines that cannot use plugins).

Copies each skill of the plugin into <project>/.claude/skills/design-<skill>/ (for example design-web)
and keeps an install record, backups and pending merges in <project>/.design/. In a plugin install the
skill is called /design:<skill>; in a folder install it is /design-<skill>, so the installer writes the
folder name into the "name:" line of the installed SKILL.md. Built on the shared installer core
(lib/aiskills).

Usage:
  python setup/install.py --target <project folder>                 dry run, writes nothing
  python setup/install.py --target <project folder> --apply         install or update
  python setup/install.py --target <project folder> --uninstall [--apply]
  python setup/install.py --target <project folder> --rollback <stamp>
  python setup/install.py --target <project folder> --list-backups
Options: --adopt (take over files with the same name that the record does not list),
--language vi|en|ja (default: the project setting).
Before it installs, it checks every skill file against MANIFEST.json (SHA-256). It never edits
CLAUDE.md or settings.json, needs no network and no Python package.
"""
import argparse
import json
import os
import re
import shutil
import sys
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
sys.path.insert(0, os.path.join(ROOT, "lib"))

from aiskills import config, i18n, installer_core as core  # noqa: E402

SKIP_DIRS = ("__pycache__",)
STATE_DIR = ".design"
OLD_STATE_DIR = ".webdesign"   # state folder of version 1 (see setup/rename-map.json); the migrate step moves it, this installer never reads it
NAME_LINE = re.compile(r"\A(---\r?\nname:[ \t]*)([a-z0-9-]+)([ \t]*\r?\n)")


def plugin_meta():
    with open(os.path.join(ROOT, ".claude-plugin", "plugin.json"), encoding="utf-8") as handle:
        return json.load(handle)


def skill_names():
    base = os.path.join(ROOT, "skills")
    return sorted(n for n in os.listdir(base) if os.path.isfile(os.path.join(base, n, "SKILL.md")))


FOLDER_PREFIX = "design"   # 3.0 keeps the 2.x folder names (design-web), like kb-* and flow-*; see couplings.json


def install_name(plugin, skill):
    """Folder name of a skill in a folder install: design-<skill> (design-web), whatever the plugin is called."""
    return "%s-%s" % (FOLDER_PREFIX, skill)


def source_files():
    """[(skill, source path, path relative to the skill folder)] for every file of every skill."""
    out = []
    for skill in skill_names():
        base = os.path.join(ROOT, "skills", skill)
        for current, dirs, files in os.walk(base):
            dirs[:] = sorted(d for d in dirs if d not in SKIP_DIRS)
            for name in sorted(files):
                if name.endswith(".pyc"):
                    continue
                src = os.path.join(current, name)
                out.append((skill, src, os.path.relpath(src, base).replace(os.sep, "/")))
    return out


def renamed_skill_md(src, new_name):
    """Bytes of SKILL.md with the frontmatter name set to new_name; InstallError if there is no name line."""
    with open(src, "rb") as handle:
        text = handle.read().decode("utf-8")
    new, count = NAME_LINE.subn(lambda m: m.group(1) + new_name + m.group(3), text, count=1)
    if count != 1:
        raise core.InstallError("setup.name_line_missing", path=os.path.relpath(src, ROOT).replace(os.sep, "/"))
    return new.encode("utf-8")


def skill_files(plugin, work):
    """[(source path, destination relative to the project)]. SKILL.md is read from a renamed copy in work."""
    out = []
    for skill, src, rel in source_files():
        folder = install_name(plugin, skill)
        if rel == "SKILL.md":
            copy = os.path.join(work, folder, "SKILL.md")
            os.makedirs(os.path.dirname(copy), exist_ok=True)
            with open(copy, "wb") as handle:
                handle.write(renamed_skill_md(src, folder))
            src = copy
        out.append((src, ".claude/skills/%s/%s" % (folder, rel)))
    return out


def package(work):
    meta = plugin_meta()
    return core.Package(name=meta["name"], version=meta["version"], state_dir=STATE_DIR,
                        files=skill_files(meta["name"], work))


def verify_manifest():
    """None when MANIFEST.json is missing (a development checkout); else the list of skill files whose
    SHA-256 differs from the manifest or that the manifest does not list."""
    path = os.path.join(ROOT, "MANIFEST.json")
    if not os.path.isfile(path):
        return None
    with open(path, encoding="utf-8") as handle:
        listed = json.load(handle).get("files", {})
    bad = []
    for _skill, src, _rel in source_files():
        rel = os.path.relpath(src, ROOT).replace(os.sep, "/")
        entry = listed.get(rel)
        if not entry or core.content_sha_file(src) != entry.get("sha256"):
            bad.append(rel)
    return bad


def main(argv=None):
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    parser = argparse.ArgumentParser(description="design folder installer")
    parser.add_argument("--target", required=True)
    parser.add_argument("--apply", action="store_true")
    parser.add_argument("--uninstall", action="store_true")
    parser.add_argument("--adopt", action="store_true")
    parser.add_argument("--rollback", metavar="STAMP")
    parser.add_argument("--list-backups", action="store_true")
    parser.add_argument("--language")
    args = parser.parse_args(argv)

    target = os.path.abspath(args.target)
    if not os.path.isdir(target):
        print(i18n.Strings([os.path.join(ROOT, "i18n"), core.strings_folder()], args.language or "vi").t(
            "setup.target_missing", target=args.target), file=sys.stderr)
        return 2
    cfg = config.load(target)
    language = args.language or config.resolve_language(cfg["language"])
    strings = i18n.Strings([os.path.join(ROOT, "i18n"), core.strings_folder()], language)
    if os.path.isdir(os.path.join(target, OLD_STATE_DIR)):
        print(strings.t("setup.old_state_dir", old=OLD_STATE_DIR, new=STATE_DIR), file=sys.stderr)
    work = tempfile.mkdtemp(prefix="design-setup-")
    try:
        pkg = package(work)
        if args.list_backups:
            for stamp in core.list_backups(target, pkg):
                print(stamp)
            return 0
        return run(args, target, pkg, strings)
    except core.InstallError as exc:
        print(exc.message(strings))
        return 1
    finally:
        shutil.rmtree(work, ignore_errors=True)


def run(args, target, pkg, strings):
    if args.rollback:
        for line in core.describe_rollback(core.rollback(target, pkg, args.rollback), strings):
            print(line)
        print(strings.t("rollback.done", stamp=args.rollback))
        return 0

    if not args.uninstall:
        bad = verify_manifest()
        if bad is None:
            print(strings.t("setup.manifest_missing"), file=sys.stderr)
        elif bad:
            print(strings.t("setup.manifest_mismatch", count=len(bad), first=bad[0]), file=sys.stderr)
            return 2

    plan = core.plan_uninstall(target, pkg) if args.uninstall else core.plan_install(target, pkg, adopt=args.adopt)
    for line in core.describe(plan, strings):
        print(line)
    if plan.blocked:
        return 2
    if not args.apply:
        if plan.changes():
            print(strings.t("plan.dry_run"))
        return 0
    if not plan.changes():
        return 0
    try:
        stamp = core.apply(plan)
    except core.InstallError as exc:
        if exc.key == "error.write_failed":
            print(strings.t("apply.rolled_back"))
        print("  %s" % exc.message(strings))
        return 1
    undo = 'python setup/install.py --target "%s" --rollback %s' % (args.target, stamp)
    print(strings.t("apply.done", count=plan.changes(), command=undo))
    return 0


if __name__ == "__main__":
    sys.exit(main())
