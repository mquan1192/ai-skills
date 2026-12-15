#!/usr/bin/env python3
"""trash.py - safe clean-up for flow: move files and folders to a trash folder, list them, restore them within the
keep window, and purge old trash days.

Usage (through flow.py, or alone for tests):
  flow.py trash move <path>... --reason "<why>" [--by <name>] [--dry-run]
  flow.py trash list [--days N]
  flow.py trash restore <id|path>... [--dry-run]
  flow.py trash purge [--days N] [--dry-run]
  flow.py trash scan [--days N] [--limit N] [--offset N] [--json] [--out FILE]
  python trash.py --root <project> <command> ...

Layout: an item goes to <paths.trash>/<yyyyMMdd>/<its path relative to the project> (default paths.trash is
.workflow/trash); a name already taken there gets " (2)", " (3)" ... before the extension. <paths.trash>/TRASH-LOG.md
gets one line per action (time, action, id, original path, trash path, size in bytes, reason, by).

Safety rules
- move refuses a path outside the project root, the root itself, .git (or anything holding it), the trash folder (or
  a folder holding it), the flow files (.workflow/workflow.config.json, .workflow/install-record.json,
  .workflow/scripts/, .workflow/backup/, paths.scripts), any protected_paths entry of the config (an entry covers
  itself and everything below it; a folder holding a protected item is refused too; * ? [ ] are glob patterns), a
  path that does not exist, wildcards, and every link: a symbolic link or junction as the item, on the way to it or
  inside a folder. Links are never followed. One refused path -> nothing moves, exit 1.
- restore never overwrites, refuses items older than the keep window (trash.keep_days, default 7) and checks every
  log entry with the move rules again (the log is a text file anyone can edit).
- purge is the only command that deletes, and only day folders (yyyyMMdd) older than --days.
- move also refuses every path of the never-list (config trash.scan.never: globs or path prefixes; an entry covers
  itself and everything below it, and a folder holding it) - the never-list holds whatever must not be cleaned up.
  An entry that is not a plain path below the project ("", ".", "../x", "/x", "C:x") is a config error: every move,
  restore and scan is refused until it is fixed (fail closed).
- scan is read-only: it lists clean-up CANDIDATES and never moves, deletes or writes anything in the project (it
  writes --out only when the caller names that file: a file inside the project, reached through no link, not in a
  protected place, and either new or a list scan wrote before). Candidate kinds: EMPTY_TASK (a task folder without any file),
  EXTRACTED (a folder named in trash.scan.extracted_dirs) and TEMP (a file matching trash.scan.temp_patterns), only
  when the newest change inside is older than trash.scan.older_days (--days overrides). Every candidate must pass the
  same refusal rules as move and must not be in the never-list; a refused candidate is not printed, only counted
  ("skipped"). Links are never followed; .git, the trash folder and zones.ignore folders are not entered.
  Config keys (all optional): trash.scan.older_days 14, trash.scan.task_folders "" (globs relative to the project
  root, e.g. "work/*/*"; empty and paths.tasks set -> "<paths.tasks>/*/*"; both empty -> no task folders),
  trash.scan.temp_patterns ["*.tmp", "_tmp*", "~$*"], trash.scan.extracted_dirs ["_extracted"], trash.scan.never [].
  Exit 0 also when candidates exist (scan only reads); exit 2 for a wrong option or config value.
- Output names paths, sizes and ids; file contents are never read for output.
Moves use os.replace (same volume); across volumes: copy, verify size + SHA-256 of every file, then remove the source.
A log line is written only after its move succeeded. Standard library only, Python 3.8+.
"""
import argparse
import datetime
import errno
import fnmatch
import hashlib
import json
import os
import re
import shutil
import stat
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
for _lib in (os.path.join(os.path.dirname(HERE), "lib"), os.path.join(os.path.dirname(os.path.dirname(HERE)), "lib")):
    if os.path.isdir(os.path.join(_lib, "aiskills")) and _lib not in sys.path:
        sys.path.insert(0, _lib)
try:
    from aiskills import config as aconfig
except Exception:  # noqa: BLE001 - the shared lib is optional here; read_json below has the same contract
    aconfig = None

CONFIG_REL = ".workflow/workflow.config.json"
FLOW_FILES = (".workflow/workflow.config.json", ".workflow/install-record.json", ".workflow/scripts/",
              ".workflow/backup/")
DEFAULT_TRASH = ".workflow/trash"
OLD_DEFAULT_TRASH = "_trash"                # schema 1 config files
OLD_DEFAULT_SCRIPTS = "scripts/process"
DEFAULT_KEEP_DAYS = 7
DEFAULT_OLDER_DAYS = 14
DEFAULT_TEMP = ["*.tmp", "_tmp*", "~$*"]
DEFAULT_EXTRACTED = ["_extracted"]
DEFAULT_IGNORE = [".git", "node_modules", "__pycache__", ".pytest_cache"]   # zones.ignore default
SCAN_DEFAULT_LIMIT = 20
SCREEN_LINES = 40
SCAN_FIXED_LINES = 6                       # summary, header, "more", two "next" lines, "full list"
JSON_MAX_CHARS = 29000
LOG_NAME = "TRASH-LOG.md"
LOG_HEADER = ("# TRASH-LOG\n\nWritten by flow trash, one line per action. Size is in bytes.\n\n"
              "| Time | Action | Id | Original path | Trash path | Size | Reason | By |\n"
              "|---|---|---|---|---|---|---|---|\n")
REPARSE_POINT = 0x400                      # FILE_ATTRIBUTE_REPARSE_POINT (junctions, symbolic links, mount points)
DAY_RE = re.compile(r"^\d{8}$")
ID_RE = re.compile(r"^\d{8}-\d{6}-\d{2,}$")
LOG_LINE_RE = re.compile(r"^\| \d{4}-\d{2}-\d{2} \d{2}:\d{2}:\d{2} \|")
BAD_NAME_RE = re.compile(r"[|\\:\x00-\x1f\x7f]")
CONTROL_RE = re.compile(r"[\x00-\x1f\x7f]")
GLOB_CHARS = "*?["
REASON_MAX = 200
BY_MAX = 64


class Refused(Exception):
    """A path, a log entry or the project setup is not accepted; the message is the reason."""


class Usage(Exception):
    """A wrong option value (exit code 2)."""


def out(text):
    print(CONTROL_RE.sub("?", str(text)))


def shown(arg):
    return CONTROL_RE.sub("?", str(arg))


def read_json(path):
    """(dict, None) for a JSON object, (None, reason) when unreadable, (None, None) when missing."""
    if aconfig is not None:
        return aconfig.read_json(path)
    import json
    if not os.path.isfile(path):
        return None, None
    try:
        with open(path, "rb") as handle:
            data = json.loads(handle.read().decode("utf-8-sig"))
    except (OSError, ValueError) as exc:
        return None, "cannot read %s: %s" % (os.path.basename(path), exc.__class__.__name__)
    if not isinstance(data, dict):
        return None, "%s is not a JSON object" % os.path.basename(path)
    return data, None


# ---------------------------------------------------------------------------------------------------------------
# Path rules
# ---------------------------------------------------------------------------------------------------------------

def is_link(path):
    """True for a symbolic link, a junction or any other reparse point; never follows it. Unreadable -> True."""
    try:
        st = os.lstat(path)
    except (FileNotFoundError, NotADirectoryError):
        return False
    except OSError:
        return True
    return stat.S_ISLNK(st.st_mode) or bool(getattr(st, "st_file_attributes", 0) & REPARSE_POINT)


def under(path, prefix):
    """Part of path below prefix ('' for prefix itself, os.sep separators), None when path is not prefix or below."""
    p, q = os.path.normcase(path), os.path.normcase(prefix)
    if p == q:
        return ""
    if not q.endswith(os.sep):
        q += os.sep
    if p.startswith(q):
        return path[len(q):]
    return None


def clean_parts(value, what):
    """Parts of a relative path written with / or \\ (config value or log entry); Refused when not a plain path
    below the project (absolute, drive letter, '..', empty)."""
    if not isinstance(value, str) or not value.strip():
        raise Refused("%s is empty or not text" % what)
    text = value.strip().replace("\\", "/")
    if text.startswith("/") or re.match(r"^[A-Za-z]:", text):
        raise Refused("%s is not a relative path" % what)
    parts = [p for p in text.split("/") if p not in ("", ".")]
    if not parts or ".." in parts:
        raise Refused("%s is not a path below the project root" % what)
    return parts


def overlaps(rel, entry):
    """True when rel is entry, lies below it, or holds it (case-insensitive, '/' separators)."""
    r, e = rel.lower(), entry.lower().rstrip("/")
    return r == e or r.startswith(e + "/") or e.startswith(r + "/")


def protected_hit(rel, entry):
    e = entry.lower().rstrip("/")
    if any(c in e for c in GLOB_CHARS):
        parts = rel.lower().split("/")
        return any(fnmatch.fnmatchcase("/".join(parts[:i]), e) for i in range(1, len(parts) + 1))
    return overlaps(rel, entry)


def never_reason(project, rel):
    """The trash.scan.never entry that covers rel ('/' separators), else None."""
    for entry in project.never:
        if protected_hit(rel, entry):
            return entry
    return None


def protection(project, rel):
    """Reason why rel ('/' separators) may never be moved, else None."""
    if any(p.lower() == ".git" for p in rel.split("/")):
        return ".git (version control data)"
    if overlaps(rel, project.trash_rel):
        return "the trash folder or a folder that holds it"
    for entry in project.flow_files:
        if overlaps(rel, entry):
            return "flow file: %s" % entry
    for entry in project.protected:
        if protected_hit(rel, entry):
            return "protected path: %s" % entry
    return None


class Project(object):
    """Project root, trash folder and protection list read from .workflow/workflow.config.json."""

    def __init__(self, root):
        self.root = os.path.abspath(root)
        self.base = os.path.realpath(self.root)
        cfg_path = os.path.join(self.base, *CONFIG_REL.split("/"))
        if is_link(cfg_path):
            raise Refused("%s is a link" % CONFIG_REL)
        data, error = read_json(cfg_path)
        if error:
            raise Refused(error)
        if data is None:
            raise Refused("no %s in the project root" % CONFIG_REL)
        paths = data.get("paths") if isinstance(data.get("paths"), dict) else {}
        old_layout = str(data.get("schema")) == "1"         # a schema 1 file keeps the old default folders
        trash = paths.get("trash") or (OLD_DEFAULT_TRASH if old_layout else DEFAULT_TRASH)
        parts = clean_parts(trash, "paths.trash")
        if any(p.lower() == ".git" for p in parts):
            raise Refused("paths.trash is inside .git")
        self.trash_rel = "/".join(parts)
        self.trash_dir = os.path.join(self.base, *parts)
        cur = self.base
        for part in parts:
            cur = os.path.join(cur, part)
            if is_link(cur):
                raise Refused("paths.trash goes through a link (symlink / junction)")
            if not os.path.lexists(cur):
                break
            if not os.path.isdir(cur):
                raise Refused("paths.trash is not a folder")
        self.log_path = os.path.join(self.trash_dir, LOG_NAME)
        protected = data.get("protected_paths", [])
        if not isinstance(protected, list):
            raise Refused("protected_paths is not a list")
        self.protected = []
        for entry in protected:
            if not isinstance(entry, str):
                raise Refused("protected_paths holds a value that is not text")
            e = entry.strip().replace("\\", "/")
            while e.startswith("./"):
                e = e[2:]
            e = e.lstrip("/")
            if e:
                self.protected.append(e)
        self.flow_files = list(FLOW_FILES)
        scripts = paths.get("scripts") or (OLD_DEFAULT_SCRIPTS if old_layout else None)
        if isinstance(scripts, str) and scripts.strip():
            entry = "/".join(clean_parts(scripts, "paths.scripts")) + "/"
            if not any(entry.lower() == f.lower() for f in self.flow_files):
                self.flow_files.append(entry)
        keep = data.get("trash", {}).get("keep_days") if isinstance(data.get("trash"), dict) else None
        valid = isinstance(keep, int) and not isinstance(keep, bool) and keep >= 1
        self.keep_days = keep if valid else DEFAULT_KEEP_DAYS
        trash_cfg = data.get("trash") if isinstance(data.get("trash"), dict) else {}
        self.scan_raw = trash_cfg.get("scan")
        self.tasks_value = paths.get("tasks")
        zones = data.get("zones") if isinstance(data.get("zones"), dict) else {}
        ignore = zones.get("ignore")
        self.ignore_names = [i.lower() for i in ignore if isinstance(i, str)] \
            if isinstance(ignore, list) else list(DEFAULT_IGNORE)
        self.never, self.never_error = [], None
        if self.scan_raw is not None and not isinstance(self.scan_raw, dict):
            self.never_error = "trash.scan is not an object; fix it in %s" % CONFIG_REL
        elif isinstance(self.scan_raw, dict) and self.scan_raw.get("never") is not None:
            never = self.scan_raw.get("never")
            if not isinstance(never, list) or any(not isinstance(n, str) for n in never):
                self.never_error = "trash.scan.never must be a list of paths or globs (text); fix it in %s" \
                    % CONFIG_REL
            else:
                # fail closed: an entry that is not a plain path below the project ("", ".", "../x", "/x", "C:x")
                # would protect nothing, so the whole list is a config error and every move / scan is refused
                for entry in never:
                    try:
                        self.never.append("/".join(clean_parts(entry, "trash.scan.never entry '%s'" % entry)))
                    except Refused as exc:
                        self.never, self.never_error = [], "%s; write a path below the project root such as " \
                            "\"keep\" or \"**/in\" and fix it in %s" % (exc, CONFIG_REL)
                        break

    def trash_path(self, trash_rel):
        return os.path.join(self.trash_dir, *trash_rel.split("/"))


def arg_parts(project, arg, cwd):
    """Parts of a command-line path below the project root (relative paths start at cwd)."""
    text = str(arg)
    if not text.strip():
        raise Refused("empty path")
    if "*" in text or "?" in text:
        raise Refused("wildcards are not accepted")
    full = os.path.abspath(os.path.join(cwd, text))
    rel = under(full, project.root)
    if rel is None:
        rel = under(full, project.base)
    if rel is None:
        raise Refused("outside the project root")
    return [p for p in rel.split(os.sep) if p]


def check_parts(project, parts, must_exist=True, check_never=True):
    """(rel, full path) when the item may be moved there / from there; Refused otherwise. Links are checked on every
    part that exists; the full path must be the item's real path. check_never=False is for scan, which tests the
    never-list itself (to count it)."""
    if not parts:
        raise Refused("the project root itself")
    if any(BAD_NAME_RE.search(p) for p in parts):
        raise Refused("unsupported character in the path (| : \\ or a control character)")
    rel = "/".join(parts)
    reason = protection(project, rel)
    if reason:
        raise Refused(reason)
    if check_never:
        if project.never_error:
            raise Refused(project.never_error)
        hit = never_reason(project, rel)
        if hit:
            raise Refused("never-list (trash.scan.never): %s" % hit)
    full = os.path.join(project.base, *parts)
    cur = project.base
    for i, part in enumerate(parts):
        cur = os.path.join(cur, part)
        if is_link(cur):
            raise Refused("link (symlink / junction): %s" % "/".join(parts[:i + 1]))
        if not os.path.lexists(cur):
            break
    exists = os.path.lexists(full)
    if must_exist and not exists:
        raise Refused("not found")
    if exists and os.path.normcase(os.path.realpath(full)) != os.path.normcase(full):
        raise Refused("not the real path of the item (short name or link)")
    return rel, full


def scan_tree(project, full, rel, check_names=True):
    """(bytes, files) of a file or folder tree, walked without following links. Refused when a link is inside or
    (check_names) an item inside may never be moved."""
    if not os.path.isdir(full) or is_link(full):
        return os.lstat(full).st_size, 1
    total = files = 0
    stack = [(full, rel)]
    try:
        while stack:
            folder, frel = stack.pop()
            with os.scandir(folder) as entries:
                for entry in sorted(entries, key=lambda e: e.name):
                    erel = frel + "/" + entry.name
                    if is_link(entry.path):
                        raise Refused("holds a link (symlink / junction): %s" % erel)
                    if check_names:
                        reason = protection(project, erel)
                        if reason:
                            raise Refused("holds %s" % reason)
                        hit = never_reason(project, erel)
                        if hit:
                            raise Refused("holds never-list (trash.scan.never): %s" % hit)
                    if entry.is_dir(follow_symlinks=False):
                        stack.append((entry.path, erel))
                    else:
                        total += entry.stat(follow_symlinks=False).st_size
                        files += 1
    except OSError as exc:
        raise Refused("cannot be read (%s)" % exc.__class__.__name__)
    return total, files


def suffixed(name, n, is_dir):
    if n == 1:
        return name
    stem, ext = (name, "") if is_dir else os.path.splitext(name)
    return "%s (%d)%s" % (stem, n, ext)


def plan_target(project, parts, is_dir, day, planned):
    """Free trash path (relative to the trash folder) for an item; Refused when an earlier item blocks the slot."""
    cur = project.trash_dir
    for part in [day] + parts[:-1]:
        cur = os.path.join(cur, part)
        if is_link(cur):
            raise Refused("the trash slot goes through a link")
        if not os.path.lexists(cur):
            break
        if not os.path.isdir(cur):
            raise Refused("the trash slot is taken by an earlier item (restore or purge it first)")
    folder = os.path.join(project.trash_dir, day, *parts[:-1])
    for n in range(1, 1000):
        name = suffixed(parts[-1], n, is_dir)
        target = os.path.join(folder, name)
        if not os.path.lexists(target) and os.path.normcase(target) not in planned:
            planned.add(os.path.normcase(target))
            return "/".join([day] + parts[:-1] + [name])
    raise Refused("no free name in the trash")


def valid_trash_rel(trash_parts, orig_parts):
    """True when a trash path is <yyyyMMdd>/<original path> with an optional ' (n)' on the last name."""
    if len(trash_parts) != len(orig_parts) + 1 or not DAY_RE.match(trash_parts[0]):
        return False
    if trash_parts[1:-1] != orig_parts[:-1]:
        return False
    last, name = trash_parts[-1], orig_parts[-1]
    if last == name:
        return True
    return any(last in (suffixed(name, int(n), False), suffixed(name, int(n), True))
               for n in re.findall(r" \((\d+)\)", last))


def day_date(name):
    if not DAY_RE.match(name or ""):
        return None
    try:
        return datetime.datetime.strptime(name, "%Y%m%d").date()
    except ValueError:
        return None


# ---------------------------------------------------------------------------------------------------------------
# Moving
# ---------------------------------------------------------------------------------------------------------------

def rename(src, dst):
    os.replace(src, dst)


def cross_device(exc):
    return exc.errno == errno.EXDEV or getattr(exc, "winerror", None) == 17   # 17 = ERROR_NOT_SAME_DEVICE


def file_digest(path):
    digest = hashlib.sha256()
    with open(path, "rb") as handle:
        for block in iter(lambda: handle.read(1 << 20), b""):
            digest.update(block)
    return digest.hexdigest()


def same_file(a, b):
    try:
        return os.path.getsize(a) == os.path.getsize(b) and file_digest(a) == file_digest(b)
    except OSError:
        return False


def make_writable(path):
    try:
        os.chmod(path, stat.S_IWRITE | stat.S_IREAD)
    except OSError:
        pass


def tree_lists(src):
    """(folders, files) relative to src ('' = src itself when it is a file); links were refused before."""
    if not os.path.isdir(src):
        return [], [""]
    dirs, files = [], []
    for base, names, fnames in os.walk(src, followlinks=False):
        rel = os.path.relpath(base, src)
        rel = "" if rel == "." else rel
        dirs.extend(os.path.join(rel, n) for n in names)
        files.extend(os.path.join(rel, n) for n in fnames)
    return dirs, files


def copy_move(src, dst):
    """Move across volumes: copy, verify every file, then remove the source. ('done'|'failed'|'partial', note)."""
    is_dir = os.path.isdir(src)
    dirs, files = tree_lists(src)
    made_files, made_dirs = [], []
    join = (lambda base, rel: os.path.join(base, rel) if rel else base)
    try:
        if is_dir:
            os.mkdir(dst)
            made_dirs.append(dst)
            for d in dirs:
                os.mkdir(os.path.join(dst, d))
                made_dirs.append(os.path.join(dst, d))
        for f in files:
            target = join(dst, f)
            if os.path.lexists(target):
                raise OSError("target exists: %s" % f)
            shutil.copy2(join(src, f), target)
            made_files.append(target)
        for f in files:
            if not same_file(join(src, f), join(dst, f)):
                raise OSError("copy check failed")
    except (OSError, shutil.Error) as exc:
        for path in reversed(made_files):
            try:
                make_writable(path)
                os.remove(path)
            except OSError:
                pass
        for path in reversed(made_dirs):
            try:
                os.rmdir(path)
            except OSError:
                pass
        left = os.path.lexists(dst)
        return "failed", "nothing moved%s (%s)" % ("; a partial copy is left in the trash" if left else "", exc)
    errors = 0
    for f in files:
        try:
            make_writable(join(src, f))
            os.remove(join(src, f))
        except OSError:
            errors += 1
    if is_dir:
        for d in sorted(dirs, key=len, reverse=True) + [""]:
            try:
                os.rmdir(join(src, d))
            except OSError:
                errors += 1
    if errors:
        return "partial", "a verified copy is in the trash; %d item(s) could not be removed from the original place" \
            % errors
    return "done", ""


def move_item(src, dst):
    """Move a file or folder; never over an existing item. ('done'|'failed'|'partial', note)."""
    try:
        os.makedirs(os.path.dirname(dst), exist_ok=True)
    except OSError as exc:
        return "failed", "nothing moved (%s)" % exc.__class__.__name__
    if os.path.lexists(dst):
        return "failed", "nothing moved (the target exists)"
    try:
        rename(src, dst)
        return "done", ""
    except OSError as exc:
        if not cross_device(exc):
            return "failed", "nothing moved (%s)" % (exc.strerror or exc.__class__.__name__)
    return copy_move(src, dst)


def remove_tree(path):
    """Delete a folder tree; links were refused before and are never entered here either."""
    with os.scandir(path) as entries:
        items = list(entries)
    for entry in items:
        if is_link(entry.path):
            raise OSError("link inside: %s" % entry.name)
        if entry.is_dir(follow_symlinks=False):
            remove_tree(entry.path)
        else:
            make_writable(entry.path)
            os.remove(entry.path)
    os.rmdir(path)


def prune_empty(folder, stop):
    """Remove empty folders from folder up to (not including) stop."""
    while under(folder, stop):
        try:
            os.rmdir(folder)
        except OSError:
            return
        folder = os.path.dirname(folder)


# ---------------------------------------------------------------------------------------------------------------
# Log
# ---------------------------------------------------------------------------------------------------------------

def cell(value, limit=None):
    text = CONTROL_RE.sub(" ", str(value)).replace("|", "/").strip()
    text = " ".join(text.split())
    if limit and len(text) > limit:
        text = text[:limit - 1] + "~"
    return text


def append_log(project, now, action, item_id, original, trash_rel, size, reason, by):
    if is_link(project.log_path):
        raise OSError("%s is a link" % LOG_NAME)
    os.makedirs(project.trash_dir, exist_ok=True)
    new = not os.path.exists(project.log_path)
    fields = (now.strftime("%Y-%m-%d %H:%M:%S"), action, item_id, original, trash_rel, size, reason, by)
    line = "| " + " | ".join(cell(f) or "-" for f in fields) + " |\n"
    with open(project.log_path, "a", encoding="utf-8", newline="\n") as handle:
        if new:
            handle.write(LOG_HEADER)
        handle.write(line)


def log_writable(project):
    if is_link(project.log_path) or (os.path.lexists(project.trash_dir) and not os.path.isdir(project.trash_dir)):
        return False
    if not os.path.exists(project.log_path):
        return True
    try:
        with open(project.log_path, "a", encoding="utf-8"):
            pass
        return True
    except OSError:
        return False


def read_log(project):
    """Rows of TRASH-LOG.md as dicts; lines in another form are ignored."""
    if not os.path.lexists(project.log_path):
        return []
    if is_link(project.log_path):
        raise Refused("%s is a link" % LOG_NAME)
    try:
        with open(project.log_path, encoding="utf-8", errors="replace") as handle:
            lines = handle.read().splitlines()
    except OSError as exc:
        raise Refused("%s cannot be read (%s)" % (LOG_NAME, exc.__class__.__name__))
    rows = []
    keys = ("time", "action", "id", "original", "trash", "size", "reason", "by")
    for line in lines:
        if not LOG_LINE_RE.match(line):
            continue
        cells = [c.strip() for c in line.strip().strip("|").split("|")]
        if len(cells) == len(keys):
            rows.append(dict(zip(keys, cells)))
    return rows


def items_in_log(rows):
    """{id: item} in log order; state 'in trash', 'restored' or 'purged'."""
    items = {}
    for row in rows:
        action, item_id = row["action"], row["id"]
        if action == "Move" and ID_RE.match(item_id) and item_id not in items:
            items[item_id] = dict(row, state="in trash")
        elif action == "Restore" and item_id in items:
            items[item_id]["state"] = "restored"
        elif action == "Purge":
            for item in items.values():
                if item["state"] == "in trash" and item["trash"].split("/")[0] == row["trash"]:
                    item["state"] = "purged"
    return items


def new_id(now, used):
    stamp = now.strftime("%Y%m%d-%H%M%S")
    n = 1
    while "%s-%02d" % (stamp, n) in used:
        n += 1
    item_id = "%s-%02d" % (stamp, n)
    used.add(item_id)
    return item_id


def human(size):
    size = int(size)
    if size >= 1 << 20:
        return "%.1f MB" % (size / float(1 << 20))
    if size >= 1 << 10:
        return "%.1f KB" % (size / float(1 << 10))
    return "%d B" % size


# ---------------------------------------------------------------------------------------------------------------
# Commands
# ---------------------------------------------------------------------------------------------------------------

def cmd_move(project, args, now, cwd):
    reason = cell(args.reason, REASON_MAX)
    if not reason:
        raise Usage("--reason must not be empty")
    by = cell(args.by or "-", BY_MAX) or "-"
    day = now.strftime("%Y%m%d")
    plans, refused, seen, planned = [], [], [], set()
    for arg in args.paths:
        try:
            parts = arg_parts(project, arg, cwd)
            rel, full = check_parts(project, parts)
            for other in seen:
                if overlaps(rel, other):
                    raise Refused("overlaps another path of this call: %s" % other)
            size, _files = scan_tree(project, full, rel)
            is_dir = os.path.isdir(full)
            target = plan_target(project, parts, is_dir, day, planned)
            seen.append(rel)
            plans.append((rel, full, target, size))
        except Refused as exc:
            refused.append((arg, str(exc)))
    if not refused and not args.dry_run and not log_writable(project):
        refused = [(arg, "%s cannot be written" % LOG_NAME) for arg in args.paths]
    if refused:
        for arg, why in refused:
            out("REFUSED: %s: %s" % (shown(arg), why))
        out("Nothing moved: %d of %d path(s) refused." % (len(refused), len(args.paths)))
        return 1
    used = set(row["id"] for row in read_log(project))
    code = 0
    for rel, full, target, size in plans:
        shown_target = "%s/%s" % (project.trash_rel, target)
        if args.dry_run:
            out("Would move  %s -> %s (%s)" % (rel, shown_target, human(size)))
            continue
        item_id = new_id(now, used)
        state, note = move_item(full, project.trash_path(target))
        if state == "failed":
            out("FAILED: %s: %s" % (rel, note))
            code = 1
            continue
        action = "Move" if state == "done" else "Move-Partial"
        try:
            append_log(project, now, action, item_id, rel, target, size,
                       reason if state == "done" else "%s - PARTIAL: %s" % (reason, note), by)
        except OSError as exc:
            out("FAILED: %s: moved to %s but the log line was not written (%s)" % (rel, shown_target,
                                                                                   exc.__class__.__name__))
            code = 1
            continue
        if state == "done":
            out("Moved       %s -> %s (%s) id %s" % (rel, shown_target, human(size), item_id))
        else:
            out("PARTIAL: %s: %s (%s)" % (rel, note, shown_target))
            code = 1
    if args.dry_run:
        out("Dry run: nothing moved.")
    return code


def cmd_list(project, args, now):
    if args.days is not None and args.days < 0:
        raise Usage("--days must be 0 or more")
    today = now.date()
    rows = []
    for item in items_in_log(read_log(project)).values():
        if item["state"] != "in trash":
            continue
        try:
            parts = clean_parts(item["trash"], "trash path")
        except Refused:
            continue
        moved = day_date(parts[0])
        if moved is None:
            continue
        age = (today - moved).days
        if args.days is not None and age > args.days:
            continue
        until = moved + datetime.timedelta(days=project.keep_days)
        if not os.path.lexists(project.trash_path("/".join(parts))):
            status = "missing"
        else:
            status = "restorable" if age <= project.keep_days else "expired"
        rows.append((item["id"], moved.isoformat(), age, until.isoformat(), status, item["original"]))
    if not rows:
        out("Trash is empty%s." % ("" if args.days is None else " for the last %d day(s)" % args.days))
        return 0
    out("%-20s %-10s %4s  %-16s %-10s %s" % ("Id", "Moved", "Age", "Restorable until", "Status", "Original path"))
    for item_id, moved, age, until, status, original in rows:
        out("%-20s %-10s %3dd  %-16s %-10s %s" % (item_id, moved, age, until, status, original))
    out("%d item(s) in the trash; keep window %d day(s)." % (len(rows), project.keep_days))
    return 0


def find_item(project, items, arg, cwd):
    text = str(arg).strip()
    if not text:
        raise Refused("empty id or path")
    active = [it for it in items.values() if it["state"] == "in trash"]
    if ID_RE.match(text):
        hits = [it for it in active if it["id"] == text]
        if not hits:
            raise Refused("no item with this id in the trash")
        return hits[0]
    full = os.path.abspath(os.path.join(cwd, text))
    trel = under(full, project.trash_dir)
    if trel:
        want = trel.replace(os.sep, "/").lower()
        hits = [it for it in active if it["trash"].lower() == want]
    else:
        rel = under(full, project.root)
        if rel is None:
            rel = under(full, project.base)
        if rel is None:
            raise Refused("outside the project root")
        want = rel.replace(os.sep, "/").lower()
        hits = [it for it in active if it["original"].lower() == want]
    if not hits:
        raise Refused("no item for this path in the trash")
    if len(hits) > 1:
        raise Refused("%d items match; use one of the ids: %s" % (len(hits), ", ".join(it["id"] for it in hits)))
    return hits[0]


def check_restore(project, item, now):
    """(trash item path, destination path, rel) when the item may go back; Refused otherwise."""
    orig_parts = clean_parts(item["original"], "the original path of the log entry")
    trash_parts = clean_parts(item["trash"], "the trash path of the log entry")
    if not valid_trash_rel(trash_parts, orig_parts):
        raise Refused("the log entry does not match its trash path")
    moved = day_date(trash_parts[0])
    if moved is None:
        raise Refused("the log entry has no valid day folder")
    age = (now.date() - moved).days
    if age > project.keep_days:
        raise Refused("older than the keep window (%d days)" % project.keep_days)
    cur = project.trash_dir
    for part in trash_parts:
        cur = os.path.join(cur, part)
        if is_link(cur):
            raise Refused("link in the trash (symlink / junction)")
    src = cur
    if not os.path.lexists(src):
        raise Refused("not in the trash any more (purged or removed by hand)")
    rel, dst = check_parts(project, orig_parts, must_exist=False)
    if os.path.lexists(dst):
        raise Refused("the original path exists again (no overwrite)")
    scan_tree(project, src, rel)
    return src, dst, rel


def cmd_restore(project, args, now, cwd):
    items = items_in_log(read_log(project))
    plans, refused, seen = [], [], set()
    for arg in args.items:
        try:
            item = find_item(project, items, arg, cwd)
            if item["id"] in seen:
                raise Refused("named twice in this call")
            src, dst, rel = check_restore(project, item, now)
            for other in plans:
                if overlaps(rel, other[3]):
                    raise Refused("overlaps another item of this call: %s" % other[3])
            seen.add(item["id"])
            plans.append((item, src, dst, rel))
        except Refused as exc:
            refused.append((arg, str(exc)))
    if not refused and not args.dry_run and not log_writable(project):
        refused = [(arg, "%s cannot be written" % LOG_NAME) for arg in args.items]
    if refused:
        for arg, why in refused:
            out("REFUSED: %s: %s" % (shown(arg), why))
        out("Nothing restored: %d of %d item(s) refused." % (len(refused), len(args.items)))
        return 1
    code = 0
    for item, src, dst, rel in plans:
        shown_src = "%s/%s" % (project.trash_rel, item["trash"])
        if args.dry_run:
            out("Would restore %s -> %s id %s" % (shown_src, rel, item["id"]))
            continue
        state, note = move_item(src, dst)
        if state == "failed":
            out("FAILED: %s: %s" % (item["id"], note))
            code = 1
            continue
        try:
            append_log(project, now, "Restore" if state == "done" else "Restore-Partial", item["id"], rel,
                       item["trash"], item["size"], "restore" if state == "done" else "restore - PARTIAL: " + note, "-")
        except OSError as exc:
            out("FAILED: %s: restored to %s but the log line was not written (%s)" % (item["id"], rel,
                                                                                      exc.__class__.__name__))
            code = 1
            continue
        if state == "done":
            prune_empty(os.path.dirname(src), project.trash_dir)
            out("Restored    %s -> %s id %s" % (shown_src, rel, item["id"]))
        else:
            out("PARTIAL: %s: %s" % (item["id"], note))
            code = 1
    if args.dry_run:
        out("Dry run: nothing restored.")
    return code


def cmd_purge(project, args, now):
    days = args.days if args.days is not None else project.keep_days
    if days < 1:
        raise Usage("--days must be 1 or more")
    if not os.path.isdir(project.trash_dir):
        out("Nothing to purge: no trash folder.")
        return 0
    code, count = 0, 0
    for name in sorted(os.listdir(project.trash_dir)):
        if name == LOG_NAME:
            continue
        full = os.path.join(project.trash_dir, name)
        moved = day_date(name)
        if moved is None:
            out("Skipped     %s: not a day folder" % shown(name))
            continue
        if (now.date() - moved).days <= days:
            continue
        count += 1
        if is_link(full) or not os.path.isdir(full):
            out("REFUSED: %s: a link or not a folder, not deleted" % name)
            code = 1
            continue
        try:
            size, files = scan_tree(project, full, name, check_names=False)
        except Refused as exc:
            out("REFUSED: %s: %s, not deleted" % (name, exc))
            code = 1
            continue
        if args.dry_run:
            out("Would purge %s/%s (%d file(s), %s)" % (project.trash_rel, name, files, human(size)))
            continue
        try:
            remove_tree(full)
        except OSError as exc:
            out("FAILED: %s: %s" % (name, exc.__class__.__name__))
            code = 1
            continue
        try:
            append_log(project, now, "Purge", "-", "-", name, size, "older than %d days" % days, "-")
        except OSError as exc:
            out("FAILED: %s: purged but the log line was not written (%s)" % (name, exc.__class__.__name__))
            code = 1
            continue
        out("Purged      %s/%s (%d file(s), %s)" % (project.trash_rel, name, files, human(size)))
    if not count:
        out("Nothing to purge: no day folder older than %d day(s)." % days)
    elif args.dry_run:
        out("Dry run: nothing deleted.")
    return code


# ---------------------------------------------------------------------------------------------------------------
# Scan (read-only)
# ---------------------------------------------------------------------------------------------------------------

class ScanConfig(object):
    """trash.scan settings with their defaults; Usage names the key and how to fix it."""

    def __init__(self, project, days):
        raw = project.scan_raw
        if raw is None:
            raw = {}
        if not isinstance(raw, dict):
            raise Usage("trash.scan is not an object; fix it in %s" % CONFIG_REL)
        if project.never_error:
            raise Usage(project.never_error)
        older = raw.get("older_days", DEFAULT_OLDER_DAYS)
        if not isinstance(older, int) or isinstance(older, bool) or older < 0:
            raise Usage("trash.scan.older_days must be a whole number, 0 or more; fix it in %s" % CONFIG_REL)
        self.older_days = days if days is not None else older
        self.temp = self.text_list(raw, "temp_patterns", DEFAULT_TEMP, False)
        self.extracted = self.text_list(raw, "extracted_dirs", DEFAULT_EXTRACTED, True)
        pattern = raw.get("task_folders", "")
        if not isinstance(pattern, str):
            raise Usage("trash.scan.task_folders must be text (a glob such as \"work/*/*\"); fix it in %s" % CONFIG_REL)
        if not pattern.strip():
            tasks = project.tasks_value
            if isinstance(tasks, str) and tasks.strip():
                try:
                    pattern = "/".join(clean_parts(tasks, "paths.tasks")) + "/*/*"
                except Refused as exc:
                    raise Usage("%s; fix paths.tasks in %s" % (exc, CONFIG_REL))
            else:
                pattern = ""
        self.task_segments = []
        if pattern.strip():
            try:
                self.task_segments = [s.lower() for s in clean_parts(pattern, "trash.scan.task_folders")]
            except Refused as exc:
                raise Usage("%s; fix it in %s" % (exc, CONFIG_REL))

    @staticmethod
    def text_list(raw, key, default, names_only):
        value = raw.get(key, default)
        bad = not isinstance(value, list) or any(not isinstance(v, str) or not v.strip() for v in value)
        if not bad and names_only:
            bad = any("/" in v or "\\" in v for v in value)
        if bad:
            raise Usage("trash.scan.%s must be a list of %s (text); fix it in %s"
                        % (key, "folder names" if names_only else "name patterns", CONFIG_REL))
        return [v.strip().lower() for v in value]

    def is_temp(self, name):
        low = name.lower()
        return any(fnmatch.fnmatchcase(low, p) for p in self.temp)

    def is_extracted(self, name):
        low = name.lower()
        return any(fnmatch.fnmatchcase(low, p) for p in self.extracted)

    def is_task(self, rel):
        parts = rel.lower().split("/")
        return bool(self.task_segments) and len(parts) == len(self.task_segments) and \
            all(fnmatch.fnmatchcase(a, b) for a, b in zip(parts, self.task_segments))


def newest_mtime(path):
    """Newest modification time of a file, or of a folder, its sub-folders and files (links are not followed)."""
    newest = os.lstat(path).st_mtime
    if os.path.isdir(path) and not is_link(path):
        for base, names, fnames in os.walk(path, followlinks=False):
            for name in names + fnames:
                try:
                    newest = max(newest, os.lstat(os.path.join(base, name)).st_mtime)
                except OSError:
                    pass
    return newest


def holds_file(path):
    """True when a folder holds a file or a link anywhere below it (only folders -> False)."""
    for base, names, fnames in os.walk(path, followlinks=False):
        if fnames or any(is_link(os.path.join(base, n)) for n in names):
            return True
    return False


def scan_candidates(project, cfg, now_ts):
    """([candidate dicts], counters): candidates older than cfg.older_days that pass the move rules."""
    older_secs = cfg.older_days * 86400
    counters = {"never": 0, "protected": 0, "newer": 0}
    found = []

    def consider(kind, rel, full):
        if never_reason(project, rel):
            counters["never"] += 1
            return
        try:
            check_parts(project, rel.split("/"), check_never=False)
            size, _files = scan_tree(project, full, rel)
            newest = newest_mtime(full)
        except Refused as exc:
            counters["never" if str(exc).startswith("holds never-list") else "protected"] += 1
            return
        except OSError:
            counters["protected"] += 1
            return
        if now_ts - newest <= older_secs:
            counters["newer"] += 1
            return
        found.append({"kind": kind, "path": rel, "bytes": size, "age_days": int((now_ts - newest) // 86400)})

    stack = [(project.base, "")]
    while stack:
        folder, frel = stack.pop()
        try:
            with os.scandir(folder) as handle:
                entries = sorted(handle, key=lambda e: e.name)
        except OSError:
            continue
        for entry in entries:
            name = entry.name
            rel = frel + "/" + name if frel else name
            if name.lower() == ".git" or name.lower() in project.ignore_names \
                    or rel.lower() == project.trash_rel.lower():
                continue
            if is_link(entry.path):          # never followed; a link that looks like a candidate counts as refused
                if cfg.is_temp(name) or cfg.is_extracted(name) or cfg.is_task(rel):
                    counters["protected"] += 1
                continue
            try:
                is_dir = entry.is_dir(follow_symlinks=False)
            except OSError:
                continue
            if not is_dir:
                if cfg.is_temp(name):
                    consider("TEMP", rel, entry.path)
            elif cfg.is_extracted(name):
                consider("EXTRACTED", rel, entry.path)
            elif cfg.is_task(rel) and not holds_file(entry.path):
                consider("EMPTY_TASK", rel, entry.path)
            else:
                stack.append((entry.path, rel))
    found.sort(key=lambda c: c["path"].lower())
    return found, counters


def scan_summary(found, counters):
    return "trash scan: %d candidate(s), %d bytes; skipped: never-list %d, protected %d, newer %d" % (
        len(found), sum(c["bytes"] for c in found), counters["never"], counters["protected"], counters["newer"])


def scan_row(c):
    return "%-10s %s  %s  %dd" % (c["kind"], c["path"], human(c["bytes"]), c["age_days"])


OUT_MARKS = ("trash scan:", '{"tool": "trash scan"')     # first bytes of a list that scan itself wrote


def written_by_scan(path):
    """True when the file at path starts like a list that trash scan wrote (text or --json)."""
    try:
        with open(path, "r", encoding="utf-8", errors="replace") as handle:
            head = handle.read(64)
    except OSError:
        return False
    return head.startswith(OUT_MARKS)


def check_out_path(project, arg, cwd):
    """Full path for --out: a file inside the project, reached through no link, not in a place the project
    protects; an existing file only when scan wrote it before. Refused otherwise (nothing is written)."""
    if not str(arg).strip():
        raise Refused("--out is empty")
    full = os.path.abspath(os.path.join(cwd, str(arg)))
    rel = under(full, project.root)
    base = project.root
    if rel is None:
        rel, base = under(full, project.base), project.base
    if rel is None:
        raise Refused("--out must be a file inside the project; give a path such as .workflow/scan.txt")
    rel = rel.replace(os.sep, "/")
    parts = [p for p in rel.split("/") if p]
    if not parts:
        raise Refused("--out: the project root itself")
    reason = protection(project, "/".join(parts))
    if reason:
        raise Refused("--out: %s" % reason)
    cur = base
    for part in parts:
        cur = os.path.join(cur, part)
        if is_link(cur):
            raise Refused("--out goes through a link (symlink / junction): %s" % shown(arg))
    if os.path.isdir(full):
        raise Refused("--out is a folder; give a file name")
    if not os.path.isdir(os.path.dirname(full)):
        raise Refused("--out: the folder does not exist")
    if os.path.lexists(full) and not written_by_scan(full):
        raise Refused("--out: %s already exists and was not written by trash scan; give a new file name"
                      % shown(arg))
    return full


def cmd_scan(project, args, now, cwd):
    cfg = ScanConfig(project, args.days)
    if cfg.older_days < 0:
        raise Usage("--days must be 0 or more")
    limit = SCAN_DEFAULT_LIMIT if args.limit is None else args.limit
    if limit < 1:
        raise Usage("--limit must be 1 or more")
    if args.offset < 0:
        raise Usage("--offset must be 0 or more")
    out_path = check_out_path(project, args.out, cwd) if args.out is not None else None
    found, counters = scan_candidates(project, cfg, now.timestamp())
    summary = scan_summary(found, counters)
    days_opt = " --days %d" % args.days if args.days is not None else ""
    next_cmd = 'flow.py trash move <paths...> --reason "<why>" --dry-run'

    def more_cmd(shown_count):
        return "flow.py trash scan --offset %d --limit %d%s" % (args.offset + shown_count, limit, days_opt)

    page = found[args.offset:args.offset + min(limit, SCREEN_LINES - SCAN_FIXED_LINES)]
    if args.json:
        def render(items):
            left = len(found) - (args.offset + len(items))
            payload = {"summary": {"candidates": len(found), "bytes": sum(c["bytes"] for c in found),
                                   "skipped": counters, "older_days": cfg.older_days},
                       "items": items, "offset": args.offset, "more": left > 0,
                       "more_command": more_cmd(len(items)) if left > 0 else None,
                       "next": next_cmd if found else None,
                       "full_list": shown(args.out) if out_path else None}
            return json.dumps(payload, ensure_ascii=True)
        while len(render(page)) > JSON_MAX_CHARS and page:
            page.pop()
        text = render(page)
        full_text = json.dumps({"tool": "trash scan", "summary": {"candidates": len(found), "bytes": sum(c["bytes"] for c in found),
                                            "skipped": counters, "older_days": cfg.older_days},
                                "items": found}, ensure_ascii=True)
    else:
        left = len(found) - (args.offset + len(page))
        lines = [summary]
        if page:
            lines.append("kind       path  size  age")
            lines.extend(scan_row(c) for c in page)
        if left > 0:
            lines.append("more: %d candidate(s) not shown; next page: %s" % (left, more_cmd(len(page))))
        if found:
            lines.append("next: %s" % next_cmd)
            lines.append("note: move only after the approver confirms.")
        text = "\n".join(lines)
        full_text = "\n".join([summary] + [scan_row(c) for c in found])
    if out_path:
        try:
            with open(out_path, "w", encoding="utf-8", newline="\n") as handle:
                handle.write(full_text + "\n")
        except OSError as exc:
            out("ERROR: --out cannot be written (%s)" % exc.__class__.__name__)
            return 1
    for line in text.split("\n"):
        out(line)
    if out_path and not args.json:
        out("full list: %s" % shown(args.out))
    return 0


def build_parser():
    parser = argparse.ArgumentParser(prog="flow.py trash", description="Move to trash, list, restore, purge, scan.")
    sub = parser.add_subparsers(dest="command")
    sub.required = True
    move = sub.add_parser("move", help="move files or folders to the trash")
    move.add_argument("paths", nargs="+")
    move.add_argument("--reason", required=True)
    move.add_argument("--by")
    move.add_argument("--dry-run", action="store_true")
    lst = sub.add_parser("list", help="list the items in the trash")
    lst.add_argument("--days", type=int)
    restore = sub.add_parser("restore", help="move items back to where they came from")
    restore.add_argument("items", nargs="+")
    restore.add_argument("--dry-run", action="store_true")
    purge = sub.add_parser("purge", help="delete trash day folders older than --days")
    purge.add_argument("--days", type=int)
    purge.add_argument("--dry-run", action="store_true")
    scan = sub.add_parser("scan", help="list clean-up candidates (read-only)")
    scan.add_argument("--days", type=int)
    scan.add_argument("--limit", type=int)
    scan.add_argument("--offset", type=int, default=0)
    scan.add_argument("--json", action="store_true")
    scan.add_argument("--out")
    return parser


def main(argv, root, now=None, cwd=None):
    """Run one trash command for the project at root. Exit code: 0 done, 1 refused or failed, 2 wrong usage.
    now and cwd are for tests (the clock and the folder relative paths start from)."""
    parser = build_parser()
    try:
        args = parser.parse_args(list(argv))
    except SystemExit as exc:
        return exc.code if isinstance(exc.code, int) else 2
    now = now or datetime.datetime.now()
    cwd = cwd or os.getcwd()
    try:
        project = Project(root)
        if args.command == "move":
            return cmd_move(project, args, now, cwd)
        if args.command == "list":
            return cmd_list(project, args, now)
        if args.command == "restore":
            return cmd_restore(project, args, now, cwd)
        if args.command == "scan":
            return cmd_scan(project, args, now, cwd)
        return cmd_purge(project, args, now)
    except Usage as exc:
        out("USAGE: %s" % exc)
        return 2
    except Refused as exc:
        out("ERROR: %s" % exc)
        return 1


def find_root(start):
    d = os.path.abspath(start)
    while True:
        if os.path.isfile(os.path.join(d, *CONFIG_REL.split("/"))):
            return d
        parent = os.path.dirname(d)
        if parent == d:
            return ""
        d = parent


def _script(argv):
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(errors="replace")
    argv = list(argv)
    if argv[:1] == ["--root"]:
        if len(argv) < 2:
            out("USAGE: --root needs a folder")
            return 2
        root, argv = argv[1], argv[2:]
    else:
        root = find_root(os.getcwd())
        if not root:
            out("ERROR: no %s found from the current folder upwards; use --root <project>" % CONFIG_REL)
            return 1
    return main(argv, root)


if __name__ == "__main__":
    sys.exit(_script(sys.argv[1:]))
