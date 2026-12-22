"""core.py - shared parts of the card flow: errors and output, the project config, JSON, hashes, text files, the
path-list function, the secret rules and the readable names.

Every path, list and threshold comes from <project root>/.workflow/workflow.config.json (schema 3; schemas 2 and 1
are still read until the next MAJOR version). mode solo (one session, role SOLO, review by an independent sub-agent)
or mode multi (several sessions; the card flow keeps the roles LEAD, DOCS, BUILD, REVIEW, OPS; the old value team is
read as multi). zones.mode in-place (a zone is the live path) or task-folder (a zone is a copy under <task>/out/).
Every file listing and every path comparison is done by ONE function: path_list (a test scans for any other).
"""
import datetime
import hashlib
import json
import os
import re
import stat
import sys

ROLES = ("LEAD", "DOCS", "BUILD", "REVIEW", "OPS", "SOLO")      # SOLO only in mode solo (Project.assert_role)
# Readable names: every value read from a file or an option goes through to_name (old -> new); comparisons use the
# new names; new records are written with the new names; old records are never rewritten.
PHASES = ("BUILD", "TEST-GATE", "REVIEW", "FIX", "VERIFY-FIX", "RELEASE", "RETRO")
STATES = ("SENT", "ACCEPTED", "DONE", "ON-HOLD", "TAKEN-OVER")
OPEN_STATES = ("SENT", "ACCEPTED", "ON-HOLD", "TAKEN-OVER")
VERDICTS = ("PASS", "FAIL", "FIX-VERIFIED")
CLOSED = ("RELEASED", "CANCELLED")
NAME_MAP = {
    "CardState": {"CANDIDATE": "IN-REVIEW", "FIXES": "FIXING", "MERGED": "RELEASED", "CLOSED": "CANCELLED"},
    "Phase": {"P1": "BUILD", "GATE": "TEST-GATE", "FIXES": "FIX", "VERIFY": "VERIFY-FIX"},
    "TicketState": {"HOLD": "ON-HOLD", "TAKEOVER": "TAKEN-OVER"},
    "Verdict": {"NG": "FAIL", "FIXES_VERIFIED": "FIX-VERIFIED", "STALE": "OUTDATED"},
    "Receipt": {"STALE": "OUTDATED"},
}
WORD_RE = re.compile(r"^\s*([A-Z][A-Z_\-]*)(?![A-Za-z0-9_\-])")             # first word of a note (verdict)
CARD_RE = re.compile(r"^(?:\d{3}-[A-Za-z0-9][A-Za-z0-9-]*|retro-\d{4}-W\d{2})$", re.I)  # NNN-slug or retro-YYYY-Www
SUBAGENT_RE = re.compile(r"^subagent:[A-Za-z0-9][A-Za-z0-9._\-]{0,63}$")   # --agent of an independent review
ARROW = "\u2192"
DOT = "\u00b7"
DASH = "\u2014"

# Secret patterns (values are never printed: only file + line + rule). Also used to refuse ticket / log text.
_KEYS = (r"(?:password|passwd|pwd|secret|api[_-]?key|access[_-]?key|auth[_-]?token|access[_-]?token|token|"
         r"client[_-]?secret)")
SECRET_RULES = [
    ("private-key", re.compile(r"-----BEGIN (?:[A-Z0-9]+ )*PRIVATE KEY-----")),
    ("aws-key", re.compile(r"\bAKIA[0-9A-Z]{16}\b")),
    ("anthropic-key", re.compile(r"\bsk-ant-[A-Za-z0-9_\-]{20,}")),
    ("api-key", re.compile(r"\bsk-[A-Za-z0-9]{32,}\b")),
    ("github-token", re.compile(r"\bgh[pousr]_[A-Za-z0-9]{30,}\b")),
    ("slack-token", re.compile(r"\bxox[abposr]-[A-Za-z0-9\-]{10,}")),
    ("google-key", re.compile(r"\bAIza[0-9A-Za-z_\-]{35}\b")),
    ("jwt", re.compile(r"\beyJ[A-Za-z0-9_\-]{10,}\.eyJ[A-Za-z0-9_\-]{10,}\.[A-Za-z0-9_\-]{10,}")),
    ("assignment", re.compile(r"(?i)\b" + _KEYS + r"\b[\"']?\s*[:=]\s*[\"'][^\"'\s]{8,}[\"']")),
    # unquoted forms (key=value, $env:KEY = value, ;Password=value; connection strings, YAML key: value).
    # Not a secret: a value that starts with $ < [ ( @ { % or a quote (variables, <placeholder>, [MASKED], code).
    ("assignment-unquoted", re.compile(r"(?i)\b" + _KEYS + r"\b\s*[:=]\s*(?![$<\[(@{%\"'])[^\s;,\"']{8,}")),
    ("session-id", re.compile(r"\blocal" + "_" + r"[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}\b")),
]

CFG_REL = ".workflow/workflow.config.json"
COMMON_REL = ".qkit.json"
OLD_COMMON_REL = ".ai-skills.json"    # name before 3.1.0
CFG_HINT = "run the flow installer, or copy config/workflow.config.example.json to .workflow/workflow.config.json"
# defaults = the example config; used only for keys the project config leaves out. A schema 1 file keeps old defaults.
DEFAULT_PATHS = {"cards": "docs/cards", "process_docs": "docs/process", "roles_docs": "docs/process/roles",
                 "lead": "lead", "scripts": ".workflow/scripts", "process_log": ".workflow/log",
                 "trash": ".workflow/trash"}
DEFAULT_PATHS1 = {"cards": "docs/cards", "process_docs": "docs/process", "roles_docs": "docs/process/roles",
                  "lead": "lead", "scripts": "scripts/process", "process_log": "process-log", "trash": "_trash"}
# keys of the "team" group (schema 2): read from team.<key> first, then from the top level (schema 1 and 3 files)
TEAM_KEYS = ("roles", "session_map_file", "report", "sprint", "docs", "stale", "steplog", "limits", "shared_paths",
             "shared_paths_except")
DEFAULT_IGNORE = [".git", "node_modules", "__pycache__", ".pytest_cache"]   # zones.ignore default (in-place zones)
MODES = ("solo", "multi")
OLD_MODES = {"team": "multi"}            # schema 2 value -> schema 3 value (read-back code: drop at the next MAJOR)
SCHEMAS = ("1", "2", "3")
SCHEMA = 3                               # the schema the installer writes
REPARSE = 0x400                                                            # FILE_ATTRIBUTE_REPARSE_POINT


class CfError(Exception):
    """A refusal or an error: the message starts with "REFUSED:" or "ERROR:" and is printed as one line."""

    def __init__(self, message):
        Exception.__init__(self, message)
        self.message = message


def refuse(text):
    raise CfError("REFUSED: " + text)


def fail(text):
    raise CfError("ERROR: " + text)


def message_of(exc):
    """The one output line of an exception (REFUSED / ERROR prefix kept, other errors get "ERROR: ")."""
    text = exc.message if isinstance(exc, CfError) else str(exc)
    if not re.match(r"^(REFUSED|ERROR):", text):
        text = "ERROR: " + text
    return text


def out(line=""):
    sys.stdout.write(line + "\n")


def warn(text):
    sys.stderr.write("WARNING: " + text + "\n")
    sys.stderr.flush()


class Rec(object):
    """A small record with named fields."""

    def __init__(self, **fields):
        self.__dict__.update(fields)

    def __repr__(self):
        return "Rec(%r)" % self.__dict__


# ---------------------------------------------------------------- plain values

def s(value):
    """A value as text the way the scripts compare it: None -> '', bool -> True / False, whole floats without .0."""
    if value is None:
        return ""
    if isinstance(value, bool):
        return "True" if value else "False"
    if isinstance(value, float) and value.is_integer() and abs(value) < 1e15:
        return str(int(value))
    if isinstance(value, (list, tuple)):
        return " ".join(s(v) for v in value)
    return str(value)


def prop(obj, name):
    """obj[name] of a JSON object (exact key first, then any case); None for a missing key or a non-object."""
    if not isinstance(obj, dict):
        return None
    if name in obj:
        return obj[name]
    low = name.lower()
    for key in obj:
        if isinstance(key, str) and key.lower() == low:
            return obj[key]
    return None


def has_prop(obj, name):
    if not isinstance(obj, dict):
        return False
    low = name.lower()
    return any(isinstance(k, str) and k.lower() == low for k in obj)


def ieq(a, b):
    return s(a).lower() == s(b).lower()


def icontains(values, value):
    low = s(value).lower()
    return any(s(v).lower() == low for v in values)


def to_name(kind, value):
    """Old name -> new name (templates NAMES, old names table). A new or unknown value comes back unchanged."""
    table = NAME_MAP.get(kind)
    if table is None:
        fail("unknown name kind '%s' (CardState, Phase, TicketState, Verdict, Receipt)." % kind)
    if value:
        for old, new in table.items():
            if old.lower() == str(value).lower():
                return new
    return value


def one_line(text):
    if text is None:
        return ""
    return re.sub(r"\s{2,}", " ", re.sub(r"[\r\n\t]+", " ", str(text))).strip()


def now():
    return datetime.datetime.now()


def now_text(when):
    return when.strftime("%Y-%m-%dT%H:%M")


def short_time(when):
    return when.strftime("%d/%m %H:%M")


def short(digest):
    if digest and len(digest) >= 12:
        return digest[:12]
    return DASH


def parse_at(text):
    """'yyyy-MM-ddTHH:mm' or 'yyyy-MM-ddTHH:mm:ss' -> datetime, else None."""
    text = s(text)
    for pattern, fmt in ((r"^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}$", "%Y-%m-%dT%H:%M"),
                         (r"^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}$", "%Y-%m-%dT%H:%M:%S")):
        if re.match(pattern, text):
            try:
                return datetime.datetime.strptime(text, fmt)
            except ValueError:
                return None
    return None


def sha256_text(text):
    return hashlib.sha256(text.encode("utf-8")).hexdigest()


def sha256_file(full):
    h = hashlib.sha256()
    with open(full, "rb") as handle:
        for block in iter(lambda: handle.read(1 << 20), b""):
            h.update(block)
    return h.hexdigest()


# ---------------------------------------------------------------- JSON (own writer: the 2.0 layout, no BOM)

def _json_string(text):
    parts = ['"']
    for ch in text:
        code = ord(ch)
        if ch == '"':
            parts.append('\\"')
        elif ch == "\\":
            parts.append("\\\\")
        elif code == 10:
            parts.append("\\n")
        elif code == 13:
            parts.append("\\r")
        elif code == 9:
            parts.append("\\t")
        elif code < 32:
            parts.append("\\u%04x" % code)
        else:
            parts.append(ch)
    parts.append('"')
    return "".join(parts)


def _json_number(value):
    if isinstance(value, float):
        if value.is_integer() and abs(value) < 1e15:
            return str(int(value))
        return repr(value).replace("e", "E")
    return str(value)


def _scalar(value):
    return value is None or isinstance(value, (str, bool, int, float))


def to_json(value, indent=0):
    """The layout of the 2.0 receipts and tickets: two-space indent; an object whose values are all scalars and that
    is not at the top is written on one line ({ "a": 1, "b": "x" }); lists one item per line."""
    pad = " " * indent
    pad2 = " " * (indent + 2)
    if value is None:
        return "null"
    if isinstance(value, str):
        return _json_string(value)
    if isinstance(value, bool):
        return "true" if value else "false"
    if isinstance(value, (int, float)):
        return _json_number(value)
    if isinstance(value, dict):
        if not value:
            return "{}"
        if indent > 0 and all(_scalar(v) for v in value.values()):
            return "{ " + ", ".join(_json_string(str(k)) + ": " + to_json(v, 0) for k, v in value.items()) + " }"
        parts = [pad2 + _json_string(str(k)) + ": " + to_json(v, indent + 2) for k, v in value.items()]
        return "{\n" + ",\n".join(parts) + "\n" + pad + "}"
    if isinstance(value, (list, tuple)):
        if not value:
            return "[]"
        return "[\n" + ",\n".join(pad2 + to_json(v, indent + 2) for v in value) + "\n" + pad + "]"
    return _json_string(str(value))


def parse_json_text(text, what):
    try:
        return json.loads(text)
    except ValueError as exc:
        refuse("malformed JSON in '%s': %s" % (what, exc))


def read_json(path):
    return parse_json_text(read_text(path), path)


def _sort_key(name):
    """Order of a case-sensitive culture sort for config keys: letters case-insensitively, lower case first."""
    return (name.casefold(), [c.isupper() for c in name])


def plain(value):
    """A JSON value of the config as a plain value for hashing: objects with sorted keys, lists in order."""
    if value is None or isinstance(value, (str, bool, int, float)):
        return value
    if isinstance(value, dict):
        return dict((k, plain(value[k])) for k in sorted((str(k) for k in value), key=_sort_key))
    if isinstance(value, (list, tuple)):
        return [plain(v) for v in value]
    return str(value)


# ---------------------------------------------------------------- text files

def read_bytes(path):
    with open(path, "rb") as handle:
        return handle.read()


def decode_text(data):
    """Bytes -> text: a UTF-8 / UTF-16 byte order mark is honoured and dropped; bad bytes become U+FFFD."""
    if data.startswith(b"\xef\xbb\xbf"):
        return data[3:].decode("utf-8", "replace")
    if data.startswith(b"\xff\xfe"):
        return data[2:].decode("utf-16-le", "replace")
    if data.startswith(b"\xfe\xff"):
        return data[2:].decode("utf-16-be", "replace")
    return data.decode("utf-8", "replace")


def read_text(path):
    return decode_text(read_bytes(path))


def write_text(path, text, new=False):
    """new: never overwrites (exclusive create). Otherwise write <file>.tmp and replace (no half-written file).
    The file is read back and must equal the text."""
    data = text.encode("utf-8")
    if new:
        with open(path, "xb") as handle:
            handle.write(data)
    else:
        tmp = path + ".tmp"
        with open(tmp, "wb") as handle:
            handle.write(data)
        os.replace(tmp, path)
    if read_bytes(path) != data:
        fail("re-read of '%s' differs from what was written." % path)


def add_line(path, line):
    """Append-only: one line, old content untouched (a missing final newline is added first)."""
    prefix = b""
    if os.path.isfile(path) and os.path.getsize(path) > 0:
        with open(path, "rb") as handle:
            handle.seek(-1, os.SEEK_END)
            if handle.read(1) != b"\n":
                prefix = b"\n"
    with open(path, "ab") as handle:
        handle.write(prefix + (line + "\n").encode("utf-8"))


def ensure_dir(path):
    if not os.path.isdir(path):
        os.makedirs(path)


def is_link(path, st=None):
    """True for a symbolic link or any other reparse point (a junction on Windows)."""
    if os.path.islink(path):
        return True
    try:
        st = st or os.lstat(path)
    except OSError:
        return False
    return bool(getattr(st, "st_file_attributes", 0) & REPARSE) or stat.S_ISLNK(st.st_mode)


def link_target(path):
    try:
        return os.readlink(path)
    except (OSError, ValueError, NotImplementedError, AttributeError):
        return "?"


def join(root, rel):
    """root + a relative path with '/' separators."""
    return os.path.join(root, *[p for p in rel.replace("\\", "/").split("/") if p])


# ======================================================================================
# THE path-list function. Every file listing, folder listing and path comparison is here.
# ======================================================================================
def path_list(kind, where=None, skip=(), directory=False, pattern="*", old=None, new=None):
    """
    path_list("under", dir, skip=names)  every file below dir (recursive, hidden included), sorted by relative path;
                                         a junction / symlink anywhere below -> REFUSED (it would escape the zone).
                                         Missing dir -> []. skip: folder names that are not entered (zones.ignore).
                                         Entries: rel ('/'), full, length, time (local datetime).
    path_list("item", file)              the one file as a list of one entry (rel ''), for a single-file zone; a link
                                         -> REFUSED. Missing file or a folder -> [].
    path_list("in", dir, directory=, pattern=)  names of the direct children (files, or folders), sorted.
    path_list("compare", old=, new=)     compare two lists of entries with .path and .hash by path, case-insensitive:
                                         added / changed (hash or case differs) / removed (hash '-'). A rename is old
                                         path removed + new path added. Output sorted by path.
    """
    if kind == "under":
        base = os.path.abspath(where).rstrip("\\/")
        if not os.path.isdir(base):
            return []
        skip_low = set(str(n).lower() for n in skip)
        items = []
        stack = [base]
        while stack:
            folder = stack.pop()
            with os.scandir(folder) as entries:
                children = list(entries)
            for e in children:
                is_dir = e.is_dir(follow_symlinks=False)
                if skip_low and is_dir and e.name.lower() in skip_low:
                    continue
                st = e.stat(follow_symlinks=False)
                if e.is_symlink() or (getattr(st, "st_file_attributes", 0) & REPARSE):
                    refuse("junction / symlink '%s' -> '%s' (links are not allowed in a zone or target; list the "
                           "target as its own zone)." % (e.path, link_target(e.path)))
                if is_dir:
                    stack.append(e.path)
                else:
                    items.append(Rec(rel=e.path[len(base) + 1:].replace("\\", "/"), full=e.path, length=st.st_size,
                                     time=datetime.datetime.fromtimestamp(st.st_mtime)))
        items.sort(key=lambda x: x.rel)
        return items
    if kind == "item":
        full = os.path.abspath(where)
        if not os.path.lexists(full) or os.path.isdir(full):
            return []
        if is_link(full):
            refuse("junction / symlink '%s' -> '%s' (links are not allowed in a zone or target; list the target "
                   "as its own zone)." % (full, link_target(full)))
        if not os.path.isfile(full):
            return []
        st = os.stat(full)
        return [Rec(rel="", full=full, length=st.st_size, time=datetime.datetime.fromtimestamp(st.st_mtime))]
    if kind == "in":
        if not where or not os.path.isdir(where):
            return []
        names = []
        with os.scandir(where) as entries:
            for e in entries:
                if directory:
                    if e.is_dir():
                        names.append(e.name)
                elif e.is_file() and _name_matches(e.name, pattern):
                    names.append(e.name)
        names.sort()
        return names
    if kind == "compare":
        old_map = {}
        for o in old or ():
            old_map[o.path.lower()] = o
        seen = set()
        result = []
        for x in new or ():
            seen.add(x.path.lower())
            o = old_map.get(x.path.lower())
            if o is None:
                result.append(Rec(path=x.path, hash=x.hash, change="added"))
            elif o.hash != x.hash or o.path != x.path:
                result.append(Rec(path=x.path, hash=x.hash, change="changed"))
        for o in old or ():
            if o.path.lower() not in seen:
                result.append(Rec(path=o.path, hash="-", change="removed"))
        result.sort(key=lambda x: x.path)
        return result
    raise ValueError("path_list: unknown kind %r" % kind)


def _name_matches(name, pattern):
    if pattern == "*":
        return True
    rx = "^" + re.escape(pattern.lower()).replace("\\*", ".*").replace("\\?", ".") + "$"
    return re.match(rx, name.lower()) is not None


# ---------------------------------------------------------------- secrets

def find_secrets_in_text(text):
    """[(line number, rule id)] - never the matched value."""
    hits = []
    for i, line in enumerate(text.replace("\r\n", "\n").split("\n")):
        for rule, rx in SECRET_RULES:
            if rx.search(line):
                hits.append((i + 1, rule))
    return hits


def assert_clean_text(texts):
    for text in texts:
        if not text:
            continue
        hits = find_secrets_in_text(text)
        if hits:
            refuse("text looks like a secret or session ID (rule %s); tickets and logs never carry them." % hits[0][1])


# ---------------------------------------------------------------- project root + config

def is_project(folder):
    return os.path.isfile(join(folder, CFG_REL))


def resolve_root(root, start_from=None):
    """--root, else the current folder upward, else start_from upward: the first folder holding the config."""
    if root:
        full = os.path.abspath(root).rstrip("\\/") or os.path.abspath(root)
        if not is_project(full):
            refuse("'%s' is not a project root (no %s) - %s." % (full, CFG_REL, CFG_HINT))
        return full
    for start in (os.getcwd(), start_from):
        if not start:
            continue
        d = os.path.abspath(start)
        while d:
            if is_project(d):
                return d
            parent = os.path.dirname(d)
            if not parent or parent == d:
                break
            d = parent
    refuse("no project root (%s) above the current folder or '%s'; pass --root - %s." % (CFG_REL, start_from, CFG_HINT))


class Project(object):
    """The project root and its config (.workflow/workflow.config.json + the optional common file)."""

    def __init__(self, root):
        self.root = root
        f = join(root, CFG_REL)
        if not os.path.isfile(f):
            refuse("%s not found in '%s' - %s." % (CFG_REL, root, CFG_HINT))
        try:
            cfg = json.loads(read_text(f))
        except (ValueError, OSError) as exc:
            refuse("%s unreadable (%s) - %s." % (CFG_REL, exc, CFG_HINT))
        schema = s(prop(cfg, "schema"))
        if schema not in SCHEMAS:
            refuse("%s: schema must be 3 (or 2 / 1, the old layouts) - got '%s' - %s." % (CFG_REL, schema, CFG_HINT))
        self.cfg = cfg
        self.schema = int(schema)
        # optional common file at the project root: only 'mode' and 'approver' are read from it, and only when the
        # project config leaves them out. An unreadable common file is ignored.
        self.common = None
        self.common_rel = COMMON_REL
        if not os.path.isfile(join(root, COMMON_REL)) and os.path.isfile(join(root, OLD_COMMON_REL)):
            self.common_rel = OLD_COMMON_REL
        cf = join(root, self.common_rel)
        if os.path.isfile(cf):
            try:
                self.common = json.loads(read_text(cf))
            except (ValueError, OSError):
                self.common = None
        self.mode()
        self.zones_mode()                       # a wrong value is refused at once, by every command
        review = s(prop(prop(cfg, "solo"), "review"))
        if review and review.strip().lower() != "subagent":
            refuse("%s: solo.review must be 'subagent' (got '%s'); a single review is waived by the approver's line "
                   "in the card, not by the config." % (CFG_REL, review))

    # ---- keys

    def get(self, name):
        if name in TEAM_KEYS:
            value = prop(prop(self.cfg, "team"), name)
            if value is not None:
                return value
        return prop(self.cfg, name)

    def mode(self):
        """mode: project config, else the common file, else the default (schema 2 / 3: solo; schema 1: multi).
        Returns solo or multi; the old value team is read as multi."""
        m, src = s(prop(self.cfg, "mode")), CFG_REL
        if not m:
            m, src = s(prop(self.common, "mode")), self.common_rel
        if not m:
            return "multi" if self.schema == 1 else "solo"
        m = m.strip().lower()
        m = OLD_MODES.get(m, m)
        if m not in MODES:
            refuse("%s: mode must be solo or multi (got '%s')." % (src, m))
        return m

    def multi(self):
        return self.mode() == "multi"

    def old_schema_hint(self):
        """One line for a schema 1 / 2 config (read as before); '' for schema 3."""
        if self.schema >= SCHEMA:
            return ""
        return ("NOTE: %s is schema %d; it is read as before (mode team = multi). Run the Q Kit installer "
                "(tools/install/qkit_setup.py config) to move it to schema %d." % (CFG_REL, self.schema, SCHEMA))

    def solo(self):
        return self.mode() == "solo"

    def zones_mode(self):
        z = s(prop(prop(self.cfg, "zones"), "mode"))
        if not z:
            return "task-folder" if self.schema == 1 else "in-place"
        z = z.strip().lower()
        if z not in ("in-place", "task-folder"):
            refuse("%s: zones.mode must be in-place or task-folder (got '%s')." % (CFG_REL, z))
        return z

    def zone_ignore(self):
        """zones.ignore: folder NAMES that are not entered when an in-place zone is listed (caches, dependencies)."""
        zones = prop(self.cfg, "zones")
        if not has_prop(zones, "ignore"):
            return list(DEFAULT_IGNORE)
        raw = prop(zones, "ignore")
        values = raw if isinstance(raw, list) else [raw]
        names = [s(v) for v in values if v is not None and s(v)]
        bad = [n for n in names if not re.match(r"^[A-Za-z0-9._\-]+$", n) or n in (".", "..")]
        if bad:
            refuse("%s: zones.ignore holds folder names only (letters, digits, _ . -), got '%s'." % (CFG_REL, bad[0]))
        return names

    def release_apply(self):
        value = prop(prop(self.cfg, "release"), "apply")
        if value is None:
            return True
        if isinstance(value, bool):
            return value
        refuse("%s: release.apply must be true or false." % CFG_REL)

    def rel(self, key):
        """paths.<key> as a relative path with '/' (no leading / trailing slash); a rooted path or '..' is refused."""
        value = ""
        paths = self.get("paths")
        if paths:
            value = s(prop(paths, key))
        if not value:
            value = (DEFAULT_PATHS1 if self.schema == 1 else DEFAULT_PATHS).get(key, "")
        value = value.replace("\\", "/").strip().strip("/")
        if not value or ":" in value or any(p in ("..", "") for p in value.split("/")):
            refuse("%s: paths.%s '%s' must be a plain relative path." % (CFG_REL, key, value))
        return value

    def tasks_prefix(self):
        """paths.tasks ('' = the project root): the folder that holds <YYYY-MM>/<DD_NN-task>/ ('' or 'x/y/')."""
        value = s(prop(self.get("paths"), "tasks"))
        if not value.strip().strip("/\\."):
            return ""
        return self.rel("tasks") + "/"

    def path(self, key):
        return join(self.root, self.rel(key))

    def cfg_list(self, name):
        value = self.get(name)
        values = value if isinstance(value, list) else ([] if value is None else [value])
        return [s(v) for v in values if v is not None and s(v)]

    def number(self, group, key, default):
        g = self.get(group)
        value = prop(g, key) if g else None
        if value is None or s(value) == "":
            return float(default)
        try:
            if isinstance(value, bool):
                raise ValueError("bool")
            number = float(s(value))
        except ValueError:
            number = -1.0
        if not number > 0:
            refuse("%s: %s.%s must be a positive number." % (CFG_REL, group, key))
        return number

    def approver(self):
        """The approver's name as it starts an approval / waiver line in Decisions: one word."""
        one = r"^[A-Za-z0-9_.-]{1,40}$"
        for key in ("approver", "approval_name"):
            name = s(prop(self.cfg, key))
            if name:
                if not re.match(one, name):
                    refuse("%s: %s '%s' must be one word (letters, digits, _ . -)." % (CFG_REL, key, name))
                return name
        for name in (s(prop(self.common, "approver")), s(prop(self.cfg, "owner_name"))):
            if name and re.match(one, name):
                return name
        return "owner"

    def assert_role(self, role, what="--as"):
        if not role:
            refuse("%s is required (one of %s)." % (what, ", ".join(ROLES)))
        r = role.upper()
        if r not in ROLES:
            refuse("%s '%s' is not a role (%s)." % (what, role, ", ".join(ROLES)))
        if r == "SOLO" and not self.solo():
            refuse("%s SOLO is only for mode solo; this project is mode multi (use LEAD, DOCS, BUILD, REVIEW or OPS)."
                   % what)
        return r

    def who(self, team_role):
        """In mode solo the one session does every step as SOLO; hints and logs name SOLO in place of the role."""
        return "SOLO" if self.solo() else team_role

    # ---- protected / shared paths (config: protected_paths, team.shared_paths, team.shared_paths_except)

    def protected(self, path):
        if ".." in path.replace("\\", "/").split("/"):
            return True
        return path_in_list(path, self.cfg_list("protected_paths"))

    def shared(self, path):
        """shared = installed by DOCS in mode multi (team.shared_paths; a protected path is always shared)."""
        if self.protected(path):
            return True
        if path_in_list(path, self.cfg_list("shared_paths_except")):
            return False
        return path_in_list(path, self.cfg_list("shared_paths"))


# Match rules, case-insensitive, '\' = '/':
#   entry ending in '/'            -> a folder: the path starts with it, or the folder appears anywhere in the path
#   entry without '/'              -> a file name: the last segment equals it (e.g. AGENTS.md anywhere);
#   entry with '/' not at the end  -> one file: the whole path equals it.
def path_in_list(path, entries):
    p = path.replace("\\", "/").lower().lstrip("/")
    leaf = p.split("/")[-1]
    for e in entries:
        n = str(e).replace("\\", "/").strip().lower().lstrip("/")
        if not n:
            continue
        if n.endswith("/"):
            if p.startswith(n) or ("/" + n) in p:
                return True
        elif "/" not in n:
            if leaf == n:
                return True
        elif p == n:
            return True
    return False
