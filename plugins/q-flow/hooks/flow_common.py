"""flow_common.py - shared helpers of the flow hooks (flow_context.py, flow_turnlog.py).

Standard library only, offline, no model calls. Callers catch every error and exit 0 (a hook never breaks a session).
Fixed text comes from the string tables in i18n/ (fallback vi -> en -> ja).

Project root: --root <dir> (tests), else the first folder, from $CLAUDE_PROJECT_DIR (or the hook's "cwd", or the
current folder) upwards, that holds .workflow/workflow.config.json. No such folder -> the hooks do nothing.

Writes only inside the project: .workflow/local/ (per-session note state, last 50 sessions) and, for the turn log,
the folder named by paths.process_log. A path is used only when it resolves to itself inside the project: a
symbolic link or junction anywhere on the way -> nothing is read or written there. State files are written through
a temporary file in the same folder and os.replace, never through an existing link.

Where the files sit: in the plugin (hooks/ next to lib/ and i18n/) or in a project (.workflow/hooks/ with lib/
and i18n/ inside it). Both places are looked up.
"""
import json
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
for _lib in (os.path.join(ROOT, "lib"), os.path.join(HERE, "lib")):
    if os.path.isdir(_lib) and _lib not in sys.path:
        sys.path.insert(0, _lib)

try:                                       # missing or broken lib/ -> the hooks stay silent (see run_main)
    from aiskills import config as aconfig  # noqa: E402
    from aiskills import i18n as ai18n  # noqa: E402
except Exception:  # noqa: BLE001
    aconfig = ai18n = None

STATE_DIR = ".workflow"
CONFIG_FILE = STATE_DIR + "/workflow.config.json"
LIMIT_NOTE = 160
KEEP_SESSIONS = 50
SESSION_RE = re.compile(r"^[A-Za-z0-9_-]{1,80}$")
DEFAULTS = {
    "paths": {"process_log": ".workflow/log"},
    "context": {"enabled": True, "warn_tokens": 200000, "strong_tokens": 500000, "window_tokens": 0,
                "warn_percent": 0, "strong_percent": 0},
    "clearguard": {"enabled": False},
    "turnlog": {"enabled": False},
    "donewatch": {"enabled": False},
}


def has_config(folder):
    return bool(folder) and os.path.isfile(os.path.join(folder, *CONFIG_FILE.split("/")))


def find_root(start):
    """The first folder from start upwards that holds .workflow/workflow.config.json, else ''."""
    try:
        d = os.path.abspath(start)
    except (TypeError, ValueError):
        return ""
    while True:
        if has_config(d):
            return d
        parent = os.path.dirname(d)
        if not parent or parent == d:
            return ""
        d = parent


def project_root(argv, data):
    """--root <dir> (tests) > $CLAUDE_PROJECT_DIR > the hook's cwd > the current folder, each looked up upwards."""
    if "--root" in argv:
        i = argv.index("--root")
        if i + 1 < len(argv):
            root = os.path.abspath(argv[i + 1])
            return root if has_config(root) else ""
    cwd = data.get("cwd") if isinstance(data, dict) else None
    for start in (os.environ.get("CLAUDE_PROJECT_DIR"), cwd if isinstance(cwd, str) else None, os.getcwd()):
        if start and os.path.isdir(start):
            root = find_root(start)
            if root:
                return root
    return ""


def read_stdin():
    try:
        raw = sys.stdin.buffer.read().decode("utf-8", "replace").strip("﻿ \r\n\t")
        data = json.loads(raw) if raw else {}
        return data if isinstance(data, dict) else {}
    except Exception:
        return {}


MULTI_MODES = ("multi", "team")             # schema 3 value, then the schema 1 / 2 value (read-back: drop at the next MAJOR)


def is_multi(cfg):
    """True for a project with several sessions: mode multi (schema 3) or the old value team (schema 1 / 2)."""
    return isinstance(cfg, dict) and cfg.get("mode") in MULTI_MODES


def load(root):
    """Merged flow configuration (dict) or None when the project has no .workflow/workflow.config.json.
    Common keys (mode, language, approver) come from the file, then .qkit.json, then the defaults."""
    if not has_config(root):
        return None
    cfg = aconfig.load(root, CONFIG_FILE)
    values = dict(cfg.values)
    if cfg.sources.get("mode") == "default" and str(values.get("schema")) == "1":
        # a schema 1 file (version 1 layout) without mode was a team project: the scripts read it the same way
        values["mode"] = "multi"
    for key, default in DEFAULTS.items():
        user = values.get(key)
        merged = dict(default)
        if isinstance(user, dict):
            merged.update(user)
        values[key] = merged
    return values


def number(value, default):
    return value if isinstance(value, int) and not isinstance(value, bool) and value > 0 else default


def strings(cfg, text=None):
    language = aconfig.resolve_language((cfg or {}).get("language"), text)
    folders = [f for f in (os.path.join(HERE, "i18n"), os.path.join(ROOT, "i18n")) if os.path.isdir(f)]
    return ai18n.Strings(folders, language)


def clip(text, limit):
    text = " ".join(str(text).split())
    return text if len(text) <= limit else text[:limit - 1].rstrip() + "…"


def inside(root, rel):
    """Absolute path of rel ("/" separators) when it resolves to itself below root (no link or junction on the
    way, no "..", not absolute), else None."""
    rel = str(rel)
    parts = [p for p in rel.replace("\\", "/").split("/") if p not in ("", ".")]
    if not parts or ".." in parts or os.path.isabs(rel) or re.match(r"^[A-Za-z]:", rel) or rel.startswith(("/", "\\")):
        return None
    try:
        base = os.path.realpath(root)
        want = os.path.join(base, *parts)
        cur = base
        for part in parts:
            cur = os.path.join(cur, part)
            if os.path.islink(cur) or is_junction(cur):
                return None
        if os.path.normcase(os.path.realpath(want)) != os.path.normcase(want):
            return None
        return want
    except (OSError, ValueError):
        return None


def is_junction(path):
    check = getattr(os.path, "isjunction", None)
    try:
        return bool(check(path)) if check else False
    except OSError:
        return True


def state_path(root, name):
    """Path of .workflow/local/<name> when it is safe to use (see inside), else None."""
    return inside(root, "%s/local/%s" % (STATE_DIR, name))


def read_json(path):
    if not path:
        return {}
    try:
        with open(path, encoding="utf-8") as handle:
            data = json.load(handle)
        return data if isinstance(data, dict) else {}
    except Exception:
        return {}


def write_text(path, text):
    """Write text through a temporary file in the same folder and os.replace; an existing link at path or at its
    folder -> False, nothing written. Errors -> False."""
    if not path:
        return False
    tmp = None
    try:
        folder = os.path.dirname(path)
        os.makedirs(folder, exist_ok=True)
        if os.path.islink(path) or os.path.islink(folder) or is_junction(folder):
            return False
        import tempfile   # only when a state file is written (keeps the hook start fast)
        fd, tmp = tempfile.mkstemp(prefix=".tmp-", dir=folder)
        with os.fdopen(fd, "w", encoding="utf-8", newline="\n") as handle:
            handle.write(text)
        os.replace(tmp, path)
        tmp = None
        return True
    except Exception:
        return False
    finally:
        if tmp:
            try:
                os.remove(tmp)
            except OSError:
                pass


def first_time(root, session_id, kind):
    """True the first time a kind of note comes up in a session (state kept for the last 50 sessions).
    No usable session id, or no safe place for the state -> False (a note is never repeated every turn)."""
    sid = str(session_id or "")
    if not SESSION_RE.match(sid):
        return False
    path = state_path(root, "hook-state.json")
    if not path:
        return False
    state = read_json(path)
    sessions = state.get("sessions") if isinstance(state.get("sessions"), list) else []
    sessions = [s for s in sessions if isinstance(s, dict)]
    entry = next((s for s in sessions if s.get("id") == sid), None)
    if entry is None:
        entry = {"id": sid, "kinds": []}
        sessions.append(entry)
    kinds = entry.get("kinds") if isinstance(entry.get("kinds"), list) else []
    if kind in kinds:
        return False
    entry["kinds"] = kinds + [kind]
    try:
        text = json.dumps({"sessions": sessions[-KEEP_SESSIONS:]}, ensure_ascii=False)
    except Exception:
        return False
    return write_text(path, text)               # not saved -> no note (never every turn)


def emit_context(event, line):
    """Print the hook JSON that adds one line to the model context."""
    if not line:
        return
    payload = {"hookSpecificOutput": {"hookEventName": event, "additionalContext": clip(line, LIMIT_NOTE)}}
    sys.stdout.write(json.dumps(payload, ensure_ascii=False))


def run_main(main):
    """Run a hook main(argv); any error, or no shared core in lib/ -> silent exit 0."""
    try:
        if aconfig is not None and ai18n is not None:
            main(sys.argv[1:])
    except BaseException:  # noqa: BLE001 - a hook never breaks the session
        pass
    try:
        sys.stdout.flush()
    except BaseException:  # noqa: BLE001
        pass
    sys.exit(0)
