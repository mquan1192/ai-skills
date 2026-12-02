#!/usr/bin/env python3
"""kb_scaffold.py - create the empty KB of a project part. Never overwrites a file. Dry run unless --apply.

Usage (project root; installed as .qkb/engine/scripts/kb_scaffold.py):
  python .qkb/engine/scripts/kb_scaffold.py --project <project> [--sub <part>] [--apply] [--root <dir>]

Creates, when missing (<kb> = kb_root of kb.config.json, <part> default "main"):
  <kb>/VERSION, <kb>/CHANGELOG.md
  <kb>/<project>/README.md
  <kb>/<project>/<part>/INDEX.md, _sources.md, notes.md
kb.config.json is never changed: the new folders are a search scope by themselves (/kb-search --project <p>/<part>).
Templates: templates/pages/ and templates/kb/ next to this script's parent folder.
Exit code: 0 done or dry run, 2 bad use.
"""
import argparse
import datetime
import os
import re
import sys

sys.dont_write_bytecode = True
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, os.path.join(ROOT, "hooks"))
import kb_common as kc  # noqa: E402

TEMPLATES = os.path.join(ROOT, "templates")
NAME = re.compile(r"^[A-Za-z0-9][A-Za-z0-9._-]{0,63}$")


def template(rel, fields):
    with open(os.path.join(TEMPLATES, *rel.split("/")), encoding="utf-8") as handle:
        text = handle.read()
    for key, value in fields.items():
        text = text.replace("{{%s}}" % key, value)
    return text


def plan(root, cfg, project, sub):
    """[(relative path, text, exists)] of the files of the part."""
    kb = str(cfg.get("kb_root") or "kb").strip("/")
    fields = {"PROJECT": project, "SUB": sub, "DATE": datetime.date.today().isoformat()}
    wanted = [
        (kb + "/VERSION", "kb/VERSION"),
        (kb + "/CHANGELOG.md", "kb/CHANGELOG.md"),
        ("%s/%s/README.md" % (kb, project), "pages/project-README.md"),
        ("%s/%s/%s/INDEX.md" % (kb, project, sub), "pages/INDEX.md"),
        ("%s/%s/%s/_sources.md" % (kb, project, sub), "pages/_sources.md"),
        ("%s/%s/%s/notes.md" % (kb, project, sub), "pages/notes.md"),
    ]
    return [(rel, template(src, fields), os.path.exists(os.path.join(root, *rel.split("/")))) for rel, src in wanted]


def main(argv=None):
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8", errors="replace")
        sys.stderr.reconfigure(encoding="utf-8", errors="replace")
    parser = argparse.ArgumentParser(description="Create the empty KB of a project part.")
    parser.add_argument("--project")
    parser.add_argument("--sub", default="main")
    parser.add_argument("--apply", action="store_true")
    parser.add_argument("--root", default=None)
    args = parser.parse_args(argv)
    root = os.path.abspath(args.root) if args.root else kc.project_root([])
    cfg = kc.load(root)
    s = kc.strings(cfg or {})
    if not args.project:
        print(s.t("kb.scaffold.usage"), file=sys.stderr)
        return 2
    for name in (args.project, args.sub):
        if not NAME.match(name):
            print(s.t("kb.scaffold.bad_name", name=name), file=sys.stderr)
            return 2
    if cfg is None:
        print(s.t("kb.scaffold.no_config"), file=sys.stderr)
        return 2
    files = plan(root, cfg, args.project, args.sub)
    todo = [f for f in files if not f[2]]
    for rel, _text, exists in files:
        print(s.t("kb.scaffold.keep" if exists else "kb.scaffold.create", path=rel))
    if not todo:
        print(s.t("kb.scaffold.nothing"))
        return 0
    if not args.apply:
        print(s.t("kb.scaffold.dry_run"))
        return 0
    for rel, text, _exists in todo:
        path = os.path.join(root, *rel.split("/"))
        os.makedirs(os.path.dirname(path), exist_ok=True)
        with open(path, "x", encoding="utf-8", newline="\n") as handle:
            handle.write(text)
    print(s.t("kb.scaffold.done", count=len(todo), scope="%s/%s" % (args.project, args.sub)))
    return 0


if __name__ == "__main__":
    sys.exit(main())
