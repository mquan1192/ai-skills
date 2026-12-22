"""ticket.py - tickets (send / accept / done / hold / takeover), checkpoint lines and the manifest command.

One open ticket per card; only the receiver changes a ticket. A send to REVIEW (or --freeze) freezes the manifest:
manifest_digest + manifest lines go into the ticket. REVIEW closes with --note PASS | FAIL | FIX-VERIFIED and only at
the frozen digest (else OUTDATED, no verdict). Mode solo: --as SOLO does every step and --to may be the sender's own
role; a REVIEW verdict needs --agent 'subagent:<model>' (logged, not proven). Mode multi: SOLO is refused.
"""
import os
import re

from . import board, cards, core
from .core import out, refuse, s, warn

ACTIONS = ("send", "accept", "done", "hold", "takeover")


# A card without an open ticket (often: the first ticket H-01 was never sent) -> say which command opens one.
NO_TICKET_HINT = " - LEAD sends a ticket first: python .workflow/scripts/flow.py ticket send %s --as LEAD --to <ROLE> --phase <PHASE>"

def read_session_map(p, map_file=""):
    if not map_file:
        rel = s(p.get("session_map_file"))
        if not rel:
            return None
        rel = rel.replace("\\", "/").strip().strip("/")
        if ":" in rel or ".." in rel.split("/"):
            warn("session_map_file '%s' must be a relative path inside the project - paste the bell by hand." % rel)
            return None
        map_file = core.join(p.root, rel)
    if not os.path.isfile(map_file):
        return None
    try:
        return core.read_json(map_file)
    except Exception:
        warn("session map unreadable (%s) - paste the bell by hand." % map_file)
        return None


def bell(p, t, session, when):
    n, c = cards.ticket_name(t), t["card"]
    return [
        "[TICKET %s %s] %s %s %s %s %s" % (c, n, t["from"], core.ARROW, t["to"], core.DOT, cards.t_phase(t)),
        "Card: %s/%s/CARD.md (Takeover)" % (p.rel("cards"), c),
        "Ticket: %s/%s/handoff/%s.json %s manifest %s" % (p.rel("cards"), c, n, core.DOT, core.short(t["manifest_digest"])),
        "Sent %s by %s" % (core.short_time(when), session),
    ]


def ticket(p, action, card_name, as_role, to=None, phase=None, note="", agent="", session="", freeze=False,
           session_map=""):
    if not action or action.lower() not in ACTIONS:
        refuse("action must be one of %s." % " | ".join(ACTIONS))
    action = action.lower()
    as_role = p.assert_role(as_role)
    c = cards.get_card(p, card_name)
    if cards.is_closed(c.state):
        refuse("card '%s' is %s." % (card_name, c.state))
    note, agent, session = core.one_line(note), core.one_line(agent), core.one_line(session)
    core.assert_clean_text([note, agent, session])
    ts = cards.get_tickets(c)
    o = cards.open_ticket(ts)
    when = core.now()
    # mode solo: SOLO does every step (it passes every turn check) and a ticket may go to the sender's own role.
    solo = p.solo()
    wild = solo and as_role == "SOLO"

    if action == "send":
        if o:
            refuse("%s is still open (%s, turn %s) - one open ticket per card; the holder closes it first (ticket "
                   "done)." % (cards.ticket_name(o), o["state"], o["to"]))
        if ts:
            last = ts[-1]
            if as_role != cards.t_to(last) and as_role != "LEAD" and not wild:
                refuse("not %s's turn to send (last ticket %s went to %s; LEAD may always send)."
                       % (as_role, cards.ticket_name(last), last["to"]))
        elif as_role != "LEAD" and not wild:
            refuse("the first ticket of a card is sent by LEAD%s." % (" (mode solo: or by SOLO)" if solo else ""))
        to = p.assert_role(to, "--to")
        if to == as_role and not solo:
            refuse("--to must be another role (a ticket to the own role is only for mode solo).")
        pn = core.to_name("Phase", phase.upper()) if phase else ""
        if pn not in core.PHASES:
            refuse("--phase must be one of %s (old names P1, GATE, FIXES, VERIFY are still read)."
                   % ", ".join(core.PHASES))
        do_freeze = freeze or to == "REVIEW"
        digest, lines = "", None
        if do_freeze:
            m = cards.get_manifest(p, c)
            digest, lines = m.digest, m.lines
        num = ts[-1]["n"] + 1 if ts else 1
        hd = os.path.join(c.dir, "handoff")
        core.ensure_dir(hd)
        t = {"card": c.name, "n": num, "from": as_role, "to": to, "phase": pn, "manifest_digest": digest}
        if do_freeze:
            t["manifest"] = list(lines)
        t["state"] = "SENT"
        t["agent"] = agent
        t["history"] = [{"at": core.now_text(when), "by": as_role, "state": "SENT", "note": note}]
        t["_file"] = os.path.join(hd, "H-%02d.json" % num)
        cards.save_ticket(t, new=True)
        smap = read_session_map(p, session_map)
        if not session:
            session = as_role
            me = core.prop(smap, as_role)
            if me and core.prop(me, "title"):
                session = s(core.prop(me, "title"))
        out("OK: %s written (%s %s %s, %s, SENT%s)." % (
            cards.ticket_name(t), as_role, core.ARROW, to, pn,
            ", manifest %s, %d line(s)" % (core.short(digest), len(lines)) if do_freeze else ""))
        if solo:
            if to == "REVIEW":
                out("mode solo: give the frozen manifest %s to an independent read-only sub-agent; then ticket accept, "
                    "and ticket done --agent 'subagent:<model>' --note 'PASS ...' (or FAIL ...)." % core.short(digest))
        else:
            out("")
            for line in bell(p, t, session, when):
                out(line)
            out("")
            rcv = core.prop(smap, to)
            if rcv and core.prop(rcv, "id"):
                out("Ring (local map, not stored): %s %s" % (s(core.prop(rcv, "title")), s(core.prop(rcv, "id"))))
            else:
                out("Ring: no local session map entry for %s - paste the 4 bell lines to that session." % to)
    else:
        if not o:
            refuse(("no open ticket on card '%s'" + NO_TICKET_HINT + ".") % (card_name, card_name))
        name = cards.ticket_name(o)
        o_to = cards.t_to(o)
        # a REVIEW ticket whose frozen manifest no longer matches the zone can be closed with a note starting OUTDATED
        # (old: STALE; no verdict) by REVIEW, or by LEAD as fallback when REVIEW is gone.
        is_stale = (action == "done" and o_to == "REVIEW" and
                    re.match(r"^\s*(STALE|OUTDATED)(?![A-Za-z0-9_\-])", note) is not None)
        if as_role != o_to and not wild and not (is_stale and as_role == "LEAD"):
            refuse("only the receiver (%s) changes %s; %s cannot %s it." % (o["to"], name, as_role, action))
        old = cards.t_state(o)
        stale_text, by_agent = "", ""
        if action == "accept":
            if old not in ("SENT", "ON-HOLD", "TAKEN-OVER"):
                refuse("%s is %s; accept needs SENT, ON-HOLD or TAKEN-OVER." % (name, old))
            new = "ACCEPTED"
        elif action == "done":
            if is_stale:
                # OUTDATED close (no verdict) - only when the current manifest really differs from the frozen one.
                if old not in ("SENT", "ACCEPTED", "ON-HOLD", "TAKEN-OVER"):
                    refuse("%s is %s; an OUTDATED close needs SENT, ACCEPTED, ON-HOLD or TAKEN-OVER." % (name, old))
                m = cards.get_manifest(p, c)
                if m.digest == o["manifest_digest"]:
                    refuse("%s is not OUTDATED - the current manifest equals the frozen %s; REVIEW closes with --note "
                           "starting PASS, FAIL or FIX-VERIFIED." % (name, core.short(o["manifest_digest"])))
                stale_text = "closed OUTDATED at %s (current %s)" % (core.short(o["manifest_digest"]),
                                                                     core.short(m.digest))
            else:
                if old not in ("ACCEPTED", "TAKEN-OVER"):
                    refuse("%s is %s; accept it first (done needs ACCEPTED)." % (name, old))
                if o_to == "REVIEW":
                    w = core.WORD_RE.match(note)
                    v = core.to_name("Verdict", w.group(1)) if w else ""
                    if v not in core.VERDICTS:
                        refuse("REVIEW closes with --note starting PASS, FAIL or FIX-VERIFIED (old NG / FIXES_VERIFIED "
                               "are read too; OUTDATED when the zone changed after the freeze).")
                    m = cards.get_manifest(p, c)
                    if m.digest != o["manifest_digest"]:
                        refuse("OUTDATED review - current manifest %s differs from the frozen %s in %s; close it with "
                               "--note 'OUTDATED ...' (no verdict), then send a new frozen ticket."
                               % (core.short(m.digest), core.short(o["manifest_digest"]), name))
                    # mode solo: the verdict comes from an independent read-only sub-agent and names it
                    if solo and not core.SUBAGENT_RE.match(agent):
                        refuse("mode solo: a REVIEW verdict is recorded with --agent 'subagent:<model>' (the "
                               "independent read-only sub-agent that reviewed the frozen manifest). The session that "
                               "built the change does not review it. Without a review: the approver's Decisions line "
                               "'... -> waives review'.")
                    by_agent = agent
            new = "DONE"
        elif action == "hold":
            if old not in ("SENT", "ACCEPTED", "TAKEN-OVER"):
                refuse("%s is %s; hold needs SENT, ACCEPTED or TAKEN-OVER." % (name, old))
            if not note:
                refuse("hold needs --note (why).")
            new = "ON-HOLD"
        else:
            if old not in ("SENT", "ACCEPTED", "ON-HOLD"):
                refuse("%s is %s; takeover needs SENT, ACCEPTED or ON-HOLD." % (name, old))
            if not session:
                refuse("takeover needs --session <new session title>.")
            new = "TAKEN-OVER"
        digest_now = ""
        if action == "takeover":
            try:
                digest_now = cards.get_manifest(p, c).digest
            except Exception:
                digest_now = o["manifest_digest"]
        n2 = note
        if action == "takeover" and not n2:
            n2 = "%s took over" % session
        # write the new name: an old first word (NG, FIXES_VERIFIED, STALE) of a REVIEW close becomes the new one
        if action == "done" and o_to == "REVIEW":
            w = core.WORD_RE.match(n2)
            if w:
                nw = core.to_name("Verdict", w.group(1))
                if nw != w.group(1):
                    n2 = n2[:w.start(1)] + nw + n2[w.end(1):]
        if stale_text:
            n2 = "%s - %s" % (n2, stale_text)
        he = {"at": core.now_text(when), "by": as_role, "state": new, "note": n2}
        if agent:
            he["agent"] = agent
        o["history"] = list(o["history"]) + [he]
        o["state"] = new
        cards.save_ticket(o)
        out("OK: %s %s %s %s (%s)%s." % (name, old, core.ARROW, new, as_role,
                                         ", " + stale_text + " - no verdict" if stale_text else ""))
        if by_agent:
            out("review verdict by %s (logged, not proven: a script cannot prove who reviewed)." % by_agent)
        if stale_text:
            core.add_line(cards.log_file(c), "- %s %s %s %s (no verdict)" % (core.short_time(when), as_role, name,
                                                                             stale_text))
            out("log.md: OUTDATED line appended. Next: LEAD (or %s) sends a new ticket, e.g. ticket send --to REVIEW "
                "--freeze at the current manifest." % as_role)
        if action == "takeover":
            core.add_line(cards.log_file(c), "- %s %s as %s took over %s at %s" % (
                core.short_time(when), session, as_role, c.name, digest_now or core.DASH))
            out("log.md: takeover line appended.")
    board.board_safe(p)
    return 0


def checkpoint(p, card_name, as_role, done, doing, nxt, check):
    """Appends ONE line to <cards>/<card>/log.md. Refused when --as is not the turn holder of the open ticket; with
    no open ticket only LEAD may write (mode solo: SOLO writes at any time)."""
    as_role = p.assert_role(as_role)
    vals = []
    for key, value in (("done", done), ("doing", doing), ("next", nxt), ("check", check)):
        v = core.one_line(value)
        if not v:
            refuse("--%s is required (use '-' when there is nothing)." % key)
        vals.append(v)
    core.assert_clean_text(vals)
    c = cards.get_card(p, card_name)
    o = cards.open_ticket(cards.get_tickets(c))
    wild = p.solo() and as_role == "SOLO"
    if o:
        if as_role != cards.t_to(o) and not wild:
            refuse("turn holder is %s (%s %s); %s cannot write a checkpoint now." % (o["to"], cards.ticket_name(o),
                                                                                  o["state"], as_role))
    elif as_role != "LEAD" and not wild:
        refuse(("no open ticket on '%s' - only LEAD writes a checkpoint now (card start / close)" + NO_TICKET_HINT + ".")
               % (card_name, card_name))
    line = cards.checkpoint_line(core.now(), as_role, vals[0], vals[1], vals[2], vals[3])
    core.add_line(cards.log_file(c), line)
    out("OK: log.md + 1 line")
    out(line)
    board.board_safe(p)
    return 0


def manifest(p, card_name, baseline=False, as_role=""):
    """Prints the manifest (added / changed / removed vs baseline.manifest) and its digest; --baseline writes
    baseline.manifest from the live targets (write-once; the turn holder at BUILD start, or SOLO)."""
    c = cards.get_card(p, card_name)
    if baseline:
        as_role = p.assert_role(as_role)
        o = cards.open_ticket(cards.get_tickets(c))
        # mode solo: SOLO writes the baseline before the first change; no ticket is needed for it
        wild = p.solo() and as_role == "SOLO"
        if not wild and (not o or cards.t_to(o) != as_role):
            refuse("baseline is written by the turn holder at BUILD start (open ticket holder: %s)."
                   % (o["to"] if o else "none"))
        f = os.path.join(c.dir, "baseline.manifest")
        if os.path.exists(f):
            refuse("baseline.manifest exists and is write-once; a new baseline needs a Decisions line in the card and "
                   "is done by hand.")
        mp = cards.zone_map(p, c)
        live = core.path_list("compare", old=[], new=cards.target_entries(p, mp))
        lines = cards.manifest_lines(live)
        core.write_text(f, cards.manifest_text(lines), new=True)
        out("OK: baseline.manifest written (%d live target file(s): %s)." % (len(lines), ", ".join(m.target for m in mp)))
        return 0
    m = cards.get_manifest(p, c)
    for line in m.lines:
        out(line)
    out("---")
    out("digest: %s" % m.digest)
    count = dict((k, len([x for x in m.changes if x.change == k])) for k in ("added", "changed", "removed"))
    out("entries: %d (added %d, changed %d, removed %d) %s zone files: %d %s zones: %s" % (
        len(m.lines), count["added"], count["changed"], count["removed"], core.DOT, len(m.zone), core.DOT,
        "; ".join("%s %s %s" % (x.zone, core.ARROW, x.target) for x in m.map)))
    prot = ["%s (%s)" % (x.path, x.change) for x in m.changes if p.protected(x.path)]
    out("protected: %s" % (", ".join(prot) if prot else "none"))
    return 0
