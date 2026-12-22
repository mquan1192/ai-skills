"""flow_donewatch.py - optional Stop hook (multi mode; the old value team counts too): a [DONE] / [BLOCKED] report for LEAD must be SENT with a tool.

Text in a session's own reply reaches nobody: only a message tool delivers it to the LEAD session. When a team
session ends its turn with a report for LEAD in its reply ("[DONE" or "[BLOCKED" together with "-> LEAD" / "→ LEAD",
or the LEAD session title / id) and did NOT call a message tool (SendMessage, mcp__*send_message) to LEAD with
success in the same turn, the hook blocks the stop ONCE:
  {"decision": "block", "reason": "<send it with the tool to LEAD>"}
so the session sends the report and stops again.

Silent (exit 0, no output) when: donewatch.enabled is not true or mode is not multi (or team), stop_hook_active is true (never
blocks twice), the session is LEAD itself or has no title, the final reply is no report for LEAD, a send to LEAD
succeeded in the turn, or anything is unclear: error, unreadable transcript, turn start not found, more than 2 s
(fail-open). Reads only the tail of the transcript named in the hook input and the project config. No network.
Only when .workflow/workflow.config.json has "donewatch": {"enabled": true} (set by setup/install.py --donewatch).
LEAD is found by team.roles.LEAD.session_id, then team.roles.LEAD.session_title (schema 2, read back until the
installer moves the file), then the role name "LEAD". Schema 3 (4.0.0) drops those keys and names no coordinating
session, so there only the role name counts ("-> LEAD"; a report to a session title such as "-> Lead" is not seen).
Usage: run-hook.sh flow_donewatch.py [--root <dir>]   (stdin: hook JSON)
"""
import json
import os
import re
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import flow_common as fc  # noqa: E402

T0 = time.monotonic()
DEADLINE_S = 2.0
TAIL_BYTES = 4 * 1024 * 1024                        # the turn must start inside the tail, else silent
LEAD_ROLE = "LEAD"
REPORT = re.compile(r"\[(DONE|BLOCKED)(\]|\s|·)")


class Late(Exception):
    pass


def check_time():
    if time.monotonic() - T0 > DEADLINE_S:
        raise Late()


def lead_names(cfg):
    """(id, title) of the LEAD session from team.roles.LEAD (schema 2); empty strings when not set, which is always
    the case in schema 3 (no key for the coordinating session: the role name alone is used)."""
    cfg = cfg if isinstance(cfg, dict) else {}
    team = cfg.get("team") if isinstance(cfg.get("team"), dict) else {}
    roles = team.get("roles") if isinstance(team.get("roles"), dict) else {}
    lead = roles.get(LEAD_ROLE) if isinstance(roles.get(LEAD_ROLE), dict) else {}
    sid = lead.get("session_id") if isinstance(lead.get("session_id"), str) else ""
    title = lead.get("session_title") if isinstance(lead.get("session_title"), str) else ""
    return sid.strip(), title.strip()


def read_tail(path):
    size = os.path.getsize(path)
    start = size - TAIL_BYTES if size > TAIL_BYTES else 0
    with open(path, "rb") as handle:
        handle.seek(start)
        buf = handle.read(TAIL_BYTES)
    lines = buf.split(b"\n")
    if start > 0:
        lines = lines[1:]                           # the first piece is a partial line
    out = []
    for raw in lines:
        raw = raw.strip()
        if not raw:
            continue
        try:
            item = json.loads(raw.decode("utf-8", "replace"))
        except ValueError:
            continue
        if isinstance(item, dict):
            out.append(item)
    return out


def blocks(entry):
    msg = entry.get("message")
    content = msg.get("content") if isinstance(msg, dict) else None
    if isinstance(content, str):
        return [{"type": "text", "text": content}]
    return [b for b in content if isinstance(b, dict)] if isinstance(content, list) else []


def is_prompt(entry):
    """A user entry that starts a turn: text, not a tool result, meta line, side chain or compact summary."""
    if entry.get("type") != "user" or entry.get("isSidechain") is True or entry.get("isMeta") is True:
        return False
    if entry.get("isCompactSummary") is True:
        return False
    items = blocks(entry)
    if not items or any(b.get("type") == "tool_result" for b in items):
        return False
    return any(b.get("type") == "text" and isinstance(b.get("text"), str) for b in items)


def session_title(entries):
    for entry in reversed(entries):
        if entry.get("type") == "custom-title" and isinstance(entry.get("customTitle"), str):
            return entry["customTitle"].strip()
        if entry.get("type") == "agent-name" and isinstance(entry.get("agentName"), str):
            return entry["agentName"].strip()
    return ""


def names_lead(value, lead):
    """True when a recipient string names LEAD (its id, its title or the role name)."""
    if not isinstance(value, str):
        return False
    value = value.strip()
    sid, title = lead
    if sid and sid in value:
        return True
    for name in (title, LEAD_ROLE):
        if name and (value == name or value.startswith(name + " ")):
            return True
    return False


def is_send(name):
    return isinstance(name, str) and (name == "SendMessage" or (name.startswith("mcp__") and name.endswith("send_message")))


def to_lead(tool_input, lead):
    if not isinstance(tool_input, dict):
        return False
    return any(names_lead(tool_input.get(k), lead) for k in ("to", "recipient", "session_id"))


def result_ok(block):
    if block.get("is_error") is True:
        return False
    content = block.get("content")
    text = content if isinstance(content, str) else ""
    if isinstance(content, list):
        text = " ".join(x.get("text", "") for x in content if isinstance(x, dict) and isinstance(x.get("text"), str))
    text = text.replace(" ", "")
    return '"success":false' not in text and '\\"success\\":false' not in text


def turn_start(entries):
    """Index of the entry that starts the last turn of the main chain, or None.
    Newer transcripts mark user entries with turnPosition {turnIndex}; the turn starts at the FIRST entry of the
    last turnIndex. Older transcripts: the last prompt entry."""
    first = {}
    last = None
    for i, entry in enumerate(entries):
        pos = entry.get("turnPosition") if entry.get("type") == "user" and entry.get("isSidechain") is not True else None
        if isinstance(pos, dict) and isinstance(pos.get("turnIndex"), int):
            first.setdefault(pos["turnIndex"], i)
            last = pos["turnIndex"]
    if last is not None:
        return first[last]
    for i in range(len(entries) - 1, -1, -1):
        if is_prompt(entries[i]):
            return i
    return None


def analyse(entries, lead):
    """(turn found, sent to LEAD, final reply text) for the last turn of the main chain."""
    start = turn_start(entries)
    if start is None:
        return False, False, ""
    sends = set()
    sent = False
    final = []
    for entry in entries[start + 1:]:
        if entry.get("isSidechain") is True:
            continue
        kind = entry.get("type")
        for block in blocks(entry):
            btype = block.get("type")
            if kind == "assistant" and btype == "tool_use":
                final = []                          # reply text after the last tool call is the final text
                if is_send(block.get("name")) and to_lead(block.get("input"), lead):
                    sends.add(block.get("id"))
            elif kind == "assistant" and btype == "text" and isinstance(block.get("text"), str):
                final.append(block["text"])
            elif kind == "user" and btype == "tool_result" and block.get("tool_use_id") in sends and result_ok(block):
                sent = True
    return True, sent, "\n".join(final)


def is_report(text, lead):
    """True when the reply text is a [DONE] / [BLOCKED] report addressed to LEAD."""
    if not text or not REPORT.search(text):
        return False
    sid, title = lead
    for name in (title, LEAD_ROLE, sid):
        if name and re.search(r"(→|->)\s*" + re.escape(name) + r"(?![\w-])", text):
            return True
    return False


def is_lead(title, lead):
    _sid, lead_title = lead
    return title in (LEAD_ROLE,) or (lead_title and title.lower() == lead_title.lower())


def main(argv):
    data = fc.read_stdin()
    if data.get("hook_event_name") != "Stop" or data.get("stop_hook_active") is True:
        return
    root = fc.project_root(argv, data)
    cfg = fc.load(root) if root else None
    if not cfg or not fc.is_multi(cfg) or cfg["donewatch"].get("enabled") is not True:
        return
    path = data.get("transcript_path")
    if not isinstance(path, str) or not path.lower().endswith(".jsonl") or not os.path.isfile(path):
        return
    lead = lead_names(cfg)
    check_time()
    entries = read_tail(path)
    check_time()
    title = session_title(entries)
    if not title or is_lead(title, lead):
        return                                      # no title (cannot tell the role) or LEAD itself
    found, sent, final = analyse(entries, lead)
    last = data.get("last_assistant_message")
    if isinstance(last, str) and last.strip():
        final = last                                # newer Claude Code passes the final reply itself
    if not found or sent or not is_report(final, lead):
        return
    check_time()
    target = lead[0] or lead[1] or LEAD_ROLE
    line = fc.strings(cfg, final).t("flow.donewatch.block", lead=target)
    sys.stdout.write(json.dumps({"decision": "block", "reason": fc.clip(line, 300)}, ensure_ascii=False))


if __name__ == "__main__":
    fc.run_main(main)
