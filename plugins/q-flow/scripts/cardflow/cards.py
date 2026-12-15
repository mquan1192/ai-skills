"""cards.py - card files, zones, the manifest (versioning without git), tickets and the approver's lines.

Manifest = one line "<sha256>  <path>" per file the card adds, changes or removes (removed: hash "-"), sorted by
path; digest = SHA-256 of the manifest text (UTF-8, LF, final LF). baseline.manifest is written once at BUILD start
from the live targets; a missing baseline is never treated as empty.
"""
import os
import re

from . import core
from .core import refuse, s


# ---------------------------------------------------------------- card

def front_matter(text, file):
    t = text.replace("\r\n", "\n")
    if not t.startswith("---\n"):
        refuse("'%s' has no front matter (--- ... ---)." % file)
    end = t.find("\n---", 4)
    if end < 0:
        refuse("'%s' front matter is not closed." % file)
    data = {}
    for line in t[4:end].split("\n"):
        m = re.match(r"^([A-Za-z_]+):\s*(.*)$", line)
        if not m:
            continue
        key = m.group(1).lower()
        value = re.sub(r"\s+#.*$", "", m.group(2)).strip()
        if value.startswith("["):
            close = value.rfind("]")
            if close < 0:
                refuse("'%s' front matter '%s' list is not closed." % (file, m.group(1)))
            data[key] = [v.strip() for v in value[1:close].split(",") if v.strip()]
        else:
            data[key] = value
    return data


def section(text, heading):
    lines = text.replace("\r\n", "\n").split("\n")
    found, inside = [], False
    for line in lines:
        m = re.match(r"^##\s+(.+?)\s*$", line)
        if m:
            inside = m.group(1).lower() == heading.lower()
            continue
        if inside:
            found.append(line)
    return found


def as_list(value):
    if value is None:
        return []
    if isinstance(value, list):
        return list(value)
    return [value]


def get_card(p, name):
    if not name:
        refuse("card name is required (NNN-slug).")
    if not core.CARD_RE.match(name):
        refuse("card name '%s' is not NNN-slug (or retro-YYYY-Www)." % name)
    folder = os.path.join(p.path("cards"), name)
    file = os.path.join(folder, "CARD.md")
    if not os.path.isfile(file):
        refuse("card '%s' not found (%s/%s/CARD.md)." % (name, p.rel("cards"), name))
    text = core.read_text(file)
    fm = front_matter(text, file)
    if fm.get("card") and not core.ieq(fm.get("card"), name):
        refuse("CARD.md says card '%s', folder is '%s'." % (s(fm.get("card")), name))
    return core.Rec(name=name, dir=folder, file=file, text=text, front=fm,
                    state=core.to_name("CardState", s(fm.get("state"))), state_raw=s(fm.get("state")),
                    risk=s(fm.get("risk_class")), zones=as_list(fm.get("zones")),
                    protected=as_list(fm.get("protected_paths")), decisions=section(text, "Decisions"))


def is_closed(state):
    return core.icontains(core.CLOSED, state)


# ---------------------------------------------------------------- zones

def _kind(full):
    if os.path.isdir(full):
        return "Dir"
    if os.path.isfile(full):
        return "File"
    return ""


def _overlap(a, b):
    a, b = a.lower(), b.lower()
    return a == b or a.startswith(b + "/") or b.startswith(a + "/")


def zone_map(p, card):
    if not card.zones:
        refuse("card '%s' has no zones." % card.name)
    in_place = p.zones_mode() == "in-place"
    tasks = "" if in_place else p.tasks_prefix()
    found = []
    for z in card.zones:
        n = z.replace("\\", "/").strip().rstrip("/")
        segs = n.split("/")
        if n.startswith("/") or ":" in n or any(x in ("..", ".", "") for x in segs):
            refuse("zone '%s' must be a plain relative path (no drive, no '..')." % z)
        if in_place:
            # in-place: the zone IS the live path. The cards folder cannot be (part of) a zone: tickets and receipts
            # are written there, so the manifest would change with every step.
            cr = p.rel("cards")
            if _overlap(n, cr):
                refuse("zone '%s' overlaps the cards folder '%s' (zones.mode in-place: a zone is a project path "
                       "outside the cards folder)." % (z, cr))
            target = n
        else:
            m = re.match("^" + re.escape(tasks) + r"\d{4}-\d{2}/\d{2}_\d{2}-[^/]+/out/(.+)$", n, re.I)
            if not m:
                refuse("zone '%s' must be %s<YYYY-MM>/<DD_NN-task>/out/<target path> (a folder or one file; "
                       "<task>/out/ itself is not a zone)." % (z, tasks))
            target = m.group(1)
            if re.match(r"^_(m|s)(/|$)", target, re.I):
                refuse("zone '%s' is a part sub-zone (_m / _s); list the merged zone instead." % z)
        zf, tf = core.join(p.root, n), core.join(p.root, target)
        # a zone is a folder (Dir) or one file (File). The zone decides; when the zone does not exist yet the live
        # target decides; neither -> Missing (refused when the zone files are listed). File vs folder -> refused.
        zk, tk = _kind(zf), _kind(tf)
        if zk and tk and zk != tk:
            refuse("zone '%s' is a %s but the live target '%s' is a %s." % (
                n, "file" if zk == "File" else "folder", target, "file" if tk == "File" else "folder"))
        found.append(core.Rec(zone=n, zone_full=zf, target=target, target_full=tf, kind=zk or tk or "Missing",
                              in_place=in_place))
    for i in range(len(found)):
        for j in range(i + 1, len(found)):
            for key in ("zone", "target"):
                if in_place and key == "target":
                    continue                       # same path as the zone
                a, b = getattr(found[i], key), getattr(found[j], key)
                if _overlap(a, b):
                    refuse("zones overlap (%s '%s' / '%s')." % (key.capitalize(), a, b))
    root_len = len(p.root)
    for m in found:
        for start in (m.zone_full, m.target_full):
            d = start
            while len(d) > root_len:
                if os.path.lexists(d) and core.is_link(d):
                    refuse("'%s' is a junction / symlink (a zone or target path must not pass through a link)." % d)
                d = os.path.dirname(d)
    return found


def map_files(p, m, full):
    """Files of one zone map entry on one side (zone or live target): a folder zone lists the folder, a file zone
    the one file."""
    if m.kind == "File":
        return core.path_list("item", full)
    if m.in_place:
        return core.path_list("under", full, skip=p.zone_ignore())
    return core.path_list("under", full)


def join_rel(base, rel):
    return base + "/" + rel if rel else base


def zone_entries(p, mp):
    found = []
    for m in mp:
        if m.kind == "Missing":
            refuse("zone folder missing: %s (neither a folder nor a file exists at the zone or at its live target)"
                   % m.zone)
        if m.kind == "Dir" and not os.path.isdir(m.zone_full):
            refuse("zone folder missing: %s" % m.zone)
        # a file zone whose file is gone while the live target exists lists nothing -> the target shows as removed
        for f in map_files(p, m, m.zone_full):
            found.append(core.Rec(path=join_rel(m.target, f.rel), hash=core.sha256_file(f.full),
                                  zone_rel=join_rel(m.zone, f.rel), full=f.full, time=f.time))
    return found


def target_entries(p, mp):
    found = []
    for m in mp:
        for f in map_files(p, m, m.target_full):
            found.append(core.Rec(path=join_rel(m.target, f.rel), hash=core.sha256_file(f.full), full=f.full,
                                  time=f.time))
    return found


def manifest_lines(entries):
    return ["%s  %s" % (e.hash, e.path) for e in entries]


def manifest_text(lines):
    return "\n".join(lines) + "\n" if lines else ""


def read_baseline(p, card):
    f = os.path.join(card.dir, "baseline.manifest")
    if not os.path.isfile(f):
        refuse("%s/%s/baseline.manifest missing - run 'manifest %s --baseline --as %s' at BUILD start (a missing "
               "baseline is never treated as empty)." % (p.rel("cards"), card.name, card.name, p.who("BUILD")))
    found = []
    for no, line in enumerate(core.read_text(f).replace("\r\n", "\n").split("\n"), 1):
        if line == "":
            continue
        m = re.match(r"^([0-9a-f]{64})  (.+)$", line, re.I)
        if not m:
            refuse("baseline.manifest line %d is malformed." % no)
        found.append(core.Rec(path=m.group(2), hash=m.group(1)))
    return found


def get_manifest(p, card):
    mp = zone_map(p, card)
    base = read_baseline(p, card)
    zone = zone_entries(p, mp)
    changes = core.path_list("compare", old=base, new=zone)
    lines = manifest_lines(changes)
    text = manifest_text(lines)
    return core.Rec(map=mp, baseline=base, zone=zone, changes=changes, lines=lines, text=text,
                    digest=core.sha256_text(text))


# ---------------------------------------------------------------- approver's lines

def covering_entry(path, entries):
    p = path.replace("\\", "/")
    for e in entries:
        n = e.replace("\\", "/").strip()
        if not n or ".." in n.split("/"):
            continue
        if n.endswith("/"):
            if p.lower().startswith(n.lower()):
                return e
        elif p.lower() == n.lower():
            return e
    return None


def _line_head(p):
    q1, q2, nq = "[\"\u201c]", "[\"\u201d]", "[^\"\u201c\u201d]"
    return (r"^\s*(?:-\s+)?" + re.escape(p.approver()) + r"\s+\d{2}/\d{2}\s+\d{2}:\d{2}:\s+" + q1 + nq + "{3,}" + q2 +
            r"\s+(?:->|" + "\u2192" + r")\s+")


def has_approval(p, entry, decisions):
    """The approver's typed approval has ONE fixed form in Decisions (strict, whole line; <name> = config approver):
      - <name> <dd/MM HH:mm>: "<the approver's sentence, 3+ chars>" -> approves <path>[, <path>...]
    (arrow '->' or U+2192; quotes "" or U+201C / U+201D). <path> must equal the entry (case, \\ or / ignored)."""
    n = entry.replace("\\", "/").strip()
    rx = re.compile(_line_head(p) + r"approves\s+(.+?)\s*$")
    for line in decisions:
        m = rx.match(line)
        if not m:
            continue
        for part in m.group(1).split(","):
            if part.strip().replace("\\", "/").lower() == n.lower():
                return True
    return False


def has_waiver(p, decisions):
    """- <name> <dd/MM HH:mm>: "<sentence>" -> waives review (same quote / arrow rules). Only the form is checked here;
    release_check decides whether the card may use it."""
    rx = re.compile(_line_head(p) + r"waives\s+review\s*$")
    return any(rx.match(line) for line in decisions)


def waived_note(t):
    """The LAST history entry of the ticket has a note starting with "review waived"."""
    hist = t.get("history") or []
    if not hist:
        return False
    return re.match(r"^\s*review waived\b", s(hist[-1].get("note")), re.I) is not None


# ---------------------------------------------------------------- tickets

TICKET_FIELDS = ("card", "n", "from", "to", "phase", "manifest_digest", "state", "agent", "history")


def to_ticket(d, file):
    for key in TICKET_FIELDS:
        if not core.has_prop(d, key):
            refuse("ticket '%s' has no field '%s'." % (file, key))
    t = {}
    t["card"] = s(core.prop(d, "card"))
    try:
        t["n"] = int(round(float(s(core.prop(d, "n")))))
    except ValueError:
        core.fail("ticket '%s': n is not a number." % file)
    for key in ("from", "to", "phase", "manifest_digest"):
        t[key] = s(core.prop(d, key))
    if core.has_prop(d, "manifest"):
        t["manifest"] = [s(x) for x in as_list(core.prop(d, "manifest"))]
    t["state"] = s(core.prop(d, "state"))
    t["agent"] = s(core.prop(d, "agent"))
    hist = []
    raw = core.prop(d, "history")
    for e in (raw if isinstance(raw, list) else as_list(raw)):
        if not isinstance(e, dict):
            continue
        he = {"at": s(core.prop(e, "at")), "by": s(core.prop(e, "by")), "state": s(core.prop(e, "state")),
              "note": s(core.prop(e, "note"))}
        agent = s(core.prop(e, "agent"))
        if agent:
            he["agent"] = agent                 # who did this step (accept / done ... --agent)
        hist.append(he)
    t["history"] = hist
    if not core.icontains(core.STATES, core.to_name("TicketState", t["state"])):
        refuse("ticket '%s' has unknown state '%s'." % (file, t["state"]))
    if not core.icontains(core.ROLES, t["from"]) or not core.icontains(core.ROLES, t["to"]):
        refuse("ticket '%s' has an unknown role in from / to." % file)
    if not hist:
        refuse("ticket '%s' has an empty history." % file)
    return t


def t_state(t):
    return core.to_name("TicketState", t["state"]).upper()


def t_phase(t):
    return core.to_name("Phase", t["phase"])


def t_to(t):
    return t["to"].upper()


def is_open(t):
    return t_state(t) in core.OPEN_STATES


def ticket_name(t):
    return "H-%02d" % int(t["n"])


def get_tickets(card):
    hd = os.path.join(card.dir, "handoff")
    found = []
    seen = {}
    for name in core.path_list("in", hd):
        # every file in handoff/ must be a ticket H-NN.json - a misnamed one would hide an open ticket.
        m = re.match(r"^H-(\d{2,})\.json$", name, re.I)
        if not m:
            refuse("handoff/%s is not a ticket name (H-NN.json, at least two digits) - LEAD renames or removes it "
                   "by hand." % name)
        num = int(m.group(1))
        if num in seen:
            refuse("handoff/ holds two tickets with n=%d (%s, %s)." % (num, seen[num], name))
        seen[num] = name
        file = os.path.join(hd, name)
        t = to_ticket(core.read_json(file), file)
        if t["n"] != num:
            refuse("ticket '%s' says n=%d." % (name, t["n"]))
        if not core.ieq(t["card"], card.name):
            refuse("ticket '%s' belongs to card '%s'." % (name, t["card"]))
        t["_file"] = file
        found.append(t)
    found.sort(key=lambda x: x["n"])
    opened = [t for t in found if is_open(t)]
    if len(opened) > 1:
        refuse("card '%s' has %d open tickets (only one allowed) - LEAD must fix by hand." % (card.name, len(opened)))
    return found


def open_ticket(tickets):
    for t in tickets:
        if is_open(t):
            return t
    return None


def save_ticket(t, new=False):
    file = t["_file"]
    data = dict((k, v) for k, v in t.items() if k != "_file")
    text = core.to_json(data) + "\n"
    back = to_ticket(core.parse_json_text(text, file), file)       # validates before anything is written
    if back["state"] != t["state"] or back["n"] != t["n"]:
        core.fail("ticket serialisation check failed.")
    core.write_text(file, text, new=new)
    again = to_ticket(core.read_json(file), file)
    if again["state"] != t["state"] or len(again["history"]) != len(t["history"]):
        core.fail("re-read of '%s' does not match." % file)


def _done_entries(t):
    return [h for h in t["history"] if core.ieq(h.get("state"), "DONE")]


def verdict(t):
    done = _done_entries(t)
    if not done:
        return ""
    m = core.WORD_RE.match(s(done[-1].get("note")))
    return core.to_name("Verdict", m.group(1)) if m else ""


def verdict_agent(t):
    """The --agent recorded with the verdict (the last DONE entry); '' when none."""
    done = _done_entries(t)
    return s(done[-1].get("agent")) if done else ""


def independent_review(t):
    return core.SUBAGENT_RE.match(verdict_agent(t)) is not None


def log_file(card):
    return os.path.join(card.dir, "log.md")


def checkpoint_line(when, who, done, doing, nxt, check):
    d = core.DOT
    return "- %s %s %s done: %s %s doing: %s %s next: %s %s check: %s" % (
        core.short_time(when), who, d, done, d, doing, d, nxt, d, check)
