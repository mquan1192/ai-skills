"""kb_guard.py - optional reminders on tool use. Off by default: not in hooks/hooks.json, because a hook on every
tool call costs one process each time. Turn on with `setup/install.py --target <project> --guard --apply`.
Never blocks, never changes a call, never checks rights.

  pre   (PreToolUse Grep|Glob): a search into kb_root or projects_root -> "use /q-kb:search (folder install: /kb-search) first";
        a search over the whole kb_root or one whole project -> "too broad, one <kb>/<project>/<part>/ only"
  post  (PostToolUse Bash): a qkb.py command whose output shows stale sources, or more broken links than the last
        value seen on this machine -> a note for the model
Each kind of note at most once per session, at most 160 characters. Tool input and output are read in memory only.
Usage: run-hook.sh kb_guard.py pre|post [--root <dir>]   (stdin: hook JSON)
"""
import os
import re
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import kb_common as kc  # noqa: E402

STALE = re.compile(r'"source_status"\s*:\s*"(STALE|BROKEN)"|"state"\s*:\s*"STALE"|\bSource is (STALE|BROKEN)\b')
BROKEN = re.compile(r'"broken"\s*:\s*(\d+)')


def pre(root, cfg, hcfg, data):
    tool = data.get("tool_name") or ""
    if tool not in ("Grep", "Glob"):
        return
    ti = data.get("tool_input") or {}
    path = ti.get("path") or ""
    if not path and tool == "Glob":
        path = str(ti.get("pattern") or "").split("*")[0]
    target = kc.rel(root, path) if path else None
    kb = str(cfg.get("kb_root") or "kb").replace("\\", "/").strip("/")
    projects = str(cfg.get("projects_root") or "projects").replace("\\", "/").strip("/")
    if target is None or not (kc.under(target, kb) or kc.under(target, projects)):
        return
    s = kc.strings(cfg)
    if kc.under(target, kb) and len([x for x in target[len(kb):].split("/") if x]) < 2:
        kind, line = "SEARCH_TOO_BROAD", s.t("kb.guard.broad", path=target or kb, kb=kb)
    else:
        kind, line = "SEARCH_WITHOUT_INDEX", s.t("kb.guard.search")
    if kc.first_time(root, data.get("session_id"), kind):
        kc.emit(root, hcfg, "PreToolUse", "kb_guard", model_line=line, codes=[kind])


def texts(value, depth=0):
    """Every string inside the tool response (the stdout of a shell tool may hold the JSON as text)."""
    if depth > 6:
        return []
    if isinstance(value, str):
        return [value]
    if isinstance(value, dict):
        return [t for v in value.values() for t in texts(v, depth + 1)]
    if isinstance(value, list):
        return [t for v in value for t in texts(v, depth + 1)]
    return []


def post(root, cfg, hcfg, data):
    if (data.get("tool_name") or "") != "Bash":
        return
    if "qkb.py" not in str((data.get("tool_input") or {}).get("command") or ""):
        return
    text = "\n".join(texts(data.get("tool_response")))
    s = kc.strings(cfg)
    notes = []
    if STALE.search(text):
        notes.append(("STALE_RESULT", s.t("kb.guard.stale")))
    m = BROKEN.search(text)
    if m:
        count = int(m.group(1))
        path = kc.state_path(root, "kb-links-baseline.json")
        last = kc.read_json(path).get("broken")
        kc.write_json(path, {"broken": count})          # a drop lowers the baseline too
        if isinstance(last, int) and count > last:
            notes.append(("BROKEN_LINKS_ROSE", s.t("kb.guard.broken", before=last, after=count)))
    for kind, line in notes:
        if kc.first_time(root, data.get("session_id"), kind):
            kc.emit(root, hcfg, "PostToolUse", "kb_guard", model_line=line, codes=[kind])
            return                                       # one note per call


def main(argv):
    mode = next((a for a in argv if a in ("pre", "post")), None)
    root = kc.project_root(argv)
    data = kc.read_stdin()
    if mode is None:
        return
    cfg = kc.load(root)
    if cfg is None:
        return
    hcfg = kc.hooks_cfg(cfg)
    if hcfg["mode"] == "off":
        return
    {"pre": pre, "post": post}[mode](root, cfg, hcfg, data)


if __name__ == "__main__":
    kc.run_main(main)
