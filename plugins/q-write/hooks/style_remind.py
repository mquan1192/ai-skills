#!/usr/bin/env python3
"""style_remind.py - writing-style reminder hook (plugin writing-style 2.2.1; was stylewatch.py in v1).

Started by hooks/run-hook.sh (see hooks/hooks.json). Events:
  UserPromptSubmit  the prompt holds a writing keyword (config prompt_reminder.keywords) -> one reminder line
  PostToolUse       Write / Edit / MultiEdit of a document file (file_reminder.extensions) under one of
                    file_reminder.output_dirs -> one reminder line; Bash / PowerShell: a document path in that
                    place named in tool_input.command whose file changed in the last FRESH_SECONDS seconds
  SessionStart      source "compact": forget what this session was already reminded of (no output)

Hook rules: silent when there is nothing to say; how often a reminder repeats is set by "repeat"
(prompt_reminder: session | always; file_reminder: session | file | always; defaults session and file);
keywords match whole words, not parts of words (CJK keywords, which have no spaces, match as
text); the line comes from the string tables in i18n/ (language: config "language", "auto" = the language
of the prompt, fallback vi -> en -> ja); a line is at most 160 characters; never blocks: any error ->
exit 0 and no output. Never prints or stores the prompt or file content.

Configuration: <project>/.writing-style/style.config.json (optional; v1 files are read unchanged) and the
common file <project>/.qkit.json (old name .ai-skills.json) (keys mode, language, approver). No file -> the defaults below.
State: one small JSON file per project, last 50 sessions, in a folder of the current user only:
<OS temp>/qkit-<uid or user name>/writing-style/, created with mode 0o700. Before use the hook checks that
no folder on that path is a symlink, that the current user owns it and (POSIX) that no other user may write
or read it; the state file is read without following symlinks and written through a new private temp file.
Any doubt -> the hook stays silent.
Standard library only, Python 3.8+. Test: tests/test_style_remind.py.
"""
import hashlib
import json
import os
import re
import stat
import sys
import tempfile
import time
import unicodedata

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
I18N = os.path.join(ROOT, "i18n")
CONFIG_FILE = os.path.join(".writing-style", "style.config.json")
STATE_APP = "writing-style"
KEEP_SESSIONS = 50
MAX_LINE = 160
EDIT_TOOLS = ("Write", "Edit", "MultiEdit")
SHELL_TOOLS = ("Bash", "PowerShell")
FRESH_SECONDS = 300
KEEP_FILES = 100
MAX_COMMAND = 20000
PROMPT_REPEAT = ("session", "always")
FILE_REPEAT = ("file", "session", "always")
SKILL_DEFAULT = "writing-style"
OLD_SKILL_NAMES = ("q-writing-style", "q-doc-edit")

DEFAULT_KEYWORDS = [
    "báo cáo", "tài liệu", "biên bản", "bài viết", "văn bản", "viết lại", "giọng văn", "văn phong",
    "bản dịch", "dịch sang", "văn AI",
    "report", "document", "minutes", "email", "mail", "chat", "ticket", "slide", "blog",
    "release note", "proofread", "rewrite", "translate", "translation", "humanize",
    "報告書", "資料", "メール", "議事録", "翻訳", "文章", "記事",
]
DEFAULTS = {
    "enabled": True,
    "skill_name": SKILL_DEFAULT,
    "project_rules": "",
    "glossary": "",
    "voice_profile": "",
    "prompt_reminder": {"enabled": True, "repeat": "session", "keywords": DEFAULT_KEYWORDS},
    "file_reminder": {"enabled": True, "repeat": "file", "extensions": [".md", ".docx", ".xlsx", ".html", ".pptx"],
                      "output_dirs": ["docs/", "reports/", "out/"]},
}
_CJK = re.compile("[぀-ヿ㐀-鿿ｦ-ﾟ]")
_ASCII_WORD = re.compile(r"^[a-z][a-z ]*[a-z]$")


def norm(text):
    return unicodedata.normalize("NFC", text).casefold()


def keyword_pattern(keyword):
    """Regex for one keyword: whole word (English plural s / es allowed); CJK keywords match as text."""
    k = norm(keyword).strip()
    if not k:
        return None
    if _CJK.search(k):
        return re.compile(re.escape(k))
    tail = "(?:s|es)?" if _ASCII_WORD.match(k) else ""
    body = r"\s+".join(re.escape(part) for part in k.split())
    return re.compile(r"(?<!\w)" + body + tail + r"(?!\w)")


def has_keyword(prompt, keywords):
    text = norm(prompt)
    for keyword in keywords:
        pattern = keyword_pattern(keyword) if isinstance(keyword, str) else None
        if pattern and pattern.search(text):
            return True
    return False


def part(cfg, name):
    value = cfg.get(name)
    merged = dict(DEFAULTS[name])
    if isinstance(value, dict):
        merged.update(value)
    return merged


def str_list(value, default):
    if isinstance(value, list):
        return [v for v in value if isinstance(v, str) and v.strip()]
    return list(default)


def skill_name(cfg):
    name = cfg.get("skill_name")
    if not isinstance(name, str) or not name.strip() or len(name) > 60 or name.strip() in OLD_SKILL_NAMES:
        return SKILL_DEFAULT
    return name.strip()


def repeat_mode(settings, allowed):
    """The "repeat" value of one reminder kind; an unknown value -> the first (default) of allowed."""
    value = settings.get("repeat")
    return value if value in allowed else allowed[0]


def extensions(settings):
    return [e.lower() for e in str_list(settings.get("extensions"), DEFAULTS["file_reminder"]["extensions"])]


def full_path(project, path, base=None):
    root = os.path.abspath(project)
    start = base if isinstance(base, str) and base else root
    return root, os.path.abspath(path if os.path.isabs(path) else os.path.join(start, path))


def document_rel(project, path, settings, base=None):
    """Project-relative path ('/docs/a.md', lower case) when path is a document file under one of the output
    folders of the project, else ''. A relative path is read from base (the command folder) or the project."""
    if not isinstance(path, str) or not path:
        return ""
    try:
        root, full = full_path(project, path, base)
        if os.path.commonpath([root, full]) != root:
            return ""
    except ValueError:
        return ""  # another drive, or a character the OS does not take
    rel = "/" + os.path.relpath(full, root).replace("\\", "/").lower()
    if os.path.splitext(rel)[1] not in extensions(settings):
        return ""
    dirs = [d.replace("\\", "/").strip("/").lower()
            for d in str_list(settings.get("output_dirs"), DEFAULTS["file_reminder"]["output_dirs"])]
    return rel if any(d and ("/" + d + "/") in rel for d in dirs) else ""


def is_document(project, path, settings):
    """True when path is a document file under one of the output folders of the project."""
    return bool(document_rel(project, path, settings))


_PATH_CHARS = "[^\\s\"'`<>|;&(){}=,]"


def command_documents(project, command, settings, base=None):
    """Document paths named in a shell command (Bash / PowerShell) whose file changed in the last
    FRESH_SECONDS seconds, so a command that only reads an old file gives no reminder. Returns [(rel, ext)]."""
    if not isinstance(command, str) or not command or len(command) > MAX_COMMAND:
        return []
    exts = [e for e in extensions(settings) if re.match(r"^\.[a-z0-9]{1,8}$", e)]
    if not exts:
        return []
    pattern = re.compile(_PATH_CHARS + "+?(?:" + "|".join(re.escape(e) for e in exts) + r")(?![\w.])",
                         re.IGNORECASE)
    found, now = [], time.time()
    for match in pattern.finditer(command):
        path = match.group(0)
        if os.sep == "/":
            path = path.replace("\\", "/")  # PowerShell on macOS / Linux also takes reports\a.xlsx
        rel = document_rel(project, path, settings, base)
        if not rel or any(rel == r for r, _ in found):
            continue
        try:
            info = os.stat(full_path(project, path, base)[1])
        except (OSError, ValueError):
            continue
        if stat.S_ISREG(info.st_mode) and now - info.st_mtime <= FRESH_SECONDS:
            found.append((rel, os.path.splitext(rel)[1]))
    return found


def file_key(rel):
    return hashlib.sha256(rel.encode("utf-8")).hexdigest()[:12]


class UnsafeState(Exception):
    """The state folder or file may be controlled by someone else: do not read or write it."""


def _current_uid():
    getuid = getattr(os, "getuid", None)
    return getuid() if getuid else None


def user_tag():
    uid = _current_uid()
    if uid is not None:
        return "u%d" % uid
    name = os.environ.get("USERNAME") or os.environ.get("USER") or "user"
    return re.sub(r"[^A-Za-z0-9_.-]", "_", name)[:40] or "user"


def default_folder():
    return os.path.join(tempfile.gettempdir(), "qkit-" + user_tag(), STATE_APP)


def check_folder(path):
    """Raise UnsafeState unless path is a real folder (no symlink) of the current user, private on POSIX."""
    try:
        info = os.lstat(path)
    except OSError:
        raise UnsafeState("cannot stat")
    if stat.S_ISLNK(info.st_mode) or not stat.S_ISDIR(info.st_mode):
        raise UnsafeState("not a real folder")
    uid = _current_uid()
    if uid is not None and info.st_uid != uid:
        raise UnsafeState("owned by another user")
    if os.name == "posix" and info.st_mode & 0o077:
        raise UnsafeState("open to other users")


def private_folder(chain, create):
    """Check (and create with mode 0o700 when create is true) each folder of chain, outermost first."""
    for path in chain:
        if not os.path.lexists(path):
            if not create:
                return False
            os.mkdir(path, 0o700)
        check_folder(path)
    return True


class State(object):
    """Per-project record of the reminders already given, keyed by session id."""

    def __init__(self, project, folder=None):
        digest = hashlib.sha256(os.path.abspath(project).encode("utf-8")).hexdigest()[:16]
        self.folder = folder or default_folder()
        # default: <temp>/qkit-<user>/writing-style, both ours; a folder given by the user: only that folder
        self.chain = [self.folder] if folder else [os.path.dirname(self.folder), self.folder]
        self.path = os.path.join(self.folder, digest + ".json")
        self.data = {}
        if not private_folder(self.chain, create=False):
            return
        flags = os.O_RDONLY | getattr(os, "O_NOFOLLOW", 0) | getattr(os, "O_BINARY", 0)
        try:
            if os.path.islink(self.path):
                raise UnsafeState("state file is a symlink")
            handle = os.open(self.path, flags)
        except OSError:
            return
        try:
            with os.fdopen(handle, "rb") as stream:
                data = json.loads(stream.read().decode("utf-8"))
            if isinstance(data, dict):
                self.data = data
        except (OSError, ValueError):
            self.data = {}

    def session(self, sid):
        entry = self.data.get(sid)
        return entry if isinstance(entry, dict) else {}

    def forget(self, sid):
        """Drop what this session was reminded of (after a compact); write only when there was something."""
        if sid in self.data:
            del self.data[sid]
            self._write()

    def mark(self, sid, **fields):
        entry = self.session(sid)
        entry.update(fields)
        entry["t"] = time.time()
        self.data[sid] = entry
        self._write()

    def _write(self):
        keep = sorted(self.data.items(), key=lambda kv: (kv[1] or {}).get("t", 0) if isinstance(kv[1], dict) else 0)
        self.data = dict(keep[-KEEP_SESSIONS:])
        private_folder(self.chain, create=True)
        handle, tmp = tempfile.mkstemp(dir=self.folder, prefix=".state-", suffix=".tmp")  # O_EXCL, mode 0o600
        try:
            with os.fdopen(handle, "wb") as stream:
                stream.write(json.dumps(self.data).encode("utf-8"))
            os.replace(tmp, self.path)
        except BaseException:
            try:
                os.unlink(tmp)
            except OSError:
                pass
            raise


def load_config(project):
    sys.path.insert(0, os.path.join(ROOT, "lib"))
    from aiskills import config  # noqa: E402 - shared copy in lib/aiskills
    return config, config.load(project, plugin_file=CONFIG_FILE, defaults=DEFAULTS)


def strings(language):
    sys.path.insert(0, os.path.join(ROOT, "lib"))
    from aiskills import i18n  # noqa: E402
    return i18n.Strings([I18N], language)


def fit(line):
    return line if len(line) <= MAX_LINE else line[:MAX_LINE - 1] + "…"


def save(state, sid, **fields):
    """Record a reminder; False when the state folder is unsafe or cannot be written (then stay silent)."""
    try:
        state.mark(sid, **fields)
        return True
    except (UnsafeState, OSError):
        return False


def decide(data, project, state_folder=None):
    """Return the reminder line for one hook event, or '' when the hook stays silent."""
    event = data.get("hook_event_name")
    if event not in ("UserPromptSubmit", "PostToolUse", "SessionStart"):
        return ""
    config, cfg = load_config(project)
    if cfg.get("enabled", True) is False:
        return ""
    sid = str(data.get("session_id") or "")
    try:
        state = State(project, state_folder)
    except (UnsafeState, OSError):
        return ""
    if event == "SessionStart":
        if sid and data.get("source") == "compact":
            try:
                state.forget(sid)
            except (UnsafeState, OSError):
                pass
        return ""
    seen = state.session(sid) if sid else {}
    if event == "UserPromptSubmit":
        settings = part(cfg, "prompt_reminder")
        prompt = data.get("prompt")
        if settings.get("enabled", True) is False or not isinstance(prompt, str) or not prompt:
            return ""
        if repeat_mode(settings, PROMPT_REPEAT) == "session" and seen.get("prompt"):
            return ""
        if not has_keyword(prompt, str_list(settings.get("keywords"), DEFAULT_KEYWORDS)):
            return ""
        language = config.resolve_language(cfg["language"], prompt)
        line = strings(language).t("remind.prompt", skill=skill_name(cfg))
        if sid and not save(state, sid, prompt=1, lang=language):
            return ""
        return fit(line)
    settings = part(cfg, "file_reminder")
    tool = data.get("tool_name")
    if settings.get("enabled", True) is False or tool not in EDIT_TOOLS + SHELL_TOOLS:
        return ""
    repeat = repeat_mode(settings, FILE_REPEAT)
    if repeat == "session" and seen.get("file"):
        return ""
    tool_input = data.get("tool_input")
    if not isinstance(tool_input, dict):
        return ""
    if tool in EDIT_TOOLS:
        rel = document_rel(project, tool_input.get("file_path"), settings)
        docs = [(rel, os.path.splitext(rel)[1])] if rel else []
    else:
        cwd = data.get("cwd")
        docs = command_documents(project, tool_input.get("command"), settings, cwd if isinstance(cwd, str) else None)
    done = seen.get("files") if isinstance(seen.get("files"), list) else []
    if repeat == "file":
        docs = [d for d in docs if file_key(d[0]) not in done]
    if not docs:
        return ""
    language = config.resolve_language(cfg["language"]) if cfg["language"] != "auto" else (
        seen.get("lang") or config.resolve_language("auto"))
    line = strings(language).t("remind.file", skill=skill_name(cfg), ext=docs[0][1])
    if sid:
        fields = {"file": 1}
        if repeat == "file":
            fields["files"] = (done + [file_key(rel) for rel, _ in docs])[-KEEP_FILES:]
        if not save(state, sid, **fields):
            return ""
    return fit(line)


def main():
    raw = sys.stdin.buffer.read().decode("utf-8", "replace").strip("﻿ \r\n\t")
    data = json.loads(raw) if raw else {}
    if not isinstance(data, dict):
        return
    cwd = data.get("cwd")
    project = os.environ.get("CLAUDE_PROJECT_DIR") or (cwd if isinstance(cwd, str) and cwd else os.getcwd())
    line = decide(data, project, os.environ.get("AI_SKILLS_STATE_DIR") or None)
    if line:
        payload = {"hookSpecificOutput": {"hookEventName": data["hook_event_name"], "additionalContext": line}}
        sys.stdout.write(json.dumps(payload, ensure_ascii=True))


if __name__ == "__main__":
    try:
        main()
    except BaseException:  # noqa: B036 - a hook never breaks the turn
        pass
    try:
        sys.stdout.flush()
    except BaseException:  # noqa: B036
        pass
    sys.exit(0)
