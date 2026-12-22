"""release.py - the single release check (release --if-safe, its --dry-run and intake), release itself, intake and
the suggested next step.

release --if-safe refuses unless: a REVIEW ticket is DONE with PASS / FIX-VERIFIED at the current manifest digest
(mode solo: its verdict recorded with --agent 'subagent:<model>'; or the approver's "-> waives review" line), the gate
receipt is PASS at that digest with every test file and every gate.tests command, the same gate.tests list and the
same release rules (policy_sha256), no other ticket is open, the live target is unchanged since baseline.manifest
(task-folder zones), and every changed protected path is listed on the card and covered by the approver's line.
"""
import os
import re

from . import board, cards, core, gate
from .core import out, refuse, s


def release_check(p, card):
    """Read-only. Returns Rec(reasons, manifest, tickets, open, review, gate, gate_state, protected, shared, waived)."""
    reasons = []
    res = core.Rec(reasons=reasons, manifest=None, tickets=[], open=None, review=None, gate=None,
                   gate_state="missing", protected=[], shared=[], waived=False)
    if cards.is_closed(card.state):
        reasons.append("card is %s" % card.state)
    try:
        res.tickets = cards.get_tickets(card)
    except Exception as exc:
        reasons.append("tickets: %s" % core.message_of(exc))
    try:
        res.manifest = cards.get_manifest(p, card)
    except Exception as exc:
        reasons.append("manifest: %s" % core.message_of(exc))
    res.open = cards.open_ticket(res.tickets)
    solo = p.solo()
    in_place = p.zones_mode() == "in-place"
    rev_why = []
    # an OUTDATED close has no verdict - it is not a review result and not a "recorded review" for the waiver.
    rev = [t for t in res.tickets if cards.t_to(t) == "REVIEW" and cards.t_state(t) == "DONE"
           and cards.verdict(t) != "OUTDATED"]
    if not rev:
        rev_why.append("no REVIEW ticket DONE")
    else:
        res.review = rev[-1]
        v = cards.verdict(res.review)
        if v not in ("PASS", "FIX-VERIFIED"):
            rev_why.append("REVIEW verdict is '%s' in %s (needs PASS or FIX-VERIFIED)" % (v, cards.ticket_name(res.review)))
        if res.manifest and res.review["manifest_digest"] != res.manifest.digest:
            rev_why.append("reviewed manifest %s != current %s (files changed after review)" % (
                core.short(res.review["manifest_digest"]), core.short(res.manifest.digest)))
        # mode solo: the verdict must come from an independent sub-agent (recorded with the verdict; logged, not proven)
        if solo and not cards.independent_review(res.review):
            rev_why.append("mode solo: no independent review - the verdict in %s names no 'subagent:<model>' agent "
                           "(send a new REVIEW ticket and close it with --agent 'subagent:<model>')"
                           % cards.ticket_name(res.review))
    # a valid "-> waives review" line replaces the REVIEW PASS only when
    #   - no REVIEW ticket is DONE, or the latest REVIEW ticket is ON-HOLD with "review waived" as its last note
    #     (a recorded review - FAIL or an old PASS - is never overridden);
    #   - task-folder zones: deliverable only: no live target of the card exists (nothing is installed anywhere), so
    #     every change is 'added', and no changed path is shared or protected;
    #   - in-place zones: no changed path is shared or protected.
    if rev_why and cards.has_waiver(p, card.decisions):
        all_rev = [t for t in res.tickets if cards.t_to(t) == "REVIEW"]
        held = bool(all_rev) and cards.t_state(all_rev[-1]) == "ON-HOLD" and cards.waived_note(all_rev[-1])
        if rev and not held:
            rev_why.append("review waiver not allowed: %s is a REVIEW ticket DONE ('%s'); a recorded review is not "
                           "overridden" % (cards.ticket_name(res.review), cards.verdict(res.review)))
        elif not res.manifest:
            rev_why.append("review waiver: manifest unreadable")
        elif in_place:
            blk = [ch for ch in res.manifest.changes if p.shared(ch.path)]
            if blk:
                rev_why.append("review waiver not allowed: shared / protected path changed (%s)"
                               % ", ".join(ch.path for ch in blk[:3]))
            else:
                res.waived = True
                del rev_why[:]
        else:
            # the target and every parent folder below the root must be absent (a new folder inside a shared folder
            # is an install, too)
            live = []
            for m in res.manifest.map:
                segs = m.target.split("/")
                for k in range(1, len(segs) + 1):
                    if os.path.exists(core.join(p.root, "/".join(segs[:k]))):
                        live.append(m)
                        break
            blk = [ch for ch in res.manifest.changes if p.shared(ch.path) or ch.change != "added"
                   or os.path.isfile(core.join(p.root, ch.path))]
            if live:
                rev_why.append("review waiver not allowed: live target exists in the workspace (%s) - deliverable "
                               "cards only" % ", ".join(m.target for m in live[:3]))
            elif blk:
                rev_why.append("review waiver not allowed: shared / protected or existing path changed (%s)"
                               % ", ".join(ch.path for ch in blk[:3]))
            else:
                res.waived = True
                del rev_why[:]
    reasons.extend(rev_why)
    # the ticket release closes itself: open with LEAD (mode multi) or with LEAD / SOLO (mode solo)
    o = res.open
    if o and cards.t_to(o) != "LEAD" and not (solo and cards.t_to(o) == "SOLO"):
        # with a valid waiver, a REVIEW ticket ON-HOLD whose last note starts with "review waived" does not block
        skip = res.waived and cards.t_to(o) == "REVIEW" and cards.t_state(o) == "ON-HOLD" and cards.waived_note(o)
        if not skip:
            reasons.append("%s is open with %s (%s)" % (cards.ticket_name(o), o["to"], cards.t_state(o)))
    try:
        res.gate = board.read_gate(card)
    except Exception as exc:
        reasons.append("gate.json: %s" % core.message_of(exc))
        res.gate_state = "unreadable"
    decl, decl_ok = [], True
    try:
        decl = gate.gate_tests(p)
    except Exception as exc:
        decl_ok = False
        reasons.append("gate.tests: %s" % core.message_of(exc))
    if res.gate is not None:
        g = res.gate
        gd, gr = s(core.prop(g, "manifest_digest")), s(core.prop(g, "result"))
        if res.manifest and gd != res.manifest.digest:
            res.gate_state = "OUTDATED"
            reasons.append("gate receipt OUTDATED (%s != current %s)" % (core.short(gd), core.short(res.manifest.digest)))
        elif gr != "PASS":
            res.gate_state = gr
            reasons.append("gate result is '%s'" % gr)
        else:
            # the receipt must show PASS on every host each test file in the zones needs - a hand-made or one-host
            # receipt does not count.
            res.gate_state = "PASS"
            raw = core.prop(g, "tests")
            entries = [e for e in (raw if isinstance(raw, list) else ([] if raw is None else [raw]))
                       if isinstance(e, dict)]
            tf = gate.test_files(res.manifest.zone) if res.manifest else []
            if not tf and not decl:
                res.gate_state = "INCOMPLETE"
                reasons.append("gate receipt: no test_*.py or *.Tests.ps1 in the zones and no gate.tests command "
                               "(no tests)")

            def has_pass(file, host):
                return any(s(core.prop(e, "file")) == file and s(core.prop(e, "host")) == host and
                           s(core.prop(e, "result")) == "PASS" for e in entries)
            # every declared command needs its PASS entry, and the receipt must be made with the same gate.tests
            # list (tests_sha256): a command removed, added or edited after the gate does not count.
            for t in decl:
                if not has_pass("cmd:" + t["name"], "cmd"):
                    res.gate_state = "INCOMPLETE"
                    reasons.append("gate receipt has no PASS for the declared test '%s' (cmd:%s)" % (t["name"], t["name"]))
            if decl_ok:
                rh = s(core.prop(g, "tests_sha256")) or gate.tests_hash([])
                ch = gate.tests_hash(decl)
                if rh != ch:
                    res.gate_state = "OUTDATED"
                    reasons.append("gate.tests changed since the gate (receipt %s != config %s) - run gate again"
                                   % (core.short(rh), core.short(ch)))
            # the release rules must be the ones the gate ran with; a receipt made before this check (no
            # policy_sha256) does not count either.
            rp, cp = s(core.prop(g, "policy_sha256")), gate.policy_hash(p)
            if not rp:
                res.gate_state = "OUTDATED"
                reasons.append("gate receipt has no policy_sha256 (made before the policy check) - run gate again")
            elif rp != cp:
                res.gate_state = "OUTDATED"
                reasons.append("policy keys changed since the gate (receipt %s != config %s) - run gate again"
                               % (core.short(rp), core.short(cp)))
            for f in tf:
                for h in gate.hosts_needed(p, f):
                    if not has_pass(f.zone_rel, h):
                        res.gate_state = "INCOMPLETE"
                        reasons.append("gate receipt has no %s PASS for %s" % (h, f.zone_rel))
    elif res.gate_state == "missing":
        reasons.append("gate receipt missing (receipts/gate.json)")
    if res.manifest:
        # in-place zones: the zone is the live target, so there is no second copy that could drift.
        # mode solo + task-folder: a target file that already equals its manifest line is not drift (a release that
        # stopped half-way can be run again).
        drift = []
        if not in_place:
            try:
                drift = core.path_list("compare", old=res.manifest.baseline, new=cards.target_entries(p, res.manifest.map))
            except Exception as exc:
                reasons.append("live target: %s" % core.message_of(exc))
            if solo and drift:
                want = dict((ch.path, ch.hash) for ch in res.manifest.changes)
                drift = [d for d in drift if not (d.path in want and want[d.path] == d.hash and d.hash != "-")]
        if drift:
            reasons.append("live target changed since baseline.manifest (%s) - LEAD decides"
                           % ", ".join(d.path for d in drift[:3]))
        plist = []
        for ch in res.manifest.changes:
            if not p.protected(ch.path):
                continue
            e = cards.covering_entry(ch.path, card.protected)
            st = "ok"
            if not e:
                st = "NOT in protected_paths"
                reasons.append("protected path changed but not in protected_paths: %s (%s)" % (ch.path, ch.change))
            elif not cards.has_approval(p, e, card.decisions):
                st = "no %s sentence for '%s' in Decisions" % (p.approver(), e)
                reasons.append("protected path %s: no Decisions line with the owner's quoted sentence naming '%s' "
                               "(form: - %s <dd/MM HH:mm>: \"<sentence>\" -> approves %s)" % (ch.path, e, p.approver(), e))
            plist.append("%s (%s): %s" % (ch.path, ch.change, st))
        res.protected = plist
        res.shared = [ch for ch in res.manifest.changes if p.shared(ch.path)]
    return res


def apply_copy(p, manifest):
    """mode solo + task-folder zones + release.apply: copy every added / changed zone file to its live target and
    re-hash the copy against the manifest line. Stops at the first mismatch. Never deletes: 'removed' is reported."""
    files, left, bad = [], [], ""
    src = dict((z.path, z.full) for z in manifest.zone)
    for ch in manifest.changes:
        if ch.change == "removed":
            left.append(ch.path)
            continue
        dest = core.join(p.root, ch.path)
        try:
            folder = os.path.dirname(dest)
            core.ensure_dir(folder)
            with open(src[ch.path], "rb") as a, open(dest, "wb") as b:
                b.write(a.read())
            h = core.sha256_file(dest)
        except Exception as exc:
            h = "error: %s" % exc
        ok = h == ch.hash
        files.append({"path": ch.path, "sha256": h, "result": "OK" if ok else "MISMATCH"})
        if not ok:
            bad = ch.path
            break
    return core.Rec(files=files, not_deleted=left, bad=bad)


def release(p, card_name, as_role, if_safe, dry_run):
    solo = p.solo()
    who = "SOLO" if solo else "LEAD"
    limit = "Limit: --as is logged, not proven - without worktrees a script cannot prove which session calls it."
    if not if_safe:
        refuse("there is no release without --if-safe (use: release <card> --if-safe --as %s [--dry-run])." % who)
    if not as_role or as_role.upper() != who:
        if solo:
            refuse("mode solo: release is --as SOLO. %s" % limit)
        refuse("release is LEAD only (--as LEAD)%s. %s" % (
            "; --as SOLO is only for mode solo" if as_role and as_role.upper() == "SOLO" else "", limit))
    c = cards.get_card(p, card_name)
    r = release_check(p, c)
    zm = p.zones_mode()
    apply = solo and zm == "task-folder" and p.release_apply()
    dg = r.manifest.digest if r.manifest else ""
    d = core.DOT
    out("release --if-safe %s %s%s manifest %s %s gate %s %s policy %s %s caller --as %s (logged, not proven)" % (
        card_name, "(DRY RUN) " if dry_run else "", d, core.short(dg), d, r.gate_state, d,
        core.short(gate.policy_hash(p)), d, who))
    if solo:
        extra = ""
        if r.review and not r.waived:
            extra = " %s review %s by %s (logged, not proven)" % (d, cards.ticket_name(r.review),
                                                                  cards.verdict_agent(r.review))
        out("  mode solo %s zones %s%s" % (d, zm, extra))
    if r.waived:
        out("  review: waived by %s (Decisions line \"-> waives review\"; no shared / protected change)" % p.approver())
    if r.reasons:
        for x in r.reasons:
            out("  - " + x)
        refuse("release --if-safe: %d check(s) failed%s." % (
            len(r.reasons), " (dry run, nothing written)" if dry_run else "; nothing written"))
    copy_n = len([ch for ch in r.manifest.changes if ch.change != "removed"])
    if dry_run:
        out("DRY RUN: all checks pass; nothing written.%s" % (
            " A real run copies %d file(s) to the live target(s)." % copy_n if apply else ""))
        return 0
    when = core.now()
    wv = "; released without review (waived by %s)" % p.approver() if r.waived else ""
    # 0. mode solo: copy the zone to its live target (task-folder zones + release.apply), re-hash, release.json
    ap = None
    if solo:
        if apply:
            ap = apply_copy(p, r.manifest)
        rv = ""
        if r.review and not r.waived:
            rv = "%s %s" % (cards.ticket_name(r.review), cards.verdict_agent(r.review))
        elif r.waived:
            rv = "waived by %s" % p.approver()
        rj = {"card": c.name, "manifest_digest": dg, "policy_sha256": gate.policy_hash(p), "mode": "solo",
              "zones_mode": zm, "review": rv, "applied": bool(apply), "files": list(ap.files) if ap else [],
              "not_deleted": list(ap.not_deleted) if ap else [], "result": "FAIL" if ap and ap.bad else "PASS",
              "by": who, "at": core.now_text(when)}
        rd = os.path.join(c.dir, "receipts")
        core.ensure_dir(rd)
        core.write_text(os.path.join(rd, "release.json"), core.to_json(rj) + "\n")
        if ap and ap.bad:
            core.add_line(cards.log_file(c), "- %s %s release --if-safe stopped: re-hash mismatch at %s (%d file(s) "
                          "touched; card not RELEASED)" % (core.short_time(when), who, ap.bad, len(ap.files)))
            core.fail("release stopped: the copy of '%s' does not match its manifest line (zone changed during the "
                      "release, or the copy failed). %d file(s) touched - see %s/%s/receipts/release.json. Card NOT "
                      "released: fix by hand, run gate and review again." % (ap.bad, len(ap.files), p.rel("cards"),
                                                                              card_name))
    # 1. close the last ticket (open with LEAD / SOLO)
    if r.open:
        r.open["history"] = list(r.open["history"]) + [{
            "at": core.now_text(when), "by": who, "state": "DONE",
            "note": "released at %s (--as %s logged)%s" % (core.short(dg), who, wv)}]
        r.open["state"] = "DONE"
        cards.save_ticket(r.open)
    # 2. CARD.md: state -> RELEASED + State log line
    text = c.text
    nl = "\r\n" if "\r\n" in text else "\n"
    fm_end = text.find(nl + "---", 3)
    front = re.sub(r"(?m)^state:[ \t]*[A-Za-z_\-]+", "state: RELEASED", text[:fm_end])
    text = front + text[fm_end:]
    log_line = "- %s %s %s RELEASED %s %s (release --if-safe, manifest %s%s; --as %s logged, not proven)" % (
        core.short_time(when), c.state, core.ARROW, core.DASH, who, core.short(dg), wv, who)
    lines = text.split(nl)
    hi = -1
    for i, line in enumerate(lines):
        if re.match(r"^##\s+State log\s*$", line, re.I):
            hi = i
            break
    if hi < 0:
        lines += ["", "## State log", log_line]
    else:
        ins = len(lines)
        for i in range(hi + 1, len(lines)):
            if re.match(r"^##\s", lines[i]):
                ins = i
                break
        while ins > hi + 1 and not lines[ins - 1].strip():
            ins -= 1
        lines.insert(ins, log_line)
    core.write_text(c.file, nl.join(lines))
    # 3. log.md
    nxt = "DOCS install request" if not solo and zm != "in-place" and r.shared else "-"
    done = "release --if-safe (--as %s) at %s%s" % (who, core.short(dg), wv)
    if ap:
        done += "; %d file(s) copied and re-hashed" % len(ap.files)
    core.add_line(cards.log_file(c), cards.checkpoint_line(when, who, done, "-", nxt, "all release checks passed"))
    out("OK: %s RELEASED (manifest %s)%s." % (card_name, dg, wv))
    targets = "; ".join("%s %s %s" % (m.zone, core.ARROW, m.target) for m in r.manifest.map)
    if solo:
        if ap:
            out("applied: %d file(s) copied to the live target(s) and re-hashed (all match) %s receipt %s/%s/receipts/"
                "release.json" % (len(ap.files), d, p.rel("cards"), card_name))
            for x in ap.not_deleted:
                out("  not deleted (removed in the manifest; delete by hand if intended): %s" % x)
        elif zm == "in-place":
            out("in-place zones: nothing to copy (the reviewed files are the live files) %s receipt %s/%s/receipts/"
                "release.json" % (d, p.rel("cards"), card_name))
        else:
            out("release.apply is false: nothing copied. Copy by hand and re-hash against the manifest: %s" % targets)
    elif zm == "in-place":
        out("in-place zones: nothing to install (the reviewed files are the live files).")
    elif r.shared:
        a = len([x for x in r.shared if x.change == "added"])
        chg = len([x for x in r.shared if x.change == "changed"])
        rm = len([x for x in r.shared if x.change == "removed"])
        out("")
        out("--- install request for DOCS (shared / protected paths; DOCS installs and re-hashes) ---")
        out("install card %s" % card_name)
        out("Type: install %s Card: %s/%s/CARD.md %s Manifest digest: %s" % (d, p.rel("cards"), card_name, d, dg))
        out("Source %s target: %s" % (core.ARROW, targets))
        out("Content:")
        out("- install the frozen manifest %s (%d added, %d changed, %d removed; lines in the REVIEW ticket %s); after "
            "copying, re-hash the targets - every line must match, else stop" % (
                dg, a, chg, rm, cards.ticket_name(r.review) if r.review else core.DASH))
        for x in r.shared:
            out("  %s  %s" % (x.hash, x.path))
    board.board_safe(p)
    return 0


def next_step(p, card, rel, has_baseline):
    if cards.is_closed(card.state):
        return "none (card %s)" % card.state
    cn = card.name
    if p.solo():
        if not has_baseline:
            return "manifest %s --baseline --as SOLO (before the first change)" % cn
        if not rel.reasons:
            return "release %s --if-safe --as SOLO%s" % (cn, " (review waived by %s)" % p.approver() if rel.waived else "")
        o = rel.open
        if o:
            n = cards.ticket_name(o)
            if cards.t_to(o) == "REVIEW":
                if o["manifest_digest"] and rel.manifest and rel.manifest.digest != o["manifest_digest"]:
                    return ("%s is OUTDATED (files changed after the freeze): ticket done %s --as SOLO --note "
                            "'OUTDATED ...', then gate and a new ticket send --to REVIEW" % (n, cn))
                if cards.t_state(o) != "ACCEPTED":
                    return ("independent sub-agent reviews manifest %s; then ticket accept %s --as SOLO"
                            % (core.short(o["manifest_digest"]), cn))
                return ("ticket done %s --as SOLO --agent 'subagent:<model>' --note 'PASS ...' (or FAIL ...) with the "
                        "sub-agent's verdict" % cn)
            if cards.t_to(o) not in ("SOLO", "LEAD"):
                return "finish %s on %s, then ticket done %s --as SOLO" % (cards.t_phase(o), n, cn)
        if rel.review and cards.verdict(rel.review) == "FAIL" and rel.manifest and \
                rel.review["manifest_digest"] == rel.manifest.digest:
            return ("fix the findings of %s, then gate %s --as SOLO and ticket send %s --as SOLO --to REVIEW --phase "
                    "VERIFY-FIX" % (cards.ticket_name(rel.review), cn, cn))
        if rel.gate_state != "PASS":
            return "gate %s --as SOLO (%s)" % (cn, rel.reasons[0])
        return "ticket send %s --as SOLO --to REVIEW --phase REVIEW (%s)" % (cn, rel.reasons[0])
    if not has_baseline:
        return "BUILD: manifest %s --baseline --as BUILD (BUILD start)" % cn
    if rel.waived and not rel.reasons:
        return "LEAD: release %s --if-safe --as LEAD (review waived by %s)" % (cn, p.approver())
    o = rel.open
    if o:
        n = cards.ticket_name(o)
        # the OUTDATED hint comes first, for every open state (SENT and ON-HOLD too)
        if cards.t_to(o) == "REVIEW" and o["manifest_digest"] and rel.manifest and \
                rel.manifest.digest != o["manifest_digest"]:
            return ("REVIEW (or LEAD): %s is OUTDATED (frozen %s, current %s) - ticket done --note 'OUTDATED ...', "
                    "then LEAD sends a new frozen ticket" % (n, core.short(o["manifest_digest"]),
                                                            core.short(rel.manifest.digest)))
        state = cards.t_state(o)
        if state == "SENT":
            return "%s: ticket accept %s --as %s  (%s)" % (o["to"], cn, o["to"], n)
        if state == "ON-HOLD":
            return "%s / LEAD: resolve the ON-HOLD on %s" % (o["to"], n)
        to = cards.t_to(o)
        if to == "BUILD":
            return ("BUILD: finish %s, gate %s, ticket done, then ticket send --to REVIEW" % (cards.t_phase(o), cn))
        if to == "REVIEW":
            return ("REVIEW: review manifest %s, then ticket done --note PASS | FAIL | FIX-VERIFIED"
                    % core.short(o["manifest_digest"]))
        if to == "LEAD":
            if not rel.reasons:
                return "LEAD: release %s --if-safe --as LEAD" % cn
            return "LEAD: decide (%s)" % rel.reasons[0]
        return "%s: finish %s on %s" % (o["to"], cards.t_phase(o), n)
    if not rel.reasons:
        return "LEAD: release %s --if-safe --as LEAD" % cn
    if rel.review and cards.verdict(rel.review) == "FAIL":
        return "LEAD: send the FIX ticket to BUILD (ticket send --to BUILD --phase FIX)"
    if rel.gate_state != "PASS":
        return "BUILD / OPS: gate %s" % cn
    return "LEAD: send the next ticket (%s)" % rel.reasons[0]


def intake(p, card_name):
    """Read-only: open ticket, manifest digest vs the last frozen ticket, gate state, changed protected paths, the
    release --if-safe dry-run reasons (same check as release) and one suggested next step. Writes nothing."""
    c = cards.get_card(p, card_name)
    r = release_check(p, c)
    d, ar = core.DOT, core.ARROW
    out("Card %s %s state %s %s risk %s %s protected_paths: %s" % (card_name, d, c.state, d, c.risk, d,
                                                                  ", ".join(c.protected) if c.protected else "none"))
    if r.open:
        o = r.open
        out("Open ticket: %s %s %s %s %s %s %s %s %s manifest %s" % (
            cards.ticket_name(o), o["from"], ar, o["to"], d, cards.t_phase(o), d, cards.t_state(o), d,
            core.short(o["manifest_digest"])))
    else:
        out("Open ticket: none (%d ticket(s))" % len(r.tickets))
    if r.manifest:
        cmp_txt = ""
        frozen = [t for t in r.tickets if t["manifest_digest"]]
        if frozen:
            lt = frozen[-1]
            cmp_txt = " %s last frozen %s in %s: %s" % (d, core.short(lt["manifest_digest"]), cards.ticket_name(lt),
                                                        "MATCH" if lt["manifest_digest"] == r.manifest.digest
                                                        else "DIFFERENT")
        n = len(r.manifest.lines)
        out("Manifest: %s (%d entr%s)%s" % (core.short(r.manifest.digest), n, "y" if n == 1 else "ies", cmp_txt))
    else:
        out("Manifest: not available (see reasons)")
    g_at = ""
    if r.gate:
        g_at = " at %s for %s" % (s(core.prop(r.gate, "at")), core.short(s(core.prop(r.gate, "manifest_digest"))))
    out("Gate: %s%s" % (r.gate_state, g_at))
    out("Protected changed: %s" % ("; ".join(r.protected) if r.protected else "none"))
    if not r.reasons:
        out("Release dry-run: SAFE")
    else:
        out("Release dry-run: REFUSED (%d)" % len(r.reasons))
        for x in r.reasons:
            out("  - " + x)
    has_base = os.path.isfile(os.path.join(c.dir, "baseline.manifest"))
    out("Next: %s" % next_step(p, c, r, has_base))
    return 0
