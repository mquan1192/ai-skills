"""flow_turnlog.py - optional hook: turn times for the process log. Prints nothing.

Events: UserPromptSubmit (turn start), Stop (turn end), SubagentStop; SessionStart is accepted too.
Appends ONE line per event to <project>/<paths.process_log>/turns/<yyyy-MM-dd>.jsonl:
  {"at": "yyyy-MM-ddTHH:mm:ss", "event": "...", "session_id": "..."}
Only when .workflow/workflow.config.json has "turnlog": {"enabled": true} (set by setup/install.py --turnlog).
paths.process_log must be a plain relative path inside the project (default .workflow/log); a link or junction on
the way -> nothing is written. Never writes the prompt, the transcript path or content, or tool input.
Never prints anything (output of a UserPromptSubmit hook would go into the model context). Always exit 0.
Usage: run-hook.sh flow_turnlog.py [--root <dir>]   (stdin: hook JSON)
"""
import json
import os
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import flow_common as fc  # noqa: E402

EVENTS = ("SessionStart", "UserPromptSubmit", "Stop", "SubagentStop")
MAX_FILE = 16 * 1024 * 1024                         # a day file larger than this is not appended to


def log_path(root, cfg, now):
    """Safe path of today's turn log, or None."""
    rel = cfg["paths"].get("process_log")
    if not isinstance(rel, str) or not rel.strip():
        rel = fc.DEFAULTS["paths"]["process_log"]
    rel = rel.replace("\\", "/").strip().strip("/")
    return fc.inside(root, "%s/turns/%s.jsonl" % (rel, time.strftime("%Y-%m-%d", now)))


def append(path, data):
    """Append bytes; on Windows byte 0 is locked so parallel sessions do not interleave lines."""
    folder = os.path.dirname(path)
    os.makedirs(folder, exist_ok=True)
    if os.path.islink(path) or fc.is_junction(folder) or os.path.islink(folder):
        return
    if os.path.isfile(path) and os.path.getsize(path) > MAX_FILE:
        return
    with open(path, "ab") as handle:
        locked = False
        try:
            import msvcrt
            for _ in range(50):
                try:
                    handle.seek(0)
                    msvcrt.locking(handle.fileno(), msvcrt.LK_NBLCK, 1)
                    locked = True
                    break
                except OSError:
                    time.sleep(0.01)
        except ImportError:
            msvcrt = None
        try:
            handle.seek(0, 2)
            handle.write(data)
            handle.flush()
        finally:
            if locked:
                handle.seek(0)
                msvcrt.locking(handle.fileno(), msvcrt.LK_UNLCK, 1)


def main(argv):
    data = fc.read_stdin()
    event = data.get("hook_event_name")
    if event not in EVENTS:
        return
    root = fc.project_root(argv, data)
    cfg = fc.load(root) if root else None
    if not cfg or cfg["turnlog"].get("enabled") is not True:
        return
    sid = data.get("session_id")
    if not isinstance(sid, str) or not fc.SESSION_RE.match(sid):
        sid = None
    now = time.localtime()
    path = log_path(root, cfg, now)
    if not path:
        return
    line = {"at": time.strftime("%Y-%m-%dT%H:%M:%S", now), "event": event, "session_id": sid}
    append(path, (json.dumps(line, separators=(",", ":")) + "\n").encode("utf-8"))


if __name__ == "__main__":
    fc.run_main(main)
