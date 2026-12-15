#!/usr/bin/env python3
"""install.py - set up the flow package in a project, built on the shared installer core (lib/aiskills).

Usage (dry run first; nothing is written without --apply):
  python setup/install.py --target <project>                    scripts, config and the CLAUDE.md pointer
  python setup/install.py --target <project> --folder           also the skills and the context hook (no plugin)
  python setup/install.py --target <project> ... --apply        write (backup first; prints the undo command)
  python setup/install.py --target <project> --uninstall [--apply]
  python setup/install.py --target <project> --rollback <stamp>
  python setup/install.py --target <project> --list-backups
Options:
  --mode solo|team   solo (default): one person, every step with the SOLO role. team: separate role sessions;
                     the folder install copies flow-team and flow-lead only in team mode.
  --language auto|vi|en|ja   language of the hook line, written to the config (default: kept, else auto)
  --init-data        create the card templates (<paths.cards>/_TEMPLATE/, README.md); team mode also the lead
                     folder, ROLES.md, NAMES.md, POLICY.md and role templates. An existing file is never overwritten.
  --turnlog          optional turn log: copy flow_turnlog.py into .workflow/hooks/ and add it to .claude/settings.json
                     (UserPromptSubmit, Stop, SubagentStop); kept on later runs until --no-turnlog
  --donewatch        team mode: copy flow_donewatch.py into .workflow/hooks/ and add it to .claude/settings.json (Stop):
                     a [DONE] / [BLOCKED] for LEAD left only in the reply text gets one reminder to send it with the
                     message tool; kept on later runs until --no-donewatch
  --agents-md        also write AGENTS.md (the card rules for other AI tools); kept until --no-agents-md
  --folder           folder install: .claude/skills/flow-card/ (+ flow-team, flow-lead in team mode) and the
                     context hook in .claude/settings.json; kept until --no-folder
  --adopt            take over files with the same name that the install record does not list (backed up)

What it writes, all inside the project: .workflow/scripts/ (flow.py and cardflow/, Python 3.8+, standard library
only), .workflow/workflow.config.json
(existing values kept, missing keys added, old keys mapped and listed; the team keys of
config/workflow.config.team.json only in team mode), .workflow/.gitignore, a short block in CLAUDE.md; with the
options above also the files named there. No network. Every plugin file is checked against MANIFEST.json before
anything else. Uninstall removes what the package installed and the state it made (.workflow/local/ hook state,
.workflow/pending/ copies, folders left empty); it keeps the user's configuration and data (KEEP_AFTER_UNINSTALL, one "Kept" line each).
An update from 2.0 removes the old PowerShell scripts (.workflow/scripts/*.ps1, CardFlow.psm1) when they are unchanged;
an edited one is kept and listed.
Exit code: 0 done or dry run, 1 error, 2 stopped (see the dry run).
"""
import argparse
import copy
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

STATE = ".workflow"
CONFIG = STATE + "/workflow.config.json"
SCRIPTS_DEST = STATE + "/scripts"
HOOKS_DEST = STATE + "/hooks"
HOOK_CMD = 'bash "$CLAUDE_PROJECT_DIR/.workflow/hooks/run-hook.sh" %s'
CARD_SKILLS = ("card",)
TEAM_SKILLS = ("team", "lead")
NAME_LINE = re.compile(r"\A(---\r?\nname:[ \t]*)([a-z0-9-]+)([ \t]*\r?\n)")
HOOK_SCRIPTS = ("flow_context.py", "flow_clearguard.py", "flow_turnlog.py", "flow_donewatch.py")
FRAGMENT = "templates/CLAUDE-fragment.md"
FRAGMENT_MAX = 400
COMPACT = "templates/compact-instructions.md"
CONFIG_EXAMPLE = "config/workflow.config.example.json"
CONFIG_TEAM = "config/workflow.config.team.json"
OLD_BLOCK = "<!-- BEGIN workflow-skill-bundle -->"
# log/turns/: the turn log holds session ids (no prompt text); kept out of git by default
GITIGNORE = "local/\nbackup/\npending/\n*.local.json\nlog/turns/\n"
FOLDER_MARK = ".claude/skills/flow-card/SKILL.md"
DEFAULT_CONFIG = {
    "schema": 2, "mode": "solo", "language": "auto", "approver": "owner", "project_name": "",
    "paths": {"cards": "docs/cards", "process_docs": "docs/process", "roles_docs": "docs/process/roles",
              "lead": "lead", "tasks": "", "scripts": SCRIPTS_DEST, "process_log": ".workflow/log",
              "trash": ".workflow/trash"},
    "zones": {"mode": "in-place"},
    "solo": {"review": "subagent"},
    "gate": {"hosts": ["python"], "tests": []},
    "release": {"apply": True},
    "protected_paths": ["AGENTS.md", "CLAUDE.md", ".claude/", ".workflow/scripts/", ".workflow/workflow.config.json",
                        ".github/workflows/", "hooks/", "migrations/"],
    "context": {"enabled": True, "warn_tokens": 200000, "strong_tokens": 500000, "window_tokens": 0,
                "warn_percent": 0, "strong_percent": 0, "compact_instructions": False},
    "clearguard": {"enabled": False},
    "preload": {"claude_md_warn_kb": 26, "claude_md_max_kb": 30, "total_max_kb": 40},
    "usage": {"warn_percent": 80},
    "turnlog": {"enabled": False},
    "donewatch": {"enabled": False},
    "integrations": {"writing_style_skill": "auto", "kb": "auto"},
}
DEFAULT_TEAM = {
    "team": {"roles": {}, "session_map_file": ".workflow/sessions.local.json", "report": {}, "sprint": {}, "docs": {},
             "stale": {}},
}
# state the package (its hooks, the install core) makes in the project; removed on uninstall (backed up first)
STATE_DIRS = (STATE + "/local", STATE + "/pending")
# kept on uninstall on purpose, one "Kept" line each: (config key holding the path, or None; fixed path; string key)
KEEP_AFTER_UNINSTALL = (
    (None, CONFIG, "flow.install.kept_config"),
    ("team.session_map_file", None, "flow.install.kept_config"),
    ("paths.cards", None, "flow.install.kept_data"),
    ("paths.process_docs", None, "flow.install.kept_data"),
    ("paths.lead", None, "flow.install.kept_data"),
    ("paths.process_log", None, "flow.install.kept_data"),
    ("paths.trash", None, "flow.install.kept_data"),
    (None, STATE + "/" + core.BACKUP, "flow.install.kept_backup"),
)
LEGACY_TEAM_KEYS = ("roles", "session_map_file", "report", "sprint", "docs", "stale")
OLD_STYLE_SKILLS = ("q-doc-edit", "q-writing-style")
INIT_PATH_KEYS = ("cards", "process_docs", "roles_docs", "lead")
USER_MAPS = ("roles",)


def meta():
    with open(os.path.join(ROOT, ".claude-plugin", "plugin.json"), encoding="utf-8") as handle:
        return json.load(handle)


def walk(folder, skip_dirs=()):
    """Relative POSIX paths of the files below folder (no caches, no folders named in skip_dirs)."""
    out = []
    for base, dirs, names in os.walk(folder):
        dirs[:] = sorted(d for d in dirs if d != "__pycache__" and d not in skip_dirs)
        for name in sorted(names):
            if name.endswith(".pyc"):
                continue
            out.append(os.path.relpath(os.path.join(base, name), folder).replace(os.sep, "/"))
    return out


def src(rel):
    return os.path.join(ROOT, *rel.split("/"))


def tree(src_rel, dest_rel, skip_dirs=()):
    return [(os.path.join(src(src_rel), *r.split("/")), dest_rel + "/" + r) for r in walk(src(src_rel), skip_dirs)]


def script_files():
    """scripts/ (flow.py and the cardflow package) without tests or caches."""
    return tree("scripts", SCRIPTS_DEST, skip_dirs=("tests",))


def hook_files(context_hook, turnlog, donewatch=False):
    """Files of .workflow/hooks/: the shared helper, the wrapper and the core, plus the hooks asked for."""
    if not (context_hook or turnlog or donewatch):
        return []
    files = [(src("hooks/flow_common.py"), HOOKS_DEST + "/flow_common.py"),
             (src("hooks/run-hook.sh"), HOOKS_DEST + "/run-hook.sh")]
    if turnlog:
        files.append((src("hooks/flow_turnlog.py"), HOOKS_DEST + "/flow_turnlog.py"))
    if donewatch:
        files.append((src("hooks/flow_donewatch.py"), HOOKS_DEST + "/flow_donewatch.py"))
    if context_hook:
        files.append((src("hooks/flow_context.py"), HOOKS_DEST + "/flow_context.py"))
        files.append((src("hooks/flow_clearguard.py"), HOOKS_DEST + "/flow_clearguard.py"))
        files += tree("i18n", HOOKS_DEST + "/i18n")
    files += tree("lib/aiskills", HOOKS_DEST + "/lib/aiskills")
    return files


def install_name(skill):
    """Folder of a skill in a folder install: flow-<skill> (flow-card); the plugin calls it flow:<skill>."""
    return "flow-" + skill


def skill_files(mode, tmp=None):
    """Skill files of a folder install. With tmp, each SKILL.md comes from a copy in tmp whose front matter name is
    the folder name (flow-card), so the folder install keeps the /flow-card command."""
    files = []
    for name in CARD_SKILLS + (TEAM_SKILLS if mode == "team" else ()):
        dest = ".claude/skills/" + install_name(name)
        for source, rel in tree("skills/" + name, dest):
            if tmp and rel == dest + "/SKILL.md":
                text = core.read_bytes(source).decode("utf-8")
                text = NAME_LINE.sub(lambda m: m.group(1) + install_name(name) + m.group(3), text, count=1)
                source = os.path.join(tmp, "skills", install_name(name), "SKILL.md")
                os.makedirs(os.path.dirname(source), exist_ok=True)
                with open(source, "wb") as handle:
                    handle.write(text.encode("utf-8"))
            files.append((source, rel))
    return files


def plugin_files():
    """Every plugin file a run may install or read, for the MANIFEST check before anything else runs."""
    files = script_files() + hook_files(True, True) + tree("templates", "templates") + tree("skills", "skills")
    files += [(src("templates/AGENTS.md"), "AGENTS.md")]
    if os.path.isfile(src(CONFIG_EXAMPLE)):
        files.append((src(CONFIG_EXAMPLE), CONFIG))
    if os.path.isfile(src(CONFIG_TEAM)):
        files.append((src(CONFIG_TEAM), CONFIG))
    return files


def check_manifest(files):
    """Plugin files of this run whose SHA-256 differs from MANIFEST.json, or that are missing (a git clone with CRLF
    line endings still matches). No MANIFEST.json -> every file counts as unchecked, so nothing is installed."""
    try:
        with open(os.path.join(ROOT, "MANIFEST.json"), encoding="utf-8") as handle:
            data = json.load(handle)
        listed = data.get("files") if isinstance(data, dict) else None
    except (OSError, ValueError):
        listed = None
    if not isinstance(listed, dict):
        listed = {}
    bad = []
    root = os.path.normcase(os.path.abspath(ROOT)) + os.sep
    seen = set()
    for path, _dest in files:
        if not os.path.normcase(os.path.abspath(path)).startswith(root):
            continue                                   # generated in a temporary folder
        rel = os.path.relpath(path, ROOT).replace(os.sep, "/")
        if rel in seen:
            continue
        seen.add(rel)
        entry = listed.get(rel)
        want = entry.get("sha256") if isinstance(entry, dict) else None
        try:
            data = core.read_bytes(path)
        except OSError:
            data = None
        if not want or data is None or want not in (core.sha256_bytes(data),
                                                     core.sha256_bytes(data.replace(b"\r\n", b"\n"))):
            bad.append(rel)
    return bad


# ---------------------------------------------------------------- configuration

def team_template():
    """The team keys: config/workflow.config.team.json of the plugin (without its "_note"), else built-in defaults."""
    data, _err = config.read_json(src(CONFIG_TEAM))
    if not (isinstance(data, dict) and isinstance(data.get("team"), dict)):
        data = DEFAULT_TEAM
    return dict((k, copy.deepcopy(v)) for k, v in data.items() if k != "_note")


def config_template(mode="solo"):
    """config/workflow.config.example.json of the plugin (solo keys only), else the built-in schema 2 defaults; in
    team mode the team keys are added (team_template)."""
    data, _err = config.read_json(src(CONFIG_EXAMPLE))
    data = copy.deepcopy(data) if isinstance(data, dict) else copy.deepcopy(DEFAULT_CONFIG)
    if mode == "team":
        fill(data, team_template())
    return data


def fill(data, base):
    """Add the keys of base that data lacks (nested objects too); values already in data stay. A map the user fills
    with his own entries (team.roles) is never completed from the example."""
    for key, value in base.items():
        if key not in data:
            data[key] = copy.deepcopy(value)
        elif isinstance(data[key], dict) and isinstance(value, dict) and key not in USER_MAPS:
            fill(data[key], value)


def empty(value):
    return value in (None, "", {}, [])


def team_keys(template):
    """Old top-level keys that now live under "team": the fixed list plus every key of the team template that is
    not also a top-level key of the example."""
    team = team_template().get("team") or {}
    extra = [k for k in team if k not in template and k not in LEGACY_TEAM_KEYS]
    return LEGACY_TEAM_KEYS + tuple(extra)


def map_legacy(data, template):
    """Move old (schema 1) keys to their schema 2 place in data; returns [(old key, new key, value)]."""
    moved = []
    for old in ("approval_name", "owner_name"):
        if old in data:
            value = data.pop(old)
            if "approver" not in data and config.valid("approver", value):
                data["approver"] = value
                moved.append((old, "approver", value))
    if "writing_style_skill" in data:
        value = data.pop("writing_style_skill")
        if value in OLD_STYLE_SKILLS:
            value = "writing-style"
        integrations = data.get("integrations") if isinstance(data.get("integrations"), dict) else {}
        if empty(integrations.get("writing_style_skill")) or integrations.get("writing_style_skill") == "auto":
            integrations["writing_style_skill"] = value
            data["integrations"] = integrations
            moved.append(("writing_style_skill", "integrations.writing_style_skill", value))
    team = data.get("team") if isinstance(data.get("team"), dict) else None
    for key in team_keys(template):
        if key not in data:
            continue
        if team is None:
            team = {}
            data["team"] = team
        value = data.pop(key)
        if empty(team.get(key)):
            team[key] = value
            moved.append((key, "team." + key, short(value)))
    paths = data.get("paths")
    if isinstance(paths, dict) and "scripts" in paths and paths["scripts"] != SCRIPTS_DEST:
        moved.append(("paths.scripts", "paths.scripts", SCRIPTS_DEST))
        paths["scripts"] = SCRIPTS_DEST
        protected = data.get("protected_paths")
        if isinstance(protected, list) and SCRIPTS_DEST + "/" not in protected:
            protected.append(SCRIPTS_DEST + "/")
    return moved


def short(value):
    text = json.dumps(value, ensure_ascii=False)
    return text if len(text) <= 40 else text[:39] + "…"


def flow_config(existing, mode, language, turnlog, project_name, donewatch=False):
    """workflow.config.json: the existing values kept (old keys mapped), missing keys added, this run's options on
    top. Returns (data, moved)."""
    data = copy.deepcopy(existing) if isinstance(existing, dict) else {}
    template = config_template(mode)
    moved = map_legacy(data, template)
    fill(data, template)
    data["schema"] = 2
    data["mode"] = mode
    if language:
        data["language"] = language
    if not isinstance(data.get("turnlog"), dict):
        data["turnlog"] = {}
    data["turnlog"]["enabled"] = bool(turnlog)
    if not isinstance(data.get("donewatch"), dict):
        data["donewatch"] = {}
    data["donewatch"]["enabled"] = bool(donewatch)
    if empty(data.get("project_name")):
        data["project_name"] = project_name
    return data, moved


def plain_rel(value):
    """True for a plain relative path inside the project ("/" separators, no "..", not absolute)."""
    if not isinstance(value, str) or not value.strip():
        return False
    value = value.replace("\\", "/").strip()
    if value.startswith("/") or re.match(r"^[A-Za-z]:", value):
        return False
    return all(p not in ("", ".", "..") for p in value.strip("/").split("/"))


def init_files(target, cfg, mode):
    """(files, kept): templates for --init-data whose destination does not exist yet, and the destinations that
    already exist (never overwritten)."""
    paths = cfg.get("paths") or {}
    p = dict((k, str(paths.get(k)).replace("\\", "/").strip().strip("/")) for k in INIT_PATH_KEYS)
    wanted = tree("templates/cards", p["cards"])
    if mode == "team":
        wanted += tree("templates/lead", p["lead"])
        wanted += tree("templates/roles", p["roles_docs"])
        for name in ("ROLES.md", "NAMES.md", "RULES-HISTORY.md"):
            if os.path.isfile(src("templates/" + name)):
                wanted.append((src("templates/" + name), p["process_docs"] + "/" + name))
        if os.path.isfile(src("templates/POLICY.default.md")):
            wanted.append((src("templates/POLICY.default.md"), p["process_docs"] + "/POLICY.md"))
    files, kept = [], []
    for path, dest in wanted:
        if os.path.lexists(os.path.join(target, *dest.split("/"))):
            kept.append(dest)
            continue
        files.append((path, dest))
    return files, kept


# ---------------------------------------------------------------- package

def hooks(context_hook, turnlog, donewatch=False):
    out = {}
    if context_hook:
        out["UserPromptSubmit"] = [{"hooks": [{"type": "command", "command": HOOK_CMD % "flow_context.py",
                                               "timeout": 10}]}]
        # silent unless clearguard.enabled is true in the project config (off by default)
        out["PreToolUse"] = [{"matcher": "mcp__.*clear_session",
                              "hooks": [{"type": "command", "command": HOOK_CMD % "flow_clearguard.py", "timeout": 10}]}]
    if turnlog:
        for event in ("UserPromptSubmit", "Stop", "SubagentStop"):
            out.setdefault(event, []).append({"hooks": [{"type": "command", "command": HOOK_CMD % "flow_turnlog.py",
                                                         "timeout": 10}]})
    if donewatch:
        out.setdefault("Stop", []).append({"hooks": [{"type": "command", "command": HOOK_CMD % "flow_donewatch.py",
                                                      "timeout": 10}]})
    return out or None


def v1_script_names():
    """Old hook script names of the flow package (setup/rename-map.json), so v1 entries in settings.json are
    recognised: replaced with --adopt, reported as kept otherwise."""
    try:
        with open(os.path.join(HERE, "rename-map.json"), encoding="utf-8") as handle:
            rows = json.load(handle).get("entries") or []
        return [r["old"] for r in rows if isinstance(r, dict) and r.get("kind") == "hook"
                and r.get("package") == "flow" and str(r.get("old", "")).endswith(".py")]
    except (OSError, ValueError, AttributeError, KeyError, TypeError):
        return []


def owned_scripts():
    return list(HOOK_SCRIPTS) + [n for n in v1_script_names() if n not in HOOK_SCRIPTS]


def uninstall_package():
    info = meta()
    return core.Package(name=info["name"], version=info["version"], state_dir=STATE, owned_scripts=owned_scripts())


def read_fragment():
    with open(src(FRAGMENT), encoding="utf-8") as handle:
        return handle.read().strip("\r\n")


def read_compact(mode):
    """The Compact instructions text for the mode ("solo" or "team") from templates/compact-instructions.md,
    the part between <!-- <mode> --> and <!-- /<mode> -->."""
    with open(src(COMPACT), encoding="utf-8") as handle:
        text = handle.read()
    want = "team" if mode == "team" else "solo"
    start, end = "<!-- %s -->" % want, "<!-- /%s -->" % want
    if start not in text or end not in text:
        raise ValueError("%s: no %s part" % (COMPACT, want))
    return text.split(start, 1)[1].split(end, 1)[0].strip("\r\n")


def block_text(fragment, mode, compact):
    """The CLAUDE.md block: the short pointer, plus the Compact instructions when --with-compact was chosen.
    The pointer alone is held to FRAGMENT_MAX; the Compact instructions are an opt-in on top of it."""
    return fragment + ("\n\n" + read_compact(mode) if compact else "")


def recorded(target):
    """Destinations of the current install record (empty when there is none)."""
    try:
        record = core.read_record(target, uninstall_package())
    except core.InstallError:
        return set()
    return set(e.get("dest") for e in (record or {}).get("files", []) if isinstance(e, dict))


def v1_record(target):
    """Project path of an old-format install record (no "schema" key), else None."""
    path = os.path.join(target, *(STATE + "/" + core.RECORD).split("/"))
    data, _err = config.read_json(path)
    if isinstance(data, dict) and "schema" not in data:
        return STATE + "/" + core.RECORD
    return None


def compact_choice(args, raw):
    """--with-compact / --no-compact of this run, else the earlier choice (config context.compact_instructions)."""
    if args.with_compact or args.no_compact:
        return bool(args.with_compact)
    ctx = raw.get("context") if isinstance(raw, dict) else None
    return isinstance(ctx, dict) and ctx.get("compact_instructions") is True


def choices(args, raw, target):
    """(folder, turnlog, agents_md): the options of this run, else the earlier choice."""
    have = recorded(target)
    folder = args.folder or (not args.no_folder and FOLDER_MARK in have)
    agents = args.agents_md or (not args.no_agents_md and "AGENTS.md" in have)
    old_turnlog = isinstance(raw, dict) and isinstance(raw.get("turnlog"), dict) and raw["turnlog"].get("enabled") is True
    turnlog = args.turnlog or (not args.no_turnlog and old_turnlog)
    return folder, turnlog, agents


def donewatch_choice(args, raw):
    """--donewatch / --no-donewatch of this run, else the earlier choice (donewatch.enabled in the config)."""
    old = isinstance(raw, dict) and isinstance(raw.get("donewatch"), dict) and raw["donewatch"].get("enabled") is True
    return bool(getattr(args, "donewatch", False) or (not getattr(args, "no_donewatch", False) and old))


def build_package(args, target, tmp, mode, language, folder, turnlog, agents, fragment, raw, compact=False):
    """(core.Package, new config, mapped old keys, init-data destinations, init-data paths already there);
    generated files are written to tmp first."""
    info = meta()
    donewatch = donewatch_choice(args, raw)
    files = script_files() + hook_files(folder, turnlog, donewatch)

    def generated(dest, text):
        path = os.path.join(tmp, *dest.split("/"))
        os.makedirs(os.path.dirname(path), exist_ok=True)
        with open(path, "w", encoding="utf-8", newline="\n") as handle:
            handle.write(text)
        files.append((path, dest))

    project_name = os.path.basename(os.path.normpath(target)) or "project"
    cfg, moved = flow_config(raw, mode, language, turnlog, project_name, donewatch)
    if isinstance(cfg.get("context"), dict):
        cfg["context"]["compact_instructions"] = bool(compact)
    generated(CONFIG, json.dumps(cfg, ensure_ascii=False, indent=2) + "\n")
    generated(STATE + "/.gitignore", GITIGNORE)
    if folder:
        files += skill_files(mode, tmp)
    if agents:
        files.append((src("templates/AGENTS.md"), "AGENTS.md"))
    init, kept = ([], [])
    if args.init_data:
        init, kept = init_files(target, cfg, mode)
        files += init
    pkg = core.Package(name=info["name"], version=info["version"], state_dir=STATE, files=files,
                       hooks=hooks(folder, turnlog, donewatch), owned_scripts=owned_scripts(), blocks=[("CLAUDE.md", block_text(fragment, mode, compact))])
    return pkg, cfg, moved, set(d for _s, d in init), kept


def keep_user_files(plan, init_dests=()):
    """Mark the --init-data files as the user's (never removed later); leave out of the plan the user's files the
    package no longer ships and the user's config, so they are kept and not reported. Returns the kept config paths."""
    kept = []
    out = []
    for f in plan.files:
        if f["dest"] in init_dests:
            f["user"] = True
        if f["dest"] == CONFIG and f["op"] in (core.REMOVE, core.KEEP_ORPHAN):
            kept.append(f["dest"])
            continue
        if f.get("user") and f["op"] == core.KEEP_ORPHAN:
            continue
        out.append(f)
    plan.files = out
    return kept


def remove_state(plan):
    """Add the state files the package made (STATE_DIRS: hook state, pending copies) to an uninstall plan as removals,
    so they are backed up and undone with --rollback like every other file. A folder that is a link or junction is
    skipped (nothing outside the project is touched)."""
    listed = set(f["dest"] for f in plan.files)
    for folder in STATE_DIRS:
        try:
            base = core.safe_join(plan.target, folder)
        except core.InstallError:
            continue
        if not os.path.isdir(base) or os.path.islink(base) or \
                os.path.normcase(os.path.realpath(base)) != os.path.normcase(os.path.abspath(base)):
            continue
        for rel in walk(base):
            dest = folder + "/" + rel
            try:
                path = core.safe_join(plan.target, dest)
            except core.InstallError:
                continue
            if dest in listed or os.path.islink(path) or not os.path.isfile(path):
                continue
            plan.look(dest)
            plan.files.append({"dest": dest, "src": None, "new": None, "old": core.content_sha_file(path),
                               "op": core.REMOVE})


def prune_state_dirs(target):
    """After an applied uninstall: remove the folders of STATE_DIRS that hold no file any more (empty sub-folders
    too, deepest first). Links and junctions are never followed or removed; a folder with a file stays."""
    for folder in STATE_DIRS:
        try:
            base = core.safe_join(target, folder)
        except core.InstallError:
            continue
        if not os.path.isdir(base) or os.path.islink(base) or \
                os.path.normcase(os.path.realpath(base)) != os.path.normcase(os.path.abspath(base)):
            continue
        for current, dirs, _names in os.walk(base, topdown=False):
            if os.path.islink(current):
                continue
            try:
                if not os.listdir(current):
                    os.rmdir(current)
            except OSError:
                pass


def created_by_package(target, rel):
    """True when the oldest backup of this package that names rel says it did not exist before (the install made
    it). No backup -> False (nothing is removed on a guess)."""
    folder = os.path.join(target, *(STATE + "/" + core.BACKUP).split("/"))
    if not os.path.isdir(folder):
        return False
    for stamp in sorted(os.listdir(folder)):
        data, _err = config.read_json(os.path.join(folder, stamp, core.BACKUP_MANIFEST))
        for entry in (data.get("entries") or []) if isinstance(data, dict) else []:
            if isinstance(entry, dict) and entry.get("path") == rel:
                return entry.get("before") is None
    return False


def drop_empty_created(plan):
    """Uninstall: CLAUDE.md and .claude/settings.json that the install created and that are empty once the package
    block / hook lines are taken out are removed instead of left empty (backed up, undone with --rollback)."""
    for b in plan.blocks:
        if b["op"] == core.REMOVE and b["data"] is not None and not b["data"].strip() and \
                created_by_package(plan.target, b["file"]):
            b["data"] = None
            plan.files.append({"dest": b["file"], "src": None, "new": None,
                               "old": core.content_sha_file(core.safe_join(plan.target, b["file"])), "op": core.REMOVE})
    s = plan.settings
    if s and s["data"] is not None and created_by_package(plan.target, core.SETTINGS):
        try:
            empty_now = json.loads(s["data"].decode("utf-8")) == {}
        except ValueError:
            empty_now = False
        if empty_now:
            s["data"] = None
            plan.files.append({"dest": core.SETTINGS, "src": None, "new": None,
                               "old": core.content_sha_file(core.safe_join(plan.target, core.SETTINGS)),
                               "op": core.REMOVE})


def kept_items(target):
    """[(string key, path)] of KEEP_AFTER_UNINSTALL that exist in the project (paths read from its config)."""
    raw, _err = config.read_json(os.path.join(target, *CONFIG.split("/")))
    raw = raw if isinstance(raw, dict) else {}
    out, seen = [], set()
    for key, fixed, string in KEEP_AFTER_UNINSTALL:
        rel = fixed
        if key:
            node = raw
            for part in key.split("."):
                node = node.get(part) if isinstance(node, dict) else None
            if node is None and key == "team.session_map_file":
                node = raw.get("session_map_file")           # schema 1 place
            rel = str(node).replace("\\", "/").strip().strip("/") if plain_rel(node) else None
        if not rel or rel in seen:
            continue
        path = os.path.join(target, *rel.split("/"))
        if not os.path.lexists(path):
            continue
        seen.add(rel)
        out.append((string, rel + ("/" if os.path.isdir(path) else "")))
    return out


def merge_config(plan):
    """The config file is merged, not replaced: every value of the user's file is kept (see flow_config), so an
    edited or unknown config is updated in place (backed up first) instead of being kept aside or stopping."""
    for f in plan.files:
        if f["dest"] != CONFIG:
            continue
        if f["op"] == core.KEEP_USER:
            f["op"] = core.UPDATE
            plan.pending = [p for p in plan.pending if p[0] != CONFIG]
        elif f["op"] == core.FOREIGN:
            f["op"] = core.ADOPT
            f["user"] = True
            plan.blocked = [b for b in plan.blocked if (b[1] or {}).get("path") != CONFIG]


def bad_paths(cfg):
    paths = cfg.get("paths") if isinstance(cfg.get("paths"), dict) else {}
    for key in INIT_PATH_KEYS + ("process_log",):
        if not plain_rel(paths.get(key)):
            return "paths." + key, str(paths.get(key))
    return None


def parse(argv):
    p = argparse.ArgumentParser(description="flow package installer (dry run unless --apply)")
    p.add_argument("--target", required=True)
    p.add_argument("--apply", action="store_true")
    p.add_argument("--mode", choices=config.MODES)
    p.add_argument("--language", choices=("auto", "vi", "en", "ja"))
    p.add_argument("--init-data", action="store_true")
    for name in ("turnlog", "donewatch", "agents-md", "folder"):
        g = p.add_mutually_exclusive_group()
        g.add_argument("--" + name, action="store_true")
        g.add_argument("--no-" + name, action="store_true")
    g = p.add_mutually_exclusive_group()
    g.add_argument("--with-compact", dest="with_compact", action="store_true",
                   help="add the Compact instructions (templates/compact-instructions.md) to the CLAUDE.md block")
    g.add_argument("--no-compact", dest="no_compact", action="store_true")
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
    cfg = config.load(target, CONFIG)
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
        old = v1_record(target)
        if old:
            print(strings.t("flow.install.v1_record", path=old))
            return 2
        if args.uninstall:
            plan = core.plan_uninstall(target, uninstall_package())
            keep_user_files(plan)
            if not plan.blocked:
                remove_state(plan)
                drop_empty_created(plan)
            code = run(args, plan, strings, None)
            if args.apply and code == 0 and not plan.blocked:
                prune_state_dirs(target)
            if not plan.blocked:
                for string, path in kept_items(target):
                    print(strings.t(string, path=path))
            return code
        bad = check_manifest(plugin_files())       # before anything else is read from the plugin
        if bad:
            print(strings.t("flow.install.manifest_bad", count=len(bad), path=bad[0]))
            return 2
        fragment = read_fragment()
        if len(fragment) > FRAGMENT_MAX:
            print(strings.t("flow.install.fragment_long", count=len(fragment), limit=FRAGMENT_MAX))
            return 2
        raw, _err = config.read_json(os.path.join(target, *CONFIG.split("/")))
        mode = args.mode or cfg["mode"]
        v1_team = (not args.mode and isinstance(raw, dict) and raw.get("schema") == 1 and "mode" not in raw
                   and cfg.sources.get("mode") == "default")
        if v1_team:
            mode = "team"                              # the old workflow bundle was for teams only
        folder, turnlog, agents = choices(args, raw, target)
        tmp = tempfile.mkdtemp(prefix="flow-install-")
        try:
            pkg, new_cfg, moved, init_dests, init_kept = build_package(
                args, target, tmp, mode, language, folder, turnlog, agents, fragment, raw, compact_choice(args, raw))
            print(strings.t("flow.install.title", version=pkg.version, target=target))
            wrong = bad_paths(new_cfg)
            if wrong:
                print(strings.t("flow.install.bad_path", setting=wrong[0], path=wrong[1]))
                return 2
            bad = check_manifest(pkg.files)
            if bad:
                print(strings.t("flow.install.manifest_bad", count=len(bad), path=bad[0]))
                return 2
            print(strings.t("flow.install.mode", mode=mode, language=new_cfg.get("language")))
            print(strings.t("flow.install.kind_folder" if folder else "flow.install.kind_plugin"))
            if v1_team:
                moved.insert(0, ("schema 1", "mode", mode))
            for old_key, new_key, value in moved:
                print(strings.t("flow.install.legacy_key", old=old_key, new=new_key, value=value))
            if init_kept:
                print(strings.t("flow.install.init_kept", count=len(init_kept), path=init_kept[0]))
            claude_md = os.path.join(target, "CLAUDE.md")
            if os.path.isfile(claude_md):
                with open(claude_md, encoding="utf-8", errors="replace") as handle:
                    if OLD_BLOCK in handle.read():
                        print(strings.t("flow.install.v1_block", path="CLAUDE.md"))
            plan = core.plan_install(target, pkg, adopt=args.adopt)
            keep_user_files(plan, init_dests)
            merge_config(plan)
            return run(args, plan, strings, "flow.install.next_folder" if folder else "flow.install.next")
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
    print(strings.t("flow.install.backup", path="%s/%s/%s/" % (plan.package.state_dir, core.BACKUP, stamp)))
    if next_key:
        print(strings.t(next_key))
    return 0


if __name__ == "__main__":
    sys.exit(main())
