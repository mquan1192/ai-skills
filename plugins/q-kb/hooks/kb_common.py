"""kb_common.py - shared helpers of the kb hooks (kb_session, kb_route, kb_guard) and of scripts/kb_scope.py.

Standard library only, offline, no model calls. Callers catch every error and exit 0 (a hook never breaks a session).
Fixed text comes from the string tables in i18n/ (fallback vi -> en -> ja).

Budget (checked by the tests):
  SessionStart       one line, at most 200 characters; nothing to report -> no output
  per prompt / tool  at most 160 characters; each kind of note at most once per session

Writes only inside the project's .qkb/local/ folder: the per-session note state (hook-state.json, last 50
sessions), the broken-link baseline and, in observe mode, a log of what would have been shown. The log keeps
hook name, event, rule codes and the note text (built from counts, versions and scope names); never prompt
text, tool input or output, or KB content.
A path in .qkb/local/ is used only when it resolves to itself inside the project: a symbolic link or junction
anywhere on the way (.qkb, local, the file) -> nothing is read or written there. Files are written through a
temporary file in the same folder and os.replace, never through an existing link.
Values read from kb.config.json are checked: the version file must be inside the project and its first line
must look like a version; list settings must be lists; ID patterns are limited in length.
"""
import datetime
import json
import os
import re
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)               # plugin root, or .qkb/engine/ in a project
LIB = os.path.join(ROOT, "lib")
if LIB not in sys.path:
    sys.path.insert(0, LIB)

try:                                       # missing or broken lib/ -> the hooks stay silent (see run_main)
    from aiskills import config as aconfig  # noqa: E402
    from aiskills import i18n as ai18n  # noqa: E402
except Exception:  # noqa: BLE001
    aconfig = ai18n = None

CONFIG_FILE = "kb.config.json"
STATE_DIR = ".qkb"
MODES = ("on", "observe", "off")
LIMIT_SESSION = 200
LIMIT_NOTE = 160
KEEP_SESSIONS = 50
VERSION_RE = re.compile(r"^[\w.+-]{1,32}$")
MAX_PATTERN = 200                          # characters of one ID pattern from kb.config.json
MAX_PATTERNS = 50
MAX_MATCH_TEXT = 4000                      # characters of the prompt the patterns look at
KB_DEFAULTS = {
    "kb_root": "kb",
    "projects_root": "projects",
    "qkb_command": "python -E -s -B .qkb/engine/scripts/qkb.py",
    "work_folder": ".qkb/work",
    "requests_folder": ".qkb/work/requests",
    "request_prefixes": ["REQ-"],
    "version_file": "kb/VERSION",
    "default_scope": "all",
    "manager_folder": "",
}
HOOK_DEFAULTS = {
    "mode": "on",                # on: show notes | observe: log only | off: nothing
    "route": True,               # UserPromptSubmit note for project questions
    "route_keywords": [],        # extra words that mark a project question
    "route_id_patterns": [],     # extra ID regexes (document IDs, file-name forms)
    "route_min_chars": 8,        # shorter prompts are ignored
    "scan_limit": 3000,          # max source entries looked at per session start
}


def project_root(argv=None):
    """--root <dir> (tests) > CLAUDE_PROJECT_DIR > current directory."""
    argv = sys.argv[1:] if argv is None else argv
    if "--root" in argv:
        i = argv.index("--root")
        if i + 1 < len(argv):
            return os.path.abspath(argv[i + 1])
    return os.path.abspath(os.environ.get("CLAUDE_PROJECT_DIR") or os.getcwd())


def read_stdin():
    try:
        raw = sys.stdin.buffer.read().decode("utf-8", "replace").strip("﻿ \r\n\t")
        data = json.loads(raw) if raw else {}
        return data if isinstance(data, dict) else {}
    except Exception:
        return {}


def load(root):
    """Merged kb configuration (dict), or None when the project has no .qkb/ or no kb.config.json.

    Old keys of v1 still work: languages.reply -> language, manager.solo -> mode."""
    if not os.path.isdir(os.path.join(root, STATE_DIR)) or not os.path.isfile(os.path.join(root, CONFIG_FILE)):
        return None
    cfg = aconfig.load(root, CONFIG_FILE, defaults=KB_DEFAULTS)
    values = dict(cfg.values)
    raw, _err = aconfig.read_json(os.path.join(root, CONFIG_FILE))
    raw = raw or {}
    languages = raw.get("languages")
    if cfg.sources.get("language") == "default" and isinstance(languages, dict):
        reply = languages.get("reply")
        if aconfig.valid("language", reply):
            values["language"] = reply
    manager = raw.get("manager")
    if cfg.sources.get("mode") == "default" and isinstance(manager, dict):
        values["mode"] = "solo" if manager.get("solo") is True else "team"
    return values


def hooks_cfg(cfg):
    out = dict(HOOK_DEFAULTS)
    user = (cfg or {}).get("hooks")
    if isinstance(user, dict):
        out.update((k, v) for k, v in user.items() if k in HOOK_DEFAULTS)
    if out["mode"] not in MODES:
        out["mode"] = "on"
    return out


def strings(cfg, text=None):
    language = aconfig.resolve_language((cfg or {}).get("language"), text)
    return ai18n.Strings([os.path.join(ROOT, "i18n")], language)


def is_manager(root):
    """True when this checkout is marked as the KB manager (team mode): .qkb/local/kb-manager.json."""
    return os.path.isfile(os.path.join(root, STATE_DIR, "local", "kb-manager.json"))


def manager_folder(root, cfg):
    """Absolute path of manager_folder (team mode, K-5), or None for the whole checkout: no value, "" or ".", or a
    value that is not a plain folder inside the project (see inside) - then 3.1.0 behaviour is kept."""
    value = (cfg or {}).get("manager_folder")
    if not isinstance(value, str) or not [p for p in value.replace("\\", "/").split("/") if p not in ("", ".")]:
        return None
    return inside(root, value)


def in_folder(path, folder):
    try:
        here = os.path.normcase(os.path.realpath(path))
    except (OSError, ValueError):
        return False
    want = os.path.normcase(folder)
    return here == want or here.startswith(want.rstrip(os.sep) + os.sep)


def can_write(root, cfg, cwd=None):
    """solo: always; team: only on the manager's checkout and, when manager_folder is set, only for a session that
    works in that folder (cwd from the hook input, else the current directory; K-5)."""
    if (cfg or {}).get("mode") != "team":
        return True
    if not is_manager(root):
        return False
    folder = manager_folder(root, cfg)
    return folder is None or in_folder(cwd if isinstance(cwd, str) and cwd else os.getcwd(), folder)


def rel(root, path):
    """Repository-relative POSIX path, or None when outside the root."""
    if not path:
        return None
    p = path if os.path.isabs(path) else os.path.join(root, path)
    try:
        r = os.path.relpath(os.path.normpath(p), root).replace("\\", "/")
    except ValueError:
        return None
    return None if r == ".." or r.startswith("../") else ("" if r == "." else r)


def under(path_rel, prefix):
    prefix = str(prefix).replace("\\", "/").strip("/")
    return path_rel is not None and prefix != "" and (path_rel == prefix or path_rel.startswith(prefix + "/"))


def clip(text, limit):
    text = " ".join(str(text).split())
    return text if len(text) <= limit else text[:limit - 1].rstrip() + "…"


def inside(root, rel):
    """Absolute path of rel ("/" separators) when it resolves to itself below root (no link or junction on the
    way, no "..", not absolute), else None."""
    parts = [p for p in str(rel).replace("\\", "/").split("/") if p not in ("", ".")]
    if not parts or ".." in parts or os.path.isabs(str(rel)) or re.match(r"^[A-Za-z]:", str(rel)):
        return None
    try:
        base = os.path.realpath(root)
        want = os.path.join(base, *parts)
        cur = base
        for part in parts:
            cur = os.path.join(cur, part)
            if os.path.islink(cur):
                return None
        if os.path.normcase(os.path.realpath(want)) != os.path.normcase(want):
            return None
        return want
    except (OSError, ValueError):
        return None


def state_path(root, name):
    """Path of .qkb/local/<name> when it is safe to use (see inside), else None."""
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
        if os.path.islink(path) or os.path.islink(folder):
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


def write_json(path, data):
    try:
        return write_text(path, json.dumps(data, ensure_ascii=False))
    except Exception:
        return False


def first_time(root, session_id, kind):
    """True the first time a kind of note comes up in a session (state kept for the last 50 sessions).
    No session id -> True (cannot tell; the caller's own limits still apply)."""
    sid = str(session_id or "")[:80]
    if not sid:
        return True
    path = state_path(root, "hook-state.json")
    if not path:                               # .qkb/local is a link or leaves the project: no note at all
        return False
    state = read_json(path)
    sessions = state.get("sessions") if isinstance(state.get("sessions"), list) else []
    entry = next((s for s in sessions if isinstance(s, dict) and s.get("id") == sid), None)
    if entry is None:
        entry = {"id": sid, "kinds": []}
        sessions.append(entry)
    kinds = entry.get("kinds") if isinstance(entry.get("kinds"), list) else []
    if kind in kinds:
        return False
    entry["kinds"] = kinds + [kind]
    return write_json(path, {"sessions": sessions[-KEEP_SESSIONS:]})   # not saved -> no note (never every turn)


def emit(root, hcfg, event, hook, model_line=None, user_line=None, codes=()):
    """on: print the hook JSON; observe: log what would be shown; off: nothing."""
    if hcfg["mode"] == "off" or not (model_line or user_line):
        return
    limit = LIMIT_SESSION if event == "SessionStart" else LIMIT_NOTE
    model_line = clip(model_line, limit) if model_line else None
    user_line = clip(user_line, limit) if user_line else None
    if hcfg["mode"] == "observe":
        log(root, {"hook": hook, "event": event, "codes": list(codes), "would_show": user_line or "",
                   "would_tell_model": model_line or ""})
        return
    payload = {}
    if user_line:
        payload["systemMessage"] = user_line
    if model_line and event in ("SessionStart", "UserPromptSubmit", "PreToolUse", "PostToolUse"):
        payload["hookSpecificOutput"] = {"hookEventName": event, "additionalContext": model_line}
    if payload:
        sys.stdout.write(json.dumps(payload, ensure_ascii=False))


def log(root, entry):
    """Append one line to .qkb/local/hook-observe/<date>.jsonl (rewritten through a temporary file; never
    through a link)."""
    try:
        path = state_path(root, "hook-observe/" + datetime.date.today().isoformat() + ".jsonl")
        if not path:
            return
        line = dict({"at": time.strftime("%Y-%m-%dT%H:%M:%S", time.localtime())}, **entry)
        old = ""
        if os.path.isfile(path) and os.path.getsize(path) < 1024 * 1024:
            with open(path, encoding="utf-8") as f:
                old = f.read()
        write_text(path, old + json.dumps(line, ensure_ascii=False) + "\n")
    except Exception:
        pass


def kb_version(root, cfg):
    """First line of the version file when the file is inside the project and the line looks like a version
    (letters, digits, . _ + -; at most 32 characters), else "?"."""
    try:
        path = inside(root, str(cfg.get("version_file") or "kb/VERSION"))
        if not path:
            return "?"
        with open(path, encoding="utf-8") as f:
            value = f.readline(200).strip()
        return value if VERSION_RE.match(value) else "?"
    except Exception:
        return "?"


def index_state(root, cfg, budget_s=0.8):
    """('MISSING', 0) without an index; ('CURRENT' | 'STALE', files newer than the last index run); None when unsure.
    Reads the meta value 'last_indexed' of .qkb/cache/index.sqlite3 read-only and compares KB file times."""
    import sqlite3
    db = os.path.join(root, STATE_DIR, "cache", "index.sqlite3")
    if not os.path.isfile(db):
        return ("MISSING", 0)
    try:
        import pathlib
        con = sqlite3.connect(pathlib.Path(db).resolve().as_uri() + "?mode=ro", uri=True, timeout=0.5)
        try:
            row = con.execute("SELECT value FROM meta WHERE key='last_indexed'").fetchone()
        finally:
            con.close()
        stamp = datetime.datetime.fromisoformat(row[0]).timestamp() if row and row[0] else None
    except Exception:
        return None
    if stamp is None:
        return None
    kb_root = os.path.join(root, str(cfg.get("kb_root") or "kb"))
    newer, deadline = 0, time.monotonic() + budget_s
    for folder, dirs, names in os.walk(kb_root):
        dirs[:] = [d for d in dirs if not d.startswith(".")]
        for name in names:
            try:
                if os.path.getmtime(os.path.join(folder, name)) > stamp + 1:
                    newer += 1
            except OSError:
                continue
        if time.monotonic() > deadline:
            return None
    return ("STALE" if newer else "CURRENT"), newer


def saved_scope(root):
    value = read_json(state_path(root, "scope.json")).get("scope")
    return value if isinstance(value, str) and value else None


def project_scopes(cfg):
    scopes = (cfg or {}).get("project_scopes") or {}
    if not isinstance(scopes, dict):
        return {}
    return dict((k, v) for k, v in scopes.items() if not str(k).startswith("_") and isinstance(v, list))


def str_list(value):
    """The strings of a list setting; anything else (a single string included) -> []."""
    return [v for v in value if isinstance(v, str)] if isinstance(value, list) else []


def compile_patterns(patterns):
    """Compiled ID patterns of a list setting: at most 50, each at most 200 characters; bad ones are left out."""
    out = []
    for p in str_list(patterns)[:MAX_PATTERNS]:
        if not p or len(p) > MAX_PATTERN:
            continue
        try:
            out.append(re.compile(r"(?<![\w-])" + p + r"(?![\w])"))
        except (re.error, TypeError):
            continue
    return out


def run_main(main):
    """Run a hook main(argv); any error, or no shared core in lib/ -> silent exit 0."""
    try:
        if aconfig is not None and ai18n is not None:
            main(sys.argv[1:])
    except Exception:  # noqa: BLE001 - a hook never breaks the session
        pass
    sys.exit(0)
