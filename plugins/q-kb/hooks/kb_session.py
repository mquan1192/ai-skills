"""kb_session.py - SessionStart hook (startup, clear, compact): one short KB status line, only when there is
something to do.

  📚 KB v<version>: <index out of date | no index yet> · <N new sources not ingested (p/sub, ...)> · <N open requests>
     → <type /q-kb:update (folder install: /kb-update) | tell the KB manager (/q-kb:request (folder install: /kb-request))>

Nothing to report (index current, no new source, no open request) -> no output at all.
New sources: files under <projects_root>/<p>/<sub>/docs/ and trees under src/ that the part's _sources.md does not list.
Reads only paths, the _sources.md path cells and the Status line of request files; never KB page content.
Team mode: the action is /q-kb:update only on the KB manager's checkout and, when kb.config.json sets
manager_folder, only for a session whose folder (hook input "cwd") is inside it.
Writes nothing. Silent when the project has no .qkb/ or no kb.config.json, or hooks.mode is off.
Usage: run-hook.sh kb_session.py [--root <dir>]   (stdin: hook JSON)
"""
import os
import re
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import kb_common as kc  # noqa: E402

PATH_CELL = re.compile(r"`([^`]+)`")
MAX_PARTS = 3
PART_CHARS = 30                 # a long part name is cut, so the counts and the action stay on the line


def listed_sources(path, base):
    """Paths in the first column of _sources.md, as repository-relative prefixes."""
    out = set()
    try:
        with open(path, encoding="utf-8") as f:
            for line in f:
                if not line.startswith("|") or re.match(r"^\|\s*-", line):
                    continue
                cell = line.strip().strip("|").split("|")[0].strip()
                m = PATH_CELL.search(cell)
                value = (m.group(1) if m else cell).replace("\\", "/").strip().strip("/")
                if not value or value.lower() in ("path", "source", "file"):
                    continue
                out.add(value if value.startswith(base.split("/")[0] + "/") else base + "/" + value)
    except Exception:
        pass
    return out


def new_sources(root, cfg, limit, deadline):
    """{'<p>/<sub>': count of new source units} for every project part that has raw sources."""
    projects = str(cfg.get("projects_root") or "projects").strip("/")
    kb_root = str(cfg.get("kb_root") or "kb").strip("/")
    top = os.path.join(root, projects)
    result, seen = {}, 0
    if not os.path.isdir(top):
        return result
    packs = os.path.join(root, kc.STATE_DIR, "packs")
    imported = set(n.split("__")[0] for n in os.listdir(packs)) if os.path.isdir(packs) else set()
    for project in sorted(os.listdir(top)):
        pdir = os.path.join(top, project)
        if not os.path.isdir(pdir) or project in imported:     # imported data pack: read-only, no scan
            continue
        for sub in sorted(os.listdir(pdir)):
            if time.monotonic() > deadline or seen > limit:
                return result
            sdir = os.path.join(pdir, sub)
            if not os.path.isdir(sdir):
                continue
            base = "%s/%s/%s" % (projects, project, sub)
            listed = listed_sources(os.path.join(root, kb_root, project, sub, "_sources.md"), base)
            found, stop = [], False
            for path in source_units(sdir):
                seen += 1
                if seen > limit or time.monotonic() > deadline:     # checked per entry: a huge tree stops here
                    stop = True
                    break
                found.append(kc.rel(root, path))
            new = [p for p in found if p and not any(p == x or p.startswith(x + "/") or x.startswith(p + "/")
                                                     for x in listed)]
            if new:
                result["%s/%s" % (project, sub)] = len(new)
            if stop:
                return result
    return result


def source_units(sdir):
    """Files below <part>/docs/, then the trees directly below <part>/src/ (lazily, one at a time)."""
    for folder, dirs, names in os.walk(os.path.join(sdir, "docs")):
        dirs[:] = sorted(d for d in dirs if not d.startswith("."))
        for name in sorted(names):
            yield os.path.join(folder, name)
    src = os.path.join(sdir, "src")
    if os.path.isdir(src):
        for tree in sorted(os.listdir(src)):
            if os.path.isdir(os.path.join(src, tree)) and not tree.startswith("."):
                yield os.path.join(src, tree)


def open_requests(root, cfg):
    folder = os.path.join(root, *str(cfg.get("requests_folder") or ".qkb/work/requests").split("/"))
    prefixes = [p for p in (cfg.get("request_prefixes") or ["REQ-"]) if isinstance(p, str) and p]
    count = 0
    if not os.path.isdir(folder):
        return 0
    for name in os.listdir(folder):
        if not name.endswith(".md") or not any(name.startswith(p) for p in prefixes):
            continue
        try:
            with open(os.path.join(folder, name), encoding="utf-8") as f:
                head = f.read(4000)
        except Exception:
            continue
        m = re.search(r"^- Status:\s*([\w-]+)", head, re.M)
        if m and m.group(1) in ("open", "in-progress"):
            count += 1
    return count


def build_line(root, cfg, hcfg, t0, cwd=None):
    """(line, codes) or (None, []) when there is nothing to report. cwd: the session's folder (hook input)."""
    s = kc.strings(cfg)
    items, codes = [], []
    state = kc.index_state(root, cfg)
    kb_dir = os.path.join(root, str(cfg.get("kb_root") or "kb"))
    if state and state[0] == "STALE":
        items.append(s.t("kb.session.index_stale", count=state[1]))
        codes.append("INDEX_STALE")
    elif state and state[0] == "MISSING" and os.path.isdir(kb_dir):
        items.append(s.t("kb.session.index_missing"))
        codes.append("INDEX_MISSING")
    news = new_sources(root, cfg, int(hcfg["scan_limit"]), t0 + 1.5)
    if news:
        names = sorted(news)
        parts = ", ".join(kc.clip(n, PART_CHARS) for n in names[:MAX_PARTS])
        if len(names) > MAX_PARTS:
            parts += " " + s.t("kb.session.more", count=len(names) - MAX_PARTS)
        items.append(s.t("kb.session.new_sources", count=sum(news.values()), parts=parts))
        codes.append("NEW_SOURCES")
    requests = open_requests(root, cfg)
    if requests:
        items.append(s.t("kb.session.requests", count=requests))
        codes.append("OPEN_REQUESTS")
    if not items:
        return None, []
    action = s.t("kb.action.update") if kc.can_write(root, cfg, cwd) else s.t("kb.action.request")
    line = s.t("kb.session.line", version=kc.kb_version(root, cfg), items=" · ".join(items), action=action)
    return line, codes


def main(argv):
    t0 = time.monotonic()
    root = kc.project_root(argv)
    payload = kc.read_stdin()
    cfg = kc.load(root)
    if cfg is None:
        return
    hcfg = kc.hooks_cfg(cfg)
    if hcfg["mode"] == "off":
        return
    line, codes = build_line(root, cfg, hcfg, t0, payload.get("cwd"))
    if line:
        kc.emit(root, hcfg, "SessionStart", "kb_session", model_line=line, user_line=line, codes=codes)


if __name__ == "__main__":
    kc.run_main(main)
