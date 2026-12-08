"""flow_context.py - UserPromptSubmit hook: one short line when the session context grows large.

Reads the hook JSON from stdin, opens the session's own transcript (transcript_path, a .jsonl file), reads only its
tail and takes the last main-chain assistant entry with message.usage:
  context ~= input_tokens + cache_read_input_tokens + cache_creation_input_tokens
A compact_boundary line after that entry means the session was compacted since -> nothing to say.

Settings in .workflow/workflow.config.json, key "context": {"enabled", "warn_tokens", "strong_tokens",
"window_tokens", "warn_percent", "strong_percent"}. With window_tokens (the size of the context window, e.g. 200000
or 400000) and a percent set, that limit is window_tokens * percent / 100; otherwise the *_tokens value is used.
  below warn_tokens     no output
  >= warn_tokens        one line (at most 160 characters), once per session
  >= strong_tokens      a stronger line, once per session
Text from the string tables (i18n/), language from the config ("auto" follows the prompt). The line says what to do:
nothing open -> note it, then clear; work open -> note it, then compact. Solo mode: the line names no roles and no
queue files; team mode: it names the role queue file.
Never blocks, always exit 0, writes only .workflow/local/hook-state.json (never through a link or junction).
Usage: run-hook.sh flow_context.py [--root <dir>]   (stdin: hook JSON)
"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import flow_common as fc  # noqa: E402

TAIL_BYTES = 262144
EVENT = "UserPromptSubmit"


def context_tokens(path, tail_bytes=TAIL_BYTES):
    """Context size of the last main-chain assistant turn, or None (unknown, or compacted after it)."""
    import json
    size = os.path.getsize(path)
    start = size - tail_bytes if size > tail_bytes else 0
    with open(path, "rb") as handle:
        handle.seek(start)
        buf = handle.read(tail_bytes)
    lines = buf.split(b"\n")
    if start > 0:
        lines = lines[1:]                          # the first piece is a partial line
    for raw in reversed(lines):
        boundary = b"compact_boundary" in raw
        if not boundary and (b'"usage"' not in raw or b'"assistant"' not in raw):
            continue
        try:
            entry = json.loads(raw.decode("utf-8", "replace"))
        except ValueError:
            continue
        if not isinstance(entry, dict):
            continue
        if boundary and entry.get("type") == "system" and entry.get("subtype") == "compact_boundary":
            return None
        if entry.get("type") != "assistant" or entry.get("isSidechain") is True:
            continue
        message = entry.get("message")
        usage = message.get("usage") if isinstance(message, dict) else None
        if not isinstance(usage, dict):
            continue
        total = 0
        for key in ("input_tokens", "cache_read_input_tokens", "cache_creation_input_tokens"):
            total += fc.number(usage.get(key), 0)
        if total > 0:                              # a synthetic entry carries zeros: keep looking
            return total
    return None


def limits(ctx):
    """(warn, strong) in tokens: window_tokens * percent / 100 when both are set, else the *_tokens values."""
    base = fc.DEFAULTS["context"]
    window = fc.number(ctx.get("window_tokens"), 0)
    out = []
    for level in ("warn", "strong"):
        value = fc.number(ctx.get(level + "_tokens"), base[level + "_tokens"])
        percent = fc.number(ctx.get(level + "_percent"), 0)
        if window and 0 < percent <= 100:
            value = window * percent // 100
        out.append(value)
    return out[0], max(out[0], out[1])


def level_of(total, warn, strong):
    """None, "warn" or "strong"."""
    if total is None or total < warn:
        return None
    return "strong" if total >= strong else "warn"


def main(argv):
    data = fc.read_stdin()
    if data.get("hook_event_name") not in (EVENT, None):
        return
    root = fc.project_root(argv, data)
    cfg = fc.load(root) if root else None
    if not cfg:
        return
    ctx = cfg["context"]
    if ctx.get("enabled") is False:
        return
    warn, strong = limits(ctx)
    path = data.get("transcript_path")
    if not isinstance(path, str) or not path.lower().endswith(".jsonl") or not os.path.isfile(path):
        return
    total = context_tokens(path)
    level = level_of(total, warn, strong)
    if level is None:
        return
    if not fc.first_time(root, data.get("session_id"), "context." + level):
        return
    prompt = data.get("prompt") if isinstance(data.get("prompt"), str) else None
    strings = fc.strings(cfg, prompt)
    key = "flow.context.%s%s" % (level, "_team" if cfg.get("mode") == "team" else "")
    line = strings.t(key, tokens=total // 1000, limit=(strong if level == "strong" else warn) // 1000)
    fc.emit_context(EVENT, line)


if __name__ == "__main__":
    fc.run_main(main)
