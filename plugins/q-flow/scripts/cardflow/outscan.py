#!/usr/bin/env python3
"""outscan.py - scan a deliverable before [DONE] or before it is sent. Read only.

Usage (through flow.py, or alone for tests):
  flow.py outscan <path>... [--json] [--out FILE]
  python outscan.py --root <project> <path>...

Two kinds of finding, reported as <file>:<line>  <code> - the value or word that matched is NEVER printed:
  SECRET-<rule>  credentials, found with the secret rules of gate (cardflow.core SECRET_RULES; not copied here)
  WORD           a word of the user's private word list. The list is a plain text file outside the shared files:
                 one word per line, '#' starts a comment. Its path is config outscan.words_file (default
                 .workflow/local/outscan-words.txt, relative to the project root; an absolute path is accepted).
                 No such file: the word scan is skipped and the summary says so.
  ASCII-only words match as whole words (no letter or digit around), other words as substrings; both ignore case.

Files: a folder is listed with the one path-list routine (zones.ignore folder names are skipped; a link inside
stops the command with exit 2). Text is read as UTF-8
(UTF-16 with a byte order mark too). .docx / .xlsx / .pptx: every .xml part, text per paragraph / cell, reported as
<file>!<part>:<n>. Files that cannot be scanned (binary with a NUL byte, pdf / old Office / archives, larger than
outscan.max_kb KB, default 5120) are listed as "NOT SCANNED" with the reason and the summary says PARTIAL; images and
programs hold no text and are only counted.
Output: a summary of at most 40 lines; --out FILE writes the full report to a NEW file inside the project (same
rules as trash scan --out: no link on the way, not a protected place; an existing file is refused, exit 2);
--json prints one JSON object.
Exit code: 0 no hit (also when some files were not scanned: read the notes), 1 at least one hit, 2 cannot run.
Standard library only, Python 3.8+.
"""
import argparse
import html
import json
import os
import re
import sys
import zipfile

HERE = os.path.dirname(os.path.abspath(__file__))
try:
    from . import core, trash
except ImportError:                                   # started as a script, or loaded without its package
    _scripts = os.path.dirname(HERE)
    if _scripts not in sys.path:
        sys.path.insert(0, _scripts)
    from cardflow import core, trash

DEFAULT_WORDS_FILE = ".workflow/local/outscan-words.txt"
DEFAULT_MAX_KB = 5120
MAX_LINES = 40
MAX_CHARS = 30000
JSON_ITEMS = 200
MEDIA_EXT = frozenset(".png .jpg .jpeg .gif .bmp .ico .webp .tif .tiff .exe .dll .pdb .obj .lib .mp4 .mp3 .wav .pyc "
                      ".gcda .gcno".split())
DOC_BIN_EXT = frozenset(".pdf .xls .doc .ppt .vsdx .zip .7z .gz .rar .msg".split())
OFFICE_EXT = frozenset(".docx .xlsx .pptx .xlsm .docm .pptm".split())
UNIT_RE = re.compile(r"<(w:p|a:p|si|c)\b(?:[^>]*[^/>])?>(.*?)</\1>", re.S)
BREAK_RE = re.compile(r"<(?:w:tab|w:br|w:cr|a:br)\b[^>]*/>")
TAG_RE = re.compile(r"<[^>]*>")


class Usage(Exception):
    """Cannot run (exit code 2); the message includes the fix."""


def emit(text):
    sys.stdout.write(text + "\n")


# ---------------------------------------------------------------- word list

def word_regex(word):
    w = word.strip()
    if re.match(r"^[\x20-\x7e]+$", w):
        return re.compile(r"(?<![A-Za-z0-9])" + re.escape(w) + r"(?![A-Za-z0-9])", re.I)
    return re.compile(re.escape(w), re.I)


def load_words(project):
    """(regex list, status text, words file path as written). The words themselves are never reported."""
    cfg = core.prop(project.cfg, "outscan")
    value = core.s(core.prop(cfg, "words_file")).strip() or DEFAULT_WORDS_FILE
    path = value if os.path.isabs(value) else core.join(project.root, value)
    if not os.path.isfile(path):
        return [], "no word file (%s): the private word scan was skipped, credentials only" % value, value
    try:
        text = core.read_text(path)
    except OSError as exc:
        raise Usage("word file '%s' cannot be read (%s); fix the file or the config key outscan.words_file."
                    % (value, exc.__class__.__name__))
    rxs = []
    for line in text.replace("\r\n", "\n").split("\n"):
        line = line.strip()
        if line and not line.startswith("#"):
            rxs.append(word_regex(line))
    if not rxs:
        return [], "word file '%s' holds no word: the private word scan found nothing to look for" % value, value
    return rxs, "word file '%s': %d word(s)" % (value, len(rxs)), value


def max_bytes(project):
    raw = core.prop(core.prop(project.cfg, "outscan"), "max_kb")
    if raw is None or core.s(raw) == "":
        return DEFAULT_MAX_KB * 1024
    try:
        if isinstance(raw, bool):
            raise ValueError("bool")
        kb = float(core.s(raw))
    except ValueError:
        kb = -1.0
    if not kb > 0:
        raise Usage("%s: outscan.max_kb must be a positive number (KB)." % core.CFG_REL)
    return int(kb * 1024)


# ---------------------------------------------------------------- scanning

def scan_text(where, text, rxs, hits):
    seen = set()

    def add(n, code):
        if (n, code) not in seen:
            seen.add((n, code))
            hits.append({"file": where, "line": n, "code": code})

    for n, rule in core.find_secrets_in_text(text):
        add(n, "SECRET-" + rule)
    for i, line in enumerate(text.replace("\r\n", "\n").split("\n")):
        for rx in rxs:
            if rx.search(line):
                add(i + 1, "WORD")
                break


def office_units(xml):
    found = UNIT_RE.findall(xml)
    if found:
        parts = [body for _tag, body in found]
    else:
        parts = xml.replace("><", ">\n<").split("\n")
    return [html.unescape(TAG_RE.sub("", BREAK_RE.sub(" ", x))).replace("\r", " ").replace("\n", " ") for x in parts]


def scan_file(full, shown, rxs, limit, state):
    ext = os.path.splitext(full)[1].lower()
    if ext in MEDIA_EXT:
        state["media"] += 1
        return
    if ext in DOC_BIN_EXT:
        state["skipped"].append({"file": shown, "why": "%s file (text not readable here)" % ext.lstrip(".")})
        return
    try:
        size = os.path.getsize(full)
    except OSError:
        state["skipped"].append({"file": shown, "why": "cannot be read"})
        return
    if size > limit:
        state["skipped"].append({"file": shown, "why": "larger than %d KB (outscan.max_kb)" % (limit // 1024)})
        return
    if ext in OFFICE_EXT:
        try:
            with zipfile.ZipFile(full) as z:
                for info in sorted(z.infolist(), key=lambda i: i.filename):
                    if not re.search(r"\.(xml|rels)$", info.filename):
                        continue
                    if info.file_size > limit:
                        state["skipped"].append({"file": shown + "!" + info.filename,
                                                 "why": "part larger than %d KB" % (limit // 1024)})
                        continue
                    xml = core.decode_text(z.read(info))
                    scan_text(shown + "!" + info.filename, "\n".join(office_units(xml)), rxs, state["hits"])
            state["files"] += 1
        except (zipfile.BadZipFile, OSError, RuntimeError, NotImplementedError):
            state["skipped"].append({"file": shown, "why": "Office file cannot be opened (password or damaged)"})
        return
    try:
        data = core.read_bytes(full)
    except OSError:
        state["skipped"].append({"file": shown, "why": "cannot be read"})
        return
    if data[:2] not in (b"\xff\xfe", b"\xfe\xff") and b"\x00" in data[:8192]:
        state["skipped"].append({"file": shown, "why": "binary file (NUL byte)"})
        return
    state["files"] += 1
    scan_text(shown, core.decode_text(data), rxs, state["hits"])


def run_scan(root, paths):
    project = core.Project(root)
    rxs, words_status, _wf = load_words(project)
    limit = max_bytes(project)
    state = {"hits": [], "skipped": [], "files": 0, "media": 0}
    cwd = os.getcwd()
    for arg in paths:
        full = os.path.abspath(arg if os.path.isabs(arg) else os.path.join(cwd, arg))
        if os.path.isfile(full):
            scan_file(full, arg, rxs, limit, state)
        elif os.path.isdir(full):
            for f in core.path_list("under", full, skip=project.zone_ignore()):
                scan_file(f.full, (arg.rstrip("/\\") + "/" + f.rel), rxs, limit, state)
        else:
            raise Usage("path not found: %s. Give an existing file or folder." % arg)
    hits = state["hits"]
    hits.sort(key=lambda h: (h["file"], h["line"], h["code"]))
    by_code = {}
    for h in hits:
        by_code[h["code"]] = by_code.get(h["code"], 0) + 1
    nfiles = len(set(h["file"].split("!")[0] for h in hits))
    result = "hit" if hits else ("partial" if state["skipped"] else "ok")
    return {"result": result, "scanned": state["files"], "hits": hits, "hit_files": nfiles, "by_code": by_code,
            "skipped": state["skipped"], "media": state["media"], "words": words_status}


def summary_line(d):
    codes = ", ".join("%s %d" % (k, d["by_code"][k]) for k in sorted(d["by_code"]))
    extra = ""
    if d["skipped"]:
        extra += ", %d file(s) NOT scanned (check by hand)" % len(d["skipped"])
    if d["media"]:
        extra += ", %d image / program file(s) without text" % d["media"]
    if d["hits"]:
        return "outscan: FAIL - %d hit(s) in %d file(s) (%s); %d file(s) scanned%s" % (
            len(d["hits"]), d["hit_files"], codes, d["scanned"], extra)
    label = "PARTIAL" if d["skipped"] else "OK"
    return "outscan: %s - %d file(s) scanned, 0 hit%s" % (label, d["scanned"], extra)


def body_lines(d):
    return (["%s:%d  %s" % (h["file"], h["line"], h["code"]) for h in d["hits"]] +
            ["NOT SCANNED: %s  %s" % (x["file"], x["why"]) for x in d["skipped"]])


def text_lines(d, out_path="", full=False):
    head = ["note: " + d["words"]]
    tail = [summary_line(d)]
    items = body_lines(d)
    if full:
        return head + items + tail
    budget = MAX_LINES - len(head) - len(tail) - 1
    shown = items[:max(budget, 0)]
    more = []
    if len(items) > len(shown):
        left = len(items) - len(shown)
        more = ["... %d more line(s); full report: %s" % (left, out_path or "rerun with --out <file>")]
    elif out_path:
        more = ["full report: " + out_path]
    return head + shown + more + tail


def render_json(d, out_path=""):
    hits, skipped = list(d["hits"][:JSON_ITEMS]), list(d["skipped"][:JSON_ITEMS])
    while True:
        doc = dict(d, hits=hits, skipped=skipped, hits_total=len(d["hits"]), skipped_total=len(d["skipped"]))
        if len(hits) < len(d["hits"]) or len(skipped) < len(d["skipped"]):
            doc["more"] = "full report: " + out_path if out_path else "rerun with --out <file> for the full report"
        text = json.dumps(doc, ensure_ascii=False, indent=1)
        if len(text) <= MAX_CHARS or not (hits or skipped):
            return text
        hits, skipped = hits[:len(hits) // 2], skipped[:len(skipped) // 2]


def build_parser():
    parser = argparse.ArgumentParser(prog="flow.py outscan",
                                     description="Scan files for credentials and private words before [DONE] / sending.")
    parser.add_argument("paths", nargs="+", metavar="path")
    parser.add_argument("--json", action="store_true", dest="as_json")
    parser.add_argument("--out", default="", help="write the full report to this new file inside the project")
    return parser


def new_out_file(root, arg, error=None):
    """Full path for --out under the rules of trash scan --out: a file inside the project, reached through no link,
    not in a place the project protects, in a folder that exists. It must be a NEW file: an existing file is
    refused, so a report never replaces something else. Raises error (default Usage) with the fix."""
    error = error or Usage
    if not str(arg).strip():
        raise error("--out is empty; give a new file name inside the project.")
    try:
        project = trash.Project(root)
    except trash.Refused as exc:
        raise error("--out cannot be checked (%s)." % exc)
    full = os.path.abspath(str(arg))
    rel, base = trash.under(full, project.root), project.root
    if rel is None:
        rel, base = trash.under(full, project.base), project.base
    if rel is None:
        raise error("--out '%s' must be a file inside the project; give a path such as .workflow/report.txt."
                    % trash.shown(arg))
    parts = [p for p in rel.replace(os.sep, "/").split("/") if p]
    if not parts:
        raise error("--out '%s' is the project root; give a file name." % trash.shown(arg))
    reason = trash.protection(project, "/".join(parts))
    if reason:
        raise error("--out '%s': %s." % (trash.shown(arg), reason))
    cur = base
    for part in parts:
        cur = os.path.join(cur, part)
        if trash.is_link(cur):
            raise error("--out '%s' goes through a link (symlink / junction)." % trash.shown(arg))
    if os.path.isdir(full):
        raise error("--out '%s' is a folder; give a file name." % trash.shown(arg))
    if not os.path.isdir(os.path.dirname(full)):
        raise error("--out '%s': the folder does not exist." % trash.shown(arg))
    if os.path.lexists(full):
        raise error("--out '%s' already exists; give a new file name (the report never replaces a file)."
                    % trash.shown(arg))
    return full


def write_new(path, body):
    """Create path and write body; 'x' mode refuses a file that appeared after the check."""
    with open(path, "x", encoding="utf-8", newline="\n") as handle:
        handle.write(body + "\n")


def main(argv, root):
    """Exit code 0 no hit, 1 at least one hit, 2 cannot run."""
    try:
        args = build_parser().parse_args(list(argv))
    except SystemExit as exc:
        return exc.code if isinstance(exc.code, int) else 2
    try:
        out_path = new_out_file(root, args.out) if args.out else ""
        d = run_scan(root, args.paths)
        if out_path:
            body = (json.dumps(d, ensure_ascii=False, indent=1) if args.as_json
                    else "\n".join(text_lines(d, full=True)))
            try:
                write_new(out_path, body)
            except OSError as exc:
                raise Usage("cannot write --out '%s' (%s); choose another file." % (args.out, exc.__class__.__name__))
        if args.as_json:
            emit(render_json(d, out_path))
        else:
            for line in text_lines(d, out_path):
                emit(line)
        return 1 if d["hits"] else 0
    except Usage as exc:
        emit("outscan: CANNOT RUN - %s" % exc)
        return 2
    except core.CfError as exc:
        emit("outscan: CANNOT RUN - %s" % core.message_of(exc))
        return 2


def _script(argv):
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(errors="replace")
    argv = list(argv)
    root = ""
    if argv[:1] == ["--root"]:
        if len(argv) < 2:
            emit("USAGE: --root needs a folder")
            return 2
        root, argv = argv[1], argv[2:]
    try:
        root = core.resolve_root(root, os.getcwd())
    except core.CfError as exc:
        emit(core.message_of(exc))
        return 2
    return main(argv, root)


if __name__ == "__main__":
    sys.exit(_script(sys.argv[1:]))
