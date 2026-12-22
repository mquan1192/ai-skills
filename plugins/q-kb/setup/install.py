#!/usr/bin/env python3
"""install.py - set up the kb package in a project, built on the shared installer core (lib/aiskills).

Usage (dry run first; nothing is written without --apply):
  python setup/install.py --target <project>                    folder install: skills, hooks, engine, config
  python setup/install.py --target <project> --init-data        with the plugin: engine and config only
  python setup/install.py --target <project> ... --apply        write (backup first; prints the undo command)
  python setup/install.py --target <project> --uninstall [--apply]
  python setup/install.py --target <project> --rollback <stamp>
  python setup/install.py --target <project> --list-backups
Options:
  --mode solo|team   solo (default): one person writes the KB with /q-kb:update (folder install: /kb-update). team: one KB manager writes,
                     everyone else sends /kb-request (folder install: the kb-request skill is copied only in team mode).
  --manager          team mode: mark this checkout as the KB manager's (.qkb/local/kb-manager.json, not shared).
                     A later run without it keeps an existing marker; --no-manager takes it away
  --manager-folder <folder>  team mode: the folder, inside the project, where the KB manager's sessions work
                     (kept in kb.config.json as manager_folder; "." = the whole checkout, the default). The
                     kb-update skill is copied only on the manager's checkout, into <folder>/.claude/skills/, and
                     the hooks count a session as the manager's only when it works in that folder
  --env local|cloud  local (default) or a cloud project: in the cloud, and on Linux when python3 is found,
                     qkb_command starts with python3 (a full path of this machine is never written for the cloud)
  --guard            also add the optional tool-use reminders (kb_guard.py) to .claude/settings.json; the choice is
                     kept in kb.config.json (hooks.guard), so a later run without the option keeps them
  --no-guard         remove the tool-use reminders again
  --allow            add permissions.allow lines for the engine's read commands (status, query, search, read,
                     explore, related, path, impact, verify); only needed when Python is not "python"/"python3"
  --language auto|vi|en|ja   reply and hook language written to kb.config.json (default: kept, else auto)
  --python <command> the command that starts Python 3.10+ with SQLite FTS5 (default: found on this machine; a
                     command from the project's kb.config.json is reused only when it is python, python3 or py -3)
  --adopt            take over files with the same name that the install record does not list (backed up)

What it writes, all inside the project: .qkb/engine/ (engine, scripts, hooks, templates, string tables),
.qkb/config.json, .qkb/.gitignore, kb.config.json; folder install also .claude/skills/kb-*/ and hook entries
in .claude/settings.json (kb-request only in team mode; kb-update in team mode only on the KB manager's
checkout, in its manager folder). It never touches kb/ (your knowledge
pages), CLAUDE.md or other plugins. No network. Uninstall keeps kb.config.json and .qkb/config.json (your
settings). A v1 kb.config.json is converted: manager.solo -> mode, languages.reply -> language.
Exit code: 0 done or dry run, 1 error, 2 stopped (see the dry run).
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
sys.path.insert(0, HERE)

from aiskills import config, i18n, installer_core as core  # noqa: E402
import pylauncher  # noqa: E402

STATE = ".qkb"
ENGINE = ".qkb/engine"
QKB = ENGINE + "/scripts/qkb.py"
SCRIPTS = ("kb_session.py", "kb_route.py", "kb_guard.py")
USER_CONFIGS = ("kb.config.json", STATE + "/config.json")   # the user's settings: never removed by this installer
READ_COMMANDS = ("status", "query", "search", "read", "explore", "related", "path", "impact", "verify")
HOOK_CMD = 'bash "$CLAUDE_PROJECT_DIR/.qkb/engine/hooks/run-hook.sh" %s'
SKILLS = ("search", "update", "index")
MANAGER = STATE + "/local/kb-manager.json"
ENVS = ("local", "cloud")
NAME_LINE = re.compile(r"\A(---\r?\nname:[ \t]*)([a-z0-9-]+)([ \t]*\r?\n)")
MIN_PYTHON = (3, 10)
GITIGNORE = "cache/\nexports/\nproposals/\nbackups/\nbackup/\npending/\nlocal/\nmodels/\n"
ASK_FIRST = ["policy finding", "conflict or reversed user decision", "deletion or loosened rule",
             "permissions or settings", "unclear source", "very large change"]


def meta():
    with open(os.path.join(ROOT, ".claude-plugin", "plugin.json"), encoding="utf-8") as handle:
        return json.load(handle)


def walk(folder):
    """Relative POSIX paths of the files below folder (no caches)."""
    out = []
    for base, dirs, names in os.walk(folder):
        dirs[:] = sorted(d for d in dirs if d != "__pycache__")
        for name in sorted(names):
            if name.endswith(".pyc"):
                continue
            out.append(os.path.relpath(os.path.join(base, name), folder).replace(os.sep, "/"))
    return out


def tree(src_rel, dest_rel):
    src = os.path.join(ROOT, *src_rel.split("/"))
    return [(os.path.join(src, *r.split("/")), dest_rel + "/" + r) for r in walk(src)]


def install_name(skill):
    """Folder of a skill in a folder install: kb-<skill> (kb-search, kb-index); the plugin calls it kb:<skill>."""
    return "kb-" + skill


def skill_tree(skill, tmp=None, folder=""):
    """[(source, destination)] of one skill in a folder install. With tmp, SKILL.md comes from a copy in tmp whose
    front matter name is the folder name (kb-search), so the folder install keeps the /kb-search command.
    folder: project folder that gets the skill (<folder>/.claude/skills/...); "" = the project root."""
    dest = (folder + "/" if folder else "") + ".claude/skills/" + install_name(skill)
    out = []
    for src, rel in tree("skills/" + skill, dest):
        if tmp and rel == dest + "/SKILL.md":
            text = core.read_bytes(src).decode("utf-8")
            text = NAME_LINE.sub(lambda m: m.group(1) + install_name(skill) + m.group(3), text, count=1)
            copy = os.path.join(tmp, "skills", install_name(skill), "SKILL.md")
            os.makedirs(os.path.dirname(copy), exist_ok=True)
            with open(copy, "wb") as handle:
                handle.write(text.encode("utf-8"))
            src = copy
        out.append((src, rel))
    return out


def engine_files():
    files = tree("engine/scripts", ENGINE + "/scripts")
    files += [(os.path.join(ROOT, "scripts", n), ENGINE + "/scripts/" + n) for n in ("kb_scope.py", "kb_scaffold.py", "codemap.py")]
    files += tree("engine/references", ENGINE + "/references")
    files += [(os.path.join(ROOT, "hooks", n), ENGINE + "/hooks/" + n)
              for n in ("kb_common.py", "run-hook.sh") + SCRIPTS]
    files += tree("lib/aiskills", ENGINE + "/lib/aiskills")
    files += tree("i18n", ENGINE + "/i18n")
    files += tree("templates/pages", ENGINE + "/templates/pages")
    files += tree("templates/kb", ENGINE + "/templates/kb")
    files += [(os.path.join(ROOT, "templates", n), ENGINE + "/templates/" + n)
              for n in ("kb-policy.default.md", "request.md")]
    return files


def v1_values(existing):
    """(mode or None, language or None, [(old key, new key, value)]) from the v1 keys of kb.config.json."""
    data = existing if isinstance(existing, dict) else {}
    mode = language = None
    moved = []
    manager = data.get("manager")
    if "mode" not in data and isinstance(manager, dict) and isinstance(manager.get("solo"), bool):
        mode = "solo" if manager["solo"] else "team"
        moved.append(("manager.solo", "mode", mode))
    languages = data.get("languages")
    reply = languages.get("reply") if isinstance(languages, dict) else None
    if "language" not in data and config.valid("language", reply):
        language = reply
        moved.append(("languages.reply", "language", reply))
    return mode, language, moved


def kb_config(existing, mode, language, qkb_command, guard=False, manager_folder=None):
    """kb.config.json: the existing values kept (v1 keys converted), the options of this run on top.
    manager_folder None keeps the value already in the file."""
    data = json.loads(json.dumps(existing)) if isinstance(existing, dict) else {}
    _old_mode, old_language, _moved = v1_values(data)
    if old_language and not language:
        language = old_language
    if isinstance(data.get("languages"), dict):
        data["languages"].pop("reply", None)            # v1 key, replaced by language
        if not data["languages"]:
            del data["languages"]
    base = {
        "mode": mode, "language": language or "auto", "approver": "user",
        "kb_root": "kb", "projects_root": "projects", "qkb_command": qkb_command,
        "work_folder": STATE + "/work", "requests_folder": STATE + "/work/requests",
        "locks_folder": STATE + "/work/locks", "staging_folder": STATE + "/work/staging",
        "request_prefixes": ["REQ-"], "version_file": "kb/VERSION", "changelog_file": "kb/CHANGELOG.md",
        "policy_file": "", "glossary_files": [], "languages": {"kb_content": "en"},
        "project_scopes": {}, "default_scope": "all", "manager_folder": "",
        "search": {"read_paths": ["kb/"], "never_read": ["projects/", STATE + "/work/"]},
        "issue_id_patterns": ["OPEN-\\d+", "OP-\\d+"], "source_labels": True, "ask_first": ASK_FIRST,
        "hooks": {"mode": "on", "route": True, "route_keywords": [], "route_id_patterns": []},
    }
    for key, value in base.items():
        data.setdefault(key, value)
    data["mode"] = mode
    if language:
        data["language"] = language
    data["qkb_command"] = qkb_command
    if manager_folder is not None:
        data["manager_folder"] = manager_folder
    if not isinstance(data.get("hooks"), dict):
        data["hooks"] = dict(base["hooks"])
    data["hooks"]["guard"] = bool(guard)
    data.pop("manager", None)                      # v1 key, converted to mode above
    return data


def engine_config(project_name):
    return {
        "project_name": project_name, "knowledge_paths": ["kb"], "source_paths": ["projects"],
        "project_roots": ["kb", "projects"], "history_paths": ["**/CHANGELOG.md"],
        "issue_id_patterns": ["OPEN-\\d+", "OP-\\d+"], "languages": {"kb_content": "en"},
        "usage_log": {"path": "", "query_text": False, "miss_score": 0},
    }


def dump(obj):
    return json.dumps(obj, ensure_ascii=False, indent=2) + "\n"


def hooks(folder_install, guard, router=False):
    """Hook entries of this run. router: the q-core plugin is on, so kb_route.py (UserPromptSubmit) is not written
    (R3, 4.0.0): the router gives that line; an earlier entry of the install record is removed."""
    out = {}
    if folder_install:
        out["SessionStart"] = [{"matcher": "startup|clear|compact",
                                "hooks": [{"type": "command", "command": HOOK_CMD % "kb_session.py", "timeout": 10}]}]
        if not router:
            out["UserPromptSubmit"] = [{"hooks": [{"type": "command", "command": HOOK_CMD % "kb_route.py",
                                                   "timeout": 10}]}]
    if guard:
        out["PreToolUse"] = [{"matcher": "Grep|Glob", "hooks": [
            {"type": "command", "command": HOOK_CMD % "kb_guard.py pre", "timeout": 10}]}]
        out["PostToolUse"] = [{"matcher": "Bash", "hooks": [
            {"type": "command", "command": HOOK_CMD % "kb_guard.py post", "timeout": 10}]}]
    return out or None


def router_on(target):
    """True when the q-core plugin is on for this project (R3, 4.0.0): enabledPlugins of the user, project and
    local settings, far to near, the nearest scope that names q-core decides (as auto.enabled_plugins, R1). The
    router then gives the kb-first line, so a folder install leaves out its own UserPromptSubmit hook."""
    home = os.environ.get("CLAUDE_CONFIG_DIR") or os.path.join(os.path.expanduser("~"), ".claude")
    on = False
    for path in (os.path.join(home, "settings.json"), os.path.join(target, ".claude", "settings.json"),
                 os.path.join(target, ".claude", "settings.local.json")):
        data, _why = config.read_json(path)
        enabled = data.get("enabledPlugins") if isinstance(data, dict) else None
        for key, value in (enabled.items() if isinstance(enabled, dict) else ()):
            if str(key).split("@")[0] == "q-core" and isinstance(value, bool):
                on = value
    return on


def v1_script_names():
    """Old hook script names of the kb package (setup/rename-map.json), so v1 entries in settings.json are
    recognised: replaced with --adopt, reported as kept otherwise."""
    try:
        with open(os.path.join(HERE, "rename-map.json"), encoding="utf-8") as handle:
            rows = json.load(handle).get("entries") or []
        names = [r["old"] for r in rows if isinstance(r, dict) and r.get("kind") == "hook" and r.get("package") == "kb"
                 and str(r.get("old", "")).endswith(".py") and r.get("old") != "kbcommon.py"]
        return names
    except (OSError, ValueError, AttributeError, KeyError, TypeError):
        return []


def owned_scripts():
    return list(SCRIPTS) + [n for n in v1_script_names() if n not in SCRIPTS]


def folder_value(value):
    """A manager folder as stored: "a/b" ("/" separators), "" for the whole checkout ("" or "."); None when it is
    not a plain folder inside the project (absolute, drive letter, "..", not a string)."""
    if not isinstance(value, str):
        return None
    text = value.strip().replace("\\", "/")
    if text.startswith("/") or re.match(r"^[A-Za-z]:", text):
        return None
    parts = [p for p in text.split("/") if p not in ("", ".")]
    if ".." in parts:
        return None
    return "/".join(parts)


def folder_arg(value):
    """argparse type of --manager-folder (exit 2 names the option, L4)."""
    folder = folder_value(value)
    if folder is None:
        raise argparse.ArgumentTypeError("a folder inside the project is needed, e.g. kb-manager (got %r)" % value)
    return folder


def stored_folder(raw):
    """manager_folder of kb.config.json; a value that is not a folder inside the project is not used."""
    value = raw.get("manager_folder") if isinstance(raw, dict) else None
    return folder_value(value) or ""


def written_launcher(launcher, explicit, env, platform, has_python3):
    """The Python command written into qkb_command (DESIGN 3.5, CHOICE-6).
    cloud: python3, unless --python named a plain command (no folder, e.g. python3.12); a full path of this
    machine is never written for the cloud. Linux: python3 when it is found and --python was not given.
    Elsewhere: the launcher found on this machine (as 3.1.0)."""
    if env == "cloud":
        plain = explicit and "/" not in explicit.replace("\\", "/") and not re.match(r"^[A-Za-z]:", explicit)
        return launcher if plain else "python3"
    if platform.startswith("linux") and not explicit and has_python3:
        return "python3"
    return launcher


def manager_marker(args, target):
    """(keep, data) for .qkb/local/kb-manager.json (K-1): --manager makes it; an existing marker is kept, byte for
    byte, unless --no-manager. data None = no marker in this run."""
    path = os.path.join(target, *MANAGER.split("/"))
    exists = os.path.isfile(path) and not os.path.islink(path)
    if args.no_manager:
        return None
    if exists:
        return core.read_bytes(path)
    if args.manager:
        return dump({"manager": True}).encode("utf-8")
    return None


def build_package(args, target, tmp, launcher, mode, language, guard, manager_folder=""):
    """core.Package of this run; generated files are written to tmp first."""
    info = meta()
    files = engine_files()

    def generated(dest, text):
        path = os.path.join(tmp, *dest.split("/"))
        os.makedirs(os.path.dirname(path), exist_ok=True)
        with open(path, "wb") as handle:
            handle.write(text if isinstance(text, bytes) else text.encode("utf-8"))
        files.append((path, dest))

    existing, _err = config.read_json(os.path.join(target, "kb.config.json"))
    qkb_command = "%s -E -s -B %s" % (launcher, QKB)
    generated("kb.config.json", dump(kb_config(existing, mode, language, qkb_command, guard,
                                               manager_folder if args.manager_folder is not None else None)))
    engine_path = os.path.join(target, STATE, "config.json")
    if not os.path.isfile(engine_path):            # an existing file is the user's index scope: left as it is
        generated(STATE + "/config.json", dump(engine_config(os.path.basename(os.path.normpath(target)) or "project")))
    generated(STATE + "/.gitignore", GITIGNORE)
    folder_install = not args.init_data
    marker = manager_marker(args, target)
    if marker is not None:                         # K-1: kept on every later run unless --no-manager
        generated(MANAGER, marker)
    if folder_install:
        for name in SKILLS + (("request",) if mode == "team" else ()):
            if name == "update" and mode == "team":
                if marker is not None:             # K-4: only the KB manager's checkout, in its folder
                    files += skill_tree(name, tmp, manager_folder)
                continue
            files += skill_tree(name, tmp)
    allow = ["Bash(%s %s *)" % (qkb_command, c) for c in READ_COMMANDS] if args.allow else []
    return core.Package(name=info["name"], version=info["version"], state_dir=STATE, files=files,
                        hooks=hooks(folder_install, guard, folder_install and router_on(target)), allow=allow,
                        owned_scripts=owned_scripts())


def plugin_files():
    """Every plugin file a run may install (all skills), for the MANIFEST check before anything else runs."""
    files = engine_files()
    for name in SKILLS + ("request",):
        files += skill_tree(name)
    return files


def keep_user_configs(plan):
    """Never remove kb.config.json or .qkb/config.json (the user's settings); returns the kept paths."""
    kept = [f["dest"] for f in plan.files if f["dest"] in USER_CONFIGS and f["op"] in (core.REMOVE, core.KEEP_ORPHAN)]
    plan.files = [f for f in plan.files if f["dest"] not in kept]
    return kept


def guard_wanted(args, cfg_raw, target):
    """--guard / --no-guard of this run, else the earlier choice: hooks.guard in kb.config.json, else guard
    entries in the install record."""
    if args.no_guard:
        return False
    if args.guard:
        return True
    hooks_raw = cfg_raw.get("hooks") if isinstance(cfg_raw, dict) else None
    if isinstance(hooks_raw, dict) and isinstance(hooks_raw.get("guard"), bool):
        return hooks_raw["guard"]
    try:
        record = core.read_record(target, uninstall_package())
    except core.InstallError:
        return False
    entries = ((record or {}).get("settings") or {}).get("entries") or {}
    return any("|kb_guard.py|" in key for key in entries)


def check_manifest(files):
    """Plugin files of this run whose SHA-256 differs from MANIFEST.json (a git clone with CRLF line endings
    still matches). No MANIFEST.json -> every file counts as unchecked, so nothing is installed."""
    try:
        with open(os.path.join(ROOT, "MANIFEST.json"), encoding="utf-8") as handle:
            data = json.load(handle)
        listed = data.get("files") if isinstance(data, dict) else None
    except (OSError, ValueError):
        listed = None
    if not isinstance(listed, dict):               # missing, broken or wrong shape: nothing counts as checked
        listed = {}
    bad = []
    root = os.path.normcase(os.path.abspath(ROOT)) + os.sep
    for src, _dest in files:
        if not os.path.normcase(os.path.abspath(src)).startswith(root):
            continue                                   # generated in a temporary folder, or the user's own file
        rel = os.path.relpath(src, ROOT).replace(os.sep, "/")
        entry = listed.get(rel)
        want = entry.get("sha256") if isinstance(entry, dict) else None
        data = core.read_bytes(src)
        if not want or want not in (core.sha256_bytes(data), core.sha256_bytes(data.replace(b"\r\n", b"\n"))):
            bad.append(rel)
    return bad


def uninstall_package():
    info = meta()
    return core.Package(name=info["name"], version=info["version"], state_dir=STATE, owned_scripts=owned_scripts())


def parse(argv):
    p = argparse.ArgumentParser(description="kb package installer (dry run unless --apply)")
    p.add_argument("--target", required=True)
    p.add_argument("--apply", action="store_true")
    p.add_argument("--init-data", "--plugin", dest="init_data", action="store_true")
    p.add_argument("--mode", choices=config.MODES)
    m = p.add_mutually_exclusive_group()
    m.add_argument("--manager", action="store_true")
    m.add_argument("--no-manager", action="store_true")
    p.add_argument("--manager-folder", type=folder_arg, metavar="FOLDER")
    p.add_argument("--env", choices=ENVS, default="local")
    g = p.add_mutually_exclusive_group()
    g.add_argument("--guard", action="store_true")
    g.add_argument("--no-guard", action="store_true")
    p.add_argument("--allow", action="store_true")
    p.add_argument("--language", choices=("auto", "vi", "en", "ja"))
    p.add_argument("--python")
    p.add_argument("--adopt", action="store_true")
    p.add_argument("--uninstall", action="store_true")
    p.add_argument("--rollback", metavar="STAMP")
    p.add_argument("--list-backups", action="store_true")
    return p.parse_args(argv)


def main(argv=None):
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    args = parse(argv)
    target = os.path.abspath(args.target)
    cfg = config.load(target, "kb.config.json")
    language = args.language or (cfg.get("language") if cfg.sources.get("language") != "default" else None)
    strings = i18n.Strings([os.path.join(ROOT, "i18n"), core.strings_folder()],
                           config.resolve_language(language or cfg["language"]))
    try:
        if args.list_backups:
            for stamp in core.list_backups(target, uninstall_package()):
                print(stamp)
            return 0
        if args.rollback:
            for line in core.describe_rollback(core.rollback(target, uninstall_package(), args.rollback), strings):
                print(line)
            print(strings.t("rollback.done", stamp=args.rollback))
            return 0
        if args.uninstall:
            plan = core.plan_uninstall(target, uninstall_package())
            kept = keep_user_configs(plan)
            code = run(args, plan, strings, None)
            for path in kept:
                print(strings.t("kb.install.kept_config", path=path))
            return code
        bad = check_manifest(plugin_files())       # before anything named by the project is run
        if bad:
            print(strings.t("kb.install.manifest_bad", count=len(bad), path=bad[0]))
            return 2
        raw, _err = config.read_json(os.path.join(target, "kb.config.json"))
        old_mode, _old_language, moved = v1_values(raw)
        mode = args.mode or (old_mode if old_mode and cfg.sources.get("mode") == "default" else cfg["mode"])
        if args.manager and mode != "team":
            print(strings.t("kb.install.manager_solo"))
            return 2
        existing = pylauncher.launcher_of(str(cfg.get("qkb_command") or ""))
        if existing and existing not in pylauncher.CANDIDATES and not args.python:
            print(strings.t("kb.install.python_ignored", command=existing))
            existing = None                        # a path from a project file is never run; name it with --python
        try:
            launcher, _info, _tried = pylauncher.choose(MIN_PYTHON, need_fts5=True, explicit=args.python,
                                                        existing=[existing] if existing else [], strings=strings)
        except pylauncher.LauncherError as exc:
            print(strings.t("kb.install.python_none", reason=exc.message(strings)))
            return 1
        launcher = written_launcher(launcher, args.python, args.env, sys.platform,
                                    bool(pylauncher.find_exe("python3")) if sys.platform.startswith("linux") else False)
        manager_folder = args.manager_folder if args.manager_folder is not None else stored_folder(raw)
        tmp = tempfile.mkdtemp(prefix="kb-install-")
        try:
            pkg = build_package(args, target, tmp, launcher, mode, language, guard_wanted(args, raw, target),
                                manager_folder)
            print(strings.t("kb.install.title", version=pkg.version, target=target))
            bad = check_manifest(pkg.files)
            if bad:
                print(strings.t("kb.install.manifest_bad", count=len(bad), path=bad[0]))
                return 2
            print(strings.t("kb.install.mode", mode=mode, language=language or "auto", python=launcher))
            print(strings.t("kb.install.kind_plugin" if args.init_data else "kb.install.kind_folder"))
            for old, new, value in moved:
                print(strings.t("kb.install.v1_key", old=old, new=new, value=value))
            plan = core.plan_install(target, pkg, adopt=args.adopt)
            keep_user_configs(plan)
            return run(args, plan, strings, "kb.install.next_plugin" if args.init_data else "kb.install.next")
        finally:
            shutil.rmtree(tmp, ignore_errors=True)
    except core.InstallError as exc:
        print(exc.message(strings))
        return 1


def run(args, plan, strings, next_key):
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
    print(strings.t("kb.install.backup", path="%s/%s/%s/" % (plan.package.state_dir, core.BACKUP, stamp)))
    if next_key:
        print(strings.t(next_key))
    return 0


if __name__ == "__main__":
    sys.exit(main())
