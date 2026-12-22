"""Installer core shared by the four plugins: install record, backup, rollback, settings merge.

A plugin's ``setup/install.py`` describes what it installs with a ``Package`` and calls
``plan_install`` (dry run, writes nothing), then ``apply`` when the user agreed.

Rules:

* Dry run first. ``plan_*`` never writes.
* Back up first, write after. Every file that is about to change or go away is copied to
  ``<state>/backup/<yyyyMMdd-HHmmss>/`` with ``backup-manifest.json`` (path, SHA-256 before / after, action);
  the copies are checked before anything is written.
* Rollback. ``rollback`` puts every file back byte for byte and checks SHA-256; a file the run created is
  deleted only while it is still exactly as created. A file the user changed after the run is first copied to
  ``changed-after/`` in the backup folder. A failure inside ``apply`` rolls back by itself.
* Never overwrite a file the user changed. Three-way check: SHA-256 in the install record, the file on disk,
  the new file. A changed file is kept; the new version goes to ``<state>/pending/`` for a manual merge.
* A file that is not in the install record (a foreign file with the same name) stops the install unless
  ``adopt`` is set; with ``adopt`` it is backed up and replaced.
* ``settings.json``: only hook entries that call one of the package's own scripts and that the record lists
  are replaced; ``permissions.allow`` lines are added, and removed on uninstall only when the record says the
  installer added them. Everything else in the file stays as it is.
* Text blocks (for example in ``CLAUDE.md``) live between ``<!-- BEGIN qkit:<package> -->`` and
  ``<!-- END qkit:<package> -->``; only that part is replaced, and only when it is unchanged.
* Running the same install twice gives "nothing to do" the second time.
* ``apply`` first checks that the disk is still as the dry run saw it (every file the plan looked at, and
  ``settings.json``); when anything changed it stops and writes nothing.
* Text files (a text suffix, see TEXT_SUFFIXES, and no NUL byte) are compared with line endings normalised
  (CRLF -> LF), so a clone with CRLF line endings is not taken for a user edit; any other file is compared
  byte for byte. Backups and rollback compare the exact bytes.
* A file the user already had (same content, or taken over with adopt) is marked "user" in the install
  record: an uninstall, or a later version that no longer ships it, leaves it in place.
* Messages: every report line, stop reason and error has a key in the core string tables (``i18n/*.json``);
  ``describe``, ``describe_rollback`` and ``InstallError.message`` give them in the user's language.

Standard library only, Python 3.8+.
"""
import datetime
import hashlib
import json
import os
import re
import shutil

SCHEMA = 1
RECORD = "install-record.json"
BACKUP = "backup"
PENDING = "pending"
BACKUP_MANIFEST = "backup-manifest.json"
CHANGED_AFTER = "changed-after"                   # in a backup: files the user changed after that run
SETTINGS = ".claude/settings.json"
BEGIN = "<!-- BEGIN qkit:%s -->"
END = "<!-- END qkit:%s -->"
OLD_BEGIN = "<!-- BEGIN ai-skills:%s -->"      # markers before 3.1.0: found, replaced by the new ones on update
OLD_END = "<!-- END ai-skills:%s -->"
OLDEST_UPGRADE = (2, 1, 0)                         # an older install goes to VIA_VERSION first
NOT_UPGRADED = ((3, 0, 0),)                        # never released: to VIA_VERSION first as well
VIA_VERSION = "3.0.1"

# file operations
ADD, UPDATE, SAME, KEEP_USER, FOREIGN, ADOPT, REMOVE, KEEP_ORPHAN = (
    "add", "update", "same", "keep-user", "foreign", "adopt", "remove", "keep-orphan")
CHANGING = (ADD, UPDATE, ADOPT, REMOVE)


_EN = None


def _english():
    """The English core table (text of InstallError.__str__)."""
    global _EN
    if _EN is None:
        try:
            with open(os.path.join(strings_folder(), "en.json"), "rb") as handle:
                _EN = json.loads(handle.read().decode("utf-8-sig"))
        except (OSError, ValueError):
            _EN = {}
    return _EN


def _format(text, fields):
    try:
        return text.format(**fields)
    except (KeyError, IndexError, ValueError):
        return text


class InstallError(Exception):
    """Error with a message key ("error.*" in the core string tables). str() is English;
    message(strings) is in the language of strings (aiskills.i18n.Strings). A field that is itself an
    InstallError is shown in the same language."""

    def __init__(self, key, **fields):
        self.key = key
        self.fields = fields
        Exception.__init__(self, self.message())

    def message(self, strings=None):
        fields = dict((k, v.message(strings) if isinstance(v, InstallError) else v) for k, v in self.fields.items())
        text = strings.t(self.key) if strings is not None else _english().get(self.key, self.key)
        return _format(text, fields)


class Package(object):
    """What one plugin installs into a project.

    name          plugin name (kb, flow, writing-style, design)
    version       plugin version
    state_dir     the plugin's state folder, relative to the project (".qkb", ".workflow", ...)
    files         list of (source path on disk, destination path relative to the project, "/" separators)
    hooks         {event: [hook group, ...]} for .claude/settings.json, or None
    allow         list of permissions.allow lines, or None
    owned_scripts file names of the package's hook scripts (new and old names); a settings hook entry whose
                  command calls one of them belongs to the package
    blocks        list of (file relative to the project, text); the text is wrapped in the package markers
    """

    def __init__(self, name, version, state_dir, files=(), hooks=None, allow=None, owned_scripts=(), blocks=()):
        self.name = name
        self.version = version
        self.state_dir = state_dir.replace("\\", "/").strip("/")
        self.files = [(src, dest.replace("\\", "/")) for src, dest in files]
        self.hooks = hooks
        self.allow = list(allow or [])
        self.owned_scripts = list(owned_scripts)
        self.blocks = list(blocks)


# ---------------------------------------------------------------- helpers

def sha256_bytes(data):
    return hashlib.sha256(data).hexdigest()


def sha256_file(path):
    digest = hashlib.sha256()
    with open(path, "rb") as handle:
        for chunk in iter(lambda: handle.read(65536), b""):
            digest.update(chunk)
    return digest.hexdigest()


TEXT_SUFFIXES = (".md", ".txt", ".json", ".jsonl", ".py", ".sh", ".ps1", ".psm1", ".bat", ".cmd", ".css", ".scss",
                 ".html", ".htm", ".js", ".mjs", ".cjs", ".ts", ".tsx", ".jsx", ".vue", ".svg", ".xml", ".yml",
                 ".yaml", ".toml", ".ini", ".cfg", ".csv", ".tsv", ".sql", ".rst")


def is_text(data, path=None):
    """True for a text file: no NUL byte and, when the path is known, a text suffix (TEXT_SUFFIXES).
    Text without a path is a text block (for example in CLAUDE.md)."""
    if b"\0" in data:
        return False
    return path is None or os.path.splitext(path)[1].lower() in TEXT_SUFFIXES


def content_bytes(data, path=None):
    """Bytes used to compare content: for a text file (is_text) CRLF line endings become LF; any other file is
    compared byte for byte."""
    return data.replace(b"\r\n", b"\n") if is_text(data, path) else data


def content_sha(data, path=None):
    """SHA-256 of the content with line endings normalised for text files (see content_bytes)."""
    return sha256_bytes(content_bytes(data, path))


def content_sha_file(path):
    return content_sha(read_bytes(path), path)


def disk_sha(target, rel):
    """Exact SHA-256 of a file in the project, "dir" for a folder, None when nothing is there."""
    path = safe_join(target, rel)
    if os.path.isfile(path):
        return sha256_file(path)
    return "dir" if os.path.exists(path) else None


def canonical(obj):
    return json.dumps(obj, sort_keys=True, ensure_ascii=False, separators=(",", ":"))


def sha256_json(obj):
    return sha256_bytes(canonical(obj).encode("utf-8"))


def safe_join(target, rel):
    """Absolute path of rel inside target; InstallError when rel leaves target."""
    if not rel or rel.startswith("/") or re.match(r"^[A-Za-z]:", rel) or "\\" in rel:
        raise InstallError("error.bad_path", path=rel)
    parts = rel.split("/")
    if any(p in ("", ".", "..") for p in parts):
        raise InstallError("error.bad_path", path=rel)
    root = os.path.realpath(target)
    full = os.path.realpath(os.path.join(root, *parts))
    try:
        inside = os.path.commonpath([root, full]) == root
    except ValueError:
        inside = False
    if not inside:
        raise InstallError("error.outside", path=rel)
    return os.path.join(root, *parts)


def read_bytes(path):
    with open(path, "rb") as handle:
        return handle.read()


def write_bytes(path, data):
    folder = os.path.dirname(path)
    if folder and not os.path.isdir(folder):
        os.makedirs(folder)
    tmp = path + ".qkit-tmp"
    with open(tmp, "wb") as handle:
        handle.write(data)
    os.replace(tmp, path)


def read_record(target, package):
    path = safe_join(target, package.state_dir + "/" + RECORD)
    if not os.path.isfile(path):
        return None
    try:
        data = json.loads(read_bytes(path).decode("utf-8-sig"))
    except ValueError:
        raise InstallError("error.record_json", path=package.state_dir + "/" + RECORD)
    if not isinstance(data, dict) or data.get("schema") != SCHEMA:
        raise InstallError("error.record_format", path=package.state_dir + "/" + RECORD)
    return data


def too_old(version):
    """True when an install of this version must be taken to VIA_VERSION first."""
    match = re.match(r"^(\d+)\.(\d+)\.(\d+)", str(version or ""))
    if not match:
        return False
    found = tuple(int(n) for n in match.groups())
    return found < OLDEST_UPGRADE or found in NOT_UPGRADED


def _record_files(record):
    return dict((e["dest"], e["sha256"]) for e in (record or {}).get("files", []))


def _record_user(record):
    """Files of the record that were the user's before the install (same content already there, or adopted):
    an uninstall or a later version that drops them leaves them in place."""
    return set(e["dest"] for e in (record or {}).get("files", []) if e.get("user"))


# ---------------------------------------------------------------- settings.json

def _owned(command, scripts):
    for name in scripts:
        if re.search(r"(^|[\\/\"' ])" + re.escape(name) + r"($|[\"' ])", command or ""):
            return name
    return None


def _entries(settings):
    """(event, group index, entry index, entry) for every hook entry."""
    hooks = settings.get("hooks") if isinstance(settings, dict) else None
    for event, groups in (hooks.items() if isinstance(hooks, dict) else ()):
        for gi, group in enumerate(groups if isinstance(groups, list) else ()):
            for ei, entry in enumerate((group.get("hooks") if isinstance(group, dict) else None) or ()):
                if isinstance(entry, dict):
                    yield event, gi, ei, entry


def entry_key(event, group, entry, scripts):
    """Identity of a package hook entry: event + matcher + script (+ first argument)."""
    command = entry.get("command", "")
    script = _owned(command, scripts)
    tail = command.split(script, 1)[1] if script else ""
    arg = re.match(r"[\"']?\s+(\w+)", tail)
    return "%s|%s|%s|%s" % (event, group.get("matcher", ""), script, arg.group(1) if arg else "")


def merge_settings(current, package, record, adopt=False):
    """New settings dict and a report for one package.

    Returns (new_settings, report, rec) where report is a list of (op, key) and rec is the settings part of
    the new install record: {"entries": {key: sha}, "allow_added": [...]} (+ "allow_created" /
    "permissions_created" when the install made that key, so the uninstall can take it away again).
    An entry that is already exactly as the package wants stays where it is and is not reported. An entry of the
    install record that the package no longer wants is removed and reported (REMOVE).
    """
    settings = json.loads(json.dumps(current if isinstance(current, dict) else {}))
    old = (record or {}).get("settings") or {}
    old_entries = old.get("entries") or {}
    report = []
    wanted = {}
    for event, groups in (package.hooks or {}).items():
        for group in groups:
            for entry in group.get("hooks", []):
                if not _owned(entry.get("command", ""), package.owned_scripts):
                    raise InstallError("error.hook_not_owned", event=event)
                wanted[entry_key(event, group, entry, package.owned_scripts)] = (event, group, entry)

    kept_user = set()
    in_place = set()
    remove = []
    for event, gi, ei, entry in list(_entries(settings)):
        if not _owned(entry.get("command", ""), package.owned_scripts):
            continue
        group = settings["hooks"][event][gi]
        key = entry_key(event, group, entry, package.owned_scripts)
        sha = sha256_json(entry)
        if key in wanted and key not in in_place and sha == sha256_json(wanted[key][2]):
            in_place.add(key)                      # already as wanted: keep its place, report nothing
        elif old_entries.get(key) == sha or adopt or (key in wanted and sha == sha256_json(wanted[key][2])):
            remove.append((event, gi, ei, key))
        else:
            kept_user.add(key)
            report.append((KEEP_USER, key))
    for event, gi, ei, key in sorted(remove, key=lambda r: r[:3], reverse=True):
        del settings["hooks"][event][gi]["hooks"][ei]
    for key in sorted(set(r[3] for r in remove)):
        if key not in wanted and key not in kept_user and key not in in_place:
            report.append((REMOVE, key))
    for event in list((settings.get("hooks") or {}).keys()):
        groups = settings["hooks"][event]
        settings["hooks"][event] = [g for g in groups if not (isinstance(g, dict) and g.get("hooks") == [])]
        if not settings["hooks"][event]:
            del settings["hooks"][event]
    if "hooks" in settings and not settings["hooks"]:
        del settings["hooks"]

    rec = {"entries": {}, "allow_added": []}
    for key, (event, group, entry) in wanted.items():
        if key in kept_user:
            continue
        rec["entries"][key] = sha256_json(entry)
        if key in in_place:
            continue
        new_group = dict((k, v) for k, v in group.items() if k != "hooks")
        new_group["hooks"] = [entry]
        settings.setdefault("hooks", {}).setdefault(event, []).append(new_group)
        report.append((UPDATE if key in old_entries else ADD, key))

    allow_old = list(old.get("allow_added") or [])
    perms = settings.get("permissions")
    had_perms = isinstance(perms, dict)
    had_allow = had_perms and "allow" in perms
    allow = list((perms or {}).get("allow") or [])
    for line in package.allow:
        if line not in allow:
            allow.append(line)
            rec["allow_added"].append(line)
            report.append((ADD, "allow:" + line))
        elif line in allow_old:
            rec["allow_added"].append(line)
    for line in allow_old:
        if line not in package.allow and line in allow:
            allow.remove(line)
            report.append((REMOVE, "allow:" + line))
    if had_allow or allow:                         # never add an empty "allow" the user did not have
        if not had_perms:
            settings["permissions"] = {}
            rec["permissions_created"] = True
        elif old.get("permissions_created"):
            rec["permissions_created"] = True
        if not had_allow:
            rec["allow_created"] = True
        elif old.get("allow_created"):
            rec["allow_created"] = True
        settings["permissions"]["allow"] = allow
    return settings, report, rec


def unmerge_settings(current, package, record):
    """Settings without the package's own unchanged entries and added allow lines. An "allow" list or a
    "permissions" object that the install created is taken away again when it is empty."""
    settings = json.loads(json.dumps(current if isinstance(current, dict) else {}))
    old = (record or {}).get("settings") or {}
    old_entries = old.get("entries") or {}
    report = []
    remove = []
    for event, gi, ei, entry in list(_entries(settings)):
        if not _owned(entry.get("command", ""), package.owned_scripts):
            continue
        key = entry_key(event, settings["hooks"][event][gi], entry, package.owned_scripts)
        if old_entries.get(key) == sha256_json(entry):
            remove.append((event, gi, ei))
            report.append((REMOVE, key))
        else:
            report.append((KEEP_USER, key))
    for event, gi, ei in sorted(remove, reverse=True):
        del settings["hooks"][event][gi]["hooks"][ei]
    for event in list((settings.get("hooks") or {}).keys()):
        settings["hooks"][event] = [g for g in settings["hooks"][event]
                                    if not (isinstance(g, dict) and g.get("hooks") == [])]
        if not settings["hooks"][event]:
            del settings["hooks"][event]
    if "hooks" in settings and not settings["hooks"]:
        del settings["hooks"]
    perms = settings.get("permissions")
    allow = (perms or {}).get("allow") if isinstance(perms, dict) else None
    if isinstance(allow, list):
        for line in old.get("allow_added") or []:
            if line in allow:
                allow.remove(line)
                report.append((REMOVE, "allow:" + line))
        if not allow and old.get("allow_created"):
            del perms["allow"]
    if isinstance(perms, dict) and not perms and old.get("permissions_created"):
        del settings["permissions"]
    return settings, report


def drop_recorded_entries(current, record):
    """Settings without the hook entries that an install record lists and that are still exactly as that install
    wrote them (same SHA-256), without knowing the package. Used by tools/install/qkit_setup.py when a folder install
    gives way to the plugin install (--way plugin). An entry the user changed stays. Returns (settings, removed keys)."""
    settings = json.loads(json.dumps(current if isinstance(current, dict) else {}))
    wanted = dict(((record or {}).get("settings") or {}).get("entries") or {})
    by_sha = {}
    for key, sha in wanted.items():
        by_sha.setdefault(sha, []).append(key)
    removed, drop = [], []
    for event, gi, ei, entry in list(_entries(settings)):
        keys = [k for k in by_sha.get(sha256_json(entry), []) if k.split("|", 1)[0] == event]
        if keys:
            drop.append((event, gi, ei))
            removed.append(keys[0])
            by_sha[sha256_json(entry)].remove(keys[0])
    for event, gi, ei in sorted(drop, reverse=True):
        del settings["hooks"][event][gi]["hooks"][ei]
    for event in list((settings.get("hooks") or {}).keys()):
        settings["hooks"][event] = [g for g in settings["hooks"][event]
                                    if not (isinstance(g, dict) and g.get("hooks") == [])]
        if not settings["hooks"][event]:
            del settings["hooks"][event]
    if "hooks" in settings and not settings["hooks"]:
        del settings["hooks"]
    return settings, sorted(removed)


def dump_json(obj):
    return (json.dumps(obj, ensure_ascii=False, indent=2) + "\n").encode("utf-8")


# ---------------------------------------------------------------- text blocks

def find_block(text, name):
    """(start, end, inner) of the package block in text, or None. end is after the END marker."""
    marks = [(BEGIN % name, END % name), (OLD_BEGIN % name, OLD_END % name)]
    if name.startswith("q-"):           # 2.x: the plugin had no "q-" yet (flow -> q-flow)
        marks.append((OLD_BEGIN % name[2:], OLD_END % name[2:]))
    for begin, end in marks:
        i = text.find(begin)
        if i >= 0:
            break
    else:
        return None
    j = text.find(end, i)
    if j < 0:
        raise InstallError("error.no_end_marker", name=name)
    inner = text[i + len(begin):j].strip("\r\n")
    return i, j + len(end), inner


def put_block(text, name, inner):
    block = "%s\n%s\n%s" % (BEGIN % name, inner.strip("\r\n"), END % name)
    found = find_block(text, name)
    if found:
        return text[:found[0]] + block + text[found[1]:]
    if text and not text.endswith("\n"):
        text += "\n"
    return text + ("\n" if text else "") + block + "\n"


def drop_block(text, name):
    """text without the package block. put_block adds one blank line before the block; it goes away with the block,
    so the file is the same as before the install. Text that follows the block keeps one blank line after the text
    before it."""
    found = find_block(text, name)
    if not found:
        return text
    head, tail = text[:found[0]], text[found[1]:]
    if not tail.strip("\r\n"):                       # the block was the last thing in the file
        return head[:-1] if head.endswith("\n\n") else head
    if head.endswith("\n\n") or not head:
        return head + tail.lstrip("\r\n")
    return head + tail


# ---------------------------------------------------------------- plan

class Plan(object):
    def __init__(self, target, package, record, uninstall=False):
        self.target = target
        self.package = package
        self.record = record
        self.uninstall = uninstall
        self.files = []          # dicts: op, dest, src, old, new
        self.settings = None     # dict: report, data (new bytes), rec, before (sha or None)
        self.blocks = []         # dicts: op, file, inner, data, sha
        self.blocked = []        # (key, fields) of the reasons that stop apply ("blocked.*" in the string tables)
        self.pending = []        # (dest, new bytes) for files the user changed
        self.disk = {}           # {project path: disk_sha} of every path the dry run looked at (checked by apply)

    def block(self, key, **fields):
        self.blocked.append((key, fields))

    def look(self, rel):
        """Remember the state of rel as the dry run saw it."""
        self.disk[rel] = disk_sha(self.target, rel)

    def version_change(self):
        """(old, new) when an install over an older record changes only the version, else None. The record must
        then be written too, or it keeps naming the old version although the new one is installed."""
        old = (self.record or {}).get("version")
        if self.uninstall or not self.record or old == self.package.version:
            return None
        return (old or "?", self.package.version)

    def changes(self):
        n = sum(1 for f in self.files if f["op"] in CHANGING)
        if self.version_change():
            n += 1
        if self.settings and self.settings["data"] is not None:
            n += 1
        n += sum(1 for b in self.blocks if b["op"] in (ADD, UPDATE, REMOVE))
        return n

    def lines(self):
        """[(op, key, fields)]: what changes, as keys of the string tables ("what.*", "blocked.*")."""
        out = []
        for f in self.files:
            if f["op"] != SAME:
                out.append((f["op"], "what.file", {"path": f["dest"]}))
        if self.settings:
            for op, key in self.settings["report"]:
                if key.startswith("allow:"):
                    out.append((op, "what.settings_allow", {"path": SETTINGS, "line": key[len("allow:"):]}))
                elif op == KEEP_USER and self.uninstall:
                    # the entry stays but calls a script this uninstall removes: the user must delete it
                    out.append((op, "what.settings_hook_kept", {"path": SETTINGS, "hook": key}))
                else:
                    out.append((op, "what.settings_hook", {"path": SETTINGS, "hook": key}))
        for b in self.blocks:
            if b["op"] != SAME:
                out.append((b["op"], "what.block", {"name": self.package.name, "path": b["file"]}))
        change = self.version_change()
        if change:
            out.append((UPDATE, "what.record_version", {"path": self.package.state_dir + "/" + RECORD,
                                                        "old": change[0], "new": change[1]}))
        for key, fields in self.blocked:
            out.append(("blocked", key, fields))
        return out


def plan_install(target, package, adopt=False):
    """Dry run of an install or update. Writes nothing."""
    record = read_record(target, package)
    known = _record_files(record)
    users = _record_user(record)
    plan = Plan(target, package, record)
    if record and too_old(record.get("version")) and not record.get("from_version_1"):
        plan.block("blocked.too_old", package=package.name, version=record.get("version"),
                   oldest=VIA_VERSION)
    new_dests = set()
    for src, dest in package.files:
        safe_join(target, dest)
        if dest in new_dests:
            raise InstallError("error.dest_twice", path=dest)
        new_dests.add(dest)
        data = read_bytes(src)
        new = content_sha(data, dest)
        path = safe_join(target, dest)
        plan.look(dest)
        item = {"dest": dest, "src": src, "new": new, "old": None, "op": ADD, "user": dest in users}
        if os.path.isfile(path):
            cur = content_sha_file(path)
            item["old"] = cur
            if cur == new:
                item["op"] = SAME
                if dest not in known:
                    item["user"] = True        # the user's own file, already the same: not the package's
            elif dest in known and known[dest] == cur:
                item["op"] = UPDATE
            elif dest in known:
                item["op"] = KEEP_USER
                plan.pending.append((dest, data))
            elif adopt:
                item["op"] = ADOPT
                item["user"] = True
            else:
                item["op"] = FOREIGN
                plan.block("blocked.foreign", package=package.name, path=dest)
        elif os.path.exists(path):
            plan.block("blocked.not_file", path=dest)
        plan.files.append(item)
    for dest, sha in sorted(known.items()):
        if dest in new_dests:
            continue
        path = safe_join(target, dest)
        plan.look(dest)
        if not os.path.isfile(path):
            continue
        cur = content_sha_file(path)
        plan.files.append({"dest": dest, "src": None, "new": None, "old": cur, "user": dest in users,
                           "op": REMOVE if cur == sha and dest not in users else KEEP_ORPHAN})
    _plan_settings(plan, adopt)
    _plan_blocks(plan)
    _look_state(plan)
    return plan


def _look_state(plan):
    """Remember the state files apply writes: the install record and the pending copies."""
    state = plan.package.state_dir
    plan.look(state + "/" + RECORD)
    for dest, _data in plan.pending:
        plan.look(state + "/" + PENDING + "/" + dest)


def plan_uninstall(target, package):
    """Dry run of an uninstall: unchanged files, own settings entries and unchanged blocks go away."""
    record = read_record(target, package)
    plan = Plan(target, package, record, uninstall=True)
    if record is None:
        plan.block("blocked.no_record", package=package.name, path=package.state_dir)
        return plan
    users = _record_user(record)
    for dest, sha in sorted(_record_files(record).items()):
        path = safe_join(target, dest)
        plan.look(dest)
        if not os.path.isfile(path):
            continue
        cur = content_sha_file(path)
        plan.files.append({"dest": dest, "src": None, "new": None, "old": cur,
                           "op": REMOVE if cur == sha and dest not in users else KEEP_ORPHAN})
    path = safe_join(target, SETTINGS)
    plan.look(SETTINGS)
    if os.path.isfile(path) and record.get("settings"):
        raw = read_bytes(path)
        current = _load_settings(raw)
        new, report = unmerge_settings(current, package, record)
        data = dump_json(new) if new != current else None
        plan.settings = {"report": report, "data": data, "rec": None, "before": sha256_bytes(raw)}
    for blk in record.get("blocks", []):
        _plan_block(plan, blk["file"], None, blk.get("sha256"), blk.get("created", False))
    _look_state(plan)
    return plan


def _load_settings(raw):
    try:
        data = json.loads(raw.decode("utf-8-sig")) if raw.strip() else {}
    except ValueError:
        raise InstallError("error.settings_json", path=SETTINGS)
    if not isinstance(data, dict):
        raise InstallError("error.settings_object", path=SETTINGS)
    return data


def _plan_settings(plan, adopt):
    package = plan.package
    if not package.hooks and not package.allow and not (plan.record or {}).get("settings"):
        return
    path = safe_join(plan.target, SETTINGS)
    plan.look(SETTINGS)
    raw = read_bytes(path) if os.path.isfile(path) else None
    current = _load_settings(raw) if raw is not None else {}
    new, report, rec = merge_settings(current, package, plan.record, adopt)
    changed = new != current
    plan.settings = {"report": report if changed else [r for r in report if r[0] == KEEP_USER],
                     "data": dump_json(new) if changed else None, "rec": rec,
                     "before": sha256_bytes(raw) if raw is not None else None}


def _plan_blocks(plan):
    old = dict((b["file"], b) for b in (plan.record or {}).get("blocks", []))
    wanted = set()
    for rel, inner in plan.package.blocks:
        wanted.add(rel)
        _plan_block(plan, rel, inner, old.get(rel, {}).get("sha256"), old.get(rel, {}).get("created", False))
    for rel, blk in old.items():
        if rel not in wanted:
            _plan_block(plan, rel, None, blk.get("sha256"), blk.get("created", False))


def _plan_block(plan, rel, inner, recorded, created=False):
    """inner None = remove the block. created: the install made the file; when removing the block leaves only
    blank lines, the file itself goes away (item["delete"])."""
    name = plan.package.name
    path = safe_join(plan.target, rel)
    plan.look(rel)
    exists = os.path.isfile(path)
    text = read_bytes(path).decode("utf-8-sig") if exists else ""
    found = find_block(text, name)
    item = {"file": rel, "inner": inner, "data": None, "sha": None, "op": SAME, "created": bool(created),
            "delete": False}
    if inner is not None:
        item["sha"] = content_sha(inner.strip("\r\n").encode("utf-8"))
    if found is None:
        if inner is not None:
            item["op"] = ADD
            item["created"] = not exists
            item["data"] = put_block(text, name, inner).encode("utf-8")
    else:
        cur = content_sha(found[2].encode("utf-8"))
        if inner is not None and cur == item["sha"]:
            if not text.startswith(BEGIN % name, found[0]):     # same text under the markers before 3.1.0
                item["op"] = UPDATE
                item["data"] = put_block(text, name, inner).encode("utf-8")
        elif recorded is not None and cur != recorded:
            item["op"] = KEEP_USER
            item["sha"] = recorded
            if inner is not None:
                plan.pending.append((rel + ".block.md", inner.encode("utf-8")))
        elif recorded is None:
            item["op"] = FOREIGN
            plan.block("blocked.block_foreign", name=name, path=rel)
        elif inner is None:
            item["op"] = REMOVE
            rest = drop_block(text, name)
            if created and not rest.strip():
                item["delete"] = True
            else:
                item["data"] = rest.encode("utf-8")
        else:
            item["op"] = UPDATE
            item["data"] = put_block(text, name, inner).encode("utf-8")
    plan.blocks.append(item)


# ---------------------------------------------------------------- apply / rollback

def _stamp(state_abs, now=None):
    base = (now or datetime.datetime.now()).strftime("%Y%m%d-%H%M%S")
    stamp, n = base, 2
    while os.path.exists(os.path.join(state_abs, BACKUP, stamp)):
        stamp = "%s-%d" % (base, n)
        n += 1
    return stamp


def apply(plan, now=None, fault=None):
    """Carry out a plan. Returns the backup stamp. On any error the run is rolled back and InstallError raised.

    fault: test hook, called before each write with the write number; raising inside it simulates a crash.
    """
    if plan.blocked:
        raise InstallError("error.stopped", count=len(plan.blocked))
    _check_unchanged(plan)
    target, package = plan.target, plan.package
    state_rel = package.state_dir
    state_abs = safe_join(target, state_rel)
    stamp = _stamp(state_abs, now)
    backup_abs = os.path.join(state_abs, BACKUP, stamp)
    record_rel = state_rel + "/" + RECORD

    writes = []  # (rel, data or None for delete, action)
    for f in plan.files:
        if f["op"] in (ADD, UPDATE, ADOPT):
            writes.append((f["dest"], read_bytes(f["src"]), f["op"]))
        elif f["op"] == REMOVE:
            writes.append((f["dest"], None, REMOVE))
    if plan.settings and plan.settings["data"] is not None:
        writes.append((SETTINGS, plan.settings["data"], "settings"))
    for b in plan.blocks:
        if b["data"] is not None or b.get("delete"):
            writes.append((b["file"], b["data"], "block-" + b["op"]))
    for dest, data in plan.pending:
        writes.append((state_rel + "/" + PENDING + "/" + dest, data, "pending"))
    new_record = None if plan.uninstall else build_record(plan, stamp, now)
    writes.append((record_rel, None if plan.uninstall else dump_json(new_record), "record"))

    entries = []
    os.makedirs(os.path.join(backup_abs, "files"))
    for rel, data, action in writes:
        path = safe_join(target, rel)
        before = sha256_file(path) if os.path.isfile(path) else None
        if before is not None:
            copy = os.path.join(backup_abs, "files", *rel.split("/"))
            os.makedirs(os.path.dirname(copy), exist_ok=True)
            shutil.copyfile(path, copy)
            if sha256_file(copy) != before:
                raise InstallError("error.backup_differs", path=rel)
        entries.append({"path": rel, "before": before,
                        "after": sha256_bytes(data) if data is not None else None, "action": action})
    manifest = {"schema": SCHEMA, "package": package.name, "version": package.version,
                "created_at": (now or datetime.datetime.now()).strftime("%Y-%m-%dT%H:%M:%S"),
                "uninstall": plan.uninstall, "entries": entries}
    write_bytes(os.path.join(backup_abs, BACKUP_MANIFEST), dump_json(manifest))

    try:
        for n, (rel, data, action) in enumerate(writes, 1):
            if fault:
                fault(n)
            path = safe_join(target, rel)
            if data is None:
                if os.path.isfile(path):
                    os.remove(path)
                    _prune_dirs(target, rel)
            else:
                write_bytes(path, data)
    except Exception as exc:
        rollback(target, package, stamp)
        raise InstallError("error.write_failed", stamp=stamp, error=exc)
    return stamp


def _check_unchanged(plan):
    """InstallError (nothing written) when a path the dry run looked at is no longer as it saw it."""
    for rel in sorted(plan.disk):
        if disk_sha(plan.target, rel) != plan.disk[rel]:
            raise InstallError("error.changed_since_dry_run", path=rel)


def _prune_dirs(target, rel):
    parts = rel.split("/")[:-1]
    while parts:
        folder = safe_join(target, "/".join(parts))
        try:
            if os.path.isdir(folder) and not os.listdir(folder):
                os.rmdir(folder)
            else:
                return
        except OSError:
            return
        parts.pop()


def build_record(plan, stamp, now=None):
    package = plan.package
    old = plan.record or {}
    files = []
    for f in plan.files:
        if f["op"] in (ADD, UPDATE, ADOPT, SAME):
            entry = {"dest": f["dest"], "sha256": f["new"]}
        elif f["op"] in (KEEP_USER, KEEP_ORPHAN):
            entry = {"dest": f["dest"], "sha256": _record_files(old).get(f["dest"])}
        else:
            continue
        if f.get("user"):
            entry["user"] = True
        files.append(entry)
    settings = None
    if plan.settings:
        rec = plan.settings["rec"]
        kept = dict((k, v) for k, v in ((old.get("settings") or {}).get("entries") or {}).items()
                    if (KEEP_USER, k) in plan.settings["report"])
        rec["entries"].update(kept)
        settings = rec
    blocks = [dict({"file": b["file"], "sha256": b["sha"]}, **({"created": True} if b.get("created") else {}))
              for b in plan.blocks if b["op"] != REMOVE and b["sha"]]
    history = list(old.get("history") or [])
    history.append(stamp)
    return {"schema": SCHEMA, "package": package.name, "version": package.version,
            "installed_at": (now or datetime.datetime.now()).strftime("%Y-%m-%dT%H:%M:%S"),
            "files": sorted(files, key=lambda e: e["dest"]), "settings": settings,
            "blocks": blocks, "history": history[-20:]}


def _keep_changed(target, package, stamp, entries):
    """Copy every file the rollback would overwrite although it holds neither the old nor the installed bytes to
    <backup>/changed-after/. Runs before the first write: an InstallError here leaves the project as it was. A copy
    kept by an earlier rollback is never replaced (changed-after-2, ...). Returns [("saved", "path -> copy")]."""
    saved = []
    for entry in entries:
        rel = entry["path"]
        path = safe_join(target, rel)
        if entry["before"] is None or not os.path.isfile(path):
            continue
        try:
            data = read_bytes(path)
            if sha256_bytes(data) in (entry["before"], entry["after"]):
                continue
            number = 1
            while True:
                copy_rel = "/".join([package.state_dir, BACKUP, stamp,
                                     CHANGED_AFTER + ("-%d" % number if number > 1 else ""), rel])
                copy = safe_join(target, copy_rel)
                new = not os.path.lexists(copy)
                if new:
                    write_bytes(copy, data)
                if os.path.isfile(copy) and read_bytes(copy) == data:
                    break
                if new:
                    raise OSError("copy differs: " + copy_rel)
                number += 1
        except OSError as exc:
            raise InstallError("error.keep_failed", path=rel, stamp=stamp, error=exc)
        saved.append(("saved", "%s -> %s" % (rel, copy_rel)))
    return saved


def rollback(target, package, stamp):
    """Undo one apply. Returns [(op, path)] with op "saved" (changed after the install: the changed version is kept in
    the backup folder, then the file is restored), "removed", "kept" (the run created it and it was changed later: left
    in place) or "restored" (see describe_rollback); raises InstallError when a file cannot be kept or restored."""
    state_abs = safe_join(target, package.state_dir)
    backup_abs = os.path.join(state_abs, BACKUP, stamp)
    manifest_path = os.path.join(backup_abs, BACKUP_MANIFEST)
    if not re.match(r"^\d{8}-\d{6}(-\d+)?$", stamp) or not os.path.isfile(manifest_path):
        raise InstallError("error.no_backup", stamp=stamp)
    manifest = json.loads(read_bytes(manifest_path).decode("utf-8"))
    done = _keep_changed(target, package, stamp, manifest["entries"])
    for entry in reversed(manifest["entries"]):
        rel = entry["path"]
        path = safe_join(target, rel)
        if entry["before"] is None:
            if os.path.isfile(path):
                if sha256_file(path) == entry["after"]:
                    os.remove(path)
                    _prune_dirs(target, rel)
                    done.append(("removed", rel))
                else:
                    done.append(("kept", rel))
            continue
        copy = os.path.join(backup_abs, "files", *rel.split("/"))
        data = read_bytes(copy)
        if sha256_bytes(data) != entry["before"]:
            raise InstallError("error.backup_damaged", path=rel)
        if not (os.path.isfile(path) and sha256_file(path) == entry["before"]):
            write_bytes(path, data)
        if sha256_file(path) != entry["before"]:
            raise InstallError("error.restore_failed", path=rel)
        done.append(("restored", rel))
    return done


def list_backups(target, package):
    folder = os.path.join(safe_join(target, package.state_dir), BACKUP)
    if not os.path.isdir(folder):
        return []
    return sorted(n for n in os.listdir(folder) if os.path.isfile(os.path.join(folder, n, BACKUP_MANIFEST)))


# ---------------------------------------------------------------- report

def describe(plan, strings):
    """Short report lines of a plan in the user's language (strings: aiskills.i18n.Strings)."""
    lines = []
    for op, key, fields in plan.lines():
        lines.append("  %s: %s" % (strings.t("op." + op), strings.t(key, **fields)))
    if not lines and not plan.pending:
        return [strings.t("plan.nothing")]
    if plan.pending:
        lines.append(strings.t("plan.pending", count=len(plan.pending),
                               folder=plan.package.state_dir + "/" + PENDING + "/"))
    return lines


def describe_rollback(done, strings):
    """Report lines of rollback() in the user's language."""
    return ["  %s: %s" % (strings.t("undo." + op), path) for op, path in done]


def strings_folder():
    """Folder of the core string tables (next to this file)."""
    return os.path.join(os.path.dirname(os.path.abspath(__file__)), "i18n")
