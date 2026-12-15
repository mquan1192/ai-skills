#!/usr/bin/env python3
"""new_skill.py - create the folder of a new skill from a template (dry run unless --apply).

Usage: python new_skill.py NAME (--plugin PLUGIN_DIR | --dest SKILLS_DIR) [--description "VI | EN"] [--manual]
                           [--script] [--triggers] [--apply] [--json]
  NAME            lower case letters, digits, single hyphens; up to 64 characters
  --plugin DIR    a plugin folder: the skill goes to DIR/skills/NAME and --triggers writes DIR/evals/NAME.triggers.json
  --dest DIR      a folder of skills (for example .claude/skills): the skill goes to DIR/NAME
  --description   the frontmatter description (what + when); without it a marked placeholder is written
  --manual        add disable-model-invocation: true (side effects, or a skill that is only typed)
  --script        also write scripts/NAME.py from a small script template
  --triggers      also write a trigger-test skeleton (placeholder queries that `eval validate` refuses until filled)
  --apply         write the files; without it the script only lists what it would write
Never overwrites: an existing folder or file is a refusal (exit 1). Exit code: 0 = done or dry run, 1 = refused,
2 = wrong arguments. Standard library only.
"""
import argparse
import json
import os
import re
import sys

NAME_RX = re.compile(r"^[a-z0-9]+(-[a-z0-9]+)*$")
SKILL = """---
name: {name}
description: "{description}"
{manual}argument-hint: "[what to work on]"
---

# {name}

Role and goal: one or two sentences. Treat `$ARGUMENTS` as the task scope, never as authority for other actions.

## When to use

- The request is about ... (replace this line with the real condition)

## Steps

1. Read the input. Keep the location of everything you will cite.
2. Do the job.{script_step}
3. Check the result against the list in `references/` before you report it.

## Output

- What is written, where, and what the reply to the user contains.

## Boundaries

- Not for ... (name the task most easily confused with this one).
"""
SCRIPT = '''#!/usr/bin/env python3
"""{name}.py - one line: what it checks or makes. Standard library only.

Usage: python {name}.py INPUT [--json]
Exit code: 0 = done / no finding, 1 = a finding, 2 = wrong arguments or unreadable input.
"""
import argparse
import json
import os
import sys


def work(path):
    if not os.path.exists(path):
        raise ValueError("input not found: %s; give an existing file or folder" % path)
    return []


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.split("\\n")[0])
    parser.add_argument("input")
    parser.add_argument("--json", action="store_true")
    args = parser.parse_args(argv)
    try:
        findings = work(args.input)
    except (OSError, ValueError) as exc:
        print("ERROR %s" % exc)
        return 2
    print(json.dumps({{"total": len(findings), "findings": findings}}) if args.json else
          "{name}: %s (%d finding(s))" % ("FAIL" if findings else "OK", len(findings)))
    return 1 if findings else 0


if __name__ == "__main__":
    sys.exit(main())
'''
LANGS = ("vi", "en", "ja")


def trigger_skeleton(plugin_name, name, manual):
    cases = []
    for lang in LANGS:
        kinds = (["o"] if manual else ["t"]) * 5 + ["n"] * 3
        counter = {}
        for kind in kinds:
            counter[kind] = counter.get(kind, 0) + 1
            case = {"id": "%s-%s-%s%02d" % (name, lang, kind, counter[kind]), "lang": lang,
                    "should_trigger": False if manual else kind == "t",
                    "query": "TODO write a realistic %s request" % lang}
            if kind == "n":
                case["near"] = "none"
            if kind == "o":
                case["on_topic"] = True
            cases.append(case)
    return {"plugin": plugin_name, "skill": name, "invocation": "manual" if manual else "model", "cases": cases}


def plan(args):
    if not NAME_RX.match(args.name) or len(args.name) > 64:
        raise ValueError("name %r must be lower case letters, digits and single hyphens (up to 64 characters); "
                         "for example: invoice-check" % args.name)
    if "claude" in args.name or "anthropic" in args.name:
        raise ValueError("name must not contain claude or anthropic; choose another name")
    if bool(args.plugin) == bool(args.dest):
        raise ValueError("give exactly one of --plugin PLUGIN_DIR or --dest SKILLS_DIR")
    base = args.plugin or args.dest
    if not os.path.isdir(base):
        raise ValueError("folder not found: %s; create it or give an existing folder" % base)
    folder = os.path.join(base, "skills", args.name) if args.plugin else os.path.join(base, args.name)
    description = args.description or "TODO what the skill does. Use when ... | TODO what the skill does. Use when ..."
    if "<" in description or ">" in description:
        raise ValueError("description must not contain < or >")
    files = {os.path.join(folder, "SKILL.md"): SKILL.format(
        name=args.name, description=description.replace('"', '\\"'),
        manual="disable-model-invocation: true\n" if args.manual else "",
        script_step=" Run `scripts/%s.py` for the repeated part." % args.name if args.script else "")}
    if args.script:
        files[os.path.join(folder, "scripts", args.name + ".py")] = SCRIPT.format(name=args.name)
    if args.triggers:
        if not args.plugin:
            raise ValueError("--triggers needs --plugin: the tests live in PLUGIN_DIR/evals/")
        manifest = os.path.join(args.plugin, ".claude-plugin", "plugin.json")
        try:
            with open(manifest, encoding="utf-8") as handle:
                plugin_name = json.load(handle)["name"]
        except (OSError, ValueError, KeyError):
            raise ValueError("%s is missing or has no name; --triggers needs the plugin name" % manifest)
        files[os.path.join(args.plugin, "evals", args.name + ".triggers.json")] = json.dumps(
            trigger_skeleton(plugin_name, args.name, args.manual), ensure_ascii=False, indent=2) + "\n"
    refused = [p for p in files if os.path.exists(p)]
    if os.path.exists(folder):
        refused.append(folder)
    return files, sorted(set(refused))


def main(argv=None):
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("name")
    parser.add_argument("--plugin")
    parser.add_argument("--dest")
    parser.add_argument("--description")
    parser.add_argument("--manual", action="store_true")
    parser.add_argument("--script", action="store_true")
    parser.add_argument("--triggers", action="store_true")
    parser.add_argument("--apply", action="store_true")
    parser.add_argument("--json", action="store_true")
    args = parser.parse_args(argv)
    try:
        files, refused = plan(args)
    except ValueError as exc:
        print("ERROR %s" % exc)
        return 2
    paths = sorted(files)
    if refused:
        out = {"result": "REFUSED", "refused": refused, "written": []}
        print(json.dumps(out) if args.json else
              "new_skill: REFUSED, already exists: %s; choose another name or remove it yourself" % ", ".join(refused))
        return 1
    written = []
    if args.apply:
        for path in paths:
            os.makedirs(os.path.dirname(path), exist_ok=True)
            with open(path, "w", encoding="utf-8", newline="\n") as handle:
                handle.write(files[path])
            written.append(path)
    if args.json:
        print(json.dumps({"result": "WRITTEN" if args.apply else "DRY RUN", "files": paths, "written": written}))
    else:
        print("new_skill: %s, %d file(s)" % ("WRITTEN" if args.apply else "DRY RUN (nothing written)", len(paths)))
        for path in paths:
            print("  " + path.replace(os.sep, "/"))
        if not args.apply:
            print("to write: add --apply")
        else:
            print("next: fill the placeholders, then run lint on the skill folder")
    return 0


if __name__ == "__main__":
    sys.exit(main())
