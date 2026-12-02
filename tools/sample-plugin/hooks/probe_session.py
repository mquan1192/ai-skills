#!/usr/bin/env python3
"""probe_session.py - sample SessionStart hook, started by hooks/run-hook.sh.

Hook rules it shows: silent unless it has something to add, at most one short context line
per session, never fails the session (any error -> exit 0 with no output), state only in the project's
.probe/ folder. It also leaves one log line per run so the 5-point test can see which Python ran it.
"""
import datetime
import json
import os
import platform
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
sys.path.insert(0, os.path.join(ROOT, "lib"))


def main():
    try:
        data = json.loads(sys.stdin.read() or "{}")
    except ValueError:
        data = {}
    project = os.environ.get("CLAUDE_PROJECT_DIR") or data.get("cwd") or os.getcwd()
    state = os.path.join(project, ".probe")
    if not os.path.isdir(state):
        return  # plugin not set up in this project: stay silent
    session = str(data.get("session_id") or "")
    with open(os.path.join(state, "hook-runs.log"), "a", encoding="utf-8") as log:
        log.write("%s\tsource=%s\tpython=%s\texe=%s\tos=%s\n" % (
            datetime.datetime.now().strftime("%Y-%m-%d %H:%M:%S"), data.get("source", "?"),
            platform.python_version(), os.path.basename(sys.executable), platform.system()))
    seen_path = os.path.join(state, "hook-last-session.txt")
    seen = ""
    if os.path.isfile(seen_path):
        with open(seen_path, encoding="utf-8") as handle:
            seen = handle.read().strip()
    if session and session == seen:
        return  # once per session
    with open(seen_path, "w", encoding="utf-8") as handle:
        handle.write(session)

    from aiskills import config, i18n
    cfg = config.load(project)
    language = config.resolve_language(cfg["language"])
    text = i18n.Strings([os.path.join(ROOT, "i18n")], language).t("hook.ready")
    print(json.dumps({"hookSpecificOutput": {"hookEventName": "SessionStart",
                                             "additionalContext": "PROBE-HOOK-OK " + text}},
                     ensure_ascii=False))


if __name__ == "__main__":
    try:
        main()
    except Exception:  # noqa: BLE001 - a hook never breaks the session
        pass
    sys.exit(0)
