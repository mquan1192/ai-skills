#!/usr/bin/env python3
"""scope.py - scope-check: files that changed since the start of a card and lie OUTSIDE the card's zones. Read only.

Usage (through flow.py, or alone for tests):
  flow.py scope-check <card> [--since YYYY-MM-DDTHH:MM] [--json] [--out FILE]
  python scope.py --root <project> <card> ...

What counts as "changed" (the idea of the old scope-check.ps1: a start time and a list of watched files):
- The start point is the time of <cards>/<card>/baseline.manifest (written once at BUILD start), or --since.
- A file counts as changed when its last-write time is at or after that start point. The whole project is watched,
  except the folder names of zones.ignore (default .git, node_modules, ...), the trash folder and the process-log
  folder (paths.trash, paths.process_log). Links are never followed: a link anywhere in the watched tree stops the
  command with exit 2 (the one path-list routine refuses it; name the folder in zones.ignore or remove the link).
- A baseline.manifest entry that lies outside the zones now (the zones were narrowed after BUILD started) is checked
  by hash: a missing file is reported as "deleted", a different hash as "changed".
- A file deleted outside the zones that the baseline never listed cannot be known (the baseline holds zone files only).
Allowed (not reported): the zones, their live targets, and the card's own folder <paths.cards>/<card>/.
Other sessions may write in parallel: the list is for checking your own work, not proof of who wrote a file.

Output: a summary of at most 40 lines; --out FILE writes the full list to a NEW file inside the project (the rules
of outscan --out; an existing file is refused, exit 2); --json prints one JSON object.
Exit code: 0 no file outside the zones, 1 at least one, 2 wrong input (the message says how to fix it).
Standard library only, Python 3.8+.
"""
import argparse
import datetime
import json
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
try:
    from . import cards, core, outscan
except ImportError:                                   # started as a script, or loaded without its package
    _scripts = os.path.dirname(HERE)
    if _scripts not in sys.path:
        sys.path.insert(0, _scripts)
    from cardflow import cards, core, outscan

MAX_LINES = 40
MAX_CHARS = 30000
JSON_ITEMS = 100
SINCE_RE = re.compile(r"^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}$")


class Usage(Exception):
    """Wrong input (exit code 2); the message includes the fix."""


def emit(text):
    sys.stdout.write(text + "\n")


def parse_since(text):
    if not SINCE_RE.match(text or ""):
        raise Usage("--since '%s' is not a time: write it as YYYY-MM-DDTHH:MM (local time), e.g. 2026-03-10T09:30." % text)
    try:
        return datetime.datetime.strptime(text, "%Y-%m-%dT%H:%M")
    except ValueError:
        raise Usage("--since '%s' is not a real date and time (YYYY-MM-DDTHH:MM)." % text)


def allowed_prefixes(p, card):
    """Lower-case relative prefixes that may change: zones, live targets, the card folder."""
    found = []
    for m in cards.zone_map(p, card):
        for rel in (m.zone, m.target):
            rel = rel.replace("\\", "/").strip("/").lower()
            if rel and rel not in found:
                found.append(rel)
    found.append((p.rel("cards") + "/" + card.name).lower())
    return found


def in_allowed(rel, prefixes):
    low = rel.lower()
    return any(low == z or low.startswith(z + "/") for z in prefixes)


def changed_since(p, since):
    """[(rel, mtime)] of the files whose last-write time is at or after since. The whole project is listed with the
    one path-list routine (core.path_list: zones.ignore folder names are not entered, a link anywhere -> REFUSED);
    the trash and process-log folders are left out."""
    skip_rel = [p.rel("trash").lower() + "/", p.rel("process_log").lower() + "/"]
    changed = []
    for f in core.path_list("under", p.root, skip=p.zone_ignore()):
        if f.time < since or any(f.rel.lower().startswith(x) for x in skip_rel):
            continue
        changed.append((f.rel, f.time.timestamp()))
    return changed


def baseline_outside(p, card, prefixes):
    """Baseline entries outside the zones that are now missing (deleted) or different (changed)."""
    f = os.path.join(card.dir, "baseline.manifest")
    found = []
    if not os.path.isfile(f):
        return found
    for pth, h in [(x.path, x.hash) for x in cards.read_baseline(p, card)]:
        if in_allowed(pth, prefixes):
            continue
        full = core.join(p.root, pth)
        if not os.path.isfile(full) or core.is_link(full):
            found.append((pth, "deleted", None))
        elif core.sha256_file(full).lower() != h.lower():
            found.append((pth, "changed", os.stat(full).st_mtime))
    return found


def scan(root, card_name, since_text=""):
    p = core.Project(root)
    card = cards.get_card(p, card_name)
    prefixes = allowed_prefixes(p, card)
    base_file = os.path.join(card.dir, "baseline.manifest")
    if since_text:
        since = parse_since(since_text)
        source = "--since"
    else:
        if not os.path.isfile(base_file):
            raise Usage("%s/%s/baseline.manifest is missing, so there is no start point. Run the card's baseline step "
                        "(flow.py manifest %s --baseline --as <role>) or pass --since YYYY-MM-DDTHH:MM."
                        % (p.rel("cards"), card.name, card.name))
        since = datetime.datetime.fromtimestamp(os.stat(base_file).st_mtime)
        source = "baseline.manifest time"
    changed = changed_since(p, since)
    items = {}
    for rel, mtime in changed:
        if not in_allowed(rel, prefixes):
            items[rel.lower()] = {"path": rel, "kind": "changed", "time": mtime}
    if os.path.isfile(base_file):
        for pth, kind, mtime in baseline_outside(p, card, prefixes):
            items[pth.lower()] = {"path": pth, "kind": kind, "time": mtime}
    result = sorted(items.values(), key=lambda x: x["path"])
    for it in result:
        it["time"] = (datetime.datetime.fromtimestamp(it["time"]).strftime("%d/%m %H:%M") if it["time"] else "-")
    return {"card": card.name, "since": since.strftime("%Y-%m-%dT%H:%M"), "since_source": source,
            "zones": prefixes, "files": result}


def text_lines(data, out_path="", full=False):
    head = ["scope-check %s: files changed since %s (%s) outside the zones" % (
        data["card"], data["since"].replace("T", " "), data["since_source"]),
        "  allowed: %s" % ", ".join(data["zones"])]
    items = ["OUTSIDE %s %s %s" % (f["path"], f["kind"], f["time"]) for f in data["files"]]
    n = len(items)
    if n:
        tail = ["FOUND: %d file(s) outside the zones - check each one (yours by mistake, or another session's work)." % n]
    else:
        tail = ["OK: no file changed outside the zones."]
    if full:
        return head + items + tail
    budget = MAX_LINES - len(head) - len(tail) - 1
    shown = items[:max(budget, 0)]
    more = []
    if len(items) > len(shown):
        left = len(items) - len(shown)
        if out_path:
            more = ["... %d more; full list: %s" % (left, out_path)]
        else:
            more = ["... %d more; full list: rerun with --out <file>" % left]
    elif out_path:
        more = ["full report: " + out_path]
    return head + shown + more + tail


def render_json(data, out_path=""):
    files = data["files"]
    shown = list(files[:JSON_ITEMS])
    while True:
        doc = dict(data, files=shown, count=len(files), truncated=len(files) - len(shown))
        if doc["truncated"]:
            doc["more"] = "rerun with --out <file> for the full list" if not out_path else "full list: " + out_path
        text = json.dumps(doc, ensure_ascii=False, indent=1)
        if len(text) <= MAX_CHARS or not shown:
            return text
        shown = shown[:max(len(shown) // 2, 0)]


def build_parser():
    parser = argparse.ArgumentParser(prog="flow.py scope-check",
                                     description="List files changed since the card started that lie outside its zones.")
    parser.add_argument("card")
    parser.add_argument("--since", default="", help="start point YYYY-MM-DDTHH:MM (default: time of baseline.manifest)")
    parser.add_argument("--json", action="store_true", dest="as_json")
    parser.add_argument("--out", default="", help="write the full list to this new file inside the project")
    return parser


def main(argv, root):
    """Exit code 0 clean, 1 files outside the zones, 2 wrong input."""
    try:
        args = build_parser().parse_args(list(argv))
    except SystemExit as exc:
        return exc.code if isinstance(exc.code, int) else 2
    try:
        out_path = outscan.new_out_file(root, args.out, Usage) if args.out else ""
        data = scan(root, args.card, args.since)
        if out_path:
            body = (json.dumps(dict(data, count=len(data["files"])), ensure_ascii=False, indent=1) if args.as_json
                    else "\n".join(text_lines(data, full=True)))
            try:
                outscan.write_new(out_path, body)
            except OSError as exc:
                raise Usage("cannot write --out '%s' (%s); choose another file." % (args.out, exc.__class__.__name__))
        if args.as_json:
            emit(render_json(data, out_path))
        else:
            for line in text_lines(data, out_path):
                emit(line)
        return 1 if data["files"] else 0
    except Usage as exc:
        emit("USAGE: %s" % exc)
        return 2
    except core.CfError as exc:
        emit(core.message_of(exc))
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
