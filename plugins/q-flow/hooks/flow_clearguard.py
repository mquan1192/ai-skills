"""flow_clearguard.py - PreToolUse hook: the desktop app's clear tool may clear only the session that calls it.

The Claude desktop app has a tool that clears a session's context (its name ends in "clear_session"). A permission
rule for an MCP tool names the tool, not its arguments, so allowing it lets a session clear ANOTHER session too.
This hook closes that gap. It is OFF by default: key "clearguard": {"enabled": true} in
.workflow/workflow.config.json turns it on (the owner agreed to this one blocking hook, off by default).

  config file missing, or readable and clearguard not on -> silent pass (no output)
  config file there but not a readable JSON object       -> treated as on (fail closed: a typo or a broken file
                                                            must not switch the guard off without a sign)
  a tool whose name does not end in "clear_session"      -> silent pass (this hook judges no other tool)
  enabled, tool_input.session_id is exactly "self"       -> silent pass
  enabled, any other id, empty, missing or not a string  -> deny (one line from the string tables)
  enabled, hook input unreadable, or any error after it  -> deny (fail closed)
The id that was given is never printed. Reads stdin and the config only; writes nothing; no network.
Without Python the wrapper run-hook.sh runs nothing and the clear goes through: see the plugin README.
Usage: run-hook.sh flow_clearguard.py [--root <dir>]   (stdin: hook JSON)
"""
import json
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

EVENT = "PreToolUse"
TOOL_SUFFIX = "clear_session"
FALLBACK = 'Clear only works on this session (session_id "self"); clearing another session is blocked (clearguard).'


def enabled(root):
    """True when the project config says clearguard.enabled is true, or when the config file is there but cannot
    be read as a JSON object (fail closed). No config file -> False. Plain JSON read, no shared core needed."""
    path = os.path.join(root, ".workflow", "workflow.config.json")
    if not os.path.lexists(path):
        return False
    try:
        with open(path, encoding="utf-8-sig") as handle:
            cfg = json.load(handle)
    except Exception:  # noqa: BLE001 - config there but unreadable (syntax, encoding, access) -> fail closed
        return True
    if not isinstance(cfg, dict):
        return True
    section = cfg.get("clearguard")
    return isinstance(section, dict) and section.get("enabled") is True


def decide(data):
    """True = pass, False = deny. data is the parsed hook JSON (dict) or None when it could not be read."""
    if not isinstance(data, dict):
        return False
    tool = data.get("tool_name")
    if not isinstance(tool, str) or not tool:
        return False
    if not tool.endswith(TOOL_SUFFIX):
        return True
    tool_input = data.get("tool_input")
    if not isinstance(tool_input, dict):
        return False
    return tool_input.get("session_id") == "self"


def reason(root, data):
    try:
        import flow_common as fc
        cfg = fc.load(root) or {}
        return fc.clip(fc.strings(cfg, None).t("flow.clearguard.deny"), fc.LIMIT_NOTE) or FALLBACK
    except Exception:  # noqa: BLE001 - the deny stands even when the string tables cannot be read
        return FALLBACK


def deny(line):
    payload = {"hookSpecificOutput": {"hookEventName": EVENT, "permissionDecision": "deny",
                                      "permissionDecisionReason": line}}
    sys.stdout.write(json.dumps(payload, ensure_ascii=False))


def find_root(argv, data):
    """Own copy of the root lookup (--root, $CLAUDE_PROJECT_DIR, the hook's cwd, the current folder, each upwards),
    so the guard still works when flow_common.py or lib/ is missing."""
    if "--root" in argv:
        i = argv.index("--root")
        return os.path.abspath(argv[i + 1]) if i + 1 < len(argv) else ""
    cwd = data.get("cwd") if isinstance(data, dict) else None
    for start in (os.environ.get("CLAUDE_PROJECT_DIR"), cwd if isinstance(cwd, str) else None, os.getcwd()):
        if not start or not os.path.isdir(start):
            continue
        d = os.path.abspath(start)
        while True:
            if os.path.isfile(os.path.join(d, ".workflow", "workflow.config.json")):
                return d
            parent = os.path.dirname(d)
            if not parent or parent == d:
                break
            d = parent
    return ""


def project_root(argv, data):
    try:
        import flow_common as fc
        return fc.project_root(argv, data if isinstance(data, dict) else {})
    except Exception:  # noqa: BLE001 - shared helper missing: use the own lookup
        return find_root(argv, data)


def main(argv):
    raw = sys.stdin.buffer.read()
    try:
        data = json.loads(raw.decode("utf-8", "replace").strip("\ufeff \r\n\t"))
    except ValueError:
        data = None
    root = project_root(argv, data)
    if not root or not enabled(root):
        return
    try:
        allow = decide(data)
    except Exception:  # noqa: BLE001 - enabled and something unexpected: fail closed
        allow = False
    if not allow:
        deny(reason(root, data))


if __name__ == "__main__":
    try:
        main(sys.argv[1:])
    except BaseException:  # noqa: BLE001 - a hook never breaks the session (input not read -> nothing decided)
        pass
    try:
        sys.stdout.flush()
    except BaseException:  # noqa: BLE001
        pass
    sys.exit(0)
