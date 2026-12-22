"""Configuration loader shared by the four plugins.

Reading order for the common keys (first one that holds a valid value wins):

1. the plugin's own config file (for example ``kb.config.json``), path given by the plugin;
2. the optional common file ``.qkit.json`` at the project root (its old name ``.ai-skills.json`` is read when the
   new one is missing);
3. the defaults below.

Common keys:

``mode``      ``solo`` (default) or ``team``.
``language``  ``auto`` (default) or a two-letter code (``vi``, ``en``, ``ja`` ...). ``auto`` follows the
              language the user writes in; when that cannot be told, ``vi`` is used.
``approver``  who approves risky steps; free text, default ``user``.

Keys that only one plugin knows stay in that plugin's file and are returned unchanged.
Old key names are still read during v2.x (``legacy_keys``); each use is written to a log file in the
plugin's state folder, never printed, because hook output goes into the model context.
Standard library only, Python 3.8+.
"""
import datetime
import json
import os
import re
import unicodedata

COMMON_FILE = ".qkit.json"
OLD_COMMON_FILE = ".ai-skills.json"    # name before 3.1.0
DEFAULTS = {"mode": "solo", "language": "auto", "approver": "user"}
MODES = ("solo", "multi", "team")   # 4.0.0: "multi"; "team" = old name of multi
FALLBACK_LANGUAGE = "vi"
_LANG = re.compile(r"^(auto|[a-z]{2})$")
_VI_CHARS = re.compile(
    "[ăâđêôơưĂÂĐÊÔƠƯ"
    "Ạ-ỹ]")
_JA_CHARS = re.compile("[぀-ヿ一-鿿ｦ-ﾟ]")
_LATIN = re.compile("[A-Za-z]")
LEGACY_LOG = "legacy-keys.log"


class Config(object):
    """Merged configuration.

    values   dict of every key (common keys + the plugin's own keys)
    sources  dict key -> "plugin" | "common" | "default" for the common keys
    warnings list of short English lines (bad value, unreadable file); the caller decides where they go
    legacy   list of (old key, new key) read from the plugin file
    """

    def __init__(self):
        self.values = {}
        self.sources = {}
        self.warnings = []
        self.legacy = []

    def get(self, key, default=None):
        return self.values.get(key, default)

    def __getitem__(self, key):
        return self.values[key]


def read_json(path):
    """(dict, None) when the file holds a JSON object; (None, reason) otherwise; (None, None) when missing."""
    if not path or not os.path.isfile(path):
        return None, None
    try:
        with open(path, "rb") as handle:
            data = json.loads(handle.read().decode("utf-8-sig"))
    except (OSError, ValueError) as exc:
        return None, "cannot read %s: %s" % (os.path.basename(path), exc.__class__.__name__)
    if not isinstance(data, dict):
        return None, "%s is not a JSON object" % os.path.basename(path)
    return data, None


def valid(key, value):
    """True when value is acceptable for a common key."""
    if key == "mode":
        return value in MODES
    if key == "language":
        return isinstance(value, str) and bool(_LANG.match(value))
    if key == "approver":
        return isinstance(value, str) and 0 < len(value.strip()) <= 64 and "\n" not in value and "\r" not in value
    return True


def _apply_legacy(data, legacy_keys, cfg):
    if not legacy_keys:
        return data
    data = dict(data)
    for old, new in legacy_keys.items():
        if old in data:
            if new not in data:
                data[new] = data[old]
            del data[old]
            cfg.legacy.append((old, new))
    return data


def common_path(project_dir, common_file=COMMON_FILE):
    """Path of the common file; the old name when only that one exists."""
    path = os.path.join(project_dir, common_file)
    old = os.path.join(project_dir, OLD_COMMON_FILE)
    if common_file == COMMON_FILE and not os.path.isfile(path) and os.path.isfile(old):
        return old
    return path


def load(project_dir, plugin_file=None, defaults=None, legacy_keys=None, common_file=COMMON_FILE):
    """Load the configuration of one plugin.

    project_dir  project root (the folder that holds .qkit.json)
    plugin_file  path of the plugin's own config file, absolute or relative to project_dir; may be None
    defaults     extra defaults of the plugin; they never replace the three common defaults
    legacy_keys  {old key: new key} accepted in the plugin file
    """
    cfg = Config()
    base = dict(DEFAULTS)
    for key, value in (defaults or {}).items():
        if key not in DEFAULTS:
            base[key] = value
    plugin_data = {}
    if plugin_file:
        path = plugin_file if os.path.isabs(plugin_file) else os.path.join(project_dir, plugin_file)
        data, error = read_json(path)
        if error:
            cfg.warnings.append(error)
        plugin_data = _apply_legacy(data or {}, legacy_keys, cfg)
    common_data, error = read_json(common_path(project_dir, common_file))
    if error:
        cfg.warnings.append(error)
    common_data = common_data or {}

    cfg.values = dict(base)
    for key, value in plugin_data.items():
        if key not in DEFAULTS:
            cfg.values[key] = value
    for key in DEFAULTS:
        chosen, source = DEFAULTS[key], "default"
        for name, data in (("plugin", plugin_data), ("common", common_data)):
            if key not in data:
                continue
            if valid(key, data[key]):
                chosen, source = data[key], name
                break
            cfg.warnings.append("ignored %s=%r from the %s file" % (key, data[key], name))
        cfg.values[key] = chosen
        cfg.sources[key] = source
    return cfg


STYLE_FILE = os.path.join(".writing-style", "style.config.json")
OLD_STYLE_SKILLS = ("writing-style", "q-writing-style", "q-doc-edit")   # names before q-write: the router keeps its own
_SKILL_NAME = re.compile(r"^/?[A-Za-z0-9][A-Za-z0-9:_.-]{0,59}$")
_EXT = re.compile(r"^\.[a-z0-9]{1,8}$")
MAX_STYLE_ITEMS = 200


def _style_list(value, limit=MAX_STYLE_ITEMS):
    """The non-empty strings of a JSON list (at most limit), or None when value is not a list."""
    if not isinstance(value, list):
        return None
    return [v.strip() for v in value if isinstance(v, str) and v.strip() and len(v) <= 100][:limit]


def load_style(project_dir):
    """What the q-core router reads of <project>/.writing-style/style.config.json (K-9, 4.0.0).

    Returns a dict: prompt / file (bool: the writing-prompt / writing-file reminders may run), skill ('' or the
    project's skill as '/name', used instead of /q-write:edit), keywords (extra words of the 'write' group),
    extensions (None = the router's list, else lower-case '.ext' list), dirs (None = any folder, else lower-case
    folder names without '/'; a file counts when one of them is a folder of its path). A missing or broken file, or a
    key with a wrong type, keeps the default (the 3.1.0 router). The keys 'repeat', 'language', 'glossary' ... are not
    read: the router says a line once per turn and takes its language from .qkit.json.
    """
    out = {"prompt": True, "file": True, "skill": "", "keywords": [], "extensions": None, "dirs": None}
    data, _why = read_json(os.path.join(project_dir, STYLE_FILE))
    if not data:
        return out
    if data.get("enabled") is False:
        out["prompt"] = out["file"] = False
    name = data.get("skill_name")
    if isinstance(name, str) and _SKILL_NAME.match(name.strip()) and name.strip().lstrip("/") not in OLD_STYLE_SKILLS:
        out["skill"] = "/" + name.strip().lstrip("/")
    prompt = data.get("prompt_reminder") if isinstance(data.get("prompt_reminder"), dict) else {}
    if prompt.get("enabled") is False:
        out["prompt"] = False
    out["keywords"] = _style_list(prompt.get("keywords")) or []
    files = data.get("file_reminder") if isinstance(data.get("file_reminder"), dict) else {}
    if files.get("enabled") is False:
        out["file"] = False
    exts = _style_list(files.get("extensions"), 50)
    if exts is not None:
        out["extensions"] = [e.lower() for e in exts if _EXT.match(e.lower())]
    dirs = _style_list(files.get("output_dirs"), 50)
    if dirs is not None:
        out["dirs"] = [d for d in (x.replace("\\", "/").strip("/").lower() for x in dirs) if d]
    return out


def style_dir_ok(style, rel):
    """True when the project-relative path rel ('a/b/c.md') is under one of the style folders (or there is no rule)."""
    if style["dirs"] is None:
        return True
    low = "/" + rel.replace("\\", "/").lower()
    return any(("/" + d + "/") in low for d in style["dirs"])


def detect_language(text):
    """'vi', 'ja' or 'en' from the characters of text; None when it cannot be told."""
    if not text:
        return None
    text = unicodedata.normalize("NFC", text)
    if _VI_CHARS.search(text):
        return "vi"
    if _JA_CHARS.search(text):
        return "ja"
    if _LATIN.search(text):
        return "en"
    return None


def resolve_language(setting, text=None):
    """Language code to answer in. 'auto' follows text; unknown -> 'vi'."""
    if setting and setting != "auto" and _LANG.match(setting):
        return setting
    return detect_language(text) or FALLBACK_LANGUAGE


def log_legacy(state_dir, cfg, now=None):
    """Append one line per old key that was read to <state_dir>/legacy-keys.log. Never raises."""
    if not cfg.legacy or not state_dir:
        return False
    stamp = (now or datetime.datetime.now()).strftime("%Y-%m-%dT%H:%M:%S")
    try:
        if not os.path.isdir(state_dir):
            os.makedirs(state_dir)
        with open(os.path.join(state_dir, LEGACY_LOG), "a", encoding="utf-8") as handle:
            for old, new in cfg.legacy:
                handle.write("%s old key %s read as %s\n" % (stamp, old, new))
        return True
    except OSError:
        return False
