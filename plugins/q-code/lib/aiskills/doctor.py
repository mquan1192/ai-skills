"""doctor.py - why a plugin hook stays silent, and what is installed: one read-only health check for the ai-skills plugins.

Usage (from the project root, with the Python you want the hooks to use):
  python -I -B <plugin>/lib/aiskills/doctor.py [--root <project>] [--plugin <plugin folder>] [--json]
Prints one line per check ("OK", "INFO", "WARN" or "FAIL" first), then one result line: "doctor: FAIL (n)" when a
check FAILs (exit 1), else "doctor: WARN (n)" when a check WARNs, else "doctor: OK" (both exit 0). INFO lines never
change the result. --json prints {"rows": [{"state", "check", "text"}], "result"} instead, same exit code.
Checks:
  python      this Python is 3.8 or newer (the hooks and scripts need it)
  launcher    $AI_SKILLS_PYTHON, when set, names an existing file
  no-python   the marker run-hook.sh leaves when it found no Python 3.8+ (<project>/.workflow/local/no-python):
              present -> the hooks did not run since that time (the reminders and the clear guard were off)
  config      which project configs exist (.workflow/workflow.config.json, .qkit.json or its old name .ai-skills.json)
  install     each folder install of the project (<state folder>/install-record.json) against the plugin's
              MANIFEST.json: version older or newer than the plugin, installed files that are missing
  copies      installed scripts (.py, .sh) still exactly as the installer wrote them but different from every file
              of the plugin version at hand: they are copies of an older version (run setup/install.py again)
  couple      the soft links between plugins (couplings.json next to this file): which ones are in effect in this
              project, and what each skill does when the other plugin is missing (INFO lines)
  dup         two copies of one thing at work (WARN, each line with the command that fixes it):
              D1 a skill folder under an old name (rename-map.json) that is a full skill, not a redirect;
              D2 one plugin both enabled as a plugin and installed as folders (.claude/skills/<skill>/);
              D3 an old hook file in .claude/hooks/ or an old hook script named in a settings file;
              D4 a hook script of a plugin also registered in a settings file while that plugin is enabled.
              D5 one hook registered twice: the same script with the same arguments for the same event, in two
              places (two settings files, two hooks.json of enabled plugins, or a settings file and a hooks.json);
              D6 a reminder hook of a folder install (flow_context.py, kb_route.py, style_remind.py) registered next
              to auto.py, which gives the same reminders since 2.3: each comes twice. One line for all such scripts,
              with the version of the folder install when the install record names it (4.0.0: never "2.2.0" for a
              3.x hook); the line points to qkit_setup.py plan --way plugin|folder. A script that already has a D4
              line gets no D5 / D6.
              D7 (3.1.0) plugins of both marketplaces enabled: a <plugin>@ai-skills key next to a <plugin>@qkit key
              (the 2.x names or the 3.0 alias next to Q Kit): skills and reminders may run twice. The line points to
              tools/install/qkit_setup.py plan, then to switching the old keys off; never to removing a marketplace.
              Redirect skills under old names are INFO: they stay on purpose until "remove_in".
  team-old    (4.0.0) the skill folders team / lead (also flow-team, flow-lead) of the old role protocol, a
              workflow.config.json with mode "team" or a team.* group that the installer has not moved yet
  schema      (4.0.0) .workflow/workflow.config.json has schema 3
  env         (4.0.0) environment.kind is local or cloud (the installer asks once)
  models      (4.0.0) the model table (tiers.table) is readable and its checked_at is not older than
              tiers.max_age_days (30); read-only, no network
  tasks       (4.0.0) task folders (tasks.dir): a file over limits.start_file_kb, an open or expired task that has
              waited over 7 days
  runtime     (4.0.0) a Python 3.8+ that the hooks can start (python3, python, py -3, or $AI_SKILLS_PYTHON); bash
              on Windows (the hooks run through bash run-hook.sh)
  mkt-path    (4.0.0) every directory / file marketplace path in the settings files exists on this machine
  qkb-cmd     (4.0.0) the first word of qkb_command in kb.config.json runs here, and the engine script it names exists
  auto        the auto reminders of 2.3 (auto.py): a switch file qkit.auto.json (user: <claude home>, project:
              .claude/) that is not valid JSON or holds a key auto.py does not know (WARN: a broken file counts as
              all on); a presence mark in the state file (<claude home>/qkit/state/) that names a plugin folder
              which is gone (WARN: auto.py then names skills of a plugin that is not there)
  router      3.0: q-core runs auto.py for every event; 4.0: it reads the plugins that are on from the settings and the
              install records (3.x plugins recorded themselves with --register). WARN: a reminder plugin is enabled but q-core is not (no reminder lines); hooks.json
              of q-core does not run auto.py --plugin q-core on one of the four events; an enabled plugin still runs
              auto.py on UserPromptSubmit / PostToolUse / PostToolUseFailure (2.x layout: one more process per
              event). FAIL: auto.py selftest (a hook run in a temporary state folder) does not pass.
  rename      a skill name that 2.3 changed (rename-map.json rows with "since": "2.3.0", no redirect skill) still in
              use: an old skill folder in .claude/skills/, or the old name in CLAUDE.md, AGENTS.md, .claude/rules/*.md
              or a settings file -> WARN with the places, then the table old -> new (INFO, one line per name)
The plugin folder is the one this file sits in (<plugin>/lib/aiskills/), or --plugin. Plugins next to it (the
same marketplace folder) are compared too. Without a MANIFEST.json the install and copies checks say so and pass.
Read-only: deletes nothing (remove the marker yourself after fixing Python). Standard library only, no network.
"""
import json
import os
import re
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
MARKER = ".workflow/local/no-python"
CONFIGS = (".workflow/workflow.config.json", ".qkit.json", ".ai-skills.json")
RECORD = "install-record.json"
COUPLINGS = os.path.join(HERE, "couplings.json")
# the rename table: <plugin>/setup/rename-map.json in a plugin, shared/rename-map.json in the repository
RENAME_MAPS = (os.path.join(os.path.dirname(os.path.dirname(HERE)), "setup", "rename-map.json"),
               os.path.join(os.path.dirname(HERE), "rename-map.json"))
SCRIPT_SUFFIXES = (".py", ".sh")
TEXT_SUFFIXES = (".md", ".txt", ".json", ".jsonl", ".py", ".sh", ".ps1", ".psm1", ".bat", ".cmd", ".css", ".scss",
                 ".html", ".htm", ".js", ".mjs", ".cjs", ".ts", ".tsx", ".jsx", ".vue", ".svg", ".xml", ".yml",
                 ".yaml", ".toml", ".ini", ".cfg", ".csv", ".tsv", ".sql", ".rst")
OLD_REMINDERS = ("flow_context.py", "kb_route.py", "style_remind.py")   # 2.2.0 hooks that auto.py replaces
AUTO_SCRIPT = "auto.py"
AUTO_TOP_KEYS = ("schema", "enabled", "session_line", "items", "chains")
SCRIPT_CALL = re.compile(r"(?<![A-Za-z0-9_-])([A-Za-z0-9_.-]+\.py)(?![A-Za-z0-9_])[\"']?(.*)$")
SHOW = 3          # file names printed per row at most; the rest is counted
RENAME_SINCE = "2.3.0"
RENAME_TEXTS = ("CLAUDE.md", "AGENTS.md", ".claude/settings.json", ".claude/settings.local.json")


def read_json(path):
    try:
        with open(path, encoding="utf-8-sig") as handle:
            data = json.load(handle)
    except (OSError, ValueError):
        return None
    return data


def content_sha(path):
    """SHA-256 as the installer records it: CRLF -> LF for a text file (text suffix, no NUL byte)."""
    import hashlib
    with open(path, "rb") as handle:
        data = handle.read()
    if b"\0" not in data and os.path.splitext(path)[1].lower() in TEXT_SUFFIXES:
        data = data.replace(b"\r\n", b"\n")
    return hashlib.sha256(data).hexdigest()


def version_tuple(text):
    try:
        return tuple(int(x) for x in str(text).split("-")[0].split(".")[:3])
    except ValueError:
        return None


def names(items):
    items = sorted(items)
    more = len(items) - SHOW
    return ", ".join(items[:SHOW]) + (" (+%d more)" % more if more > 0 else "")


# ---------------------------------------------------------------- plugins and their manifests

def plugin_folder(arg):
    """The plugin folder to compare with: --plugin, else <this file>/../../ when it holds MANIFEST.json."""
    if arg:
        return os.path.abspath(arg)
    guess = os.path.dirname(os.path.dirname(HERE))
    return guess if os.path.isfile(os.path.join(guess, "MANIFEST.json")) else None


def manifests(folder):
    """{plugin name: MANIFEST.json dict} of the plugin folder and of the plugins next to it."""
    out = {}
    if not folder:
        return out
    parent = os.path.dirname(folder)
    candidates = [folder] + [os.path.join(parent, n) for n in sorted(os.listdir(parent))
                             if os.path.join(parent, n) != folder] if os.path.isdir(parent) else [folder]
    for path in candidates:
        data = read_json(os.path.join(path, "MANIFEST.json"))
        if isinstance(data, dict) and isinstance(data.get("plugin"), str) and isinstance(data.get("files"), dict):
            out.setdefault(data["plugin"], data)
    return out


def records(root, state_dirs):
    """[(state folder, record dict)] of the install records found in the project."""
    out = []
    for state in state_dirs:
        path = os.path.join(root, state, RECORD)
        if os.path.isfile(path) and not os.path.islink(path):
            data = read_json(path)
            out.append((state, data if isinstance(data, dict) else None))
    return out


def install_rows(root, found, couplings):
    rows = []
    recs = records(root, couplings.get("state_dirs") or [])
    if not recs:
        rows.append(("OK", "install", "no folder install in this project (plugin installs are checked by Claude Code)"))
        return rows
    if not found:
        rows.append(("OK", "install", "no MANIFEST.json at hand: run this file from the plugin folder or pass "
                                      "--plugin <folder> to compare the installs"))
        return rows
    for state, rec in recs:
        if rec is None:
            rows.append(("FAIL", "install", "%s/%s: not valid JSON; run setup/install.py --target . (dry run) to see "
                                            "what it would do" % (state, RECORD)))
            continue
        package, have = rec.get("package"), rec.get("version")
        manifest = found.get(package)
        if manifest is None:
            rows.append(("OK", "install", "%s %s in %s/: plugin folder not at hand, version not compared"
                         % (package, have, state)))
            continue
        want = manifest.get("version")
        files = [e for e in rec.get("files") or [] if isinstance(e, dict) and isinstance(e.get("dest"), str)]
        missing = [e["dest"] for e in files if not os.path.isfile(os.path.join(root, *e["dest"].split("/")))]
        old, new = version_tuple(have), version_tuple(want)
        if old is None or new is None or old == new:
            state_word, text = "OK", "%s %s in %s/ = plugin %s" % (package, have, state, want)
        elif old < new:
            state_word, text = "WARN", ("%s %s in %s/ is older than the plugin %s: run python <plugin>/setup/"
                                        "install.py --target . (dry run), then --apply" % (package, have, state, want))
        else:
            state_word, text = "WARN", ("%s %s in %s/ is newer than this plugin folder %s: update the plugin or run "
                                        "the doctor of the newer one" % (package, have, state, want))
        if missing:
            state_word = "WARN"
            text += "; %d installed file(s) missing: %s (run the installer again)" % (len(missing), names(missing))
        rows.append((state_word, "install", text))
        rows.extend(copies_rows(root, package, files, manifest))
    return rows


def copies_rows(root, package, files, manifest):
    """Scripts the installer wrote that are unchanged since then but match no file of the plugin version at hand."""
    known = set(e.get("sha256") for e in manifest["files"].values() if isinstance(e, dict))
    stale, changed = [], []
    for entry in files:
        dest = entry["dest"]
        if not dest.lower().endswith(SCRIPT_SUFFIXES):
            continue
        path = os.path.join(root, *dest.split("/"))
        if not os.path.isfile(path):
            continue
        sha = content_sha(path)
        if sha != entry.get("sha256"):
            changed.append(dest)
        elif sha not in known:
            stale.append(dest)
    rows = []
    if stale:
        rows.append(("WARN", "copies", "%s: %d script(s) copied from an older plugin version: %s; run python "
                                       "<plugin>/setup/install.py --target . (dry run), then --apply"
                     % (package, len(stale), names(stale))))
    else:
        rows.append(("OK", "copies", "%s: installed scripts match the plugin" % package))
    if changed:
        rows.append(("INFO", "copies", "%s: %d script(s) changed in the project since the install; the installer keeps "
                                       "them and puts its version in pending/: %s" % (package, len(changed), names(changed))))
    return rows


# ---------------------------------------------------------------- couplings

def settings_files(root):
    home = os.environ.get("CLAUDE_CONFIG_DIR") or os.path.join(os.path.expanduser("~"), ".claude")
    return [os.path.join(root, ".claude", "settings.json"), os.path.join(root, ".claude", "settings.local.json"),
            os.path.join(home, "settings.json")]


def present_plugins(root, couplings):
    """{plugin name: how it was found} from enabledPlugins, folder installs and install records. enabledPlugins is
    read far to near (user, project, local): the nearest scope that names a plugin decides, so false in the project
    wins over true for the user, as in auto.enabled_plugins (R1, 4.0.0)."""
    out = {}
    plugins = couplings.get("plugins") or {}
    state = {}
    project, local, user = settings_files(root)
    for path in (user, project, local):
        data = read_json(path)
        enabled = data.get("enabledPlugins") if isinstance(data, dict) else None
        if not isinstance(enabled, dict):
            continue
        for key, on in enabled.items():
            name = str(key).split("@")[0]
            if isinstance(on, bool) and name in plugins:
                state[name] = on
    for name in sorted(state):
        if state[name]:
            out[name] = "plugin enabled"
    for name, info in plugins.items():
        for folder in info.get("skills") or []:
            if os.path.isfile(os.path.join(root, ".claude", "skills", folder, "SKILL.md")):
                out.setdefault(name, "folder install .claude/skills/%s/" % folder)
        state = info.get("state")
        if state and os.path.isfile(os.path.join(root, state, RECORD)):
            out.setdefault(name, "install record %s/" % state)
    return out


def couple_rows(root, couplings):
    links = couplings.get("links") or []
    if not links:
        return [("OK", "couple", "no coupling list next to this file")]
    have = present_plugins(root, couplings)
    rows = []
    for link in links:
        src, dst = link.get("from", "?"), link.get("to", "?")
        src_plugin = src.split(":")[0]
        if src_plugin not in have:
            continue
        if dst.split(":")[0] in have:
            rows.append(("INFO", "couple", "%s -> %s: in effect (%s; %s)" % (src, dst, have[dst.split(":")[0]],
                                                                             link.get("step", ""))))
        else:
            rows.append(("INFO", "couple", "%s -> %s: not in effect, %s" % (src, dst, link.get("without", ""))))
    if not rows:
        rows.append(("INFO", "couple", "no plugin of a coupling found in this project"))
    return rows


# ---------------------------------------------------------------- duplicates (D1-D4)

def rename_entries():
    for path in RENAME_MAPS:
        data = read_json(path)
        if isinstance(data, dict) and isinstance(data.get("entries"), list):
            return [e for e in data["entries"] if isinstance(e, dict) and isinstance(e.get("old"), str)]
    return []


def is_redirect(skill_md):
    """True when SKILL.md is a redirect skill (front matter has disable-model-invocation: true)."""
    try:
        with open(skill_md, encoding="utf-8-sig", errors="replace") as handle:
            head = handle.read(4096)
    except OSError:
        return False
    if not head.startswith("---"):
        return False
    front = head[3:].split("\n---", 1)[0]
    return re.search(r"(?m)^disable-model-invocation:\s*true\s*$", front) is not None


def enabled_plugins(root):
    """{plugin name: settings file (relative or ~)} of the plugins switched on in enabledPlugins."""
    out = {}
    for path in settings_files(root):
        data = read_json(path)
        enabled = data.get("enabledPlugins") if isinstance(data, dict) else None
        if isinstance(enabled, dict):
            for key, on in enabled.items():
                if on is True:
                    out.setdefault(str(key).split("@")[0], short(root, path))
    return out


def short(root, path):
    rel = os.path.relpath(path, root) if os.path.splitdrive(path)[0] == os.path.splitdrive(root)[0] else path
    return path if rel.startswith("..") else rel.replace("\\", "/")


def hook_commands(root):
    """[(settings file, event, command)] of the hooks in the settings files."""
    out = []
    for path in settings_files(root):
        data = read_json(path)
        hooks = data.get("hooks") if isinstance(data, dict) else None
        if not isinstance(hooks, dict):
            continue
        for event, groups in hooks.items():
            for group in groups if isinstance(groups, list) else []:
                for hook in (group.get("hooks") if isinstance(group, dict) else None) or []:
                    command = hook.get("command") if isinstance(hook, dict) else None
                    if isinstance(command, str):
                        out.append((short(root, path), event, command))
    return out


def names_file(command, name):
    """True when command names the file name (not as part of a longer name: turnlog.py is not flow_turnlog.py)."""
    return re.search(r"(?<![A-Za-z0-9_.-])" + re.escape(name) + r"(?![A-Za-z0-9_])", command) is not None


def plugin_hooks(plugin, enabled):
    """[(where, event, command)] from hooks/hooks.json of the enabled plugins in the plugin folder's parent."""
    out = []
    if not plugin:
        return out
    parent = os.path.dirname(plugin)
    folders = [os.path.join(parent, n) for n in sorted(os.listdir(parent))] if os.path.isdir(parent) else [plugin]
    for folder in folders:
        meta = read_json(os.path.join(folder, "MANIFEST.json"))
        name = meta.get("plugin") if isinstance(meta, dict) and isinstance(meta.get("plugin"), str) \
            else os.path.basename(folder)
        if name not in enabled:
            continue
        data = read_json(os.path.join(folder, "hooks", "hooks.json"))
        hooks = data.get("hooks") if isinstance(data, dict) else None
        for event, groups in (hooks.items() if isinstance(hooks, dict) else ()):
            for group in groups if isinstance(groups, list) else []:
                for hook in (group.get("hooks") if isinstance(group, dict) else None) or []:
                    command = hook.get("command") if isinstance(hook, dict) else None
                    if isinstance(command, str):
                        out.append(("plugin %s hooks.json" % name, event, command))
    return out


def script_call(command):
    """(script file name, arguments) of a hook command: run-hook.sh auto.py hook --plugin kb -> (auto.py, ...)."""
    m = SCRIPT_CALL.search(command.replace("\\", "/"))
    if not m:
        return None
    return m.group(1), " ".join(m.group(2).replace('"', " ").replace("'", " ").split())


def twice_rows(registered, skip=(), versions=None):
    """D5 and D6 from [(where, event, command)] of the settings files and the enabled plugins; scripts in skip
    already have their D4 line (a plugin hook also in a settings file) and get no second one. versions
    {script: version of the folder install that registers it} comes from the install records (D6 text only)."""
    rows = []
    seen = {}
    for where, event, command in registered:
        call = script_call(command)
        if call and call[0] not in skip:
            seen.setdefault((event, call[0], call[1]), []).append(where)
    for (event, script, args), wheres in sorted(seen.items()):
        if len(wheres) > 1:
            rows.append(("WARN", "dup", "D5 %s%s runs twice on %s: registered in %s; keep one of the lines"
                         % (script, " " + args if args else "", event, names(set(wheres)) if len(set(wheres)) > 1
                            else "%s (%d times)" % (wheres[0], len(wheres)))))
    if any(script == AUTO_SCRIPT for _e, script, _a in seen):
        old = sorted(set((script, where) for (_e, script, _a), wheres in seen.items() if script in OLD_REMINDERS
                         for where in wheres))
        scripts = sorted(set(s for s, _w in old))
        if scripts:
            versions = versions or {}
            label = ", ".join("%s (folder install %s)" % (s, versions[s]) if versions.get(s) else s for s in scripts)
            rows.append(("WARN", "dup", "D6 reminder hook%s %s %s registered next to auto.py (%s): auto.py gives the same "
                                        "reminders since 2.3, so each one comes twice. Keep one way: python3 "
                                        "tools/install/qkit_setup.py plan --target . --way plugin (drops the folder hooks) or "
                                        "--way folder (switches the plugin keys off), or remove those lines by hand"
                         % ("s" if len(scripts) > 1 else "", label, "is" if len(scripts) == 1 else "are",
                            names(set(w for _s, w in old)))))
    return rows


def folder_versions(root, couplings):
    """{hook script: version in the install record of the state folder of the plugin that owns it}."""
    out = {}
    by_state = dict((state, rec) for state, rec in records(root, couplings.get("state_dirs") or []) if rec)
    for info in (couplings.get("plugins") or {}).values():
        rec = by_state.get(info.get("state"))
        version = rec.get("version") if rec else None
        for script in info.get("hooks") or []:
            if isinstance(version, str) and version:
                out[script] = version
    return out


def dup_rows(root, couplings, plugin=None):
    rows = []
    entries = rename_entries()
    plugins = couplings.get("plugins") or {}
    enabled = enabled_plugins(root)
    commands = hook_commands(root)
    skills = os.path.join(root, ".claude", "skills")
    redirects = []
    for e in entries:
        if e.get("kind") != "skill" or e.get("since"):   # 2.3 renames: check "rename"; 3.0 rows: the installer
            continue
        md = os.path.join(skills, e["old"], "SKILL.md")
        if not os.path.isfile(md):
            continue
        if is_redirect(md):
            redirects.append(e["old"])
        else:
            rows.append(("WARN", "dup", "D1 .claude/skills/%s/ is the old skill, not a redirect, next to %s: run python "
                                        "<plugin %s>/setup/migrate.py --target . (dry run), then --apply"
                         % (e["old"], e.get("new"), e.get("package"))))
    if redirects:
        rows.append(("INFO", "dup", "%d redirect skill(s) under old names (kept on purpose until 3.0.0): %s; remove "
                                    "them with python <plugin>/setup/migrate.py --target . --drop-redirects (dry run), "
                                    "then --apply" % (len(redirects), names(redirects))))
    for name, info in sorted(plugins.items()):
        if name not in enabled:
            continue
        folders = [f for f in info.get("skills") or [] if os.path.isfile(os.path.join(skills, f, "SKILL.md"))]
        if folders:
            rows.append(("WARN", "dup", "D2 %s is enabled as a plugin (%s) and installed as folders (.claude/skills/: %s):"
                                        " each skill loads twice. Keep one: python <plugin %s>/setup/install.py --target "
                                        ". --uninstall (dry run), then --apply; or /plugin uninstall %s"
                         % (name, enabled[name], names(folders), name, name)))
    for e in entries:
        if e.get("kind") != "hook":
            continue
        old = e["old"]
        where = []
        if os.path.isfile(os.path.join(root, ".claude", "hooks", old)):
            where.append(".claude/hooks/%s" % old)
        where.extend(sorted(set("%s (%s)" % (f, ev) for f, ev, c in commands if names_file(c, old))))
        if where:
            twice = " (plugin %s is enabled too: the same step runs twice)" % e.get("package") \
                if e.get("package") in enabled and e.get("new") else ""
            rows.append(("WARN", "dup", "D3 old hook %s still there: %s%s; run python <plugin %s>/setup/migrate.py "
                                        "--target . (dry run), then --apply, or remove the lines by hand"
                         % (old, names(where), twice, e.get("package"))))
    d4 = set()
    for name, info in sorted(plugins.items()):
        if name not in enabled:
            continue
        for script in info.get("hooks") or []:
            where = sorted(set("%s (%s)" % (f, ev) for f, ev, c in commands if names_file(c, script)))
            if where:
                d4.add(script)
                rows.append(("WARN", "dup", "D4 %s runs twice: plugin %s registers it and so does %s; remove that "
                                            "line (or keep the folder install and disable the plugin)"
                             % (script, name, names(where))))
    rows.extend(twice_rows(commands + plugin_hooks(plugin, enabled), d4, folder_versions(root, couplings)))
    rows.extend(market_rows(root))
    if not any(r[0] == "WARN" for r in rows):
        rows.insert(0, ("OK", "dup", "no skill or hook installed twice"))
    return rows


OLD_MARKET, NEW_MARKET = "ai-skills", "qkit"


def market_rows(root):
    """D7: keys of both marketplaces switched on (any settings file): <plugin>@ai-skills next to <plugin>@qkit."""
    old, new = [], []
    for path in settings_files(root):
        data = read_json(path)
        enabled = data.get("enabledPlugins") if isinstance(data, dict) else None
        for key, on in (enabled.items() if isinstance(enabled, dict) else ()):
            if on is True and str(key).endswith("@" + OLD_MARKET):
                old.append("%s (%s)" % (key, short(root, path)))
            elif on is True and str(key).endswith("@" + NEW_MARKET):
                new.append(key)
    if not (old and new):
        return []
    return [("WARN", "dup", "D7 plugins of both marketplaces are enabled: %s next to %d %s key(s); skills and reminders "
                            "may run twice. Run python3 tools/install/qkit_setup.py plan --target <project> of the Q Kit folder (a dry "
                            "run; apply writes, with a backup). If it stops or has nothing to do, set the @%s key(s) above to "
                            "false in the files named. Do not remove a marketplace by hand: that deletes the options and "
                            "data of its plugins in every project"
             % (", ".join(sorted(old)), len(new), "@" + NEW_MARKET, OLD_MARKET))]


# ---------------------------------------------------------------- auto reminders (2.3)
def auto_rows(root):
    """WARN on a broken switch file or an unknown key, and on presence marks that name a folder which is gone."""
    try:
        sys.path.insert(0, os.path.dirname(HERE))
        from aiskills import auto  # noqa: E402 - sibling module, lib/aiskills/ in each plugin
    except Exception:  # noqa: BLE001 - an older plugin without auto.py: nothing to check
        return [("INFO", "auto", "auto.py is not next to doctor.py: no auto reminders to check")]
    finally:
        sys.path.pop(0)
    rows = []
    found = []
    for scope in auto.SCOPES:
        path = auto.switch_source(scope, root)
        if not os.path.isfile(path):
            continue
        found.append(scope)
        shown = short(root, path)
        data = read_json(path)
        if not isinstance(data, dict):
            rows.append(("WARN", "auto", "%s (%s) is not a valid JSON object: every item counts as on until it is "
                                         "fixed; fix or delete %s, then run auto.py on all --scope %s"
                         % (shown, scope, shown, scope)))
            continue
        odd = ["%s" % k for k in data if k not in AUTO_TOP_KEYS]
        items = data.get("items")
        if items is not None and not isinstance(items, dict):
            odd.append("items (not an object)")
        elif isinstance(items, dict):
            odd += ["items.%s" % k for k in items if k not in auto.KEYS]
        if odd:
            rows.append(("WARN", "auto", "%s (%s) has keys auto.py does not know: %s; they do nothing (known items: "
                                         "%s)" % (shown, scope, names(odd), ", ".join(auto.KEYS))))
    store = auto.Store(root)
    gone = set()
    for _sid, entry in sorted(store.read().get("sessions", {}).items()):
        marks = entry.get("plugins") if isinstance(entry, dict) else None
        for name, folder in (marks.items() if isinstance(marks, dict) else ()):
            if not isinstance(folder, str) or not os.path.isdir(folder):
                gone.add("%s (%s)" % (name, folder))
    if gone:
        rows.append(("WARN", "auto", "presence marks name plugin folders that are gone: %s; auto.py may name skills "
                                     "of a plugin that is not there. Delete %s (it holds only reminder state) or start "
                                     "a new session" % (names(gone), store.path)))
    if not rows:
        rows.append(("OK", "auto", "switch files %s, presence marks point to existing folders"
                     % ("readable (%s)" % ", ".join(found) if found else "absent (all items on)")))
    return rows


# ---------------------------------------------------------------- router (3.0)

ROUTER_EVENTS = ("SessionStart", "UserPromptSubmit", "PostToolUse", "PostToolUseFailure")


def router_folder(plugin):
    """The q-core plugin folder: the plugin folder itself, or the folder q-core next to it; None when absent."""
    if not plugin:
        return None
    for folder in (plugin, os.path.join(os.path.dirname(plugin), "q-core")):
        meta = read_json(os.path.join(folder, "MANIFEST.json"))
        name = meta.get("plugin") if isinstance(meta, dict) else None
        if (name or os.path.basename(os.path.normpath(folder))) == "q-core" and os.path.isdir(folder):
            return folder
    return None


def router_rows(root, plugin=None):
    """WARN when the reminders have no router or a 2.x plugin still runs auto.py per event; FAIL on a bad selftest."""
    try:
        sys.path.insert(0, os.path.dirname(HERE))
        from aiskills import auto  # noqa: E402 - sibling module
    except Exception:  # noqa: BLE001 - an older plugin without auto.py
        return []
    finally:
        sys.path.pop(0)
    rows = []
    router = getattr(auto, "ROUTER", "q-core")
    enabled = enabled_plugins(root)
    reminders = sorted(set(i[2] for i in auto.ITEMS if i[2]) & set(enabled))
    if reminders and router not in enabled:
        rows.append(("WARN", "router", "%s is not enabled: %s give no reminder lines (3.0 runs them through %s); "
                                       "/plugin install %s, or ignore this when you do not want the reminders"
                     % (router, names(reminders), router, router)))
    folder = router_folder(plugin)
    if folder:
        data = read_json(os.path.join(folder, "hooks", "hooks.json"))
        hooks = data.get("hooks") if isinstance(data, dict) else None
        missing = []
        for event in ROUTER_EVENTS:
            found = 0
            for group in (hooks.get(event) if isinstance(hooks, dict) else None) or []:
                for hook in (group.get("hooks") if isinstance(group, dict) else None) or []:
                    call = script_call(hook.get("command") or "") if isinstance(hook, dict) else None
                    if call and call[0] == AUTO_SCRIPT and "--plugin %s" % router in call[1] \
                            and "--register" not in call[1]:
                        found += 1
            if found != 1:
                missing.append("%s (%d)" % (event, found))
        if missing:
            rows.append(("WARN", "router", "hooks/hooks.json of %s should run auto.py hook --plugin %s once per event; "
                                           "not so for %s: reinstall the plugin" % (router, router, names(missing))))
    old = set()
    for where, event, command in plugin_hooks(plugin, enabled):
        call = script_call(command)
        if call and call[0] == AUTO_SCRIPT and event in ROUTER_EVENTS[1:] and "--plugin %s" % router not in call[1]:
            old.add(where.replace(" hooks.json", ""))
    if old:
        rows.append(("WARN", "router", "%s still run auto.py on every event (2.x layout): each event starts one more "
                                       "Python process; update them to 3.0" % names(sorted(old))))
    ok, ms, detail = auto.selftest()
    rows.append(("OK" if ok else "FAIL", "router", "auto.py selftest %s in %.0f ms (%s)"
                 % ("passed" if ok else "FAILED", ms, detail)))
    if folder:  # 3.0.1: which router answers (Go first, experimental; Python fallback), read-only
        try:
            sys.path.insert(0, os.path.dirname(HERE))
            from aiskills import gorouter  # noqa: E402 - sibling module (shared/aiskills, copied into every plugin)
            level, text = gorouter.status(folder)
            rows.append((level, "router", text))
        except Exception:  # noqa: BLE001 - an older copy without gorouter.py
            pass
        finally:
            sys.path.pop(0)
    if ok and not [r for r in rows if r[0] == "WARN"]:
        rows.insert(0, ("OK", "router", "%s decides the reminder lines; it reads the plugins that are on from the settings"
                                        % router if router in enabled or folder else
                        "no reminder plugin enabled here; nothing to route"))
    return rows


# ---------------------------------------------------------------- renamed skills (2.3)

def folder_name(package, name):
    """Folder of a skill in a folder install: kb:search -> kb-search; a name without plugin prefix stays."""
    plugin, sep, skill = name.partition(":")
    return "%s-%s" % (plugin, skill) if sep else name


def rename_rows(root):
    """WARN when an old 2.3 skill name is still used in the project, then the table old -> new (INFO)."""
    table = [e for e in rename_entries() if e.get("kind") == "skill" and e.get("since") == RENAME_SINCE
             and isinstance(e.get("new"), str)]
    if not table:
        return []
    found = []
    for e in table:
        old = e["old"]
        old_dir = old if old == e["package"] or old.startswith(e["package"] + "-") else "%s-%s" % (e["package"], old)
        new_dir = folder_name(e["package"], e["new"])
        md = os.path.join(root, ".claude", "skills", old_dir, "SKILL.md")
        if old_dir != new_dir and os.path.isfile(md) and not is_redirect(md):
            found.append(".claude/skills/%s/" % old_dir)
    texts = list(RENAME_TEXTS)
    rules = os.path.join(root, ".claude", "rules")
    if os.path.isdir(rules):
        texts += [".claude/rules/" + n for n in sorted(os.listdir(rules)) if n.endswith(".md")]
    for rel in texts:
        path = os.path.join(root, *rel.split("/"))
        if not os.path.isfile(path) or os.path.islink(path):
            continue
        try:
            with open(path, encoding="utf-8-sig", errors="replace") as handle:
                text = handle.read()
        except OSError:
            continue
        for e in table:
            if re.search(r"(?<![\w-])" + re.escape("%s:%s" % (e["package"], e["old"])) + r"(?![\w-])", text):
                found.append(rel)
                break
    if not found:
        return [("OK", "rename", "no skill name that 2.3 changed is still in use")]
    rows = [("WARN", "rename", "old skill names still in use (2.3 keeps no redirect, the old name no longer works): "
                               "%s; change them to the new names below" % names(sorted(set(found))))]
    for e in table:
        rows.append(("INFO", "rename", "%s:%s -> %s" % (e["package"], e["old"], e["new"])))
    return rows


# ---------------------------------------------------------------- 4.0.0 checks (read-only)

WORKFLOW_CONFIG = ".workflow/workflow.config.json"
OLD_TEAM_SKILLS = ("team", "lead", "flow-team", "flow-lead")     # folders of the old role protocol
SCHEMA = 3
MAX_WAITING_DAYS = 7
DEFAULT_START_KB = 10
DEFAULT_TASKS_DIR = ".workflow/tasks"
DEFAULT_MODELS = ".workflow/models.json"
DEFAULT_MAX_AGE = 30
FIX_CONFIG = "python3 tools/install/qkit_setup.py config --target . (dry run), then --apply"


def workflow_config(root):
    """The parsed workflow.config.json, or None when the file is absent or not a JSON object."""
    path = os.path.join(root, *WORKFLOW_CONFIG.split("/"))
    if not os.path.isfile(path) or os.path.islink(path):
        return None
    data = read_json(path)
    return data if isinstance(data, dict) else None


def inside(root, rel, default):
    """A project-relative path from a config value; absolute, escaping or non-string values fall back to default."""
    if isinstance(rel, str) and rel and not os.path.isabs(rel) and ".." not in rel.replace("\\", "/").split("/"):
        return os.path.join(root, *rel.replace("\\", "/").split("/"))
    return os.path.join(root, *default.split("/"))


def number(value, default):
    return value if isinstance(value, (int, float)) and not isinstance(value, bool) and value > 0 else default


def get_in(cfg, *keys):
    for key in keys:
        cfg = cfg.get(key) if isinstance(cfg, dict) else None
    return cfg


def parse_time(text):
    """Seconds since the epoch (UTC) of an ISO date or date-time string, or None."""
    import calendar
    if not isinstance(text, str) or len(text) < 10:
        return None
    for fmt, size in (("%Y-%m-%dT%H:%M:%S", 19), ("%Y-%m-%d %H:%M:%S", 19), ("%Y-%m-%d", 10)):
        try:
            return calendar.timegm(time.strptime(text[:size], fmt))
        except ValueError:
            continue
    return None


def team_old_rows(root, cfg):
    """Kiểm 1: nothing of the old role protocol (skills team / lead, mode team, team.* group) is left."""
    found = [".claude/skills/%s/" % n for n in OLD_TEAM_SKILLS
             if os.path.isfile(os.path.join(root, ".claude", "skills", n, "SKILL.md"))]
    if cfg is not None:
        if cfg.get("mode") == "team":
            found.append("%s: mode team" % WORKFLOW_CONFIG)
        if isinstance(cfg.get("team"), dict):
            found.append("%s: team.* group" % WORKFLOW_CONFIG)
    if found:
        return [("WARN", "team-old", "the old role protocol is still there: %s; 4.0.0 replaces it with the tasks "
                                     "protocol: run %s (the old values stay in the backup)" % (names(found), FIX_CONFIG))]
    return [("OK", "team-old", "no team / lead skill folder, no mode team or team.* group")]


def schema_rows(cfg):
    """Kiểm 2 and the environment key: schema 3, environment.kind set."""
    if cfg is None:
        return [("OK", "schema", "%s: not present or not a JSON object (checked by config)" % WORKFLOW_CONFIG)]
    rows = []
    have = cfg.get("schema")
    if have == SCHEMA:
        rows.append(("OK", "schema", "%s has schema %d" % (WORKFLOW_CONFIG, SCHEMA)))
    else:
        rows.append(("WARN", "schema", "%s has schema %s, 4.0.0 uses %d: run %s"
                     % (WORKFLOW_CONFIG, have if have is not None else "(none)", SCHEMA, FIX_CONFIG)))
        return rows
    kind = get_in(cfg, "environment", "kind")
    if kind in ("local", "cloud"):
        rows.append(("OK", "env", "environment.kind is %s" % kind))
    else:
        rows.append(("WARN", "env", "environment.kind is not set to local or cloud (the installer asks once): run %s, "
                                    "or set it by hand" % FIX_CONFIG))
    return rows


def models_rows(root, cfg, now):
    """Kiểm 5: the model table exists and is not older than tiers.max_age_days (no network, no update)."""
    if cfg is None or cfg.get("schema") != SCHEMA:
        return []
    rel = inside(root, get_in(cfg, "tiers", "table"), DEFAULT_MODELS)
    limit = number(get_in(cfg, "tiers", "max_age_days"), DEFAULT_MAX_AGE)
    shown = short(root, rel)
    if not os.path.isfile(rel):
        return [("WARN", "models", "model table %s not found: copy config/models.json of the plugin there, or run %s"
                 % (shown, FIX_CONFIG))]
    data = read_json(rel)
    stamp = parse_time(data.get("checked_at")) if isinstance(data, dict) else None
    if stamp is None:
        return [("WARN", "models", "model table %s has no readable checked_at (YYYY-MM-DD): the tier picker cannot say "
                                   "how old it is" % shown)]
    age = int((now - stamp) // 86400)
    if age > limit:
        return [("WARN", "models", "model table %s was checked %d days ago (limit %d): copy the table of the newest "
                                   "Q Kit release over it; nothing is fetched from the network"
                 % (shown, age, int(limit)))]
    return [("OK", "models", "model table %s checked %d day(s) ago (limit %d)" % (shown, max(age, 0), int(limit)))]


def task_rows(root, cfg, now):
    """Kiểm 7: files of the task folders over limits.start_file_kb; open or expired tasks waiting over 7 days."""
    if cfg is None or cfg.get("schema") != SCHEMA:
        return []
    folder = inside(root, get_in(cfg, "tasks", "dir"), DEFAULT_TASKS_DIR)
    if not os.path.isdir(folder) or os.path.islink(folder):
        return [("OK", "tasks", "no task folder yet (%s)" % short(root, folder))]
    limit = number(get_in(cfg, "limits", "start_file_kb"), DEFAULT_START_KB)
    big, waiting, count = [], [], 0
    for entry in sorted(os.listdir(folder)):
        task = os.path.join(folder, entry)
        if not os.path.isdir(task) or os.path.islink(task):
            continue
        count += 1
        for base, _dirs, files in os.walk(task):
            for name in files:
                path = os.path.join(base, name)
                if not os.path.islink(path) and os.path.getsize(path) > limit * 1024:
                    big.append("%s (%d KB)" % (short(root, path), (os.path.getsize(path) + 1023) // 1024))
        has = lambda n: os.path.isfile(os.path.join(task, n))   # noqa: E731 - local shorthand
        if has("RESULT.json") or has("STOP.json"):
            continue
        claim = read_json(os.path.join(task, "CLAIM.json")) if has("CLAIM.json") else None
        if isinstance(claim, dict):
            since = parse_time(claim.get("lease_until"))
            if since is None or since > now:
                continue                                       # held, not expired
        else:
            meta = read_json(os.path.join(task, "TASK.json")) if has("TASK.json") else None
            since = parse_time(meta.get("created_at")) if isinstance(meta, dict) else None
            if since is None and has("TASK.json"):
                since = os.path.getmtime(os.path.join(task, "TASK.json"))
        if since is not None and (now - since) / 86400.0 > MAX_WAITING_DAYS:
            waiting.append("%s (%d days)" % (entry, int((now - since) // 86400)))
    rows = []
    if big:
        rows.append(("WARN", "tasks", "%d task file(s) over %d KB: %s; keep the brief short and put detail in a "
                                      "result file" % (len(big), int(limit), names(big))))
    if waiting:
        rows.append(("WARN", "tasks", "%d task(s) waiting over %d days (open, or lease expired): %s; take over, "
                                      "release or cancel them" % (len(waiting), MAX_WAITING_DAYS, names(waiting))))
    return rows or [("OK", "tasks", "%d task folder(s): no file over %d KB, nothing waiting over %d days"
                     % (count, int(limit), MAX_WAITING_DAYS))]


def workflow_rows(root, now=None):
    now = time.time() if now is None else now
    cfg = workflow_config(root)
    rows = team_old_rows(root, cfg)
    rows.extend(schema_rows(cfg))
    rows.extend(models_rows(root, cfg, now))
    rows.extend(task_rows(root, cfg, now))
    return rows


def python_version(command):
    """(major, minor) of the Python that command starts, or None (not found, a store stub, no answer in 10 s)."""
    import subprocess
    try:
        proc = subprocess.run(list(command) + ["-c", "import sys; print('%d.%d' % sys.version_info[:2])"],
                              stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, timeout=10)
        major, _dot, minor = proc.stdout.decode("ascii", "replace").strip().partition(".")
        return (int(major), int(minor)) if proc.returncode == 0 else None
    except (OSError, ValueError, subprocess.SubprocessError):
        return None


def runtime_rows(which=None, probe=python_version, windows=None):
    """Kiểm 3: a Python 3.8+ the hooks can start (run-hook.sh order: $AI_SKILLS_PYTHON, python3, python, py -3);
    on Windows also bash (hooks run as bash run-hook.sh)."""
    import shutil
    which = which or shutil.which
    windows = (os.name == "nt") if windows is None else windows
    rows = []
    found = None
    env = os.environ.get("AI_SKILLS_PYTHON", "")
    candidates = ([("$AI_SKILLS_PYTHON", [env])] if env and os.path.isfile(env) else []) + \
        [("python3", ["python3"]), ("python", ["python"]), ("py -3", ["py", "-3"])]
    for label, command in candidates:
        if os.path.isfile(command[0]) or which(command[0]):
            version = probe(command)
            if version and version >= (3, 8):
                found = (label, version)
                break
    if found:
        rows.append(("OK", "runtime", "hooks start Python %d.%d through %s" % (found[1][0], found[1][1], found[0])))
    else:
        rows.append(("WARN", "runtime", "no Python 3.8+ that the hooks can start (tried python3, python, py -3): the "
                                        "reminders and the clear guard stay silent. Install Python 3.8+, or set "
                                        "AI_SKILLS_PYTHON to its file"))
    if windows:
        if which("bash"):
            rows.append(("OK", "bash", "bash found: the hooks (bash run-hook.sh) can start"))
        else:
            rows.append(("WARN", "bash", "bash not found on PATH: the hooks run as bash run-hook.sh and stay silent. "
                                         "Install Git for Windows (it brings bash) and start Claude Code again"))
    return rows


def market_path_rows(root):
    """Kiểm 4: a directory or file marketplace in a settings file points to a path that exists on this machine."""
    checked, missing = 0, []
    for path in settings_files(root):
        data = read_json(path)
        markets = data.get("extraKnownMarketplaces") if isinstance(data, dict) else None
        for name, entry in sorted(markets.items() if isinstance(markets, dict) else ()):
            source = entry.get("source") if isinstance(entry, dict) else None
            where = source.get("path") if isinstance(source, dict) and source.get("source") in ("directory", "file") \
                else None
            if not isinstance(where, str) or not where:
                continue
            checked += 1
            target = os.path.expandvars(os.path.expanduser(where))
            if not os.path.isabs(target):
                target = os.path.join(root, target)
            if not os.path.exists(target):
                missing.append("%s -> %s (%s)" % (name, where, short(root, path)))
    if missing:
        return [("WARN", "mkt-path", "marketplace path not found on this machine: %s; the plugin keys of that "
                                     "marketplace cannot load here (a cloud project or another machine?). Use the folder "
                                     "install (python3 tools/install/qkit_setup.py plan --target . --way folder) or fix "
                                     "the path" % names(missing))]
    return [("OK", "mkt-path", "%s" % ("%d marketplace path(s) exist" % checked if checked
                                      else "no directory / file marketplace in the settings files"))]


def qkb_rows(root, which=None, probe=python_version):
    """qkb_command of kb.config.json: its first word runs on this machine and the engine script it names exists."""
    import shutil
    which = which or shutil.which
    cfg = read_json(os.path.join(root, "kb.config.json"))
    command = cfg.get("qkb_command") if isinstance(cfg, dict) else None
    if not isinstance(command, str) or not command.split():
        return []
    words = command.split()
    head = [words[0]] + (["-3"] if words[0] == "py" and words[1:2] == ["-3"] else [])
    runs = (os.path.isfile(head[0]) or bool(which(head[0]))) and \
        (not re.match(r"(?i)^(python|python3|py)(\.exe)?$", os.path.basename(head[0])) or probe(head) is not None)
    script = next((w for w in words[1:] if w.endswith(".py")), None)
    problems = []
    if not runs:
        problems.append("'%s' does not start here (not on PATH, or a store stub: on Linux and in a cloud project it "
                        "is usually python3)" % words[0])
    if script and not os.path.isfile(os.path.join(root, *script.replace("\\", "/").split("/"))) \
            and not os.path.isfile(script):
        problems.append("the engine script %s is missing" % script)
    if problems:
        return [("WARN", "qkb-cmd", "qkb_command in kb.config.json: %s; edit the command, or run the q-kb setup "
                                    "again on this machine" % "; ".join(problems))]
    return [("OK", "qkb-cmd", "qkb_command starts here: %s" % command)]


# ---------------------------------------------------------------- checks

def check(root, plugin=None):
    """List of (state, name, text)."""
    rows = []
    v = sys.version_info
    rows.append(("OK" if v >= (3, 8) else "FAIL", "python",
                 "Python %d.%d.%d at %s" % (v[0], v[1], v[2], sys.executable or "?")))
    env = os.environ.get("AI_SKILLS_PYTHON", "")
    if env:
        rows.append(("OK" if os.path.isfile(env) else "FAIL", "launcher",
                     "AI_SKILLS_PYTHON %s" % ("names an existing file" if os.path.isfile(env)
                                              else "names no file: the hooks skip it")))
    marker = os.path.join(root, *MARKER.split("/"))
    if os.path.isfile(marker) and not os.path.islink(marker):
        when = time.strftime("%Y-%m-%d %H:%M", time.localtime(os.path.getmtime(marker)))
        rows.append(("WARN", "no-python",
                     "%s: a hook found no Python 3.8+ (last %s); hooks were silent and blocked nothing. Install Python "
                     "or set AI_SKILLS_PYTHON, then delete the file." % (MARKER, when)))
    else:
        rows.append(("OK", "no-python", "no marker: the hooks found Python when they last ran"))
    for rel in CONFIGS:
        path = os.path.join(root, *rel.split("/"))
        if not os.path.isfile(path):
            rows.append(("OK", "config", "%s: not present" % rel))
            continue
        try:
            with open(path, encoding="utf-8-sig") as handle:
                ok = isinstance(json.load(handle), dict)
        except (OSError, ValueError):
            ok = False
        rows.append(("OK" if ok else "FAIL", "config", "%s: %s" % (rel, "readable" if ok else "not valid JSON")))
    couplings = read_json(COUPLINGS)
    couplings = couplings if isinstance(couplings, dict) else {}
    rows.extend(install_rows(root, manifests(plugin), couplings))
    rows.extend(couple_rows(root, couplings))
    rows.extend(dup_rows(root, couplings, plugin))
    rows.extend(rename_rows(root))
    rows.extend(workflow_rows(root))
    rows.extend(runtime_rows())
    rows.extend(market_path_rows(root))
    rows.extend(qkb_rows(root))
    rows.extend(auto_rows(root))
    rows.extend(router_rows(root, plugin))
    return rows


def option(argv, name):
    if name not in argv:
        return None, None
    i = argv.index(name)
    if i + 1 >= len(argv):
        return None, "REFUSED: %s needs a folder." % name
    return argv[i + 1], None


def main(argv=None):
    argv = sys.argv[1:] if argv is None else argv
    root, error = option(argv, "--root")
    plugin, error2 = option(argv, "--plugin")
    if error or error2:
        sys.stdout.write((error or error2) + "\n")
        return 1
    root = os.path.abspath(root or os.getcwd())
    rows = check(root, plugin_folder(plugin))
    bad = sum(1 for r in rows if r[0] == "FAIL")
    warn = sum(1 for r in rows if r[0] == "WARN")
    result = "FAIL (%d)" % bad if bad else "WARN (%d)" % warn if warn else "OK"
    if "--json" in argv:
        sys.stdout.write(json.dumps({"rows": [{"state": s, "check": n, "text": t} for s, n, t in rows],
                                     "result": result}, ensure_ascii=False, indent=1) + "\n")
        return 1 if bad else 0
    for state, name, text in rows:
        sys.stdout.write("%-4s %-9s %s\n" % (state, name, text))
    sys.stdout.write("doctor: %s\n" % result)
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
