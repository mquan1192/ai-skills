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
  --mode solo|multi  solo (default): one person, every step with the SOLO role. multi: several sessions
                     ("team" is accepted as the old name). 4.0.0: the team / lead skills are replaced by tasks.
  --migrate-only     only move .workflow/workflow.config.json to schema 3 [--apply] [--backup-dir D] [--json]
  --env local|cloud  where the project runs, written to environment.kind (4.0.0, asked once). Without --env the
                     value in the config is kept; when the config has none, the question is printed and local is
                     written (the schema 3 default).
  --language auto|vi|en|ja   language of the hook line, written to the config (default: kept, else auto)
  --init-data        create the card templates (<paths.cards>/_TEMPLATE/, README.md); team mode also the lead
                     folder, ROLES.md, NAMES.md, POLICY.md and role templates. An existing file is never overwritten.
  --turnlog          optional turn log: copy flow_turnlog.py into .workflow/hooks/ and add it to .claude/settings.json
                     (UserPromptSubmit, Stop, SubagentStop); kept on later runs until --no-turnlog
  --donewatch        team mode: copy flow_donewatch.py into .workflow/hooks/ and add it to .claude/settings.json (Stop):
                     a [DONE] / [BLOCKED] for LEAD left only in the reply text gets one reminder to send it with the
                     message tool; kept on later runs until --no-donewatch
  --agents-md        also write AGENTS.md (the card rules for other AI tools); kept until --no-agents-md
  --folder           folder install: .claude/skills/flow-card/ (+ flow-tasks in multi mode) and the
                     context hook in .claude/settings.json; kept until --no-folder
  --adopt            take over files with the same name that the install record does not list (backed up)

What it writes, all inside the project: .workflow/scripts/ (flow.py and cardflow/, Python 3.8+, standard library
only), .workflow/workflow.config.json
(existing values kept, missing keys added, old keys mapped and listed; the team keys of
config/workflow.config.team.json only in team mode), .workflow/.gitignore, the model table config/models.json at
tiers.table (default .workflow/models.json; 4.0.0, replaced by each release), the price table config/prices.json at
.workflow/prices.json and the agent template templates/agents/agent.example.json at .workflow/agents/agent.json (4.0.0,
read by scripts/agents/ma_run.py; package files: a copy the user changed is kept and the new one goes to
.workflow/pending/), a short block in CLAUDE.md; with the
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

sys.path.insert(0, HERE)
import migrate_v3  # noqa: E402

sys.path.insert(0, os.path.join(ROOT, "scripts"))
from cardflow import autonomy  # noqa: E402   (environment.kind: the one environment question, design 1.7)

STATE = ".workflow"
CONFIG = STATE + "/workflow.config.json"
SCRIPTS_DEST = STATE + "/scripts"
HOOKS_DEST = STATE + "/hooks"
HOOK_CMD = 'bash "$CLAUDE_PROJECT_DIR/.workflow/hooks/run-hook.sh" %s'
CARD_SKILLS = ("card",)
TEAM_SKILLS = ("tasks",)        # 4.0.0: multi mode only (/flow-tasks); the old team / lead skills are gone (an update removes them)
NAME_LINE = re.compile(r"\A(---\r?\nname:[ \t]*)([a-z0-9-]+)([ \t]*\r?\n)")
HOOK_SCRIPTS = ("flow_context.py", "flow_clearguard.py", "flow_turnlog.py", "flow_donewatch.py")
FRAGMENT = "templates/CLAUDE-fragment.md"
FRAGMENT_MAX = 400
COMPACT = "templates/compact-instructions.md"
CONFIG_EXAMPLE = "config/workflow.config.example.json"
CONFIG_TEAM = "config/workflow.config.team.json"
MODELS = "config/models.json"            # 4.0.0: model table of the tier picker, copied to tiers.table
MODELS_DEST = STATE + "/models.json"
PRICES = "config/prices.json"            # 4.0.0: price table of scripts/agents/ma_run.py estimate
PRICES_DEST = STATE + "/prices.json"
AGENT = "templates/agents/agent.example.json"   # 4.0.0: agent template of ma_run.py plan
AGENT_DEST = STATE + "/agents/agent.json"
OLD_BLOCK = "<!-- BEGIN workflow-skill-bundle -->"
# log/turns/: the turn log holds session ids (no prompt text); kept out of git by default
GITIGNORE = "local/\nbackup/\npending/\n*.local.json\nlog/turns/\n"
FOLDER_MARK = ".claude/skills/flow-card/SKILL.md"
DEFAULT_CONFIG = {
    "schema": 3, "mode": "solo", "language": "auto", "approver": "owner", "project_name": "",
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
    "environment": {"kind": "local"},
    "tasks": {"dir": ".workflow/tasks", "lease_minutes": 120, "max_active_per_worker": 1, "max_active_total": 0},
    "tiers": {"default": "opus", "table": ".workflow/models.json", "max_age_days": 30},
    "autonomy": {"level": "standard"},
    "report": {"max_waiting_items": 3},
    "limits": {"start_file_kb": 10, "rules_file_kb": 25},
    "policy_file": "",
    "shared_paths": ["docs/process/", "docs/cards/README.md", "docs/cards/_TEMPLATE/"],
    "shared_paths_except": ["docs/process/STATUS.md", "docs/process/PROGRESS.md", "docs/process/roles/"],
    "write_set_templates": {},
    "steplog": {"purge_enabled": True, "purge_days": 90},
    "api": {"enabled": False, "key_env": "ANTHROPIC_API_KEY", "max_sessions": 1, "max_session_hours": 1},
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
    for name in CARD_SKILLS + (TEAM_SKILLS if is_multi(mode) else ()):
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
    if os.path.isfile(src(MODELS)):
        files.append((src(MODELS), MODELS_DEST))
    return files + api_files()


def api_files():
    """The price table and the agent template of the API runner (scripts/agents/ma_run.py), when the package has them."""
    return [(src(rel), dest) for rel, dest in ((PRICES, PRICES_DEST), (AGENT, AGENT_DEST)) if os.path.isfile(src(rel))]


def models_dest(cfg):
    """tiers.table of the config ("/" separators), the default when unset; None when it is not a plain relative path
    (bad_paths reports it)."""
    tiers = cfg.get("tiers") if isinstance(cfg.get("tiers"), dict) else {}
    value = tiers.get("table")
    if empty(value):
        return MODELS_DEST
    return value.replace("\\", "/").strip().strip("/") if plain_rel(value) else None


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
    """config/workflow.config.example.json of the plugin (schema 3, the same keys in every mode), else the built-in
    schema 3 defaults. Schema 3 has no "team" keys (migrate_v3)."""
    data, _err = config.read_json(src(CONFIG_EXAMPLE))
    return copy.deepcopy(data) if isinstance(data, dict) else copy.deepcopy(DEFAULT_CONFIG)


def is_multi(mode):
    """True for the several-session mode: "multi" (schema 3) or its old name "team"."""
    return mode in ("multi", "team")


def config_mode(raw):
    """Mode of the project config as written (multi / solo; old "team" -> multi), None when missing or unknown.
    The shared loader knows only solo / team, so schema 3 "multi" is read here."""
    return migrate_v3.norm_mode(raw.get("mode")) if isinstance(raw, dict) else None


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
    # top-level team keys exist only in schema 1; schema 3 has its own top-level "report" (DESIGN table 4), never moved
    schema1 = str(data.get("schema", 1)) == "1"
    for key in (team_keys(template) if schema1 else ()):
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


def migrate_data(existing):
    """Schema 1 -> 2 (map_legacy) -> 3 (migrate_v3.map_v3), then the missing schema 3 keys added.
    Returns (data, moved, dropped, unknown); existing is not changed."""
    data = copy.deepcopy(existing) if isinstance(existing, dict) else {}
    template = config_template()
    moved = map_legacy(data, template)
    if "mode" not in data and existing and existing.get("schema") == 1:
        data["mode"] = "multi"                         # the old workflow bundle was for teams only
    more, dropped, unknown = migrate_v3.map_v3(data)
    fill(data, template)
    data["schema"] = migrate_v3.SCHEMA
    return data, moved + more, dropped, unknown


def env_question(env, existing):
    """True when the environment question is still open: no --env and no environment.kind local / cloud yet."""
    return not env and not autonomy.environment_of(existing if isinstance(existing, dict) else {})


def flow_config(existing, mode, language, turnlog, project_name, donewatch=False, env=None):
    """workflow.config.json: the existing values kept (old keys mapped to schema 3), missing keys added, this run's
    options on top (env: environment.kind). Returns (data, moved, dropped, unknown)."""
    data, moved, dropped, unknown = migrate_data(existing)
    if env:
        data = autonomy.with_environment(data, env)
    data["mode"] = migrate_v3.norm_mode(mode) or "solo"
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
    return data, moved, dropped, unknown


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
    if is_multi(mode):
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

def hooks(context_hook, turnlog, donewatch=False, router=False):
    """Hook entries of this run. router: the q-core plugin is on, so flow_context.py (UserPromptSubmit) is not
    written (R3, 4.0.0): the router gives the context line; an earlier entry of the install record is removed.
    The clear guard (PreToolUse) stays."""
    out = {}
    if context_hook:
        if not router:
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


def router_on(target):
    """True when the q-core plugin is on for this project (R3, 4.0.0): enabledPlugins of the user, project and
    local settings, far to near, the nearest scope that names q-core decides (as auto.enabled_plugins, R1). The
    router then gives the context line, so a folder install leaves out its own UserPromptSubmit hook."""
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
    want = "team" if is_multi(mode) else "solo"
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
    cfg, moved, dropped, unknown = flow_config(raw, mode, language, turnlog, project_name, donewatch,
                                               getattr(args, "env", None))
    if isinstance(cfg.get("context"), dict):
        cfg["context"]["compact_instructions"] = bool(compact)
    generated(CONFIG, json.dumps(cfg, ensure_ascii=False, indent=2) + "\n")
    generated(STATE + "/.gitignore", GITIGNORE)
    table = models_dest(cfg)
    if table and os.path.isfile(src(MODELS)):          # the release's table; a newer release brings a newer one
        files.append((src(MODELS), table))
    files += api_files()
    if folder:
        files += skill_files(mode, tmp)
    if agents:
        files.append((src("templates/AGENTS.md"), "AGENTS.md"))
    init, kept = ([], [])
    if args.init_data:
        init, kept = init_files(target, cfg, mode)
        files += init
    pkg = core.Package(name=info["name"], version=info["version"], state_dir=STATE, files=files,
                       hooks=hooks(folder, turnlog, donewatch, folder and router_on(target)), owned_scripts=owned_scripts(), blocks=[("CLAUDE.md", block_text(fragment, mode, compact))])
    return pkg, cfg, (moved, dropped, unknown), set(d for _s, d in init), kept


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
    if models_dest(cfg) is None:
        return "tiers.table", str(cfg["tiers"].get("table"))
    return None


def parse(argv):
    p = argparse.ArgumentParser(description="flow package installer (dry run unless --apply)")
    p.add_argument("--target", required=True)
    p.add_argument("--apply", action="store_true")
    p.add_argument("--mode", choices=("solo", "multi", "team"), help="team = old name of multi")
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
    p.add_argument("--migrate-only", dest="migrate_only", action="store_true",
                   help="only move .workflow/workflow.config.json to schema 3 (dry run unless --apply)")
    p.add_argument("--backup-dir", dest="backup_dir", help="with --migrate-only --apply: where the old file is copied")
    p.add_argument("--json", action="store_true", help="with --migrate-only: one JSON object on stdout")
    p.add_argument("--env", choices=autonomy.KINDS, help="where the project runs: environment.kind (asked once)")
    args = p.parse_args(argv)
    if (args.backup_dir or args.json) and not args.migrate_only:
        p.error("--backup-dir and --json need --migrate-only")
    return args


def migrate_only(args):
    """--migrate-only: schema 1 / 2 / 3 config -> schema 3, nothing else touched. The old file is copied byte for
    byte into the backup folder before it is replaced. Exit 0 done, nothing to do or no config file; 1 refused
    (unreadable JSON, unknown schema or mode), nothing written. The last stdout line is the summary line."""
    target = os.path.abspath(args.target)
    path = os.path.join(target, *CONFIG.split("/"))
    out = {"status": "ok", "config": CONFIG, "from_schema": None, "to_schema": migrate_v3.SCHEMA, "changed": False,
           "moved": [], "dropped": [], "unknown": [], "backup": None, "applied": False,
           "environment": None, "env_question": None}

    def done(code, reason=None):
        if reason:
            out["status"], out["reason"] = "refused", reason
        if args.json:
            print(json.dumps(out, ensure_ascii=False))
        else:
            if reason:
                print("migrate-only: REFUSED - %s" % reason)
                return code
            for old, new, value in out["moved"]:
                print("  moved   %s -> %s = %s" % (old, new, value))
            for old, value in out["dropped"]:
                print("  dropped %s = %s" % (old, value))
            for key in out["unknown"]:
                print("  WARN unknown key %s (kept)" % key)
            if out["env_question"]:
                print(out["env_question"])
            state = ("written, backup %s" % out["backup"]) if out["applied"] else (
                "dry run (add --apply)" if out["changed"] else "nothing to change")
            print("migrate-only: OK - schema %s -> %s - %d moved - %d dropped - %d unknown - %s" % (
                out["from_schema"], out["to_schema"], len(out["moved"]), len(out["dropped"]),
                len(out["unknown"]), state))
        return code

    if not os.path.isfile(path):                      # nothing to move: not an error (qkit_setup contract)
        out["status"] = "absent"
        if args.json:
            print(json.dumps(out, ensure_ascii=False))
        else:
            print("migrate-only: OK - no %s - nothing to change" % CONFIG)
        return 0
    raw, err = config.read_json(path)
    if err:
        return done(1, err)
    schema = raw.get("schema", 1)
    out["from_schema"] = schema
    if str(schema) not in ("1", "2", "3"):
        return done(1, "unknown schema %r" % (schema,))
    data, moved, dropped, unknown = migrate_data(raw)
    if args.env:
        data = autonomy.with_environment(data, args.env)
    out["environment"] = autonomy.environment_of(data) or None
    if env_question(args.env, raw):
        out["env_question"] = autonomy.ENV_QUESTION
    if raw.get("mode") is not None and migrate_v3.norm_mode(raw.get("mode")) is None:
        return done(1, "unknown mode %r" % (raw.get("mode"),))
    out["moved"] = [list(m) for m in moved]
    out["dropped"] = [list(d) for d in dropped]
    out["unknown"] = unknown
    text = migrate_v3.dump(data)
    with open(path, "rb") as handle:
        before = handle.read()
    out["changed"] = data != raw
    if out["changed"] and args.apply:
        folder = os.path.abspath(args.backup_dir) if args.backup_dir else os.path.join(
            target, STATE, core.BACKUP, migrate_v3.stamp())
        out["backup"] = migrate_v3.backup_file(path, folder)
        with open(out["backup"], "rb") as handle:
            if handle.read() != before:
                return done(1, "backup copy differs from %s" % CONFIG)
        tmp = path + ".tmp"
        with open(tmp, "w", encoding="utf-8", newline="\n") as handle:
            handle.write(text)
        os.replace(tmp, path)
        out["applied"] = True
    return done(0)


def main(argv=None):
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    args = parse(argv)
    if args.migrate_only:
        return migrate_only(args)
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
        mode = migrate_v3.norm_mode(args.mode) or config_mode(raw) or "solo"
        v1_team = (not args.mode and isinstance(raw, dict) and raw.get("schema") == 1 and "mode" not in raw
                   and cfg.sources.get("mode") == "default")
        if v1_team:
            mode = "multi"                             # the old workflow bundle was for teams only
        folder, turnlog, agents = choices(args, raw, target)
        tmp = tempfile.mkdtemp(prefix="flow-install-")
        try:
            pkg, new_cfg, (moved, dropped, unknown), init_dests, init_kept = build_package(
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
            if env_question(args.env, raw):
                print(autonomy.ENV_QUESTION)
            print(strings.t("flow.install.kind_folder" if folder else "flow.install.kind_plugin"))
            if v1_team:
                moved.insert(0, ("schema 1", "mode", mode))
            for old_key, new_key, value in moved:
                print(strings.t("flow.install.legacy_key", old=old_key, new=new_key, value=value))
            for old_key, value in dropped:
                print("  dropped %s = %s" % (old_key, value))
            for key in unknown:
                print("  WARN unknown key %s (kept)" % key)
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
    if not plan.changes() and not plan.pending:   # 4.0.0: a run that only keeps an edited file still writes pending/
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
