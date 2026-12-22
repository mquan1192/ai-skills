#!/usr/bin/env python3
"""scan_terms.py - find private words before something is shared, without printing them.

Usage:
    python tools/scan_terms.py <folder | file | .zip> --terms <list.txt> [--exclude <glob> ...] [options]
    python tools/scan_terms.py --git <repo> --terms <list.txt> [--rev <rev> ...] [--ref <name> ...] [options]
    python tools/scan_terms.py --git-staged <repo> --terms <list.txt> [options]
    python tools/scan_terms.py --message <file> --terms <list.txt> [options]
Options: --allow <file> (default: $AI_SKILLS_ALLOW) · --receipt <file> · --show-terms (own machine only)

Modes:
    <target>       a folder, a file or an archive (.zip, .docx, .xlsx, .pptx; nested up to 3 levels).
                   Not read: .git, and a cargo build folder that git ignores and that holds no tracked file.
    --git          the history of a git repository. Without --rev: every commit reachable from any ref
                   (all branches, tags, remote-tracking refs, notes). Scanned: the content and the path of
                   every blob, every file and folder name, every commit message, author and committer,
                   every annotated tag message, every ref name. --rev passes revisions to git rev-list
                   (write options with "=", e.g. --rev=--not --rev=--remotes=origin); --ref names the
                   refs whose names are scanned in that case.
    --git-staged   the files staged for the next commit (index content and names).
    --message      a commit message file (lines starting with "#" are ignored, as git does).

Output: one line per hit, ``<where>:<line>: term#<n>``, where n is the number of the term in the list
(1 = first term line; comments and empty lines are not counted). The matched word itself is NOT printed,
and every path or ref name shown has its matched words replaced by their label, so the output can go
into a public CI log or a pull request. ``--show-terms`` prints the word instead; use it only on your own
machine, never in CI. A hit in a NAME ends with `` [name]``. The last line is a summary with counts only.
Exit code: 0 = no hit (accepted hits do not count), 1 = at least one hit, 2 = usage or git error
(also: in git modes the term list lies inside the repository).

Where a hit is shown:
    folder mode    ``<scanned folder>/<path>``; inside an archive ``<archive>!<inner path>``
    --git          ``blob <id> <path>``, ``path <path>``, ``commit <id> message``, ``commit <id> author``,
                   ``tag <id> message``, ``ref <name>``
    --git-staged   ``<path>``          --message   ``message``

Term list (UTF-8, BOM ok): one term per line; empty lines and lines starting with ``#`` are ignored.
A plain term is matched anywhere, case-insensitively (so ``JOB-2026`` also finds ``JOB-20260105-01``).
A term that starts with ``=`` is matched as a whole word only (``=abc`` finds ``abc`` but not ``abcd``).
Text and terms are compared after Unicode NFKC normalisation and case folding (full-width letters match).

File content: UTF-8 text; UTF-16 text (with a BOM, or found by its zero-byte pattern) is decoded first.
Other binary files are scanned as raw bytes (the UTF-8 and UTF-16 text inside them; hits show line 0) and
counted as "binary"; compressed content (images, PDF streams, ...) cannot be read. With --git-staged and
with --git --rev (the push range) every binary file is also listed as ``binary: <path> ... check by hand``.

Built-in patterns, always on (only the label is printed, also with --show-terms):
    <session-id>     the word ``local``, an underscore and a UUID (a session identifier)
    <abs-path>       an absolute path: a drive letter with a backslash, or a Unix home folder
    <email>          an e-mail address (not in commit messages, authors and tags: trailers such as
                     Co-Authored-By carry addresses by design; put private addresses in the term list)
    <private-ip>     an IPv4 address in a private range (10/8, 172.16/12, 192.168/16)
    <unc-path>       a Windows network path (two backslashes, server, backslash, share)
    <internal-host>  a host name ending in .local, .lan or .internal
    <secret>         a common key or token form: cloud access key id, code-hosting token, chat-bot token,
                     API key with an sk- prefix, private-key header, JSON web token

Allow list (accepted hits; optional, never the words): one line ``<label><TAB><location glob><TAB><reason>``,
e.g. ``term#12<TAB>README*.md<TAB>product name in the install command``. The location is the path relative
to the scanned folder or repository (``<archive path>!<inner path>`` inside an archive), or for git
metadata ``commit:message``, ``commit:author``, ``tag:message``, ``ref:<name>``, and ``message``.
Globs use fnmatch (``*`` also matches ``/``), case-sensitive. A line without a reason is a usage error.

Receipt (--receipt): JSON with the tool version, the mode, the counts (terms, files, commits, ...), hits,
accepted hits, result and time; for --git also the HEAD commit. It never holds a word or a hash of the
list. In git modes the receipt must be written outside the repository.

The repository ships no word list: keep your list outside the repository and pass its path.
Standard library only (Python 3.8+); git modes need the git command.
"""
from __future__ import annotations

import argparse
import datetime
import fnmatch
import io
import json
import os
import re
import subprocess
import sys
import tempfile
import unicodedata
import zipfile

VERSION = "1.2.1"
ARCHIVE_SUFFIXES = (".zip", ".docx", ".xlsx", ".pptx")
MAX_ARCHIVE_DEPTH = 3
UUID = r"[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}"
# Built-in patterns run on folded text (NFKC + casefold, so lower case) and ignore case.
SECRET_FORMS = "|".join([
    r"(?<![a-z0-9])(?:akia|asia)[a-z0-9]{16}(?![a-z0-9])",          # cloud access key id
    r"(?<![a-z0-9_])gh[pousr]_[a-z0-9]{36}(?![a-z0-9])",            # code-hosting token
    r"(?<![a-z0-9_])github_pat_[a-z0-9_]{22,}",                      # code-hosting fine-grained token
    r"(?<![a-z0-9])xox[abprs]-[a-z0-9-]{10,}",                       # chat-bot token
    r"(?<![\w-])sk-(?:ant-|proj-)?[a-z0-9_-]{20,}",                  # API key with an sk- prefix
    r"(?<![a-z0-9_-])aiza[0-9a-z_-]{35}",                            # cloud API key
    r"-{5}begin (?:[a-z0-9]+ )*private key-{5}",                     # private-key header
    r"(?<![\w-])eyj[a-z0-9_-]{10,}\.eyj[a-z0-9_-]{10,}\.[a-z0-9_-]{10,}",  # JSON web token
])
BUILTIN = [
    # (word, regex, label printed by default)
    ("<session-id>", re.compile("local" + "_" + UUID, re.IGNORECASE), "<session-id>"),
    ("<abs-path>", re.compile(r"(?<![a-z0-9])[a-z]:\\|(?<![\w.])/(?:users|home)/", re.IGNORECASE), "<abs-path>"),
    ("<email>", re.compile(r"[a-z0-9._%+-]+@[a-z0-9-]+(?:\.[a-z0-9-]+)*\.[a-z]{2,}", re.IGNORECASE), "<email>"),
    ("<private-ip>", re.compile(r"(?<![\w.])(?:10\.\d{1,3}|172\.(?:1[6-9]|2\d|3[01])|192\.168)\.\d{1,3}\.\d{1,3}"
                                r"(?!\d|\.\d)", re.IGNORECASE), "<private-ip>"),
    ("<unc-path>", re.compile(r"(?<![\\\w])\\\\[a-z0-9][a-z0-9._-]+\\[a-z0-9$._-]{2,}", re.IGNORECASE), "<unc-path>"),
    ("<internal-host>", re.compile(r"(?<![\w.-])[a-z0-9](?:[a-z0-9-]*[a-z0-9])?(?:\.[a-z0-9](?:[a-z0-9-]*[a-z0-9])?)*"
                                   r"\.(?:local|lan|internal)(?![\w.(-])", re.IGNORECASE), "<internal-host>"),
    ("<secret>", re.compile(SECRET_FORMS, re.IGNORECASE), "<secret>"),
]
NOT_IN_METADATA = ("<email>",)


class UsageError(Exception):
    pass


def nfc(text):
    return unicodedata.normalize("NFC", text)


def fold(text):
    """Form used for matching: NFKC (full-width letters become ASCII) and case folding."""
    return unicodedata.normalize("NFKC", unicodedata.normalize("NFKC", text).casefold())


def utf16_codec(data):
    """'utf-16' (BOM), 'utf-16-le' / 'utf-16-be' (zero-byte pattern) or None."""
    if data[:2] in (b"\xff\xfe", b"\xfe\xff"):
        return "utf-16"
    head = data[:8192]
    even, odd = head[0::2], head[1::2]
    if len(odd) < 2:
        return None
    zero_even, zero_odd = even.count(0) / len(even), odd.count(0) / len(odd)
    if zero_odd > 0.3 and zero_even < 0.05:
        return "utf-16-le"
    if zero_even > 0.3 and zero_odd < 0.05:
        return "utf-16-be"
    return None


_ERROR_MASK = [lambda text: text]  # set to Scanner.mask in main(): git error text is masked too


def load_terms(path):
    """Return a list of (word, compiled regex, 'term#<n>') from the term list file."""
    with open(path, "rb") as handle:
        text = handle.read().decode("utf-8-sig", errors="replace")
    terms = []
    number = 0
    for raw in text.splitlines():
        line = nfc(raw.strip())
        if not line or line.startswith("#"):
            continue
        whole = line.startswith("=")
        word = line[1:].strip() if whole else line
        if not word:
            continue
        number += 1
        pattern = re.escape(fold(word))
        if whole:
            pattern = r"(?<!\w)" + pattern + r"(?!\w)"
        terms.append((word, re.compile(pattern, re.IGNORECASE), "term#%d" % number))
    return terms


def load_allow(path):
    """[(label, location glob)] from an allow list; every line needs a reason."""
    with open(path, "rb") as handle:
        text = handle.read().decode("utf-8-sig", errors="replace")
    rules = []
    for number, raw in enumerate(text.splitlines(), 1):
        line = raw.strip()
        if not line or line.startswith("#"):
            continue
        parts = [p.strip() for p in raw.split("\t")]
        if len(parts) < 3 or not parts[0] or not parts[1] or not parts[2]:
            raise UsageError("allow list line %d: need <label><TAB><location glob><TAB><reason>" % number)
        rules.append((parts[0], parts[1]))
    return rules


class Scanner:
    def __init__(self, matchers, excludes=(), skip_paths=(), show_terms=False, allow=(), list_binary=False):
        self.matchers = matchers
        self.list_binary = list_binary
        self.meta = [i for i, m in enumerate(matchers) if m[0] not in NOT_IN_METADATA]
        self.excludes = list(excludes)
        self.skip_paths = set(skip_paths)
        self.show_terms = show_terms
        self.allow = list(allow)
        self.hits = 0
        self.allowed = 0
        self.places_with_hits = set()
        self.counts = {"files": 0}

    def count(self, key, n=1):
        self.counts[key] = self.counts.get(key, 0) + n

    def find(self, text, only=None):
        """Indexes of every matcher (or of the matchers in `only`) that finds something in text, each once."""
        text = fold(text)
        indexes = range(len(self.matchers)) if only is None else only
        return [i for i in indexes if self.matchers[i][1].search(text)]

    def mask(self, text):
        """text with every match replaced by its label (paths and ref names are printed masked).

        Matching runs on the folded form: text with no match comes back in NFC, text with a match in its
        folded form (lower case) with the labels in place."""
        folded = masked = fold(text)
        for _word, rx, label in self.matchers:
            masked = rx.sub(label, masked)
        return masked if masked != folded else nfc(text)

    def report(self, shown, line, index, key, is_name=False):
        word, _rx, label = self.matchers[index]
        if any(label == a_label and fnmatch.fnmatchcase(key, glob) for a_label, glob in self.allow):
            self.allowed += 1
            return
        self.hits += 1
        self.places_with_hits.add(shown)
        if self.show_terms and not word.startswith("<"):
            label = word
        print("%s:%d: %s%s" % (shown, line, label, " [name]" if is_name else ""))

    def check_name(self, shown, name, key, meta=False):
        for index in self.find(name, self.meta if meta else None):
            self.report(shown, 0, index, key, is_name=True)

    def check_lines(self, shown, text, key, meta=False, skip_comments=False):
        for number, line in enumerate(text.splitlines(), 1):
            if skip_comments and line.startswith("#"):
                continue
            for index in self.find(line, self.meta if meta else None):
                self.report(shown, number, index, key)

    def check_text(self, shown, data, key):
        # a UTF-16 BOM first: text of two-byte characters only (for example Japanese) has no zero byte
        codec = utf16_codec(data) if data[:2] in (b"\xff\xfe", b"\xfe\xff") or b"\x00" in data[:8192] \
            else "utf-8-sig"
        if codec:
            self.check_lines(shown, data.decode(codec, errors="replace"), key)
            return
        # binary: scan the raw bytes as UTF-8 and as UTF-16 (both alignments); compressed parts stay unread
        self.count("binary")
        if self.list_binary:
            print("binary: %s: raw bytes scanned, compressed content not readable; check by hand" % shown)
        found = set()
        for text in (data.decode("utf-8", errors="replace"), data.decode("utf-16-le", errors="replace"),
                     data[1:].decode("utf-16-le", errors="replace")):
            found.update(self.find(text))
        for index in sorted(found):
            self.report(shown, 0, index, key)

    def excluded(self, name):
        return any(fnmatch.fnmatch(name, pattern) for pattern in self.excludes)

    def scan_blob(self, shown, key, name, data):
        """Content of one file (from disk, an archive, the index or a git blob)."""
        if name.lower().endswith(ARCHIVE_SUFFIXES):
            self.scan_archive(shown, key, data, 1)
        else:
            self.count("files")
            self.check_text(shown, data, key)

    def scan_archive(self, shown, key, data, depth):
        try:
            archive = zipfile.ZipFile(io.BytesIO(data))
        except zipfile.BadZipFile:
            self.count("files")
            self.check_text(shown, data, key)
            return
        with archive:
            for info in archive.infolist():
                inner_name = info.filename.rstrip("/")
                inner = "%s!%s" % (shown, self.mask(inner_name))
                inner_key = "%s!%s" % (key, inner_name)
                self.check_name(inner, inner_name, inner_key)
                if info.is_dir():
                    continue
                payload = archive.read(info)
                if info.filename.lower().endswith(ARCHIVE_SUFFIXES) and depth < MAX_ARCHIVE_DEPTH:
                    self.scan_archive(inner, inner_key, payload, depth + 1)
                else:
                    self.count("files")
                    self.check_text(inner, payload, inner_key)

    # ---- folder / file mode -------------------------------------------------------------------
    def scan_file(self, path, rel):
        name = os.path.basename(path)
        if self.excluded(name) or os.path.abspath(path) in self.skip_paths:
            return
        shown = self.mask(rel)
        key = rel.split("/", 1)[1] if "/" in rel else rel
        self.check_name(shown, name, key)
        with open(path, "rb") as handle:
            data = handle.read()
        self.scan_blob(shown, key, name, data)

    def scan_path(self, target):
        if os.path.isdir(target):
            root = os.path.abspath(target)
            base = os.path.dirname(root)
            for current, dirs, files in os.walk(root):
                # .git holds git's own data (config, logs, compressed objects), not content; the git modes
                # (--git, --git-staged) scan history. Without this, check.py fails in every clone.
                dirs[:] = sorted(d for d in dirs if d != ".git")
                for directory in [d for d in dirs if is_ignored_build(os.path.join(current, d))]:
                    dirs.remove(directory)
                    self.count("skipped build folder(s)")
                for directory in dirs:
                    rel = os.path.relpath(os.path.join(current, directory), base).replace(os.sep, "/")
                    self.check_name(self.mask(rel), directory, rel.split("/", 1)[1])
                for filename in sorted(f for f in files if f != ".git"):       # a file in a git worktree
                    full = os.path.join(current, filename)
                    self.scan_file(full, os.path.relpath(full, base).replace(os.sep, "/"))
        else:
            self.scan_file(target, os.path.basename(target))

    # ---- commit message mode ------------------------------------------------------------------
    def scan_message(self, path):
        with open(path, "rb") as handle:
            text = handle.read().decode("utf-8-sig", errors="replace")
        self.count("messages")
        self.check_lines("message", text, "message", meta=True, skip_comments=True)


# ---- git ---------------------------------------------------------------------------------------
def git(repo, *args, data=None):
    try:
        proc = subprocess.run(["git", "-C", repo, "-c", "core.quotepath=off"] + list(args), input=data,
                              stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    except OSError:
        raise UsageError("the git command was not found")
    if proc.returncode != 0:
        message = _ERROR_MASK[0](proc.stderr.decode("utf-8", "replace").strip())
        raise UsageError("git %s failed: %s" % (args[0], message[:200]))
    return proc.stdout


def is_ignored_build(folder):
    """True for a cargo build folder that cannot reach a commit unseen: it holds cargo's CACHEDIR.TAG and
    .rustc_info.json, git ignores it and tracks no file in it. Any doubt (no git, no repository) means False: scanned.
    A file added by force is tracked, so the folder is scanned again; the git modes scan every staged file."""
    if not all(os.path.isfile(os.path.join(folder, name)) for name in ("CACHEDIR.TAG", ".rustc_info.json")):
        return False
    parent, name = os.path.split(folder)
    try:
        git(parent, "check-ignore", "-q", "--", "./" + name + "/")
        return not git(parent, "ls-files", "-z", "--", "./" + name)
    except UsageError:
        return False


class BlobReader:
    """git cat-file --batch: read many objects through one process."""

    def __init__(self, repo):
        self.proc = subprocess.Popen(["git", "-C", repo, "cat-file", "--batch"],
                                     stdin=subprocess.PIPE, stdout=subprocess.PIPE)

    def read(self, oid):
        self.proc.stdin.write(oid.encode("ascii") + b"\n")
        self.proc.stdin.flush()
        header = self.proc.stdout.readline().split()
        if len(header) < 3 or header[1] == b"missing":
            return None, b""
        size = int(header[2])
        data = self.proc.stdout.read(size)
        self.proc.stdout.read(1)  # trailing newline
        return header[1].decode("ascii"), data

    def close(self):
        self.proc.stdin.close()
        self.proc.wait()


def repo_root(repo):
    top = git(repo, "rev-parse", "--show-toplevel").decode("utf-8", "replace").strip()
    return same_path(top)


def same_path(path):
    """A form of path that compares equal for the same place (case, 8.3 short names, links)."""
    return os.path.normcase(os.path.realpath(os.path.abspath(path)))


def short(oid):
    return oid[:12]


def scan_git_history(scanner, repo, revs, refs):
    all_refs = not revs
    if all_refs:
        revs = ["--all"]
        listed = git(repo, "for-each-ref", "--format=%(refname)").decode("utf-8", "replace").split("\n")
        refs = [r for r in listed if r]
    for ref in refs:
        scanner.count("refs")
        scanner.check_name("ref " + scanner.mask(ref), ref, "ref:" + ref, meta=True)

    # commits: message, author, committer
    log = git(repo, "log", "-z", "--format=%H%x01%an <%ae>%x01%cn <%ce>%x01%B", *revs, "--")
    for record in log.decode("utf-8", "replace").split("\x00"):
        record = record.lstrip("\n")
        if not record:
            continue
        parts = record.split("\x01", 3)
        if len(parts) < 4:
            continue
        oid, author, committer, message = parts
        scanner.count("commits")
        scanner.check_name("commit %s author" % short(oid), author + " / " + committer, "commit:author", meta=True)
        scanner.check_lines("commit %s message" % short(oid), message, "commit:message", meta=True)

    # every object reachable: paths and blob contents
    objects = git(repo, "rev-list", "--objects", *revs, "--").decode("utf-8", "replace")
    first_path, paths = {}, set()
    for row in objects.split("\n"):
        oid, _, path = row.partition(" ")
        if not path:
            continue
        paths.add(path)
        first_path.setdefault(oid, path)
    for path in sorted(paths):
        scanner.count("paths")
        scanner.check_name("path " + scanner.mask(path), path, path)
    if not first_path:
        return
    check = git(repo, "cat-file", "--batch-check", data=("\n".join(first_path) + "\n").encode("ascii"))
    kinds = [line.split()[:2] for line in check.decode("ascii", "replace").split("\n") if len(line.split()) >= 2]
    blobs = [oid for oid, kind in kinds if kind == "blob"]
    tags = [oid for oid, kind in kinds if kind == "tag"]
    reader = BlobReader(repo)
    try:
        # annotated tag objects reachable from the scanned revisions, whatever ref name they are pushed to
        for oid in tags:
            _type, data = reader.read(oid)
            scanner.count("tags")
            scanner.check_lines("tag %s message" % short(oid), data.decode("utf-8", "replace"),
                                "tag:message", meta=True)
        for oid in blobs:
            path = first_path[oid]
            name = path.rsplit("/", 1)[-1]
            if scanner.excluded(name):
                continue
            _type, data = reader.read(oid)
            scanner.count("blobs")
            scanner.scan_blob("blob %s %s" % (short(oid), scanner.mask(path)), path, name, data)
    finally:
        reader.close()


def scan_git_staged(scanner, repo, skip):
    names = git(repo, "diff", "--cached", "--name-only", "-z", "--diff-filter=ACMRT").decode("utf-8", "replace")
    wanted = {n for n in names.split("\x00") if n}
    if not wanted:
        return
    index = {}
    for entry in git(repo, "ls-files", "-s", "-z").decode("utf-8", "replace").split("\x00"):
        meta, _, path = entry.partition("\t")
        if path in wanted:
            index[path] = meta.split()[1]
    top = git(repo, "rev-parse", "--show-toplevel").decode("utf-8", "replace").strip()
    reader = BlobReader(repo)
    try:
        for path in sorted(index):
            name = path.rsplit("/", 1)[-1]
            if scanner.excluded(name) or same_path(os.path.join(top, path)) in skip:
                continue
            shown = scanner.mask(path)
            scanner.check_name(shown, path, path)
            _type, data = reader.read(index[path])
            scanner.scan_blob(shown, path, name, data)
    finally:
        reader.close()


def write_receipt(path, receipt):
    folder = os.path.dirname(os.path.abspath(path))
    os.makedirs(folder, exist_ok=True)
    fd, temp = tempfile.mkstemp(prefix=".scan-receipt-", dir=folder)
    try:
        with os.fdopen(fd, "w", encoding="utf-8", newline="\n") as handle:
            json.dump(receipt, handle, indent=2, sort_keys=True)
            handle.write("\n")
        os.replace(temp, path)
    except BaseException:
        if os.path.exists(temp):
            os.remove(temp)
        raise


def main(argv=None):
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    parser = argparse.ArgumentParser(description="Find private words before something is shared.")
    parser.add_argument("target", nargs="?", help="folder, file or archive to scan")
    parser.add_argument("--git", metavar="REPO", help="scan the history of this git repository")
    parser.add_argument("--git-staged", metavar="REPO", help="scan the files staged in this git repository")
    parser.add_argument("--message", metavar="FILE", help="scan a commit message file")
    parser.add_argument("--rev", action="append", default=[], help="git rev-list argument for --git (repeatable)")
    parser.add_argument("--ref", action="append", default=[], help="ref name to scan with --rev (repeatable)")
    parser.add_argument("--terms", required=True, help="term list file (one term per line), kept outside the repository")
    parser.add_argument("--allow", default=os.environ.get("AI_SKILLS_ALLOW", ""),
                        help="allow list of accepted hits (default: $AI_SKILLS_ALLOW)")
    parser.add_argument("--receipt", help="write a JSON receipt (counts only) to this file")
    parser.add_argument("--exclude", action="append", default=[], help="file name pattern to skip (repeatable)")
    parser.add_argument("--show-terms", action="store_true",
                        help="print the matched word instead of term#<n> (own machine only, never in CI)")
    args = parser.parse_args(argv)
    modes = [m for m in ("target", "git", "git_staged", "message") if getattr(args, m)]
    if len(modes) != 1:
        print("scan_terms: give exactly one of <target>, --git, --git-staged, --message", file=sys.stderr)
        return 2
    mode = modes[0]
    if (args.rev or args.ref) and mode != "git":
        print("scan_terms: --rev and --ref work only with --git", file=sys.stderr)
        return 2
    place = getattr(args, mode)
    if not os.path.exists(place):
        print("scan_terms: %s not found" % ("target" if mode == "target" else "--" + mode.replace("_", "-")),
              file=sys.stderr)
        return 2
    try:
        terms = load_terms(args.terms)
    except OSError:
        print("scan_terms: cannot read the term list", file=sys.stderr)
        return 2
    try:
        allow = load_allow(args.allow) if args.allow else []
    except OSError:
        print("scan_terms: cannot read the allow list", file=sys.stderr)
        return 2
    except UsageError as exc:
        print("scan_terms: %s" % exc, file=sys.stderr)
        return 2
    skip = {same_path(p) for p in (args.allow,) if p}
    scanner = Scanner(terms + BUILTIN, args.exclude, skip if mode != "target" else
                      {os.path.abspath(p) for p in (args.terms, args.allow) if p}, args.show_terms, allow,
                      list_binary=mode == "git_staged" or (mode == "git" and bool(args.rev)))
    _ERROR_MASK[0] = scanner.mask
    receipt = {"tool": "scan_terms", "version": VERSION, "mode": mode.replace("_", "-"),
               "terms": len(terms), "builtin": len(BUILTIN), "allow_rules": len(allow)}
    try:
        if mode in ("git", "git_staged"):
            top = repo_root(place)
            if _inside(same_path(args.terms), top):
                print("scan_terms: the term list is inside the repository; keep it outside and never commit it",
                      file=sys.stderr)
                return 2
            if args.receipt:
                if _inside(same_path(args.receipt), top):
                    print("scan_terms: write the receipt outside the repository", file=sys.stderr)
                    return 2
        if mode == "target":
            scanner.scan_path(place)
        elif mode == "message":
            scanner.scan_message(place)
        elif mode == "git":
            scan_git_history(scanner, place, args.rev, args.ref)
            head = git(place, "rev-parse", "--verify", "-q", "HEAD^{commit}") if _has_head(place) else b""
            receipt["head"] = head.decode("ascii", "replace").strip()
        else:
            scan_git_staged(scanner, place, skip)
    except UsageError as exc:
        print("scan_terms: %s" % exc, file=sys.stderr)
        return 2
    counts = ", ".join("%d %s" % (n, k) for k, n in sorted(scanner.counts.items()))
    print("scan_terms: %s: %d hit(s) in %d place(s), %d accepted; scanned %s; %d listed term(s) + %d built-in"
          % (receipt["mode"], scanner.hits, len(scanner.places_with_hits), scanner.allowed, counts,
             len(terms), len(BUILTIN)))
    if args.receipt:
        receipt.update(scanner.counts)
        receipt.update({"hits": scanner.hits, "accepted": scanner.allowed,
                        "result": "FAIL" if scanner.hits else "PASS",
                        "at": datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")})
        write_receipt(args.receipt, receipt)
    return 1 if scanner.hits else 0


def _inside(path, top):
    return path == top or path.startswith(top.rstrip(os.sep) + os.sep)


def _has_head(repo):
    proc = subprocess.run(["git", "-C", repo, "rev-parse", "--verify", "-q", "HEAD^{commit}"],
                          stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    return proc.returncode == 0


if __name__ == "__main__":
    sys.exit(main())
