"""auto_chain.py - the 10-step design chain of auto.py. Called once per hook event by auto.decide.

The chain opens on a prompt with a design word (auto.rules.json keywords.design-chain) when the switch chains.design
is on. It keeps its own state in the session entry ("chain": flags, done steps, idle count) and prints at most one
line, "[thiết kế k/10] <next step not done yet> ... project rules come first", in place of the line of items 3-6
(k = number of that next step). A step is done when its skill is called (Skill tool or a /command prompt) or its
file is written; a step is skipped when its condition is missing (no CSV: 4; no UI: 5, 6; no module - DD table: 9;
no wish to send outside: 10) or its plugin is not present. The chain closes with the session, after /clear
(auto.py drops the state) and after idle_turns prompts without design work. Steps and texts: auto.chain.json.
Same rules as auto.py: raises nothing the caller cannot swallow, never stores a prompt. Test: tools/tests/test_auto_chain.py.
"""
import copy
import json
import os
import re
import time

CHAIN_FILE = os.path.join(os.path.dirname(os.path.abspath(__file__)), "auto.chain.json")
_CFG = {}


def config():
    if not _CFG:
        with open(CHAIN_FILE, "rb") as handle:
            _CFG.update(json.loads(handle.read().decode("utf-8")))
    return _CFG


def skill_match(name, wanted):
    name = str(name or "").strip().lower().lstrip("/")
    return any(name == w or name.endswith(":" + w) for w in wanted)


def prompt_flags(core, text):
    words = config()["keywords"]
    out = dict((flag, 1) for flag in ("ui", "doc", "csv", "print") if core.has_word(text, words[flag]))
    if core.has_word(text, core.rules()["keywords"]["review"]["outbound"]):
        out["outbound"] = 1
    return out


def file_flags(core, rel):
    """Flags raised by a file written (or read) while the chain is open."""
    ext = core.ext_of(rel)
    cfg = config()
    out = {}
    if ext in cfg["extensions"]["ui"]:
        out["ui"] = 1
    if ext in cfg["extensions"]["csv"]:
        out["csv"] = 1
    if ext in core.rules()["extensions"]["code-check"] and ext not in cfg["extensions"]["ui"]:
        out["code"] = 1
    if ext in core.rules()["extensions"]["writing-file"]:
        if any(re.search(p, rel, re.IGNORECASE) for p in core.rules()["patterns"]["review-file"]):
            out["doc"] = 1
        out["written"] = 1
    return out


def dd_map_exists(project):
    cfg = config()
    pats = [re.compile(p, re.IGNORECASE) for p in cfg["patterns"]["dd-map"]]
    for folder in cfg["dd_map_folders"]:
        try:
            names = sorted(os.listdir(os.path.join(project, *folder.split("/"))))[:300]
        except OSError:
            continue
        for name in names:
            if os.path.splitext(name)[1].lower() in cfg["dd_map_ext"] and any(p.search(name) for p in pats):
                return True
    return False


def condition(name, flags, project):
    if name == "doc_side":                         # the UI-only branch skips the document steps
        return not (flags.get("ui") and not flags.get("doc"))
    if name == "dd_map":
        return dd_map_exists(project)
    return bool(flags.get(name))


def active(core, step, ch, present, project):
    """True when the step is still to do in this chain: plugin present, condition met, not obsolete."""
    flags = ch.get("flags") or {}
    if step.get("plugin") and step["plugin"] not in present:
        return False
    if step.get("kb_config") and core.kb_config(project) is None:
        return False
    if step.get("before_write") and flags.get("written"):
        return False
    if step.get("after_write") and not flags.get("written"):
        return False
    return all(condition(c, flags, project) for c in step.get("when") or [])


def next_step(core, ch, present, project):
    for step in config()["steps"]:
        if step["n"] not in ch.get("done", []) and active(core, step, ch, present, project):
            return step
    return None


def claim_skill(ch, name, args):
    """Number of the first step this skill call completes, or None."""
    flags = ch.get("flags") or {}
    for step in config()["steps"]:
        if step["n"] in ch.get("done", []) or not step.get("skills") or not skill_match(name, step["skills"]):
            continue
        if step.get("after_write") and not flags.get("written"):
            continue
        if step.get("before_write") and flags.get("written"):
            continue
        if step.get("args_not") and re.search(step["args_not"], args or "", re.IGNORECASE):
            continue
        return step["n"]
    return None


def claim_file(core, ch, rel, read):
    flags = ch.get("flags") or {}
    cfg = config()
    for step in cfg["steps"]:
        if step["n"] in ch.get("done", []):
            continue
        if read:
            pats = cfg["patterns"].get(step.get("reads") or "", [])
            if pats and not flags.get("written") and any(re.search(p, rel, re.IGNORECASE) for p in pats):
                return step["n"]
        elif step.get("files_ext") and core.ext_of(rel) in cfg["extensions"][step["files_ext"]]:
            return step["n"]
        elif step.get("files_dd") and flags.get("code") \
                and any(re.search(p, rel, re.IGNORECASE) for p in core.rules()["patterns"]["review-file"]):
            return step["n"]
    return None


def _apply(ch, flags_new, claim, idle):
    ch.setdefault("done", [])
    ch.setdefault("flags", {}).update(flags_new)
    if claim is not None and claim not in ch["done"]:
        ch["done"].append(claim)
    if idle == 0:
        ch["idle"] = 0
    elif idle == 1:
        ch["idle"] = int(ch.get("idle") or 0) + 1
    return ch


def suffix(core, entry, present, project):
    """'thiết kế k/10' for the first line of a session after a compact, or ''."""
    ch = entry.get("chain")
    step = next_step(core, ch, present, project) if isinstance(ch, dict) else None
    return "thiết kế %d/10" % step["n"] if step else ""


def turn(core, data, event, entry, present, project, eff, lang, best_n, turn_no):
    """(line, effect). line None = leave the item line as it is, '' = say nothing in its place, text = replace it.
    effect(entry) records flags, done steps and the idle count; None when nothing changes."""
    if not (eff.get("chains") or {}).get("design", True):
        return None, None
    old = entry.get("chain") if isinstance(entry.get("chain"), dict) else None
    sim = copy.deepcopy(old) if old is not None else None
    flags_new, claim, idle, design = {}, None, None, False
    if event == "UserPromptSubmit":
        text = (data.get("prompt") if isinstance(data.get("prompt"), str) else "").strip()
        if not text:
            return None, None
        if text.startswith("/"):
            if sim is None:
                return None, None
            parts = text.split(None, 1)
            claim = claim_skill(sim, parts[0], parts[1] if len(parts) > 1 else "")
        elif core.has_word(text, core.rules()["keywords"]["design-chain"]):
            design, flags_new, idle = True, prompt_flags(core, text), 0
        elif sim is None:
            return None, None
        else:
            idle = 1
    elif event == "PostToolUse" and sim is not None:
        tool = data.get("tool_name")
        tool_input = data.get("tool_input") if isinstance(data.get("tool_input"), dict) else {}
        if tool == "Skill":
            args = tool_input.get("args")
            claim = claim_skill(sim, tool_input.get("skill"), args if isinstance(args, str) else "")
            idle = 0 if claim is not None else None
        elif tool in core.SHELL_TOOLS:
            cwd = data.get("cwd") if isinstance(data.get("cwd"), str) else None
            docs = core.command_files(project, core.command_text(data),
                                      core.rules()["extensions"]["writing-file"], cwd)
            if docs:
                flags_new, idle = file_flags(core, docs[0]), 0
        else:
            read = tool == "Read"
            rel = core.rel_inside(project, core.tool_path(data)) if read or tool in core.EDIT_TOOLS else ""
            if rel:
                flags_new = file_flags(core, rel)
                if read:                                # a read only tells that CSV data exists
                    flags_new = dict((k, v) for k, v in flags_new.items() if k == "csv")
                _apply(sim, flags_new, None, None)
                claim = claim_file(core, sim, rel, read)
                idle = 0 if flags_new or claim is not None else None
    else:
        return None, None
    sim = _apply(sim if sim is not None else {}, flags_new, claim, idle)
    closing = int(sim.get("idle") or 0) >= int(config()["idle_turns"])
    step = None if closing else next_step(core, sim, present, project)
    fired = entry.get("fired") if isinstance(entry.get("fired"), dict) else {}
    line = None
    if step is not None and best_n not in (1, 2):
        wanted = best_n in (3, 4, 5, 6) or (design and best_n == 0)
        if wanted:
            line = "" if fired.get("chain") == turn_no else core.fit(
                config()["marker"].replace("{k}", str(step["n"])) + " "
                + (step["text"].get(lang) or step["text"]["vi"]) + " "
                + (config()["tail"].get(lang) or config()["tail"]["vi"]))

    def effect(e):
        if closing:
            e.pop("chain", None)
            return
        _apply(e.setdefault("chain", {}), flags_new, claim, idle)
        if line:
            e.setdefault("fired", {})["chain"] = turn_no
            e.setdefault("last", {})["chain"] = time.time()
    return line, effect
