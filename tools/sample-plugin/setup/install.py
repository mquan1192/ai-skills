#!/usr/bin/env python3
"""install.py - sample installer of the probe plugin, built on the shared installer core (lib/aiskills).

Usage:
  python setup/install.py --target <project folder>                 dry run, writes nothing
  python setup/install.py --target <project folder> --apply         install or update
  python setup/install.py --target <project folder> --uninstall [--apply]
  python setup/install.py --target <project folder> --rollback <stamp>
  python setup/install.py --target <project folder> --list-backups
Options: --adopt (take over files with the same name that the record does not list), --allow (add the
permissions.allow line for the engine script), --language vi|en|ja (default: the project setting).
"""
import argparse
import json
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
sys.path.insert(0, os.path.join(ROOT, "lib"))

from aiskills import config, i18n, installer_core as core  # noqa: E402

ENGINE_ALLOW = "Bash(python .probe/engine/probe_engine.py:*)"


def package(with_allow):
    with open(os.path.join(ROOT, ".claude-plugin", "plugin.json"), encoding="utf-8") as handle:
        meta = json.load(handle)
    return core.Package(
        name=meta["name"], version=meta["version"], state_dir=".probe",
        files=[(os.path.join(ROOT, "scripts", "probe_engine.py"), ".probe/engine/probe_engine.py")],
        allow=[ENGINE_ALLOW] if with_allow else [],
        owned_scripts=["probe_session.py"],
        blocks=[("CLAUDE.md", "probe: sample plugin, see .probe/ (remove with setup/install.py --uninstall --apply)")])


def main(argv=None):
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    parser = argparse.ArgumentParser(description="probe sample installer")
    parser.add_argument("--target", required=True)
    parser.add_argument("--apply", action="store_true")
    parser.add_argument("--uninstall", action="store_true")
    parser.add_argument("--adopt", action="store_true")
    parser.add_argument("--allow", action="store_true")
    parser.add_argument("--rollback", metavar="STAMP")
    parser.add_argument("--list-backups", action="store_true")
    parser.add_argument("--language")
    args = parser.parse_args(argv)

    target = os.path.abspath(args.target)
    cfg = config.load(target)
    language = args.language or config.resolve_language(cfg["language"])
    strings = i18n.Strings([os.path.join(ROOT, "i18n"), core.strings_folder()], language)
    pkg = package(args.allow)

    if args.list_backups:
        for stamp in core.list_backups(target, pkg):
            print(stamp)
        return 0
    try:
        return run(args, target, pkg, strings)
    except core.InstallError as exc:
        print(exc.message(strings))
        return 1


def run(args, target, pkg, strings):
    if args.rollback:
        for line in core.describe_rollback(core.rollback(target, pkg, args.rollback), strings):
            print(line)
        print(strings.t("rollback.done", stamp=args.rollback))
        return 0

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
    undo = "python setup/install.py --target %s --rollback %s" % (args.target, stamp)
    print(strings.t("apply.done", count=plan.changes(), command=undo))
    return 0


if __name__ == "__main__":
    sys.exit(main())
