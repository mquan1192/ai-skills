"""auto.py - one quiet reminder line per turn that names the right /plugin:skill.

Hook use (3.0: the q-core plugin is the router, one process per event for all plugins):
  python -I -B <q-core>/lib/aiskills/auto.py hook --plugin q-core [--root <project>]       (stdin: hook JSON)
  python -I -B <plugin>/lib/aiskills/auto.py hook --plugin <plugin> --register             (3.x plugins, SessionStart only)
  --register records the plugin as present for this session and exits without output and without a decision.
  4.0: the plugins no longer run it; the router reads the plugins that are on (enabledPlugins in the user, project
  and local settings, the nearest scope wins; folder installs by .qkb/.workflow/.design/.writing-style/install-record.json).
  Without --register any plugin may still decide (2.x layout: one command per plugin and event, see below).
Commands (print a table, or JSON with --json; --scope defaults to user):
  auto.py status [--json] [--root <project>]
  auto.py go-verify [--failed N]  hooks/run-hook.sh only: check go/bin/q.exe (SHA-256 + selftest) before the Go router
                                  answers; writes go/bin/q.exe.ok or q.exe.bad, prints nothing (gorouter.py)
  auto.py selftest [--json]       one hook run in a temporary state folder: exit 0 and "selftest: OK <ms>" when the
                                  router path works (read input, record state, one line, a repeat stays silent)
  auto.py on  <key | all> [--scope user|project] [--json] [--root <project>]
  auto.py off <key | all> [--scope user|project] [--json] [--root <project>]

Nine items (key, number = priority; the smallest number wins when several match, one line per turn at most):
  1 kb-first  2 debug  3 writing-prompt  4 figure  5 review  6 writing-file  7 code-check  8 kb-fresh  9 context
Switches: ~/.claude/qkit.auto.json (user) and <project>/.claude/qkit.auto.json (project); before 3.1.0 the name was
ai-skills.auto.json: it is read while the new file is missing, on / off write the new file. A missing file,
a missing key or a broken file counts as on; an item runs only when no scope says false ("off wins").
State: <claude home>/qkit/state/<hash of project path>.json, last 50 sessions; it holds item keys, times,
session ids, the plugin names present and the turn counters, never a prompt. The claude home is
$CLAUDE_CONFIG_DIR or ~/.claude.
The router (or, in the 2.x layout, each plugin) takes a lock file per event (O_CREAT | O_EXCL, named by session and
event hash) before it decides: a second process for the same event (an old plugin next to q-core, or q-core
enabled in two scopes) exits 0 without output. The decision looks at all items of the plugins present (the router
records them at SessionStart; a 3.x plugin may still record itself with --register).
Silent (exit 0, no output) when: enabled is false or the item is off; the session is a sub-agent (agent_type /
agent_id in the input); the plugin or file the item needs is missing; nothing matches; the item was already said in
this turn; any error; or more than 2 seconds passed (AI_SKILLS_AUTO_TIMEOUT overrides, for tests). The one
exception to the first rule is a request in the prompt to see or change the auto switches: it always gets its line.
Items 6 and 7 (a written file) are said once per write; 3.1.0 said them again at the next prompt (K-7, 4.0.0).
Items 3 and 6 follow <project>/.writing-style/style.config.json when it exists (K-9, 4.0.0; config.load_style):
enabled, skill_name (said instead of /q-write:edit), prompt_reminder.enabled / keywords (extra words of the write
group), file_reminder.enabled / extensions / output_dirs. The switch files still win ("off wins").
Never blocks a tool, never calls the network or a model, never prints or stores the prompt.
Standard library only, Python 3.8+. Test: tools/tests/test_auto.py.
"""
import argparse
import datetime
import hashlib
import json
import os
import re
import stat
import sys
import tempfile
import threading
import time
import unicodedata

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.dirname(HERE))
from aiskills import config as aconfig  # noqa: E402 - sibling module, shared/ and lib/ alike
from aiskills import auto_chain  # noqa: E402 - the 10-step design chain

RULES_FILE = os.path.join(HERE, "auto.rules.json")
SWITCH_FILE = "qkit.auto.json"
OLD_SWITCH_FILE = "ai-skills.auto.json"    # name before 3.1.0
TIMEOUT = 2.0
KEEP_SESSIONS = 50
MAX_LINE = 200
INSTALL_RECORD = "install-record.json"
FOLDER_STATES = ((".qkb", "q-kb"), (".workflow", "q-flow"), (".design", "q-design"), (".writing-style", "q-write"))
LOCK_TTL = 10.0
SCOPES = ("user", "project")
ROUTER = "q-core"                   # the plugin whose hooks.json runs this file for every event (3.0)
EVENTS = ("SessionStart", "UserPromptSubmit", "PostToolUse", "PostToolUseFailure")
EDIT_TOOLS = ("Write", "Edit", "MultiEdit", "NotebookEdit")
SHELL_TOOLS = ("Bash", "PowerShell")
FRESH_SECONDS = 300
MAX_COMMAND = 20000
MAX_MATCH_TEXT = 4000
TAIL_BYTES = 262144

# (number, key, plugin that must be present or None, needs kb.config.json)
ITEMS = [
    (1, "kb-first", "q-kb", True),
    (2, "debug", "q-code", False),
    (3, "writing-prompt", "q-write", False),
    (4, "figure", "q-design", False),
    (5, "review", "q-review", False),
    (6, "writing-file", "q-write", False),
    (7, "code-check", "q-code", False),
    (8, "kb-fresh", "q-kb", True),
    (9, "context", "q-flow", False),
]
KEYS = [item[1] for item in ITEMS]
NUMBER = dict((item[1], item[0]) for item in ITEMS)
CLEARED_BY_SKILL = {
    "writing-file": ("q-write:edit", "check"),
    "code-check": ("q-code:change", "change"),
}
_CJK = re.compile("[぀-ヿ㐀-鿿ｦ-ﾟ]")
_RULES = {}


# ---------------------------------------------------------------- small helpers

def norm(text):
    return unicodedata.normalize("NFC", text).casefold()


def sha(text):
    return hashlib.sha256(text.encode("utf-8", "replace")).hexdigest()


def rules():
    if not _RULES:
        with open(RULES_FILE, "rb") as handle:
            _RULES.update(json.loads(handle.read().decode("utf-8")))
    return _RULES


def claude_home():
    return os.environ.get("CLAUDE_CONFIG_DIR") or os.path.join(os.path.expanduser("~"), ".claude")


def state_folder():
    # AI_SKILLS_STATE_DIR (same variable as the 2.2 hooks) keeps eval and test runs out of the real Claude home
    return os.environ.get("AI_SKILLS_STATE_DIR") or os.path.join(claude_home(), "qkit", "state")


def switch_path(scope, project):
    """The switch file of a scope: where on / off write."""
    if scope == "user":
        return os.path.join(claude_home(), SWITCH_FILE)
    return os.path.join(project, ".claude", SWITCH_FILE)


def switch_source(scope, project):
    """The switch file to read: the old name while the new file is missing."""
    path = switch_path(scope, project)
    old = os.path.join(os.path.dirname(path), OLD_SWITCH_FILE)
    return old if not os.path.isfile(path) and os.path.isfile(old) else path


def keyword_pattern(keyword):
    k = norm(keyword).strip()
    if not k:
        return None
    if _CJK.search(k):
        return re.compile(re.escape(k))
    body = r"\s+".join(re.escape(part) for part in k.split())
    return re.compile(r"(?<![\w-])" + body + r"(?![\w-])")


def has_word(text, words):
    low = norm(text)
    for word in words:
        pattern = keyword_pattern(word) if isinstance(word, str) else None
        if pattern and pattern.search(low):
            return True
    return False


def ext_of(path):
    return os.path.splitext(str(path))[1].lower()


def utc(ts):
    return datetime.datetime.fromtimestamp(ts).astimezone().isoformat(timespec="seconds")


# ---------------------------------------------------------------- switches

def read_switch(path):
    """(dict, warning). A missing file -> ({}, None); a broken file -> ({}, text): both count as 'all on'."""
    data, reason = aconfig.read_json(path)
    if data is None:
        return {}, reason
    return data, None


def effective(project):
    """{'enabled', 'session_line', 'items': {key: (on, decided_by)}, 'warnings': [..], 'paths': {scope: path}}.
    The off-wins rule: an item runs only when no scope holds false for it."""
    found, warnings, paths = {}, [], {}
    for scope in SCOPES:
        paths[scope] = switch_source(scope, project)
        data, warn = read_switch(paths[scope])
        found[scope] = data
        if warn:
            warnings.append("%s: %s" % (scope, warn))

    def off_scopes(getter):
        return [s for s in SCOPES if getter(found[s]) is False]

    enabled_off = off_scopes(lambda d: d.get("enabled"))
    line_off = off_scopes(lambda d: d.get("session_line"))
    chains = off_scopes(lambda d: d["chains"].get("design") if isinstance(d.get("chains"), dict) else None)
    items = {}
    for key in KEYS:
        def getter(d, key=key):
            sub = d.get("items")
            return sub.get(key) if isinstance(sub, dict) else None
        offs = off_scopes(getter)
        if offs:
            items[key] = (False, "+".join(offs))
        else:
            ons = [s for s in SCOPES if getter(found[s]) is True]
            items[key] = (True, "+".join(ons) if ons else "default")
    return {"enabled": not enabled_off, "enabled_by": "+".join(enabled_off) or "default",
            "session_line": not line_off, "chains": {"design": not chains}, "items": items, "warnings": warnings, "paths": paths}


def atomic_write(path, text):
    folder = os.path.dirname(path)
    os.makedirs(folder, exist_ok=True)
    handle, tmp = tempfile.mkstemp(dir=folder, prefix=".auto-", suffix=".tmp")
    try:
        with os.fdopen(handle, "wb") as stream:
            stream.write(text.encode("utf-8"))
        os.replace(tmp, path)
    except BaseException:
        try:
            os.unlink(tmp)
        except OSError:
            pass
        raise


# ---------------------------------------------------------------- state and locks

class Unsafe(Exception):
    pass


def check_folder(path):
    info = os.lstat(path)
    if stat.S_ISLNK(info.st_mode) or not stat.S_ISDIR(info.st_mode):
        raise Unsafe("not a real folder")
    getuid = getattr(os, "getuid", None)
    if getuid and info.st_uid != getuid():
        raise Unsafe("owned by another user")


def ensure_folder(path):
    os.makedirs(path, mode=0o700, exist_ok=True)
    check_folder(path)


class Store(object):
    """Per-project state file with the last KEEP_SESSIONS sessions; read-modify-write under a short mutex."""

    def __init__(self, project, folder=None):
        self.folder = folder or state_folder()
        self.path = os.path.join(self.folder, sha(os.path.abspath(project))[:16] + ".json")
        self.mutex = self.path + ".mutex"

    def read(self):
        try:
            if os.path.islink(self.path):
                return {}
            with open(self.path, "rb") as handle:
                data = json.loads(handle.read().decode("utf-8"))
            return data if isinstance(data, dict) and isinstance(data.get("sessions"), dict) else {}
        except (OSError, ValueError):
            return {}

    def session(self, sid):
        entry = self.read().get("sessions", {}).get(sid)
        return entry if isinstance(entry, dict) else {}

    def _lock(self):
        deadline = time.time() + 0.6
        while time.time() < deadline:
            try:
                fd = os.open(self.mutex, os.O_CREAT | os.O_EXCL | os.O_WRONLY, 0o600)
                os.close(fd)
                return True
            except FileExistsError:
                try:
                    if time.time() - os.path.getmtime(self.mutex) > 5:
                        os.unlink(self.mutex)
                        continue
                except OSError:
                    pass
                time.sleep(0.02)
            except OSError:
                return False
        return False

    def update(self, sid, fn):
        """Run fn(entry) on the session entry under the mutex and save; False when it could not be saved."""
        try:
            ensure_folder(self.folder)
        except (Unsafe, OSError):
            return False
        if not self._lock():
            return False
        try:
            data = self.read() or {}
            sessions = data.get("sessions") if isinstance(data.get("sessions"), dict) else {}
            entry = sessions.get(sid) if isinstance(sessions.get(sid), dict) else {}
            fn(entry)
            entry["t"] = time.time()
            sessions[sid] = entry
            keep = sorted(sessions.items(), key=lambda kv: kv[1].get("t", 0) if isinstance(kv[1], dict) else 0)
            data = {"schema": 1, "sessions": dict(keep[-KEEP_SESSIONS:])}
            atomic_write(self.path, json.dumps(data, ensure_ascii=True))
            return True
        except (OSError, ValueError):
            return False
        finally:
            try:
                os.unlink(self.mutex)
            except OSError:
                pass


def claim(folder, sid, event_key, ttl=LOCK_TTL):
    """True for the one process that wins the lock of this event (O_CREAT | O_EXCL)."""
    try:
        locks = os.path.join(folder, "locks")
        ensure_folder(folder)
        ensure_folder(locks)
    except (Unsafe, OSError):
        return False
    path = os.path.join(locks, "%s-%s.lock" % (sha(sid)[:12], event_key))
    for _ in range(2):
        try:
            fd = os.open(path, os.O_CREAT | os.O_EXCL | os.O_WRONLY, 0o600)
            os.close(fd)
            _tidy(locks)
            return True
        except FileExistsError:
            try:
                if time.time() - os.path.getmtime(path) <= ttl:
                    return False
                os.unlink(path)              # the same event repeated long ago: take over
            except OSError:
                return False
        except OSError:
            return False
    return False


def _tidy(locks):
    """Drop lock files older than 5 minutes (a few per call)."""
    try:
        names = os.listdir(locks)[:200]
    except OSError:
        return
    now = time.time()
    for name in names:
        full = os.path.join(locks, name)
        try:
            if name.endswith(".lock") and now - os.path.getmtime(full) > 300:
                os.unlink(full)
        except OSError:
            pass


def event_key(data):
    parts = [str(data.get("hook_event_name")), str(data.get("tool_name")), str(data.get("tool_use_id")),
             str(data.get("source")), str(data.get("prompt")), repr(data.get("tool_input"))[:2000]]
    return sha("\x00".join(parts))[:16]


# ---------------------------------------------------------------- matching

def line_text(name, lang, **fields):
    table = rules()["lines"].get(name) or {}
    text = table.get(lang) or table.get("vi") or ""
    for key, value in fields.items():
        text = text.replace("{" + key + "}", str(value))
    return text


def fit(text):
    return text if len(text) <= MAX_LINE else text[:MAX_LINE - 1] + "…"


def agent_session(data):
    return any(data.get(k) for k in ("agent_type", "agent_id"))


def kb_config(project):
    path = os.path.join(project, "kb.config.json")
    data, _ = aconfig.read_json(path)
    return data


def kb_words(project, cfg):
    """Lower-case words that mark a project question, from kb.config.json and the KB folder names."""
    words = set()
    kb_root = str(cfg.get("kb_root") or "kb").strip("/")
    scopes = cfg.get("project_scopes")
    for scope in (scopes if isinstance(scopes, dict) else {}):
        words.update(w for w in re.split(r"[/\\]", str(scope).lower()) if len(w) >= 3)
    base = os.path.join(project, kb_root)
    try:
        for name in sorted(os.listdir(base))[:50]:
            if os.path.isdir(os.path.join(base, name)) and not name.startswith(".") and len(name) >= 3 \
                    and name.lower() not in ("shared", "rules", "common"):
                words.add(name.lower())
    except OSError:
        pass
    hooks = cfg.get("hooks") if isinstance(cfg.get("hooks"), dict) else {}
    extra = hooks.get("route_keywords")
    if isinstance(extra, list):
        words.update(norm(w) for w in extra if isinstance(w, str) and w.strip())
    return sorted(words)


def match_kb_first(prompt, project):
    cfg = kb_config(project)
    if cfg is None:
        return False
    hooks = cfg.get("hooks") if isinstance(cfg.get("hooks"), dict) else {}
    if hooks.get("mode") == "off" or hooks.get("route") is False:
        return False
    text = prompt[:MAX_MATCH_TEXT]
    if len(text.strip()) < int(hooks.get("route_min_chars") or 8) or text.strip().startswith("/"):
        return False
    if has_word(text, rules()["keywords"]["kb-first"] + kb_words(project, cfg)):
        return True
    patterns = []
    for source in (cfg.get("issue_id_patterns"), hooks.get("route_id_patterns")):
        patterns.extend(p for p in (source if isinstance(source, list) else []) if isinstance(p, str))
    for raw in patterns[:50]:
        try:
            if re.search(raw[:200], text):
                return True
        except re.error:
            continue
    return False


WRITING_GROUPS = (                 # first group that matches wins (a mail to translate is a translation)
    ("digest", "/q-write:digest"),
    ("translate", "/q-write:translate"),
    ("glossary", "/q-write:glossary"),
    ("mail", "/q-write:mail"),
    ("write", "/q-write:edit"),
)


def match_writing(prompt, style=None):
    """Skill text for item 3, or ''. The project's keywords (style file, K-9) join the 'write' group, and the
    project's skill replaces /q-write:edit."""
    words = rules()["keywords"]["writing-prompt"]
    for group, skill in WRITING_GROUPS:
        extra = style["keywords"] if style and group == "write" else []
        if has_word(prompt, (words.get(group) or []) + extra):
            return style["skill"] if style and group == "write" and style["skill"] else skill
    return ""


def match_figure(prompt):
    words = rules()["keywords"]["figure"]
    found = []
    if has_word(prompt, words["chart"]):
        found.append("/q-design:chart")
    if has_word(prompt, words["diagram"]):
        found.append("/q-design:diagram")
    return " / ".join(found)


def match_review_prompt(prompt):
    words = rules()["keywords"]["review"]
    if not has_word(prompt, words["outbound"]):
        return ""
    return "/q-review:code" if has_word(prompt, words["code"]) else "/q-review:design"


def chat_command(prompt):
    """'status' | 'switch' | '' when the prompt asks to see or change the auto switches."""
    words = rules()["keywords"]["chat-command"]
    if not has_word(prompt, words["subject"]):
        return ""
    if has_word(prompt, words["switch"]):
        return "switch"
    return "status" if has_word(prompt, words["view"]) else ""


def tool_path(data):
    tool_input = data.get("tool_input")
    if not isinstance(tool_input, dict):
        return ""
    for key in ("file_path", "notebook_path", "path"):
        if isinstance(tool_input.get(key), str):
            return tool_input[key]
    return ""


def rel_inside(project, path, base=None):
    """Project-relative path with '/', or '' when path is outside the project, hidden or a vendor folder."""
    if not isinstance(path, str) or not path:
        return ""
    try:
        root = os.path.abspath(project)
        full = os.path.abspath(path if os.path.isabs(path) else os.path.join(base or root, path))
        if os.path.commonpath([root, full]) != root:
            return ""
    except ValueError:
        return ""
    rel = os.path.relpath(full, root).replace("\\", "/")
    if any(seg.startswith(".") or seg in ("node_modules", "__pycache__") for seg in rel.split("/")[:-1]):
        return ""
    return rel


def command_files(project, command, exts, base=None):
    """Files with one of exts named in a shell command and changed in the last FRESH_SECONDS seconds."""
    if not isinstance(command, str) or not command or len(command) > MAX_COMMAND:
        return []
    chars = "[^\\s\"'`<>|;&(){}=,]"
    pattern = re.compile(chars + "+?(?:" + "|".join(re.escape(e) for e in exts) + r")(?![\w.])", re.IGNORECASE)
    out, now = [], time.time()
    for found in pattern.finditer(command):
        path = found.group(0)
        if os.sep == "/":
            path = path.replace("\\", "/")
        rel = rel_inside(project, path, base)
        if not rel or rel in out:
            continue
        try:
            info = os.stat(os.path.join(os.path.abspath(project), rel))
        except OSError:
            continue
        if stat.S_ISREG(info.st_mode) and now - info.st_mtime <= FRESH_SECONDS:
            out.append(rel)
    return out


def command_text(data):
    tool_input = data.get("tool_input")
    return tool_input.get("command") if isinstance(tool_input, dict) and isinstance(tool_input.get("command"), str) else ""


def exit_code(data):
    """Exit code of a finished shell command, or None when the input does not say."""
    if data.get("hook_event_name") == "PostToolUseFailure":
        found = re.search(r"exit code\s+(\d+)", str(data.get("error") or ""), re.IGNORECASE)
        return int(found.group(1)) if found else 1
    response = data.get("tool_response")
    if isinstance(response, dict):
        for key in ("exit_code", "exitCode", "returncode", "code"):
            value = response.get(key)
            if isinstance(value, int) and not isinstance(value, bool):
                return value
    return None


def is_test_command(command):
    return any(re.search(p, command, re.IGNORECASE) for p in rules()["patterns"]["test-command"])


def is_extract_command(command):
    return any(re.search(p, command, re.IGNORECASE) for p in rules()["patterns"]["extract-command"])


def kb_index_state(project, cfg, budget=0.6):
    """'MISSING' | 'STALE' | 'CURRENT' | None (unsure): the index time against the KB file times."""
    db = os.path.join(project, ".qkb", "cache", "index.sqlite3")
    if not os.path.isfile(db):
        return "MISSING"
    try:
        import pathlib
        import sqlite3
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
    deadline = time.monotonic() + budget
    for folder, dirs, names in os.walk(os.path.join(project, str(cfg.get("kb_root") or "kb"))):
        dirs[:] = [d for d in dirs if not d.startswith(".")]
        for name in names:
            try:
                if os.path.getmtime(os.path.join(folder, name)) > stamp + 1:
                    return "STALE"
            except OSError:
                continue
        if time.monotonic() > deadline:
            return None
    return "CURRENT"


def context_level(project, data):
    """('warn' | 'strong', tokens) from the tail of the transcript, or None."""
    path = data.get("transcript_path")
    if not isinstance(path, str) or not path.lower().endswith(".jsonl") or not os.path.isfile(path):
        return None
    raw, _ = aconfig.read_json(os.path.join(project, ".workflow", "workflow.config.json"))
    ctx = raw.get("context") if isinstance(raw, dict) and isinstance(raw.get("context"), dict) else {}
    if ctx.get("enabled") is False:
        return None

    def num(value, default):
        return value if isinstance(value, (int, float)) and not isinstance(value, bool) else default

    limits = []
    window = num(ctx.get("window_tokens"), 0)
    for level, default in (("warn", 200000), ("strong", 500000)):
        value = num(ctx.get(level + "_tokens"), default)
        percent = num(ctx.get(level + "_percent"), 0)
        if window and 0 < percent <= 100:
            value = window * percent // 100
        limits.append(value)
    warn, strong = limits[0], max(limits[0], limits[1])
    size = os.path.getsize(path)
    start = max(0, size - TAIL_BYTES)
    with open(path, "rb") as handle:
        handle.seek(start)
        buf = handle.read(TAIL_BYTES)
    lines = buf.split(b"\n")
    if start > 0:
        lines = lines[1:]
    total = None
    for line in reversed(lines):
        boundary = b"compact_boundary" in line
        if not boundary and (b'"usage"' not in line or b'"assistant"' not in line):
            continue
        try:
            entry = json.loads(line.decode("utf-8", "replace"))
        except ValueError:
            continue
        if not isinstance(entry, dict):
            continue
        if boundary and entry.get("type") == "system" and entry.get("subtype") == "compact_boundary":
            return None
        if entry.get("type") != "assistant" or entry.get("isSidechain") is True:
            continue
        message = entry.get("message")
        usage = message.get("usage") if isinstance(message, dict) else None
        if not isinstance(usage, dict):
            continue
        sub = sum(num(usage.get(k), 0) for k in ("input_tokens", "cache_read_input_tokens",
                                                 "cache_creation_input_tokens"))
        if sub > 0:
            total = int(sub)
            break
    if total is None or total < warn:
        return None
    return ("strong" if total >= strong else "warn"), total


# ---------------------------------------------------------------- decision

class Candidate(object):
    def __init__(self, key, name, effect=None, swap="", **fields):
        self.key, self.n, self.name, self.effect, self.fields = key, NUMBER.get(key, 0), name, effect, fields
        self.swap = swap                  # the project's skill, said instead of /q-write:edit (K-9)

    def text(self, lang):
        line = line_text(self.name, lang, **self.fields)
        return line.replace("/q-write:edit", self.swap) if self.swap else line


def enabled_plugins(project):
    """Names of the Q Kit plugins that are on for this project, read from the files (R1, 4.0.0): enabledPlugins of the
    user, project and local settings (far to near: the nearest scope that names a plugin decides), and the install
    record of a folder install. Reads at most 3 + 4 small files; a broken or missing file counts as nothing."""
    state = {}
    for path in (os.path.join(claude_home(), "settings.json"), os.path.join(project, ".claude", "settings.json"),
                 os.path.join(project, ".claude", "settings.local.json")):
        data, _why = aconfig.read_json(path)
        enabled = data.get("enabledPlugins") if isinstance(data, dict) else None
        for key, on in (enabled.items() if isinstance(enabled, dict) else ()):
            name = str(key).split("@")[0]
            if name.startswith("q-") and isinstance(on, bool):
                state[name] = on
    out = set(name for name, on in state.items() if on)
    for folder, name in FOLDER_STATES:
        if os.path.isfile(os.path.join(project, folder, INSTALL_RECORD)):
            out.add(name)
    return out


def present_plugins(entry, caller, project):
    """Plugins present: recorded by the router at SessionStart (key from_settings), recorded by a 3.x plugin
    (key plugins), the caller; a session that recorded nothing is read from the files now."""
    out = set(entry.get("plugins") or {}) | set(entry.get("from_settings") or [])
    if caller:
        out.add(caller)
    if not out - {caller}:
        out |= enabled_plugins(project)
    return out


def item_ready(key, eff, present, project):
    on = eff["items"][key][0]
    if not on:
        return False
    need = [i for i in ITEMS if i[1] == key][0]
    if need[2] and need[2] not in present:
        return False
    if need[3] and kb_config(project) is None:
        return False
    return True


def file_extensions(style):
    """Extensions of the writing-file item: the style file's list (K-9) when it sets one, else the rules."""
    return style["extensions"] if style["extensions"] is not None else rules()["extensions"]["writing-file"]


def candidates(data, event, eff, entry, present, project):
    """All items that match this event, as Candidate objects (the caller keeps the smallest number)."""
    out = []
    turn = int(entry.get("turn") or 0)
    fired = entry.get("fired") if isinstance(entry.get("fired"), dict) else {}
    styles = []

    def ready(key):
        return item_ready(key, eff, present, project) and fired.get(key) != turn

    def style():
        """The project's writing settings (K-9), read once per event and only when a writing item may run."""
        if not styles:
            styles.append(aconfig.load_style(project))
        return styles[0]

    if event == "UserPromptSubmit":
        prompt = data.get("prompt") if isinstance(data.get("prompt"), str) else ""
        text = prompt.strip()
        if not text or text.startswith("/"):
            return out
        if ready("kb-first") and match_kb_first(text, project):
            out.append(Candidate("kb-first", "kb-first"))
        skill = match_writing(text, style()) if ready("writing-prompt") and style()["prompt"] else ""
        if skill:
            out.append(Candidate("writing-prompt", "writing-prompt", skill=skill))
        skill = match_figure(text) if ready("figure") else ""
        if skill:
            out.append(Candidate("figure", "figure", skill=skill))
        skill = match_review_prompt(text) if ready("review") else ""
        if skill:
            out.append(Candidate("review", "review", skill=skill))
        # K-7 (4.0.0): writing-file and code-check are said once per write; the next prompt does not repeat them
        if ready("context"):
            level = context_level(project, data)
            once = entry.get("once") if isinstance(entry.get("once"), dict) else {}
            if level and not once.get("context." + level[0]):
                def effect(e, level=level):
                    e.setdefault("once", {})["context." + level[0]] = 1
                out.append(Candidate("context", "context-" + level[0], effect, k=level[1] // 1000))
        return out

    tool = data.get("tool_name")
    if event in ("PostToolUse", "PostToolUseFailure") and tool == "Skill":
        return out
    if event in ("PostToolUse", "PostToolUseFailure") and tool in SHELL_TOOLS:
        command = command_text(data)
        code = exit_code(data)
        if ready("debug") and is_test_command(command) and code not in (None, 0):
            out.append(Candidate("debug", "debug"))
        if event == "PostToolUse" and ready("kb-fresh") and is_extract_command(command):
            out.append(Candidate("kb-fresh", "kb-fresh", skill="/q-kb:update"))
        if ready("writing-file") and event == "PostToolUse" and style()["file"]:
            cwd = data.get("cwd") if isinstance(data.get("cwd"), str) else None
            exts = file_extensions(style())          # an empty list would make the command pattern match any word
            docs = [d for d in command_files(project, command, exts, cwd) if aconfig.style_dir_ok(style(), d)] \
                if exts else []
            if docs:
                out.append(Candidate("writing-file", "writing-file", swap=style()["skill"], ext=ext_of(docs[0])))
        return out
    if event == "PostToolUse" and tool in EDIT_TOOLS:
        rel = rel_inside(project, tool_path(data))
        if not rel:
            return out
        ext = ext_of(rel)
        if ready("review") and ext in rules()["extensions"]["review-file"] \
                and any(re.search(p, rel, re.IGNORECASE) for p in rules()["patterns"]["review-file"]):
            out.append(Candidate("review", "review", skill="/q-review:design"))
        if ready("writing-file") and style()["file"] and ext in file_extensions(style()) \
                and aconfig.style_dir_ok(style(), rel):
            out.append(Candidate("writing-file", "writing-file", swap=style()["skill"], ext=ext))
        if ready("code-check") and ext in rules()["extensions"]["code-check"]:
            out.append(Candidate("code-check", "code-check"))
    return out


def clearing_effects(data, event):
    """Mutation that drops a 3.1.0 re-reminder slot ("pending", kept in old state files) when the work it asks for was
    done (skill called / tests passed). 4.0.0 writes no new slot (K-7)."""
    tool = data.get("tool_name")
    drop = []
    if event == "PostToolUse" and tool == "Skill":
        tool_input = data.get("tool_input")
        name = tool_input.get("skill") if isinstance(tool_input, dict) else None
        for key, names in CLEARED_BY_SKILL.items():
            if isinstance(name, str) and name in names:
                drop.append(key)
    elif event == "PostToolUse" and tool in SHELL_TOOLS:
        command = command_text(data)
        if is_test_command(command) and exit_code(data) in (None, 0):
            drop.append("code-check")
    if not drop:
        return None

    def effect(e):
        for key in drop:
            (e.get("pending") or {}).pop(key, None)
    return effect


def session_line(data, eff, lang, project, kb_hint):
    source = data.get("source")
    text = ""
    offs = [k for k in KEYS if not eff["items"][k][0]]
    # a status line in every session pulled skill choice off; say it only when an item is off (default: silent)
    if eff["session_line"] and source in ("startup", "clear", "compact") and offs:
        names = line_text("session-off", lang, names=", ".join(offs))
        text = line_text("session", lang, on=len(KEYS) - len(offs), total=len(KEYS), off=names)
    if kb_hint:
        text = (text + line_text("session-kb", lang)) if text else line_text("kb-fresh", lang, skill="/q-kb:index")
    return fit(text)


def kb_fresh_at_start(data, eff, present, project):
    if data.get("source") not in ("startup", "clear", "compact"):
        return False
    if "q-kb" in present:              # the kb plugin's own SessionStart hook (kb_session.py) gives the KB line
        return False
    if not item_ready("kb-fresh", eff, present, project):
        return False
    cfg = kb_config(project) or {}
    return kb_index_state(project, cfg) in ("MISSING", "STALE")


def self_command(project):
    return 'python -I -B "%s" status --json' % os.path.join(HERE, "auto.py")


def decide(data, caller, project, store, eff):
    """The line to print (or ''), after recording what was said. Raises nothing the caller cannot swallow."""
    event = data.get("hook_event_name")
    sid = str(data.get("session_id") or "")
    prompt = data.get("prompt") if isinstance(data.get("prompt"), str) else None
    cfg = aconfig.load(project)
    lang = aconfig.resolve_language(cfg["language"], prompt)
    if lang not in ("vi", "en", "ja"):
        lang = "vi"
    entry = store.session(sid)
    present = present_plugins(entry, caller, project)
    stamp = time.time()

    if event == "SessionStart":
        line = session_line(data, eff, lang, project, kb_fresh_at_start(data, eff, present, project)) \
            if eff["enabled"] else ""
        mark = auto_chain.suffix(sys.modules[__name__], entry, present, project) \
            if eff["enabled"] and eff["chains"]["design"] and data.get("source") == "compact" else ""
        if mark:                         # " · " only between two parts, and the joined line still fits
            line = fit(line + " · " + mark if line else "[qkit] " + mark)
        return line, None
    if event == "UserPromptSubmit":
        mode = chat_command(prompt or "")
        def bump(e):
            e["turn"] = int(e.get("turn") or 0) + 1
            e.setdefault("fired", {}).clear()
        if mode:
            if not store.update(sid, bump):
                return "", None
            base = self_command(project)
            cmd = base if mode == "status" else base.replace("status --json", "on|off <khóa|all> --scope user --json")
            return fit_cmd(line_text("chat-command", lang, cmd=cmd)), None
        if not eff["enabled"]:
            return "", None
        if not store.update(sid, bump):
            return "", None
        entry = store.session(sid)
    elif not eff["enabled"]:
        return "", None
    found = candidates(data, event, eff, entry, present, project)
    clear = clearing_effects(data, event)
    best = min(found, key=lambda c: c.n) if found else None
    turn = int(entry.get("turn") or 0)
    chain_line, chain_fx = auto_chain.turn(sys.modules[__name__], data, event, entry, present, project, eff, lang,
                                           best.n if best else 0, turn)
    if best is None and chain_fx is None:
        return "", clear

    def apply(e):
        if best:
            e.setdefault("fired", {})[best.key] = turn
            e.setdefault("last", {})[best.key] = stamp
            if best.effect:
                best.effect(e)
        if clear:
            clear(e)
        if chain_fx:
            chain_fx(e)
    return (chain_line if chain_line is not None
            else fit(best.text(lang)) if best else ""), apply


def fit_cmd(text):
    return text


def emit(event, line):
    payload = {"hookSpecificOutput": {"hookEventName": event, "additionalContext": line}}
    sys.stdout.write(json.dumps(payload, ensure_ascii=True))
    sys.stdout.flush()


def run_hook(args):
    timeout = TIMEOUT
    try:
        timeout = float(os.environ.get("AI_SKILLS_AUTO_TIMEOUT") or TIMEOUT)
    except ValueError:
        pass
    watchdog = threading.Timer(timeout, lambda: os._exit(0))   # a hook that hangs says nothing
    watchdog.daemon = True
    watchdog.start()
    raw = sys.stdin.buffer.read().decode("utf-8", "replace").strip("﻿ \r\n\t")
    data = json.loads(raw) if raw else {}
    if not isinstance(data, dict):
        return
    event, line = handle(data, args.plugin or "", args.root, args.register)
    if line:
        emit(event, line)


def handle(data, caller, root_arg="", register_only=False, folder=None):
    """(event, line to print or '') for one hook input; the line is already recorded in the state file."""
    event = data.get("hook_event_name")
    sid = str(data.get("session_id") or "")
    if event not in EVENTS or not sid or agent_session(data):
        return event, ""
    if register_only and (event != "SessionStart" or not caller):
        return event, ""                            # --register does nothing on the other events
    cwd = data.get("cwd")
    project = os.path.abspath(root_arg or os.environ.get("CLAUDE_PROJECT_DIR")
                              or (cwd if isinstance(cwd, str) and cwd else os.getcwd()))
    store = Store(project, folder)
    if event == "SessionStart" and caller:
        root = os.environ.get("CLAUDE_PLUGIN_ROOT") or os.path.dirname(os.path.dirname(HERE))
        source = data.get("source")
        derived = [] if register_only else sorted(enabled_plugins(project))   # the router: all plugins that are on

        def register(e):
            e.setdefault("plugins", {})[caller] = root
            if not register_only:
                e["from_settings"] = derived
            if source in ("clear", "compact"):
                for name in ("fired", "pending", "once"):
                    e[name] = {}
                e["turn"] = 0
            if source == "clear":
                e.pop("chain", None)                # the design chain closes at /clear, not at compact
        store.update(sid, register)
        if register_only:
            return event, ""
    eff = effective(project)
    if not claim(store.folder, sid, event_key(data)):
        return event, ""
    line, apply = decide(data, caller, project, store, eff)
    if apply is not None and not store.update(sid, apply):
        return event, ""                            # could not record it: stay silent
    return event, line


def selftest():
    """(ok, ms, detail): the router path in a temporary state folder and project; reads no user file but the
    switch files (a chat command about the auto switches gets its line even when they are off)."""
    start = time.time()
    folder = tempfile.mkdtemp(prefix="aiskills-selftest-")
    try:
        project = os.path.join(folder, "project")
        os.makedirs(project)
        state = os.path.join(folder, "state")
        sid = "selftest-%d" % os.getpid()
        base = {"session_id": sid, "cwd": project}
        steps = []
        _e, line = handle(dict(base, hook_event_name="SessionStart", source="startup"), "q-kb", project, True, state)
        entry = Store(project, state).session(sid)
        steps.append(("register", line == "" and "q-kb" in (entry.get("plugins") or {})))
        prompt = dict(base, hook_event_name="UserPromptSubmit", prompt="auto status")
        _e, line = handle(prompt, ROUTER, project, False, state)
        steps.append(("line", "status --json" in line))
        _e, again = handle(prompt, ROUTER, project, False, state)
        steps.append(("once", again == ""))
        steps.append(("turn", int(Store(project, state).session(sid).get("turn") or 0) == 1))
    except Exception as exc:  # noqa: BLE001 - a selftest reports, it does not crash
        steps = [("error", False)]
        detail = "%s: %s" % (type(exc).__name__, exc)
    else:
        detail = ", ".join("%s %s" % (name, "ok" if ok else "FAIL") for name, ok in steps)
    finally:
        import shutil
        shutil.rmtree(folder, ignore_errors=True)
    return all(ok for _n, ok in steps), round((time.time() - start) * 1000, 1), detail


# ---------------------------------------------------------------- commands

def last_runs(project):
    last = {}
    for entry in Store(project).read().get("sessions", {}).values():
        for key, ts in (entry.get("last") or {}).items() if isinstance(entry, dict) else []:
            if isinstance(ts, (int, float)) and ts > last.get(key, 0):
                last[key] = ts
    return last


def status_data(project):
    eff = effective(project)
    last = last_runs(project)
    rows = [{"key": k, "n": NUMBER[k], "on": eff["items"][k][0], "decided_by": eff["items"][k][1],
             "last_run": utc(last[k]) if k in last else None} for k in KEYS]
    return {"schema": 1, "enabled": eff["enabled"], "enabled_by": eff["enabled_by"],
            "session_line": eff["session_line"], "items": rows, "warnings": eff["warnings"],
            "files": eff["paths"]}


def print_status(info, as_json):
    if as_json:
        print(json.dumps(info, ensure_ascii=False))
        return
    print("auto: %s (decided by %s)" % ("on" if info["enabled"] else "OFF", info["enabled_by"]))
    for row in info["items"]:
        print("%d  %-15s %-4s %-12s %s" % (row["n"], row["key"], "on" if row["on"] else "OFF",
                                          row["decided_by"], row["last_run"] or "-"))
    for warn in info["warnings"]:
        print("warning: " + warn)


def switch(project, action, target, scope, as_json):
    """Write one switch into the file of the chosen scope; the file is created when missing, never replaced
    when it is broken."""
    if target != "all" and target not in KEYS:
        print("unknown key %r; use one of: %s, all" % (target, ", ".join(KEYS)), file=sys.stderr)
        return 2
    path = switch_path(scope, project)
    data, warn = read_switch(switch_source(scope, project))
    if warn:
        print("not written: %s" % warn, file=sys.stderr)
        return 2
    value = action == "on"
    data.setdefault("schema", 1)
    if not isinstance(data.get("items"), dict):
        data["items"] = {}
    if target == "all":
        data["enabled"] = value
        if value:
            data["items"] = dict((k, True) for k in KEYS)
    else:
        data["items"][target] = value
    atomic_write(path, json.dumps(data, ensure_ascii=False, indent=2) + "\n")
    print_status(status_data(project), as_json)
    return 0


def main(argv=None):
    parser = argparse.ArgumentParser(prog="auto.py")
    sub = parser.add_subparsers(dest="cmd")
    hook = sub.add_parser("hook")
    hook.add_argument("--plugin", default="")
    hook.add_argument("--root", default="")
    hook.add_argument("--register", action="store_true")
    test = sub.add_parser("selftest")
    test.add_argument("--json", action="store_true")
    goverify = sub.add_parser("go-verify")  # hooks/run-hook.sh before it lets go/bin/q.exe answer (gorouter.py)
    goverify.add_argument("--failed", default=None)
    for name in ("status", "on", "off"):
        p = sub.add_parser(name)
        if name != "status":
            p.add_argument("target")
        p.add_argument("--scope", choices=SCOPES, default="user")
        p.add_argument("--json", action="store_true")
        p.add_argument("--root", default="")
    args = parser.parse_args(argv)
    if args.cmd == "hook":
        run_hook(args)
        return 0
    if args.cmd == "go-verify":
        from aiskills import gorouter  # noqa: E402 - sibling module, only for this command
        gorouter.verify(failed=args.failed)
        return 0
    if args.cmd is None:
        parser.print_usage(sys.stderr)
        return 2
    if args.cmd == "selftest":
        ok, ms, detail = selftest()
        if args.json:
            print(json.dumps({"schema": 1, "ok": ok, "ms": ms, "detail": detail}, ensure_ascii=True))
        else:
            print("selftest: %s %.1f ms (%s)" % ("OK" if ok else "FAIL", ms, detail))
        return 0 if ok else 1
    project = os.path.abspath(args.root or os.environ.get("CLAUDE_PROJECT_DIR") or os.getcwd())
    if args.cmd == "status":
        print_status(status_data(project), args.json)
        return 0
    return switch(project, args.cmd, args.target, args.scope, args.json)


if __name__ == "__main__":
    if len(sys.argv) > 1 and sys.argv[1] in ("hook", "go-verify"):
        try:                                       # a hook never breaks the turn
            main()
        except BaseException:  # noqa: B036
            pass
        try:
            sys.stdout.flush()
        except BaseException:  # noqa: B036
            pass
        sys.exit(0)
    sys.exit(main())
