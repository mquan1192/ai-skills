#!/usr/bin/env python3
"""migrate.py - move a version 1 install of this plugin's package to version 2.

Version 1 was installed from a release zip with its own install.py; it left an install record in
.qkb/install/, .workflow/, .writing-style/ or .webdesign/. This script, copied into every plugin as
setup/migrate.py, moves that install to version 2 of the same package:

  1. detect    find the version 1 install record and read it (both record formats)
  2. plan      print what changes, in three groups: replaced or removed / changed / for you to do.
               Without --apply it stops here and writes nothing (--json prints the plan as JSON).
  3. convert   back up, then turn the version 1 record into a version 2 install record: a file still as
               installed counts as the package's, a file you changed is kept for a manual merge. The package
               block in CLAUDE.md gets the new markers when it is unchanged; an old state folder
               (rename-map.json kind "config", for example .webdesign/) moves to the new one.
  4. install   folder install: setup/install.py --apply (it replaces or removes the old files, the old hook
               entries and permission lines in .claude/settings.json); plugin install: the old files are
               removed and you install the plugin in Claude Code. A failure undoes step 3.
  5. redirect  a short skill under each old skill name (rename-map.json "redirect": true) that sends you to
               the new name; only the user can call it (disable-model-invocation). Kept until "remove_in".
  6. verify, report   check the result and write <state>/MIGRATE-REPORT.md (done, manual merges, undo).

Every step backs up first (<state>/backup/<stamp>/, the installer core format). The first write of a run is
<state>/migrate-record.json in state "converting" with the first backup stamp. A failure inside a step, Ctrl+C
included, rolls that step back; a run that ended without undoing itself is undone and started again by the next
run, and a run stopped after step 3 or 4 continues where it stopped. --rollback takes any stamp this script made
and undoes every backup of the package from it on. Running it again after it finished prints "nothing to do".
Only paths of the version 1 package (old skill folders and hook scripts, its state and script folders) are taken
from the old record; links and junctions are never followed. Your data (kb/, cards, logs, glossary, voice
profile) is never touched.

Usage:
  python setup/migrate.py --target <project>                        dry run, writes nothing
  python setup/migrate.py --target <project> --apply
  python setup/migrate.py --target <project> --rollback <stamp>     undo a finished or stopped migration
  python setup/migrate.py --target <project> --drop-redirects [--apply]
Options:
  --to folder|plugin   folder (default when setup/install.py exists): the version 2 files go into the project;
                       plugin: only the old files go, you install the plugin in Claude Code
  --python <command>   passed to setup/install.py (the command that starts Python for the hooks)
  --adopt              passed to setup/install.py: take over files with the same name it does not know
  --language vi|en|ja  language of the messages (default: the project setting)
  --json               print the plan as JSON (dry run only)
Exit code: 0 done, dry run or nothing to do; 1 error (rolled back) or a check failed; 2 stopped (see the plan).
Standard library only, Python 3.8+. No network.
"""
import argparse
import datetime
import json
import os
import re
import shutil
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
sys.path.insert(0, os.path.join(ROOT, "lib"))

from aiskills import config, i18n, installer_core as core  # noqa: E402

SCHEMA = 1
MIGRATE_RECORD = "migrate-record.json"
REPORT = "MIGRATE-REPORT.md"
STRINGS = os.path.join(HERE, "i18n-migrate")
UNVERIFIED = "v1-unverified"           # block sha in the new record when the old block cannot be proven unchanged
LIST_MAX = 12                          # lines per group in the printed plan (--json lists everything)

# Version 1 facts that are not in rename-map.json: where each package kept its install record.
# state: version 2 state folder; v1_record: version 1 install record; folder / plugin: arguments for
# setup/install.py (None: that route has no install.py step and the old files are removed here).
# zone: version 1 package paths besides the old skill folders, the old hook scripts and the version 1 state folder
# (a path ending in "/" is a folder). Files of the old record outside the zone are the user's (see plan_convert).
PROFILES = {
    "kb": {"state": ".qkb", "v1_record": ".qkb/install/installed.json", "folder": [], "plugin": ["--init-data"],
           "zone": [".claude/rules/q-knowledgebase.md", ".claude/tools/kbpack.py", ".claude/hooks/kbscope.py"]},
    "flow": {"state": ".workflow", "v1_record": ".workflow/install-record.json", "folder": ["--folder"],
             "plugin": [], "zone": []},
    "writing-style": {"state": ".writing-style", "v1_record": ".writing-style/install-record.json",
                      "folder": None, "plugin": None, "zone": []},
    "design": {"state": ".design", "v1_record": ".webdesign/install-record.json", "folder": [], "plugin": None,
               "zone": []},
}
# 3.0 plugin name -> the name PROFILES, KNOWN_BLOCKS and the rename-map rows before 3.0 use (Q Kit rename)
OLD_NAME = {"q-kb": "kb", "q-flow": "flow", "q-write": "writing-style", "q-design": "design"}
FLOW_V1_SCRIPTS = "scripts/process"    # version 1 default of paths.scripts in .workflow/workflow.config.json

# SHA-256 (line endings LF) of the text between the version 1 CLAUDE.md markers, for every released fragment.
KNOWN_BLOCKS = {
    "flow": ("1b15634be4d7d19c8397de2df71ed17dd17057ff7a6832358e93e1ce74dc31df",
             "346cf24b351226a78e6c34eee9df06ac6eb622d6e278bc50e2a0682a0c6501ce"),
    "writing-style": ("638acd353f1ca5dddffb98e14b79a2b7a6165a5fe85a0d30d93d498d2dab846f",
                      "c3cf759b747e12a94036b8772c1626b87a16e5b2e7a0f2be091e68163d66a043",
                      "126760c43efd195edffa82621b1b24bc973afb8529791bed8e34d7a144082f0b"),
}

SKILL_MD = re.compile(r"^(?:(.+)/)?\.claude/skills/([^/]+)/SKILL\.md$")
KB_PROFILE_MODE = {"author": "team", "full": "team", "reader": "team", "solo": "solo"}


RETIRED = True       # 3.1.0: a version 1 install is sent to 3.0.1 first; this file goes away in 3.2.0 (tests set it to False)


class Stop(Exception):
    """A stop with a message key of the migrate string table."""

    def __init__(self, key, **fields):
        Exception.__init__(self, key)
        self.key = key
        self.fields = fields


# ---------------------------------------------------------------- small helpers

def now_text(now=None):
    return (now or datetime.datetime.now()).strftime("%Y-%m-%dT%H:%M:%S")


def plugin_meta():
    with open(os.path.join(ROOT, ".claude-plugin", "plugin.json"), encoding="utf-8") as handle:
        return json.load(handle)


def load_rows(package):
    """rename-map.json rows of this package (and of every package: "*")."""
    with open(os.path.join(HERE, "rename-map.json"), encoding="utf-8") as handle:
        data = json.load(handle)
    names = (package, OLD_NAME.get(package, package), "*")
    return [r for r in data.get("entries") or [] if isinstance(r, dict) and r.get("package") in names]


def read_json_file(path):
    with open(path, "rb") as handle:
        return json.loads(handle.read().decode("utf-8-sig"))


def exists_file(target, rel):
    try:
        return os.path.isfile(core.safe_join(target, rel))
    except core.InstallError:
        return False


def owned(command, scripts):
    """The script of scripts that command calls (same test as the installer core), else None."""
    for name in scripts:
        if re.search(r"(^|[\\/\"' ])" + re.escape(name) + r"($|[\"' ])", command or ""):
            return name
    return None


def hook_entries(settings):
    """(event, group, entry) for every hook entry of a settings dict."""
    hooks = settings.get("hooks") if isinstance(settings, dict) else None
    for event, groups in (hooks.items() if isinstance(hooks, dict) else ()):
        for group in (groups if isinstance(groups, list) else ()):
            for entry in ((group.get("hooks") if isinstance(group, dict) else None) or ()):
                if isinstance(entry, dict):
                    yield event, group, entry


def load_settings(target):
    path = core.safe_join(target, core.SETTINGS)
    if not os.path.isfile(path):
        return {}
    raw = core.read_bytes(path)
    try:
        data = json.loads(raw.decode("utf-8-sig")) if raw.strip() else {}
    except ValueError:
        raise Stop("migrate.stop.settings_json", path=core.SETTINGS)
    if not isinstance(data, dict):
        raise Stop("migrate.stop.settings_json", path=core.SETTINGS)
    return data


def is_link(path):
    """True for a symbolic link, a Windows junction, or a path that goes through one: its real path differs from
    the path itself (os.path.islink is False for a junction)."""
    if os.path.islink(path):
        return True
    return os.path.normcase(os.path.realpath(path)) != os.path.normcase(os.path.abspath(path))


def linked(target, rel):
    """True when the project path rel goes through a link or junction (safe_join already refuses one that leads
    out of the project; this also catches one that leads to another place inside it)."""
    return is_link(core.safe_join(target, rel))


def walk_files(folder, links=None):
    """Relative POSIX paths of the regular files below folder. Links and junctions are never followed or listed;
    their relative paths go to links when a list is given."""
    out = []
    for base, dirs, names in os.walk(folder):
        keep = []
        for d in sorted(dirs):
            if is_link(os.path.join(base, d)):
                if links is not None:
                    links.append(os.path.relpath(os.path.join(base, d), folder).replace(os.sep, "/"))
            else:
                keep.append(d)
        dirs[:] = keep
        for name in sorted(names):
            full = os.path.join(base, name)
            if is_link(full):
                if links is not None:
                    links.append(os.path.relpath(full, folder).replace(os.sep, "/"))
            elif os.path.isfile(full):
                out.append(os.path.relpath(full, folder).replace(os.sep, "/"))
    return out


# ---------------------------------------------------------------- package facts

class Facts(object):
    """What this package is called now and was called in version 1 (from rename-map.json and PROFILES)."""

    def __init__(self, name, version, rows):
        key = OLD_NAME.get(name, name)
        if key not in PROFILES:
            raise Stop("migrate.stop.unknown_package", package=name)
        prof = PROFILES[key]
        self.name = name
        self.key = key          # the pre-3.0 name: PROFILES, KNOWN_BLOCKS and the per-package branches
        self.version = version
        self.state = prof["state"]
        self.v1_record = prof["v1_record"]
        self.folder_args = prof["folder"]
        self.plugin_args = prof["plugin"]
        self.zone = list(prof.get("zone") or [])
        self.rows = rows
        mine = [r for r in rows if r.get("package") in (name, key)]
        # skill names of version 1 (redirects, old folders); the 2.3 and 3.0 rows only extend the chain of names, so a
        # redirect of version 1 leads to the 3.0 name (new_command: plugin q-kb:search, folder kb-search)
        self.chain = [r for r in mine if r.get("kind") == "skill"]
        self.skills = [r for r in self.chain if r.get("since") not in ("2.3.0", "3.0.0")]
        hooks = [r for r in mine if r.get("kind") == "hook" and str(r.get("old", "")).endswith(".py")]
        self.old_scripts = [r["old"] for r in hooks]
        new = [r["new"] for r in hooks if isinstance(r.get("new"), str) and r["new"].endswith(".py")]
        self.owned_scripts = new + [o for o in self.old_scripts if o not in new]
        markers = dict((r["old"], r["new"]) for r in mine if r.get("kind") == "marker"
                       and isinstance(r.get("old"), str) and isinstance(r.get("new"), str))
        if True:                # the install step writes the block under the current plugin name and marker
            markers = dict((o, n.replace("ai-skills:%s -->" % key, "qkit:%s -->" % name))
                           for o, n in markers.items())
        self.markers = None
        begin = [o for o in markers if o.startswith("<!-- BEGIN ")]
        end = [o for o in markers if o.startswith("<!-- END ")]
        if begin and end:
            self.markers = (begin[0], end[0], markers[begin[0]], markers[end[0]])
        self.state_moves = [(r["old"].strip("/"), r["new"].strip("/")) for r in mine if r.get("kind") == "config"
                            and str(r.get("old", "")).endswith("/") and str(r.get("new", "")).endswith("/")]

    def package(self):
        """installer core Package for backups, rollback and the plugin-install removal."""
        return core.Package(self.name, self.version, self.state, owned_scripts=self.owned_scripts)

    def has_installer(self):
        return os.path.isfile(os.path.join(HERE, "install.py"))

    def uses_installer(self, route):
        """True when step 4 runs setup/install.py; False when it removes the version 1 files itself."""
        args = self.folder_args if route == "folder" else self.plugin_args
        return args is not None and self.has_installer()


class V1(object):
    """A version 1 install record (KB format: files is a list; the other bundles: files is a dict)."""

    def __init__(self, rel, data):
        self.rel = rel
        self.data = data
        files = data.get("files")
        self.files = {}
        self.user = set()
        if isinstance(files, list):
            for e in files:
                if not (isinstance(e, dict) and isinstance(e.get("dest"), str) and isinstance(e.get("sha256"), str)):
                    continue
                self.files[e["dest"]] = e["sha256"]
                if e.get("action") not in ("add", "replace"):
                    self.user.add(e["dest"])          # "same" at the first install: the user had it already
        elif isinstance(files, dict):
            for dest, sha in files.items():
                if isinstance(dest, str) and isinstance(sha, str):
                    self.files[dest] = sha
        seeded = data.get("seeded")
        self.seeded = dict((d, s) for d, s in seeded.items() if isinstance(d, str) and isinstance(s, str)) \
            if isinstance(seeded, dict) else {}
        self.version = str(data.get("bundle_version") or data.get("version") or "?")
        settings = data.get("settings") if isinstance(data.get("settings"), dict) else {}
        blocks = settings.get("blocks")
        self.hook_blocks = blocks if isinstance(blocks, dict) else {}
        perms = settings.get("permissions")
        self.permissions = [p for p in perms if isinstance(p, str)] if isinstance(perms, list) else []
        options = data.get("options")
        self.options = options if isinstance(options, dict) else {}


def read_v1(target, facts):
    """V1 of the project, or None. A record with a "schema" key is a version 2 record, not version 1."""
    path = core.safe_join(target, facts.v1_record)
    if not os.path.isfile(path):
        return None
    try:
        data = read_json_file(path)
    except ValueError:
        raise Stop("migrate.stop.v1_json", path=facts.v1_record)
    if not isinstance(data, dict):
        raise Stop("migrate.stop.v1_json", path=facts.v1_record)
    if "schema" in data:
        return None
    return V1(facts.v1_record, data)


def read_state_json(target, facts, name):
    path = core.safe_join(target, facts.state + "/" + name)
    if not os.path.isfile(path):
        return None
    try:
        data = read_json_file(path)
    except ValueError:
        raise Stop("migrate.stop.record_json", path=facts.state + "/" + name)
    if not isinstance(data, dict) or data.get("schema") != SCHEMA:
        raise Stop("migrate.stop.record_json", path=facts.state + "/" + name)
    return data


def old_traces(target, facts):
    """Paths that show a version 1 install without its record (old skill folders, old hook scripts)."""
    found = []
    for row in facts.skills:
        rel = ".claude/skills/%s/SKILL.md" % row["old"]
        if exists_file(target, rel):
            found.append(rel)
    for name in facts.old_scripts:
        rel = ".claude/hooks/" + name
        if exists_file(target, rel):
            found.append(rel)
    return found


def plain_folder(value):
    """value as a plain relative folder ("a/b"), else None."""
    if not isinstance(value, str):
        return None
    value = value.replace("\\", "/").strip().strip("/")
    if not value or re.match(r"^[A-Za-z]:", value) or any(p in ("", ".", "..") for p in value.split("/")):
        return None
    return value


def v1_zone(target, facts, v1):
    """Paths version 1 of this package installed into ("x/" = folder): the old skill folders and hook scripts, the
    version 1 state folder, the fixed paths of PROFILES, the KB manager folder (kb) and the scripts folder of the
    old config (flow)."""
    zone = [".claude/skills/%s/" % r["old"] for r in facts.skills]
    zone += [".claude/hooks/" + name for name in facts.old_scripts]
    zone.append(facts.v1_record.split("/")[0] + "/")
    zone += facts.zone
    if facts.key == "kb":
        manager = plain_folder(v1.options.get("manager_folder"))
        if manager:
            zone.append(manager + "/")
    elif facts.key == "flow":
        scripts = None
        try:
            path = core.safe_join(target, facts.state + "/workflow.config.json")
            cfg = read_json_file(path) if os.path.isfile(path) else None
            scripts = plain_folder(((cfg or {}).get("paths") or {}).get("scripts")) if isinstance(cfg, dict) else None
        except (core.InstallError, ValueError, OSError, AttributeError):
            scripts = None
        zone.append((scripts or FLOW_V1_SCRIPTS) + "/")
    return zone


def in_zone(rel, zone):
    return any(rel.startswith(z) if z.endswith("/") else rel == z for z in zone)


# ---------------------------------------------------------------- step 3: convert (plan)

class Convert(object):
    """Dry run of the convert step: the writes, the new records and the report lines. Writes nothing."""

    def __init__(self):
        self.writes = []         # (project path, bytes or None to delete)
        self.replace = []        # files still as installed: install.py replaces or removes them
        self.edited = []         # files the user changed: kept for a manual merge
        self.hooks_old = []      # old hook entries that go
        self.hooks_kept = []     # old hook entries the user changed: kept
        self.allow_old = []      # old permissions.allow lines that go
        self.changes = []        # (key, fields) of "changed" lines
        self.todo = []           # (key, fields) of "for you to do" lines
        self.blocked = []        # (key, fields): stop
        self.redirects = []      # (old name, command) planned
        self.no_redirect = []    # (old name, reason key)
        self.record = None
        self.migrate = None
        self.install_args = []
        self.mode = None


def final_row(row, rows=None):
    """(new name, last row) of a skill row, followed through the later skill rows whose old name it is: rows of the
    same package (q-kb-search -> kb-search -> kb:search) and the 3.0 rows of the renamed plugin, whose old name is
    <package>:<skill> (kb:search -> q-kb:search); stops on a loop."""
    new = row.get("new") or ""
    pkg = row.get("package")
    later = dict((r.get("old"), r) for r in rows or [] if isinstance(r, dict) and r.get("kind") == "skill"
                 and isinstance(r.get("new"), str)
                 and (r.get("package") == pkg or str(r.get("old", "")).startswith("%s:" % pkg)))
    seen = set()
    last = row
    while True:
        key = new if new in later else (new.partition(":")[2] if new.startswith("%s:" % pkg) else new)
        if key in seen or key not in later or later[key]["new"] == new:
            return new, last
        seen.add(key)
        last = later[key]
        new = last["new"]


def final_name(row, rows=None):
    """New name of a skill row after every later rename (3.0: q-kb:search)."""
    return final_row(row, rows)[0]


def new_command(row, route, rows=None):
    """How the new skill of a rename row is called in 3.0: /kb-search (folder: the "folder" of the 3.0 row, the
    folder the folder install really writes), /q-kb:search (plugin)."""
    new, last = final_row(row, rows)
    plugin, _sep, skill = new.partition(":") if ":" in new else (row.get("package"), "", new)
    if route == "plugin":
        command = "/%s:%s" % (plugin, skill)
    elif last.get("folder"):
        command = "/" + last["folder"]
    else:
        command = "/%s-%s" % (plugin, skill) if ":" in new else "/" + new
    if row.get("mode"):
        command += " " + row["mode"]
    return command


def kb_hooks_mode(target, v1):
    """hooks.mode of the version 1 kb.config.json (KB manager folder, else the project root), or None."""
    manager = str(v1.options.get("manager_folder") or "").strip("/")
    for rel in ([manager + "/kb.config.json"] if manager else []) + ["kb.config.json"]:
        try:
            path = core.safe_join(target, rel)
            data = read_json_file(path) if os.path.isfile(path) else None
        except (core.InstallError, ValueError, OSError):
            data = None
        hooks = data.get("hooks") if isinstance(data, dict) else None
        if isinstance(hooks, dict) and isinstance(hooks.get("mode"), str):
            return hooks["mode"]
    return None


def kb_options(target, facts, v1, plan):
    """setup/install.py options that keep what version 1 did: the mode (from the profile), the KB manager
    checkout (author), and the tool-use reminders only when version 1 showed them (hooks.mode "on"; the
    default "observe" only wrote a log)."""
    args = []
    profile = str(v1.options.get("profile") or "")
    mode = KB_PROFILE_MODE.get(profile)
    if mode:
        args += ["--mode", mode]
        if profile in ("author", "full"):
            args.append("--manager")
    guard = [r["old"] for r in facts.rows if r.get("kind") == "hook" and r.get("new") == "kb_guard.py"]
    blocks = json.dumps(v1.hook_blocks)
    if kb_hooks_mode(target, v1) == "on" and any(name in blocks for name in guard):
        args.append("--guard")
    plan.mode = mode
    return args


def kb_config(target, v1, plan, files):
    """Version 2 reads kb.config.json at the project root; version 1 (author, solo) kept it in the KB manager
    folder. The file is copied to the root (never moved) and listed in the new record, so install.py merges
    into it instead of stopping on an unknown file."""
    root_rel = "kb.config.json"
    manager = v1.options.get("manager_folder")
    if exists_file(target, root_rel):
        files[root_rel] = {"dest": root_rel, "sha256": core.content_sha_file(core.safe_join(target, root_rel))}
        return
    if not isinstance(manager, str) or not manager:
        return
    src_rel = manager.strip("/") + "/kb.config.json"
    try:
        src = core.safe_join(target, src_rel)
    except core.InstallError:
        return
    if not os.path.isfile(src):
        return
    data = core.read_bytes(src)
    plan.writes.append((root_rel, data))
    plan.changes.append(("migrate.change.copy_config", {"src": src_rel, "dest": root_rel}))
    files[root_rel] = {"dest": root_rel, "sha256": core.content_sha(data, root_rel)}


def kb_data_file(v1, dest):
    """KB version 1 create-only files are the user's data (templates in the manager folder): never taken."""
    manager = str(v1.options.get("manager_folder") or "").strip("/")
    return bool(manager) and dest.startswith(manager + "/templates/")


def plan_convert(target, facts, v1, route, args, now=None):
    plan = Convert()
    state = facts.state
    record_rel = state + "/" + core.RECORD
    files = {}

    # files of the version 1 record: only paths of the version 1 package zone; any other path is the user's file
    # (a damaged record, or a record committed into another repository) and is never taken or removed
    zone = v1_zone(target, facts, v1)
    for dest, sha in sorted(v1.files.items()):
        try:
            path = core.safe_join(target, dest)
        except core.InstallError:
            plan.blocked.append(("migrate.stop.bad_path", {"path": dest}))
            continue
        if facts.key == "kb" and kb_data_file(v1, dest):
            continue
        if not in_zone(dest, zone):
            plan.todo.append(("migrate.todo.outside_zone", {"path": dest}))
            continue
        if is_link(path):
            plan.blocked.append(("migrate.stop.link", {"path": dest}))
            continue
        if not os.path.isfile(path):
            continue
        if core.sha256_file(path) == sha:
            entry = {"dest": dest, "sha256": core.content_sha_file(path)}
            if dest in v1.user:
                entry["user"] = True
            else:
                plan.replace.append(dest)
        else:
            entry = {"dest": dest, "sha256": sha}
            plan.edited.append(dest)
        files[dest] = entry

    # version 1 files made once for the project (seeded): AGENTS.md is a package file in version 2 as well
    if "AGENTS.md" in v1.seeded and exists_file(target, "AGENTS.md"):
        path = core.safe_join(target, "AGENTS.md")
        if core.sha256_file(path) == v1.seeded["AGENTS.md"]:
            files["AGENTS.md"] = {"dest": "AGENTS.md", "sha256": core.content_sha_file(path)}
            plan.replace.append("AGENTS.md")
        else:
            files["AGENTS.md"] = {"dest": "AGENTS.md", "sha256": v1.seeded["AGENTS.md"]}
            plan.edited.append("AGENTS.md")

    settings = load_settings(target)
    if facts.key == "kb":
        plan.install_args = kb_options(target, facts, v1, plan)
        kb_config(target, v1, plan, files)
    elif facts.key == "flow":
        plan.mode = "team"                      # version 1 of the workflow package was for teams only
        if "AGENTS.md" in files:
            plan.install_args.append("--agents-md")
        if "turnlog.py" in json.dumps(settings.get("hooks") or {}):
            plan.install_args.append("--turnlog")

    # hook entries and permission lines in .claude/settings.json
    entries = {}
    seeded_settings = core.SETTINGS in v1.seeded and exists_file(target, core.SETTINGS) and \
        core.sha256_file(core.safe_join(target, core.SETTINGS)) == v1.seeded[core.SETTINGS]
    recorded = []
    for event, groups in v1.hook_blocks.items():
        for group in groups if isinstance(groups, list) else ():
            for entry in (group.get("hooks") if isinstance(group, dict) else None) or ():
                recorded.append((event, core.canonical(entry)))
    for event, group, entry in hook_entries(settings):
        command = entry.get("command", "")
        if not owned(command, facts.old_scripts):
            continue
        key = core.entry_key(event, group, entry, facts.owned_scripts)
        if v1.hook_blocks:
            mine = (event, core.canonical(entry)) in recorded
        else:
            # the record lists no hook entries: they are known to be the package's only while settings.json is
            # still exactly as version 1 made it; otherwise the user may have written or changed them
            mine = seeded_settings
        if mine:
            entries[key] = core.sha256_json(entry)
            plan.hooks_old.append(key)
        else:
            plan.hooks_kept.append(key)
            plan.todo.append(("migrate.todo.hook_kept", {"hook": key, "path": core.SETTINGS}))
    perms = settings.get("permissions") if isinstance(settings.get("permissions"), dict) else {}
    allow = perms.get("allow") if isinstance(perms.get("allow"), list) else []
    plan.allow_old = [p for p in v1.permissions if p in allow]
    # an allow list (and a permissions object) that holds only the version 1 lines was made by version 1:
    # the install step may take it away again once it is empty
    allow_created = bool(plan.allow_old) and all(p in v1.permissions for p in allow)
    permissions_created = allow_created and list(perms.keys()) == ["allow"]

    # CLAUDE.md block: new markers when the old block is unchanged
    blocks = []
    if facts.markers:
        blocks = plan_markers(target, facts, v1, plan)

    # an old state folder (.webdesign/) moves to the new one; the record and the files install.py handles stay
    for old, new in facts.state_moves:
        try:
            old_abs = core.safe_join(target, old)
        except core.InstallError:
            continue
        if not os.path.lexists(old_abs):
            continue
        if is_link(old_abs):
            plan.blocked.append(("migrate.stop.link", {"path": old + "/"}))
            continue
        if not os.path.isdir(old_abs):
            continue
        moved = 0
        links = []
        files_here = walk_files(old_abs, links)
        for rel in links:
            plan.todo.append(("migrate.todo.link_kept", {"path": old + "/" + rel}))
        for rel in files_here:
            src_rel = old + "/" + rel
            if src_rel == v1.rel or src_rel in files:
                continue
            plan.writes.append((new + "/v1/" + rel, core.read_bytes(os.path.join(old_abs, *rel.split("/")))))
            plan.writes.append((src_rel, None))
            moved += 1
        if moved:
            plan.changes.append(("migrate.change.state_move", {"old": old + "/", "new": new + "/v1/",
                                                               "count": moved}))

    # the new install record: an existing version 2 record (installed before this migration) is kept and extended
    base = read_state_json(target, facts, core.RECORD) if v1.rel != record_rel else None
    record = base or {"schema": SCHEMA, "package": facts.name, "version": v1.version, "from_version_1": True, "installed_at": now_text(now),
                      "files": [], "settings": None, "blocks": [], "history": []}
    have = set(e.get("dest") for e in record.get("files") or [])
    record["files"] = sorted(list(record.get("files") or []) + [e for d, e in files.items() if d not in have],
                             key=lambda e: e["dest"])
    if entries or plan.allow_old:
        rec_settings = dict(record.get("settings") or {})
        rec_settings["entries"] = dict(rec_settings.get("entries") or {}, **entries)
        rec_settings["allow_added"] = sorted(set(list(rec_settings.get("allow_added") or []) + plan.allow_old))
        if allow_created:
            rec_settings["allow_created"] = True
        if permissions_created:
            rec_settings["permissions_created"] = True
        record["settings"] = rec_settings
    have_blocks = set(b.get("file") for b in record.get("blocks") or [])
    record["blocks"] = list(record.get("blocks") or []) + [b for b in blocks if b["file"] not in have_blocks]
    plan.record = record
    if v1.rel != record_rel:
        plan.writes.append((v1.rel, None))
    plan.writes.append((record_rel, core.dump_json(record)))
    plan.changes.insert(0, ("migrate.change.record", {"old": v1.rel, "new": record_rel, "version": v1.version}))

    # skills of the old names: where version 1 put them (redirect skills go there)
    old_skills = {}
    names = set(r["old"] for r in facts.skills)
    for dest in sorted(v1.files):
        m = SKILL_MD.match(dest)
        if m and m.group(2) in names:
            old_skills.setdefault(m.group(2), []).append(dest)
    for row in facts.skills:
        if row["old"] not in old_skills:
            continue
        if not row.get("redirect"):
            plan.no_redirect.append((row["old"], "migrate.redirect.none"))
        elif row.get("only_mode") and plan.mode and row["only_mode"] != plan.mode:
            plan.no_redirect.append((row["old"], "migrate.redirect.mode"))
        else:
            plan.redirects.append((row["old"], new_command(row, route, facts.chain)))

    plan.install_args = list((facts.folder_args if route == "folder" else facts.plugin_args) or []) + \
        plan.install_args
    for name in ("python", "language"):
        value = getattr(args, name, None)
        if value:
            plan.install_args += ["--" + name, value]
    if getattr(args, "adopt", False):
        plan.install_args.append("--adopt")
    plan.migrate = {"schema": SCHEMA, "package": facts.name, "from_version": v1.version, "v1_record": v1.rel,
                    "route": route, "install_args": plan.install_args, "mode": plan.mode, "state": "converted",
                    "stamps": [], "old_skills": old_skills, "edited": plan.edited, "hooks_kept": plan.hooks_kept,
                    "todo": [(k, f) for k, f in plan.todo if k != "migrate.todo.hook_kept"]
                    + [(key, {"old": o}) for o, key in plan.no_redirect],
                    "redirects": {}, "started_at": now_text(now)}
    return plan


def plan_markers(target, facts, v1, plan):
    old_begin, old_end, new_begin, new_end = facts.markers
    rel = "CLAUDE.md"
    if not exists_file(target, rel):
        return []
    path = core.safe_join(target, rel)
    raw = core.read_bytes(path)
    bom = raw.startswith(b"\xef\xbb\xbf")
    text = raw.decode("utf-8-sig")
    i = text.find(old_begin)
    j = text.find(old_end, i + len(old_begin)) if i >= 0 else -1
    if i < 0 or j < 0:
        return converted_block(facts, v1, plan, rel, text, bom)
    inner = text[i + len(old_begin):j].strip("\r\n")
    inner_sha = core.content_sha(inner.encode("utf-8"))
    seeded = rel in v1.seeded and core.sha256_bytes(raw) == v1.seeded[rel]
    if new_begin in text:
        plan.todo.append(("migrate.todo.block_twice", {"path": rel}))
        return []
    if not (seeded or inner_sha in KNOWN_BLOCKS.get(facts.key, ())):
        plan.todo.append(("migrate.todo.block_changed", {"path": rel, "marker": old_begin}))
        return []
    new_text = text[:i] + new_begin + text[i + len(old_begin):j] + new_end + text[j + len(old_end):]
    plan.writes.append((rel, (b"\xef\xbb\xbf" if bom else b"") + new_text.encode("utf-8")))
    plan.changes.append(("migrate.change.markers", {"path": rel, "old": old_begin, "new": new_begin}))
    return [{"file": rel, "sha256": inner_sha}]


def converted_block(facts, v1, plan, rel, text, bom):
    """A block that already has the new markers and the version 1 text (a run stopped after it changed the
    markers): it counts as converted, so the install step replaces it. Anything else: [] (not this step's)."""
    old_begin, old_end, new_begin, new_end = facts.markers
    k = text.find(new_begin)
    m = text.find(new_end, k + len(new_begin)) if k >= 0 else -1
    if k < 0 or m < 0:
        return []
    inner = text[k + len(new_begin):m].strip("\r\n")
    inner_sha = core.content_sha(inner.encode("utf-8"))
    old_text = text[:k] + old_begin + text[k + len(new_begin):m] + old_end + text[m + len(new_end):]
    old_raw = (b"\xef\xbb\xbf" if bom else b"") + old_text.encode("utf-8")
    seeded = rel in v1.seeded and core.sha256_bytes(old_raw) == v1.seeded[rel]
    if not (seeded or inner_sha in KNOWN_BLOCKS.get(facts.key, ())):
        return []
    plan.changes.append(("migrate.change.markers_done", {"path": rel, "new": new_begin}))
    return [{"file": rel, "sha256": inner_sha}]


# ---------------------------------------------------------------- commit / rollback


def stamp_key(stamp):
    """Sort key of a backup stamp: 20260101-120000-10 comes after 20260101-120000-2."""
    m = re.match(r"^(\d{8}-\d{6})(?:-(\d+))?$", stamp or "")
    return (m.group(1), int(m.group(2) or 1)) if m else (stamp or "", 0)


def migrate_backup(target, facts, stamp):
    """True when stamp is a backup this script made for this package ("migrate": true in its manifest)."""
    try:
        path = os.path.join(core.safe_join(target, facts.state), core.BACKUP, stamp, core.BACKUP_MANIFEST)
        data = read_json_file(path) if re.match(r"^\d{8}-\d{6}(-\d+)?$", stamp or "") and os.path.isfile(path) \
            else None
    except (core.InstallError, ValueError, OSError):
        return False
    return isinstance(data, dict) and data.get("migrate") is True and data.get("package") == facts.name


def run_stamps(target, facts, first):
    """Every backup of this package from stamp first on, oldest first: the backups of a migration run, also the
    install step's and those of a run that stopped before it could list them."""
    key = stamp_key(first)
    return sorted((s for s in core.list_backups(target, facts.package()) if stamp_key(s) >= key), key=stamp_key)

def new_stamp(state_abs, now=None):
    base = (now or datetime.datetime.now()).strftime("%Y%m%d-%H%M%S")
    stamp, n = base, 2
    while os.path.exists(os.path.join(state_abs, core.BACKUP, stamp)):
        stamp = "%s-%d" % (base, n)
        n += 1
    return stamp


def commit(target, facts, writes, now=None, fault=None, stamp=None):
    """Back up every file of writes, then write them (None = delete). Same backup format as the installer
    core, so installer_core.rollback undoes it; any error rolls back at once. Returns the stamp."""
    state_abs = core.safe_join(target, facts.state)
    if stamp is None or os.path.exists(os.path.join(state_abs, core.BACKUP, stamp)):
        stamp = new_stamp(state_abs, now)
    backup_abs = os.path.join(state_abs, core.BACKUP, stamp)
    entries = []
    try:
        os.makedirs(os.path.join(backup_abs, "files"))
        for rel, data in writes:
            path = core.safe_join(target, rel)
            if is_link(path):
                raise core.InstallError("error.outside", path=rel)
            before = core.sha256_file(path) if os.path.isfile(path) else None
            if before is not None:
                copy = os.path.join(backup_abs, "files", *rel.split("/"))
                os.makedirs(os.path.dirname(copy), exist_ok=True)
                shutil.copyfile(path, copy)
                if core.sha256_file(copy) != before:
                    raise core.InstallError("error.backup_differs", path=rel)
            entries.append({"path": rel, "before": before,
                            "after": core.sha256_bytes(data) if data is not None else None,
                            "action": "migrate-" + ("delete" if data is None else "write")})
        manifest = {"schema": core.SCHEMA, "package": facts.name, "version": facts.version,
                    "created_at": now_text(now), "uninstall": False, "migrate": True, "entries": entries}
        core.write_bytes(os.path.join(backup_abs, core.BACKUP_MANIFEST), core.dump_json(manifest))
    except BaseException:
        # nothing was written to the project yet: no half-made backup stays behind (nor the folders it made)
        shutil.rmtree(backup_abs, ignore_errors=True)
        for folder in (os.path.dirname(backup_abs), state_abs):
            try:
                os.rmdir(folder)                # only when empty
            except OSError:
                break
        raise
    try:
        for n, (rel, data) in enumerate(writes, 1):
            if fault:
                fault(n)
            path = core.safe_join(target, rel)
            if data is None:
                if os.path.isfile(path):
                    os.remove(path)
                    prune(target, rel)
            else:
                core.write_bytes(path, data)
    except BaseException as exc:
        # also Ctrl+C (KeyboardInterrupt) and SystemExit: undo the writes of this commit, then stop
        core.rollback(target, facts.package(), stamp)
        if isinstance(exc, Exception):
            raise core.InstallError("error.write_failed", stamp=stamp, error=exc)
        raise
    return stamp


def prune(target, rel):
    parts = rel.split("/")[:-1]
    while parts:
        folder = core.safe_join(target, "/".join(parts))
        try:
            if os.path.isdir(folder) and not os.listdir(folder):
                os.rmdir(folder)
            else:
                return
        except OSError:
            return
        parts.pop()


def undo(target, facts, stamps):
    """Roll back stamps, newest first. Returns the rollback lines."""
    done = []
    for stamp in sorted(stamps, key=stamp_key, reverse=True):
        done += core.rollback(target, facts.package(), stamp)
    return done


# ---------------------------------------------------------------- step 4: install

def run_install(target, args_list, apply):
    cmd = [sys.executable, "-I", "-B", os.path.join(HERE, "install.py"), "--target", target] + list(args_list)
    if apply:
        cmd.append("--apply")
    proc = subprocess.run(cmd, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, cwd=ROOT)
    return proc.returncode, proc.stdout.decode("utf-8", "replace").strip()


def install_step(target, facts, mrec, strings, apply, now=None):
    """(exit code, output lines, stamp or None). Folder route: setup/install.py; plugin route without an
    installer step: the converted version 2 record is uninstalled here (old files, entries and block go)."""
    if facts.uses_installer(mrec["route"]):
        code, out = run_install(target, mrec["install_args"], False)
        if code != 0 or not apply:
            return code, out.splitlines(), None
        before = set(core.list_backups(target, facts.package()))
        code, out = run_install(target, mrec["install_args"], True)
        after = [s for s in core.list_backups(target, facts.package()) if s not in before]
        return code, out.splitlines(), (after[-1] if after else None)
    pkg = facts.package()
    if core.read_record(target, pkg) is None:
        return 0, [], None
    plan = core.plan_uninstall(target, pkg)
    lines = core.describe(plan, strings)
    if plan.blocked:
        return 2, lines, None
    if not apply or not plan.changes():
        return 0, lines, None
    try:
        stamp = core.apply(plan, now=now)
    except core.InstallError as exc:
        return 1, lines + ["  " + exc.message(strings)], None
    return 0, lines, stamp


# ---------------------------------------------------------------- step 5: redirect skills

def redirect_text(strings, old, command, remove_in):
    description = strings.t("migrate.redirect.description", old=old, command=command, version=remove_in)
    lines = ["---", "name: " + old, "description: " + json.dumps(description, ensure_ascii=False),
             "disable-model-invocation: true", "---",
             strings.t("migrate.redirect.line1", old=old, version=remove_in),
             strings.t("migrate.redirect.line2", command=command),
             strings.t("migrate.redirect.line3"), ""]
    return "\n".join(lines).encode("utf-8")


def plan_redirects(target, facts, mrec, strings):
    """(writes, made {path: sha}, skipped [(old, reason key)]) for the redirect skills still to write."""
    writes, made, skipped = [], {}, []
    if mrec.get("redirects_dropped"):
        return writes, made, skipped
    remove_in = dict((r["old"], r.get("remove_in") or "?") for r in facts.skills)
    rows = dict((r["old"], r) for r in facts.skills)
    made_before = mrec.get("redirects") or {}
    for old, paths in sorted((mrec.get("old_skills") or {}).items()):
        row = rows.get(old)
        if not row or not row.get("redirect"):
            continue
        if row.get("only_mode") and mrec.get("mode") and row["only_mode"] != mrec["mode"]:
            continue
        data = redirect_text(strings, old, new_command(row, mrec["route"], facts.chain), remove_in.get(old))
        for rel in paths:
            path = core.safe_join(target, rel)
            if os.path.isfile(path):
                if core.content_sha_file(path) == core.content_sha(data, rel):
                    made[rel] = core.content_sha(data, rel)
                else:
                    skipped.append((old, rel))
                continue
            if rel in made_before:
                continue                         # made by an earlier run and deleted since: the user removed it
            writes.append((rel, data))
            made[rel] = core.content_sha(data, rel)
    return writes, made, skipped


# ---------------------------------------------------------------- step 6: verify and report

def verify(target, facts, mrec):
    """Problems after the migration: [(key, fields)]."""
    problems = []
    try:
        record = core.read_record(target, facts.package())
    except core.InstallError:
        record = None
    edited = set(mrec.get("edited") or [])
    for e in (record or {}).get("files") or []:
        dest = e.get("dest")
        if e.get("user") or dest in edited:
            continue
        try:
            path = core.safe_join(target, dest)
        except core.InstallError:
            problems.append(("migrate.verify.bad_path", {"path": dest}))
            continue
        if not os.path.isfile(path):
            problems.append(("migrate.verify.missing", {"path": dest}))
        elif core.content_sha_file(path) != e.get("sha256"):
            problems.append(("migrate.verify.changed", {"path": dest}))
    kept = set(mrec.get("hooks_kept") or [])
    try:
        settings = load_settings(target)
    except Stop:
        settings = {}
    for event, group, entry in hook_entries(settings):
        if owned(entry.get("command", ""), facts.old_scripts):
            key = core.entry_key(event, group, entry, facts.owned_scripts)
            if key not in kept:
                problems.append(("migrate.verify.old_hook", {"hook": key}))
    redirects = mrec.get("redirects") or {}
    for old, paths in (mrec.get("old_skills") or {}).items():
        for rel in paths:
            if exists_file(target, rel) and rel not in redirects and rel not in edited:
                problems.append(("migrate.verify.old_skill", {"path": rel}))
    return problems


def report_text(strings, facts, mrec, install_lines, problems, target_arg):
    t = strings.t
    out = ["# " + t("migrate.report.title", package=facts.name, old=mrec.get("from_version"), new=facts.version), ""]
    out.append(t("migrate.report.when", at=mrec.get("finished_at") or "", route=mrec.get("route")))
    out.append("")
    out.append("## " + t("migrate.report.done"))
    out.append("")
    for line in install_lines:
        if line.strip():
            out.append("    " + line.rstrip())
    for rel in sorted(mrec.get("redirects") or {}):
        out.append("- " + t("migrate.report.redirect", path=rel))
    out.append("")
    out.append("## " + t("migrate.report.manual"))
    out.append("")
    manual = [t("migrate.todo.edited", path=p) for p in mrec.get("edited") or []]
    manual += [t("migrate.todo.hook_kept", hook=h, path=core.SETTINGS) for h in mrec.get("hooks_kept") or []]
    manual += [t(k, **f) for k, f in mrec.get("todo") or []]
    manual += [t(k, **f) for k, f in problems]
    if mrec.get("route") == "plugin":
        manual.append(t("migrate.todo.plugin", package=facts.name))   # no folder install: the skill comes back as a plugin
    out += ["- " + m for m in manual] or ["- " + t("migrate.report.none")]
    out.append("")
    out.append("## " + t("migrate.report.undo"))
    out.append("")
    out.append("    python setup/migrate.py --target \"%s\" --rollback %s" % (target_arg, (mrec.get("stamps") or ["?"])[0]))
    out.append("")
    return "\n".join(out).encode("utf-8")


# ---------------------------------------------------------------- printing

def print_plan(strings, facts, v1, plan, route, out):
    t = strings.t
    out(t("migrate.title", package=facts.name, old=v1.version, new=facts.version, route=route))
    groups = (
        ("migrate.group.replace", [t("migrate.line.file", path=p) for p in plan.replace]
         + [t("migrate.line.hook", hook=h, path=core.SETTINGS) for h in plan.hooks_old]
         + [t("migrate.line.allow", line=a, path=core.SETTINGS) for a in plan.allow_old]),
        ("migrate.group.change", [t(k, **f) for k, f in plan.changes]
         + ([t("migrate.change.install", command=" ".join(["setup/install.py"] + plan.install_args))]
            if facts.uses_installer(route) else [t("migrate.change.remove_v1")])
         + [t("migrate.change.redirect", old=o, command=c) for o, c in plan.redirects]),
        ("migrate.group.todo", [t("migrate.todo.edited", path=p) for p in plan.edited]
         + [t(k, **f) for k, f in plan.todo]
         + [t(key, old=o) for o, key in plan.no_redirect]
         + ([t("migrate.todo.plugin", package=facts.name)] if route == "plugin" else [])),
    )
    for key, lines in groups:
        out(t(key, count=len(lines)))
        for line in lines[:LIST_MAX]:
            out("  - " + line)
        if len(lines) > LIST_MAX:
            out("  - " + t("migrate.line.more", count=len(lines) - LIST_MAX))
    for key, fields in plan.blocked:
        out(t("migrate.blocked") + " " + t(key, **fields))


def plan_json(facts, v1, plan, route):
    return {"package": facts.name, "from_version": v1.version, "to_version": facts.version, "route": route,
            "replace_or_remove": plan.replace, "hooks_removed": plan.hooks_old, "allow_removed": plan.allow_old,
            "changes": [[k, f] for k, f in plan.changes], "install_args": plan.install_args,
            "redirects": [[o, c] for o, c in plan.redirects], "edited": plan.edited,
            "todo": [[k, f] for k, f in plan.todo] + [[k, {"old": o}] for o, k in plan.no_redirect],
            "blocked": [[k, f] for k, f in plan.blocked]}


# ---------------------------------------------------------------- main

def parse(argv):
    p = argparse.ArgumentParser(description="move a version 1 install of this package to version 2 "
                                            "(dry run unless --apply)")
    p.add_argument("--target", required=True)
    p.add_argument("--apply", action="store_true")
    p.add_argument("--to", choices=("folder", "plugin"))
    p.add_argument("--python")
    p.add_argument("--adopt", action="store_true")
    p.add_argument("--language")
    p.add_argument("--json", action="store_true")
    p.add_argument("--rollback", metavar="STAMP")
    p.add_argument("--drop-redirects", action="store_true")
    return p.parse_args(argv)


def make_strings(target, language):
    cfg = config.load(target)
    code = language or config.resolve_language(cfg["language"])
    return i18n.Strings([STRINGS, os.path.join(ROOT, "i18n"), core.strings_folder()], code)


def main(argv=None, out=None, now=None, fault=None, stop_after=None):
    """fault: test hook passed to the convert write (see installer_core.apply). stop_after: test hook, "convert"
    ends the run right after the convert step, as an interrupted run would."""
    if out is None:
        if hasattr(sys.stdout, "reconfigure"):
            sys.stdout.reconfigure(encoding="utf-8", errors="replace")
        out = print
    args = parse(argv)
    target = os.path.abspath(args.target)
    strings = make_strings(target, args.language) if os.path.isdir(target) else \
        i18n.Strings([STRINGS, core.strings_folder()], args.language or "vi")
    if not os.path.isdir(target):
        out(strings.t("migrate.stop.target", target=args.target))
        return 2
    try:
        meta = plugin_meta()
        facts = Facts(meta["name"], meta["version"], load_rows(meta["name"]))
        if args.rollback:
            return do_rollback(target, facts, args.rollback, strings, out)
        if args.drop_redirects:
            return drop_redirects(target, facts, args.apply, strings, out, now)
        if RETIRED and read_v1(target, facts) is not None:
            raise Stop("migrate.stop.retired", package=facts.name, path=facts.v1_record)
        return migrate(target, facts, args, strings, out, now, fault, stop_after)
    except Stop as exc:
        out(strings.t(exc.key, **exc.fields))
        return 2
    except core.InstallError as exc:
        out(exc.message(strings))
        return 1
    except KeyboardInterrupt:
        out(strings.t("migrate.interrupted"))
        return 1


def choose_route(facts, args):
    if args.to == "folder" and not facts.uses_installer("folder"):
        raise Stop("migrate.stop.no_folder", package=facts.name)
    if args.to:
        return args.to
    return "folder" if facts.uses_installer("folder") else "plugin"


def counted(fault):
    """The test hook fault called with one write number that runs over every commit of the run."""
    if not fault:
        return None
    seen = [0]

    def hook(_n):
        seen[0] += 1
        fault(seen[0])
    return hook


def migrate(target, facts, args, strings, out, now, fault, stop_after):
    t = strings.t
    fault = counted(fault)
    v1 = read_v1(target, facts)
    mrec = read_state_json(target, facts, MIGRATE_RECORD)
    if mrec is not None and mrec.get("state") == "converting":
        # an earlier run was stopped inside the convert step (the process ended before it could undo itself):
        # undo every backup of that run, then start again from the version 1 install
        if not args.apply:
            out(t("migrate.resume", package=facts.name, state=mrec.get("state")))
            out(t("migrate.dry_run"))
            return 0
        first = (mrec.get("stamps") or [None])[0]
        for line in core.describe_rollback(undo(target, facts, run_stamps(target, facts, first) if first else []),
                                           strings):
            out(line)
        out(t("migrate.restart", stamp=first))
        v1 = read_v1(target, facts)
        mrec = read_state_json(target, facts, MIGRATE_RECORD)
        if mrec is not None and mrec.get("state") == "converting":
            raise Stop("migrate.stop.record_json", path=facts.state + "/" + MIGRATE_RECORD)
    if v1 is None and mrec is None:
        traces = old_traces(target, facts)
        if traces:
            out(t("migrate.stop.no_record", package=facts.name, count=len(traces), path=traces[0]))
            return 2
        out(t("migrate.none", package=facts.name))
        return 0
    if v1 is None and mrec.get("state") == "done":
        writes, _made, _skipped = plan_redirects(target, facts, mrec, strings)
        if not writes:
            out(t("migrate.nothing", package=facts.name))
            return 0
    if v1 is not None:
        route = choose_route(facts, args)
        plan = plan_convert(target, facts, v1, route, args, now)
        if args.json and not args.apply:
            out(json.dumps(plan_json(facts, v1, plan, route), ensure_ascii=False, indent=2))
            return 2 if plan.blocked else 0
        print_plan(strings, facts, v1, plan, route, out)
        if plan.blocked:
            return 2
        if not args.apply:
            out(t("migrate.dry_run"))
            return 0
        if mrec:
            plan.migrate["previous"] = dict((k, v) for k, v in mrec.items() if k != "previous")
        record_rel = facts.state + "/" + MIGRATE_RECORD
        state_abs = core.safe_join(target, facts.state)
        # first write of the run: the migration record in state "converting" with its first backup stamp, so a
        # run that ends without undoing itself is found again (next run or --rollback)
        first = new_stamp(state_abs, now)
        plan.migrate["state"] = "converting"
        plan.migrate["stamps"] = [first]
        commit(target, facts, [(record_rel, core.dump_json(plan.migrate))], now, fault, first)
        try:
            second = new_stamp(state_abs, now)
            plan.migrate["state"] = "converted"
            plan.migrate["stamps"] = [first, second]
            commit(target, facts, plan.writes + [(record_rel, core.dump_json(plan.migrate))], now, fault, second)
        except BaseException:
            core.rollback(target, facts.package(), first)       # the convert step undid itself; drop the record
            raise
        mrec = plan.migrate
        out(t("migrate.converted", stamp=mrec["stamps"][0]))
        if stop_after == "convert":
            return 0
    elif not args.apply:
        out(t("migrate.resume", package=facts.name, state=mrec.get("state")))
        out(t("migrate.dry_run"))
        return 0
    return finish(target, facts, mrec, args, strings, out, now, fault)


def finish(target, facts, mrec, args, strings, out, now, fault=None):
    """Steps 4-6 (install, redirect, verify and report), also when an earlier run stopped after step 3 or 4.
    The backups of the run are every backup of the package from the first stamp on (run_stamps), so one the run
    could not list before it stopped (the install step's) is undone as well."""
    t = strings.t
    first = (mrec.get("stamps") or [None])[0]
    state_abs = core.safe_join(target, facts.state)
    record_rel = facts.state + "/" + MIGRATE_RECORD
    mrec = dict(mrec)
    install_lines = list(mrec.get("install_lines") or [])
    if mrec.get("state") == "converted":
        code, lines, _stamp = install_step(target, facts, mrec, strings, True, now)
        install_lines = lines
        for line in lines:
            out(line)
        if code != 0:
            for line in core.describe_rollback(undo(target, facts, run_stamps(target, facts, first)), strings):
                out(line)
            out(t("migrate.install_failed", code=code))
            return 1 if code == 1 else 2
        # record the install step at once (state "installed", its backup in "stamps")
        stamp = new_stamp(state_abs, now)
        mrec["state"] = "installed"
        mrec["install_lines"] = install_lines
        mrec["stamps"] = run_stamps(target, facts, first) + [stamp]
        try:
            commit(target, facts, [(record_rel, core.dump_json(mrec))], now, fault, stamp)
        except BaseException:
            undo(target, facts, run_stamps(target, facts, first))
            raise
    writes, made, skipped = plan_redirects(target, facts, mrec, strings)
    mrec["redirects"] = dict(mrec.get("redirects") or {}, **made)
    mrec["todo"] = [list(x) for x in mrec.get("todo") or [] if x[0] != "migrate.todo.redirect_skipped"] + \
        [["migrate.todo.redirect_skipped", {"old": o, "path": p}] for o, p in skipped]
    mrec["state"] = "done"
    mrec["finished_at"] = now_text(now)
    mrec.pop("install_lines", None)
    stamp = new_stamp(state_abs, now)
    mrec["stamps"] = run_stamps(target, facts, first) + [stamp]
    problems = verify_after(target, facts, mrec, writes)
    report = report_text(strings, facts, mrec, install_lines, problems, args.target)
    final = writes + [(facts.state + "/" + REPORT, report), (record_rel, core.dump_json(mrec))]
    try:
        commit(target, facts, final, now, fault, stamp)
    except BaseException:
        undo(target, facts, run_stamps(target, facts, first))
        raise
    for path in sorted(made):
        out("  " + t("migrate.report.redirect", path=path))
    for key, fields in problems:
        out("  " + t(key, **fields))
    out(t("migrate.done", package=facts.name, report=facts.state + "/" + REPORT,
          command='python setup/migrate.py --target "%s" --rollback %s' % (args.target, mrec["stamps"][0])))
    return 1 if problems else 0


def verify_after(target, facts, mrec, writes):
    """verify() as it will be once writes are on disk (the redirect skills are written in the same step)."""
    pending = set(rel for rel, _data in writes)
    return [(k, f) for k, f in verify(target, facts, mrec)
            if not (k == "migrate.verify.missing" and f.get("path") in pending)]


def do_rollback(target, facts, stamp, strings, out):
    """Undo a migration from stamp on: any backup this script made ("migrate": true), also of a run that stopped
    before it finished. Every backup of the package from stamp on is undone, newest first (the install step's
    too). A finished migration with a later install on top is refused: undo that install first."""
    if not migrate_backup(target, facts, stamp):
        raise Stop("migrate.stop.rollback_unknown", stamp=stamp)
    stamps = run_stamps(target, facts, stamp)
    mrec = read_state_json(target, facts, MIGRATE_RECORD)
    recorded = list((mrec or {}).get("stamps") or [])
    if mrec and mrec.get("state") == "done" and recorded:
        last = stamp_key(max(recorded, key=stamp_key))
        newer = [s for s in stamps if stamp_key(s) > last and s not in recorded]
        if newer:
            raise Stop("migrate.stop.rollback_newer", stamp=newer[-1])
    for line in core.describe_rollback(undo(target, facts, stamps), strings):
        out(line)
    out(strings.t("migrate.rolled_back", stamp=stamp))
    return 0


def drop_redirects(target, facts, apply, strings, out, now):
    t = strings.t
    mrec = read_state_json(target, facts, MIGRATE_RECORD)
    redirects = (mrec or {}).get("redirects") or {}
    writes, kept = [], []
    for rel, sha in sorted(redirects.items()):
        path = core.safe_join(target, rel)
        if not os.path.isfile(path):
            continue
        if core.content_sha_file(path) == sha:
            writes.append((rel, None))
            out("  " + t("migrate.drop.remove", path=rel))
        else:
            kept.append(rel)
            out("  " + t("migrate.drop.kept", path=rel))
    if not writes:
        out(t("migrate.nothing", package=facts.name))
        return 0
    if not apply:
        out(t("migrate.dry_run"))
        return 0
    mrec = dict(mrec)
    mrec["redirects"] = dict((rel, sha) for rel, sha in redirects.items() if rel in kept)
    mrec["redirects_dropped"] = True                # a later run does not make them again
    stamp = commit(target, facts, writes + [(facts.state + "/" + MIGRATE_RECORD, core.dump_json(mrec))], now)
    out(t("migrate.drop.done", count=len(writes), stamp=stamp))
    return 0


if __name__ == "__main__":
    sys.exit(main())
