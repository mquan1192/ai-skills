#!/usr/bin/env python3
"""qcore.py - the typed commands of q-core: which Q Kit plugins and skills exist, what is on, how to set up.

Usage (python -I -B <q-core>/scripts/qcore.py <command> ...; --root defaults to the current folder):
  help   [--json] [--lang vi|en|ja] [--root <project>]   plugins next to q-core, enabled or not, and their skills
                                                         (typed-only skills marked), one short description each
  status [--json] [--root <project>]                     router (q-core hooks), enabled plugins, auto switches,
                                                         auto.py selftest
  setup  [--json] [--root <project>]                     a numbered plan with the exact commands; writes nothing
Plugins are found next to q-core: <parent>/<plugin>/ (repository or zip layout) or, in the plugin cache,
<marketplace>/<plugin>/<version>/ (the highest version). Enabled = enabledPlugins true in .claude/settings.json,
.claude/settings.local.json or <claude home>/settings.json. Read-only, standard library only, no network.
Exit code: 0, or 2 on a usage error.
"""
import argparse
import json
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
PLUGIN = os.path.dirname(HERE)
LIB = os.path.join(PLUGIN, "lib")
ROUTER = "q-core"
DEFAULT_MARKETPLACE = "qkit"
LANG_PART = {"vi": 0, "en": 1, "ja": 2}


def read_json(path):
    try:
        with open(path, encoding="utf-8-sig") as handle:
            data = json.load(handle)
    except (OSError, ValueError):
        return None
    return data if isinstance(data, dict) else None


def claude_home():
    return os.environ.get("CLAUDE_CONFIG_DIR") or os.path.join(os.path.expanduser("~"), ".claude")


def version_key(name):
    return [int(p) if p.isdigit() else -1 for p in re.split(r"[.\-+]", name)]


def plugin_meta(folder):
    data = read_json(os.path.join(folder, ".claude-plugin", "plugin.json"))
    return data if data and isinstance(data.get("name"), str) else None


def plugin_folders(root=PLUGIN):
    """{name: folder} of the plugins next to q-core, q-core included."""
    out = {}
    parent = os.path.dirname(root)
    cache = os.path.basename(parent) == ROUTER and not plugin_meta(os.path.join(parent))
    base = os.path.dirname(parent) if cache else parent
    try:
        names = sorted(os.listdir(base))
    except OSError:
        names = []
    for name in names:
        folder = os.path.join(base, name)
        if cache and os.path.isdir(folder):
            versions = sorted((v for v in os.listdir(folder) if plugin_meta(os.path.join(folder, v))),
                              key=version_key)
            folder = os.path.join(folder, versions[-1]) if versions else folder
        meta = plugin_meta(folder)
        if meta:
            out.setdefault(meta["name"], folder)
    return out


def marketplace(root=PLUGIN):
    """Name of the marketplace q-core came from: marketplace.json two levels up, the cache folder, else qkit."""
    data = read_json(os.path.join(os.path.dirname(os.path.dirname(root)), ".claude-plugin", "marketplace.json"))
    if data and isinstance(data.get("name"), str):
        return data["name"]
    parent = os.path.dirname(root)
    if os.path.basename(parent) == ROUTER:
        return os.path.basename(os.path.dirname(parent))          # cache/<marketplace>/q-core/<version>/
    return DEFAULT_MARKETPLACE


def off_by_default(root=PLUGIN):
    """Plugins the marketplace tags "optional" (off by default: q-lab, q-motion, q-research, q-video)."""
    data = read_json(os.path.join(os.path.dirname(os.path.dirname(root)), ".claude-plugin", "marketplace.json"))
    entries = data.get("plugins") if isinstance(data, dict) else None
    return set(e.get("name") for e in entries or () if isinstance(e, dict) and "optional" in (e.get("tags") or ()))


def settings_files(project):
    return [os.path.join(project, ".claude", "settings.json"), os.path.join(project, ".claude", "settings.local.json"),
            os.path.join(claude_home(), "settings.json")]


def enabled_plugins(project):
    """{plugin name: settings file} with enabledPlugins true; a later false in a closer file does not undo it."""
    out = {}
    for path in settings_files(project):
        enabled = (read_json(path) or {}).get("enabledPlugins")
        for key, on in (enabled.items() if isinstance(enabled, dict) else ()):
            if on is True:
                out.setdefault(str(key).split("@")[0], path)
    return out


FRONT = re.compile(r"\A---\r?\n(.*?)\r?\n---", re.S)


def skill_info(skill_md):
    """(name, description, typed only) from the frontmatter of a SKILL.md."""
    try:
        with open(skill_md, encoding="utf-8-sig") as handle:
            text = handle.read(8192)
    except OSError:
        return None
    m = FRONT.match(text)
    if not m:
        return None
    fields = {}
    for line in m.group(1).splitlines():
        key, sep, value = line.partition(":")
        if sep and not line.startswith((" ", "\t")):
            value = value.strip()
            if len(value) >= 2 and value[0] == value[-1] and value[0] in "\"'":
                value = value[1:-1]
            fields[key.strip()] = value
    name = fields.get("name") or os.path.basename(os.path.dirname(skill_md))
    return name, fields.get("description", ""), fields.get("disable-model-invocation", "").lower() == "true"


def short(description, lang):
    parts = [p.strip() for p in description.split(" | ")]
    text = parts[min(LANG_PART.get(lang, 0), len(parts) - 1)] if parts else ""
    first = re.split(r"(?<=[.;:。])\s", text, maxsplit=1)[0]
    return first.rstrip(".;:")[:120]


def help_data(project, lang):
    enabled = enabled_plugins(project)
    rows = []
    for name, folder in sorted(plugin_folders().items()):
        meta = plugin_meta(folder) or {}
        skills = []
        base = os.path.join(folder, "skills")
        for sub in sorted(os.listdir(base)) if os.path.isdir(base) else []:
            info = skill_info(os.path.join(base, sub, "SKILL.md"))
            if info:
                skills.append({"command": "/%s:%s" % (name, info[0]), "typed_only": info[2],
                               "about": short(info[1], lang)})
        rows.append({"plugin": name, "version": meta.get("version"), "enabled": name in enabled,
                     "about": short(meta.get("description", ""), lang), "skills": skills})
    return {"schema": 1, "marketplace": marketplace(), "plugins": rows}


def auto_module():
    sys.path.insert(0, LIB)
    try:
        from aiskills import auto  # noqa: E402 - lib/aiskills of this plugin
        return auto
    finally:
        sys.path.pop(0)


def status_data(project):
    auto = auto_module()
    enabled = enabled_plugins(project)
    hooks = read_json(os.path.join(PLUGIN, "hooks", "hooks.json")) or {}
    commands = sorted(set(h.get("command", "") for groups in (hooks.get("hooks") or {}).values()
                          for g in groups for h in g.get("hooks") or []))
    ok, ms, detail = auto.selftest()
    info = auto.status_data(project)
    on = sum(1 for r in info["items"] if r["on"])
    return {"schema": 1, "router": {"plugin": ROUTER, "enabled": ROUTER in enabled, "commands": commands,
                                    "selftest": {"ok": ok, "ms": ms, "detail": detail}},
            "plugins_enabled": sorted(n for n in enabled if n in plugin_folders()),
            "auto": {"enabled": info["enabled"], "on": on, "total": len(info["items"]),
                     "off": [r["key"] for r in info["items"] if not r["on"]], "warnings": info["warnings"]}}


def setup_data(project):
    """A plan of steps (text, command); a step that is already done says so and has no command."""
    found = plugin_folders()
    enabled = enabled_plugins(project)
    market = marketplace()
    optional = off_by_default()
    steps = []
    doctor = 'python -I -B "%s" --root "%s"' % (os.path.join(LIB, "aiskills", "doctor.py"), project)
    steps.append({"step": "check Python and the installs", "command": doctor, "done": False})
    if ROUTER in enabled:
        steps.append({"step": "router q-core enabled", "command": None, "done": True})
    else:
        steps.append({"step": "enable the router (reminder lines of every plugin)",
                      "command": "/plugin install %s@%s" % (ROUTER, market), "done": False})
    for name in sorted(n for n in found if n != ROUTER):
        if name in enabled:
            steps.append({"step": "plugin %s enabled" % name, "command": None, "done": True})
        else:
            label = "optional, off by default" if name in optional else "optional"
            steps.append({"step": "plugin %s (%s)" % (name, label),
                          "command": "/plugin install %s@%s" % (name, market), "done": False})
    for name in sorted(found):
        script = os.path.join(found[name], "setup", "install.py")
        if os.path.isfile(script):
            steps.append({"step": "folder install of %s instead of the plugin (optional, dry run first)" % name,
                          "command": 'python -I -B "%s" --target "%s"' % (script, project), "done": False})
    auto = os.path.join(LIB, "aiskills", "auto.py")
    steps.append({"step": "view or change the auto reminders", "command": 'python -I -B "%s" status' % auto,
                  "done": False})
    steps.append({"step": "start a new session so that hook changes load", "command": None, "done": False})
    return {"schema": 1, "marketplace": market, "steps": steps}


def print_help(data):
    print("Q Kit (%s): %d plugin(s)" % (data["marketplace"], len(data["plugins"])))
    for row in data["plugins"]:
        print("%s %-14s %-7s %s" % ("*" if row["enabled"] else " ", row["plugin"], row["version"] or "?", row["about"]))
        for skill in row["skills"]:
            print("    %-26s %s%s" % (skill["command"], "[typed] " if skill["typed_only"] else "", skill["about"]))
    print("* = enabled in this project or for this user")


def print_status(data):
    r = data["router"]
    t = r["selftest"]
    print("router: %s %s; selftest %s %.0f ms (%s)" % (r["plugin"], "enabled" if r["enabled"] else "NOT enabled",
                                                      "OK" if t["ok"] else "FAIL", t["ms"], t["detail"]))
    print("plugins enabled: %s" % (", ".join(data["plugins_enabled"]) or "-"))
    a = data["auto"]
    print("auto: %s, %d / %d items on%s" % ("on" if a["enabled"] else "OFF", a["on"], a["total"],
                                           " (off: %s)" % ", ".join(a["off"]) if a["off"] else ""))
    for warn in a["warnings"]:
        print("warning: " + warn)


def print_setup(data):
    for i, step in enumerate(data["steps"], 1):
        mark = "done" if step["done"] else "todo"
        print("%d. [%s] %s" % (i, mark, step["step"]))
        if step["command"]:
            print("   %s" % step["command"])
    print("setup: plan only, nothing written")


def main(argv=None):
    parser = argparse.ArgumentParser(prog="qcore.py")
    sub = parser.add_subparsers(dest="cmd")
    for name in ("help", "status", "setup"):
        p = sub.add_parser(name)
        p.add_argument("--json", action="store_true")
        p.add_argument("--root", default="")
        if name == "help":
            p.add_argument("--lang", choices=sorted(LANG_PART), default="vi")
    args = parser.parse_args(argv)
    if args.cmd is None:
        parser.print_usage(sys.stderr)
        return 2
    project = os.path.abspath(args.root or os.environ.get("CLAUDE_PROJECT_DIR") or os.getcwd())
    if args.cmd == "help":
        data = help_data(project, args.lang)
        show = print_help
    elif args.cmd == "status":
        data = status_data(project)
        show = print_status
    else:
        data = setup_data(project)
        show = print_setup
    if args.json:
        print(json.dumps(data, ensure_ascii=False, indent=1))
    else:
        show(data)
    return 0


if __name__ == "__main__":
    sys.exit(main())
