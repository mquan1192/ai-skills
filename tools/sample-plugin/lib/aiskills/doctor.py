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
  config      which project configs exist (.workflow/workflow.config.json, .ai-skills.json)
  install     each folder install of the project (<state folder>/install-record.json) against the plugin's
              MANIFEST.json: version older or newer than the plugin, installed files that are missing
  copies      installed scripts (.py, .sh) still exactly as the installer wrote them but different from every file
              of the plugin version at hand: they are copies of an older version (run setup/install.py again)
  couple      the soft links between plugins (couplings.json next to this file): which ones are in effect in this
              project, and what each skill does when the other plugin is missing (INFO lines)
The plugin folder is the one this file sits in (<plugin>/lib/aiskills/), or --plugin. Plugins next to it (the
same marketplace folder) are compared too. Without a MANIFEST.json the install and copies checks say so and pass.
Read-only: deletes nothing (remove the marker yourself after fixing Python). Standard library only, no network.
"""
import json
import os
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
MARKER = ".workflow/local/no-python"
CONFIGS = (".workflow/workflow.config.json", ".ai-skills.json")
RECORD = "install-record.json"
COUPLINGS = os.path.join(HERE, "couplings.json")
SCRIPT_SUFFIXES = (".py", ".sh")
TEXT_SUFFIXES = (".md", ".txt", ".json", ".jsonl", ".py", ".sh", ".ps1", ".psm1", ".bat", ".cmd", ".css", ".scss",
                 ".html", ".htm", ".js", ".mjs", ".cjs", ".ts", ".tsx", ".jsx", ".vue", ".svg", ".xml", ".yml",
                 ".yaml", ".toml", ".ini", ".cfg", ".csv", ".tsv", ".sql", ".rst")
SHOW = 3          # file names printed per row at most; the rest is counted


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
    """{plugin name: how it was found} from enabledPlugins, folder installs and install records."""
    out = {}
    plugins = couplings.get("plugins") or {}
    for path in settings_files(root):
        data = read_json(path)
        enabled = data.get("enabledPlugins") if isinstance(data, dict) else None
        if not isinstance(enabled, dict):
            continue
        for key, on in enabled.items():
            name = str(key).split("@")[0]
            if on is True and name in plugins:
                out.setdefault(name, "plugin enabled")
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
