"""KB structure checks of `qkb verify` (3.1.0): reported as warnings, never as errors.

- unlisted: a Markdown page that the README.md of its folder (else its INDEX.md) does not name.
- duplicate_id: one ID defined (ISSUE / IDENTIFIER node) in more than one file.
- undeclared_id_prefix: a definition line (list item, table row, heading) starts with an ID-shaped word
  (`ABC-12`, `KB-REQ-2026-1`) that no `issue_id_patterns` / `id_patterns` entry matches; one warning per prefix.
- frontmatter: a page whose frontmatter `type` is a key of `page_frontmatter` lacks one of the keys listed for it.
Read-only: index tables plus the current text of indexed Markdown files. `verify` keeps `ok` from its own checks.
"""
from __future__ import annotations

import json
import posixpath
import re

import idlinks

ID_WORD = re.compile(r"([A-Z][A-Z0-9]*(?:-[A-Z0-9]+)*-\d+)(?![\w-])")
PREFIX = re.compile(r"^([A-Z][A-Z0-9-]*?)(?=-\d)")
FENCE = re.compile(r"^\s{0,3}(```|~~~)")
LISTING = ("README.md", "INDEX.md")


def _meta(text):
    try:
        value = json.loads(text or "{}")
    except (TypeError, ValueError):
        return {}
    return value if isinstance(value, dict) else {}


def _text(store, path):
    try:
        return store.scope.read(path)[0]
    except (OSError, ValueError):
        return None


def unlisted(store):
    pages = [r["path"] for r in store.rows("SELECT path FROM files WHERE category='markdown' ORDER BY path")
             if r["path"].lower().endswith(".md")]
    by_folder = {}
    for path in pages:
        by_folder.setdefault(posixpath.dirname(path), []).append(path)
    out = []
    for folder, paths in sorted(by_folder.items()):
        names = {posixpath.basename(p): p for p in paths}
        listing = next((names[n] for n in LISTING if n in names), None)
        if not listing:
            continue
        text = (_text(store, listing) or "").casefold()
        for name, path in sorted(names.items()):
            if name in LISTING or name.casefold() in text:
                continue
            out.append({"check": "unlisted", "path": path,
                        "detail": "not named in %s" % posixpath.basename(listing)})
    return out


def duplicate_ids(store):
    rows = store.rows("SELECT label, path, start FROM nodes WHERE type IN ('ISSUE','IDENTIFIER') ORDER BY label, path, start")
    seen = {}
    for r in rows:
        seen.setdefault(r["label"], []).append("%s:%s" % (r["path"], r["start"]))
    out = []
    for label, places in sorted(seen.items()):
        files = {p.rsplit(":", 1)[0] for p in places}
        if len(files) > 1:
            out.append({"check": "duplicate_id", "id": label, "path": places[0],
                        "detail": "defined in %d files: %s" % (len(files), ", ".join(places[:5]))})
    return out


def _declared(word, compiled):
    for _, regex in compiled:
        m = regex.match(word)
        if m and m.group(1) == word:
            return True
    return False


def undeclared_prefixes(store):
    compiled = idlinks.compile_patterns(store.cfg)
    found = {}
    for row in store.rows("SELECT path FROM files WHERE category='markdown' ORDER BY path"):
        path = row["path"]
        if not path.lower().endswith(".md"):
            continue
        text = _text(store, path)
        if text is None:
            continue
        fenced = False
        for number, line in enumerate(text.splitlines(), 1):
            if FENCE.match(line):
                fenced = not fenced
                continue
            if fenced:
                continue
            for form in (idlinks.LIST_ITEM, idlinks.TABLE_ROW, idlinks.HEADING):
                m = form.match(line)
                if not m:
                    continue
                rest = line[m.end():]
                rest = rest[len(idlinks.DECOR.match(rest).group(0)):]
                hit = ID_WORD.match(rest)
                if hit and not _declared(hit.group(1), compiled):
                    prefix = PREFIX.match(hit.group(1)).group(1)
                    entry = found.setdefault(prefix, {"count": 0, "first": "%s:%d" % (path, number), "path": path})
                    entry["count"] += 1
                break
    return [{"check": "undeclared_id_prefix", "prefix": prefix, "path": e["path"],
             "detail": "%d definition line(s) start with %s-…, no ID pattern declares it (first: %s)" % (e["count"], prefix, e["first"])}
            for prefix, e in sorted(found.items())]


def frontmatter(store):
    rules = store.cfg.get("page_frontmatter") or {}
    if not rules:
        return []
    out = []
    for row in store.rows("SELECT path, metadata FROM files WHERE category='markdown' ORDER BY path"):
        meta = _meta(row["metadata"])
        kind = meta.get("type")
        if not isinstance(kind, str) or kind not in rules:
            continue
        missing = [k for k in rules[kind] if meta.get(k) in (None, "", [])]
        if missing:
            out.append({"check": "frontmatter", "path": row["path"],
                        "detail": "type %s lacks: %s" % (kind, ", ".join(missing))})
    return out


def structure_warnings(store, top=30):
    """{"warnings": [...] (at most top), "warning_count": n, "warning_checks": {check: n}}."""
    items = unlisted(store) + duplicate_ids(store) + undeclared_prefixes(store) + frontmatter(store)
    counts = {}
    for item in items:
        counts[item["check"]] = counts.get(item["check"], 0) + 1
    return {"warnings": items[:top], "warning_count": len(items), "warning_checks": counts}
