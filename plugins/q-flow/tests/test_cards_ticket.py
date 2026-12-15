"""test_cards_ticket.py - ticket: send / accept / done / hold / takeover, one open ticket, the bell, freeze, REVIEW
verdict + OUTDATED closes, readable names, refusals. Fake projects only. Run: python -I -B tests/test_cards_ticket.py"""
import os
import re
import shutil
import sys
import uuid

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from cardtest import (ARROW, DASH, DOT, CardCase, P, add_ticket, digest, main, new_card, rf, rj, run,  # noqa: E402
                      wf)

C = "001-fake"
ZONE = "2026-11/09_01-fake-task/out/tools/fake"


class Ticket(CardCase):
    def t(self, w, n, card=C):
        return P(w, "docs/cards/%s/handoff/H-%02d.json" % (card, n))

    def test_full_cycle(self):
        w = self.tree("ticket")
        cd = new_card(w)
        wf(os.path.join(P(w, ZONE), "a.py"), "print(1)\n")
        r = run("ticket", ["send", C, "--as", "BUILD", "--to", "REVIEW", "--phase", "P1"], w)
        self.refused(r)
        self.assertFalse(os.path.exists(self.t(w, 1)), "the first ticket is sent by LEAD")
        # session map (local): the receiver's id is printed, never stored
        fake_id = "local" + "_" + str(uuid.uuid4())
        smap = os.path.join(os.path.dirname(w), "sessions.json")
        wf(smap, '{ "BUILD": { "title": "Dev-H", "id": "%s" }, "LEAD": { "title": "Lead-0", "id": "x" } }' % fake_id)
        r = run("ticket", ["send", C, "--as", "LEAD", "--to", "BUILD", "--phase", "P1", "--note", "start P1", "--agent",
                           "Claude Opus high", "--session-map", smap], w)
        self.assertEqual(r.exit, 0, r.out)
        lines = r.out.replace("\r\n", "\n").split("\n")
        i = next(n for n, l in enumerate(lines) if l.startswith("[TICKET "))
        bell = lines[i:i + 5]
        self.assertEqual(bell[0], "[TICKET 001-fake H-01] LEAD %s BUILD %s BUILD" % (ARROW, DOT))
        self.assertEqual(bell[1], "Card: docs/cards/001-fake/CARD.md (Takeover)")
        self.assertEqual(bell[2], "Ticket: docs/cards/001-fake/handoff/H-01.json %s manifest %s" % (DOT, DASH))
        self.assertRegex(bell[3], r"^Sent \d\d/\d\d \d{2}:\d{2} by Lead-0$")
        self.assertEqual(bell[4], "")
        self.assertIn(fake_id, r.out)
        self.assertNotIn("local" + "_", rf(self.t(w, 1)))
        j = rj(self.t(w, 1))
        self.assertEqual(list(j.keys()), ["card", "n", "from", "to", "phase", "manifest_digest", "state", "agent",
                                          "history"])
        self.assertEqual((j["state"], j["n"], len(j["history"])), ("SENT", 1, 1))
        self.assertIn('    { "at": "', rf(self.t(w, 1)), "history entries on one line each (2.0 layout)")
        self.refused(run("ticket", ["send", C, "--as", "LEAD", "--to", "REVIEW", "--phase", "REVIEW"], w))
        self.assertFalse(os.path.exists(self.t(w, 2)), "SENT counts as open")
        before = rf(self.t(w, 1))
        for args in (["accept", C, "--as", "LEAD"], ["done", C, "--as", "BUILD"],
                     ["hold", C, "--as", "LEAD", "--note", "pause"]):
            self.refused(run("ticket", args, w))
            self.assertEqual(rf(self.t(w, 1)), before, " ".join(args))
        r = run("ticket", ["accept", C, "--as", "BUILD", "--note", "ok"], w)
        j = rj(self.t(w, 1))
        self.assertEqual(r.exit, 0, r.out)
        self.assertEqual((j["state"], len(j["history"]), j["history"][0]["note"], j["history"][0]["by"]),
                         ("ACCEPTED", 2, "start P1", "LEAD"))
        self.refused(run("ticket", ["accept", C, "--as", "BUILD"], w))
        self.refused(run("ticket", ["send", C, "--as", "BUILD", "--to", "REVIEW", "--phase", "REVIEW"], w))
        r = run("manifest", [C, "--baseline", "--as", "BUILD"], w)
        self.assertEqual(r.exit, 0, r.out)
        r = run("ticket", ["done", C, "--as", "BUILD", "--note", "P1 done"], w)
        self.assertEqual((r.exit, rj(self.t(w, 1))["state"]), (0, "DONE"), r.out)
        self.refused(run("ticket", ["done", C, "--as", "BUILD"], w), "no open ticket")
        self.refused(run("ticket", ["done", C, "--as", "BUILD"], w), "ticket send %s --as LEAD" % C)
        self.refused(run("ticket", ["send", C, "--as", "REVIEW", "--to", "BUILD", "--phase", "FIXES"], w), "not REVIEW's turn")
        r = run("ticket", ["send", C, "--as", "BUILD", "--to", "REVIEW", "--phase", "review", "--session", "Dev-H"], w)
        j2 = rj(self.t(w, 2))
        dg = digest(w)
        self.assertEqual(r.exit, 0, r.out)
        self.assertEqual((j2["manifest_digest"], len(j2["manifest"]), j2["phase"]), (dg, 1, "REVIEW"))
        self.assertRegex(j2["manifest"][0], r"^[0-9a-f]{64}  tools/fake/a\.py$")
        self.assertIn("manifest " + dg[:12], r.out)
        self.assertIn("paste the 4 bell lines", r.out)
        # REVIEW: a verdict is required, at the frozen digest only
        run("ticket", ["accept", C, "--as", "REVIEW"], w)
        before = rf(self.t(w, 2))
        self.refused(run("ticket", ["done", C, "--as", "REVIEW", "--note", "looks good"], w), "PASS, FAIL or FIX-VERIFIED")
        self.refused(run("ticket", ["done", C, "--as", "REVIEW", "--note", "pass"], w), "PASS, FAIL or FIX-VERIFIED")
        wf(os.path.join(P(w, ZONE), "a.py"), "print(2)\n")
        r = run("ticket", ["done", C, "--as", "REVIEW", "--note", "PASS"], w)
        self.refused(r, "OUTDATED")
        self.assertEqual(rf(self.t(w, 2)), before)
        wf(os.path.join(P(w, ZONE), "a.py"), "print(1)\n")
        r = run("ticket", ["done", C, "--as", "REVIEW", "--note", "NG 2 findings"], w)
        self.assertEqual((r.exit, rj(self.t(w, 2))["state"]), (0, "DONE"), r.out)
        # FIX ticket by REVIEW (last receiver), takeover, hold, never overwrite
        r = run("ticket", ["send", C, "--as", "REVIEW", "--to", "BUILD", "--phase", "FIXES", "--note", "see qa report"], w)
        self.assertEqual(r.exit, 0, "the last receiver may send the next ticket: " + r.out)
        self.refused(run("ticket", ["takeover", C, "--as", "BUILD"], w), "--session")
        r = run("ticket", ["takeover", C, "--as", "BUILD", "--session", "Dev-X"], w)
        log = rf(os.path.join(cd, "log.md"))
        self.assertEqual((r.exit, rj(self.t(w, 3))["state"]), (0, "TAKEN-OVER"), r.out)
        self.assertIn("Dev-X as BUILD took over 001-fake at %s" % dg, log)
        self.refused(run("ticket", ["hold", C, "--as", "BUILD"], w), "--note")
        r = run("ticket", ["hold", C, "--as", "BUILD", "--note", "waiting for LEAD"], w)
        self.assertEqual((r.exit, rj(self.t(w, 3))["state"]), (0, "ON-HOLD"), r.out)
        self.refused(run("ticket", ["send", C, "--as", "LEAD", "--to", "OPS", "--phase", "GATE"], w))
        self.assertFalse(os.path.exists(self.t(w, 4)), "ON-HOLD counts as open")
        run("ticket", ["accept", C, "--as", "BUILD"], w)
        run("ticket", ["done", C, "--as", "BUILD", "--note", "fixed"], w)
        j3 = rj(self.t(w, 3))
        self.assertEqual((len(j3["history"]), j3["state"], j3["history"][0]["note"]), (5, "DONE", "see qa report"))
        os.makedirs(self.t(w, 4))                                 # something already sits at H-04.json
        r = run("ticket", ["send", C, "--as", "LEAD", "--to", "REVIEW", "--phase", "VERIFY"], w)
        self.assertEqual(r.exit, 1, r.out)
        self.assertTrue(os.path.isdir(self.t(w, 4)), "nothing overwritten")

    def test_guards(self):
        w = self.tree("ticket2")
        cd2 = new_card(w, "002-other")
        sid = "local" + "_" + str(uuid.uuid4())
        r = run("ticket", ["send", "002-other", "--as", "LEAD", "--to", "BUILD", "--phase", "P1", "--note", "ring " + sid],
                w)
        self.refused(r, "session ID")
        self.assertFalse(os.path.exists(self.t(w, 1, "002-other")))
        self.refused(run("ticket", ["send", "002-other", "--as", "LEAD", "--to", "BUILD", "--phase", "P9"], w), "--phase")
        self.refused(run("ticket", ["send", "009-missing", "--as", "LEAD", "--to", "BUILD", "--phase", "P1"], w),
                     "not found")
        self.refused(run("ticket", ["fly", "002-other", "--as", "LEAD"], w), "action must be one of")
        wf(os.path.join(cd2, "handoff", "H-01.json"), '{ "card": "002-other", "n": 1, ')
        r = run("ticket", ["accept", "002-other", "--as", "BUILD"], w)
        self.refused(r, "malformed")
        self.assertEqual(rf(os.path.join(cd2, "handoff", "H-01.json")), '{ "card": "002-other", "n": 1, ')
        cd3 = new_card(w, "003-misnamed")
        wf(os.path.join(cd3, "handoff", "H-3.json"),
           '{ "card": "003-misnamed", "n": 3, "from": "LEAD", "to": "BUILD", "phase": "P1", "manifest_digest": "", '
           '"state": "SENT", "agent": "x", "history": [ { "at": "2026-11-09T09:00", "by": "LEAD", "state": "SENT", '
           '"note": "x" } ] }')
        r = run("ticket", ["send", "003-misnamed", "--as", "LEAD", "--to", "BUILD", "--phase", "P1"], w)
        self.refused(r, r"H-3\.json is not a ticket name")
        self.assertEqual(os.listdir(os.path.join(cd3, "handoff")), ["H-3.json"])
        cd4 = new_card(w, "004-stray")
        wf(os.path.join(cd4, "handoff", "notes.txt"), "x")
        self.refused(run("ticket", ["send", "004-stray", "--as", "LEAD", "--to", "BUILD", "--phase", "P1"], w),
                     r"notes\.txt is not a ticket name")
        cd5 = new_card(w, "005-dup")
        add_ticket(w, "005-dup", 1, "LEAD", "BUILD", "P1", "DONE")
        shutil.copy(os.path.join(cd5, "handoff", "H-01.json"), os.path.join(cd5, "handoff", "H-001.json"))
        self.refused(run("ticket", ["send", "005-dup", "--as", "LEAD", "--to", "BUILD", "--phase", "P1"], w),
                     "two tickets with n=1")
        tok = "to" + "ken: Hn4tR8wQ2zL"
        r = run("ticket", ["send", "002-other", "--as", "LEAD", "--to", "BUILD", "--phase", "P1", "--note", tok], w)
        self.refused(r, "looks like a secret")
        self.assertNotIn("Hn4tR8wQ2zL", r.out)
        r = run("ticket", ["send", "002-other", "--as", "LEAD", "--to", "BUILD", "--phase", "P1"], P(w, "kb"))
        self.refused(r, "not a project root")
        self.assertIn("run the flow installer", r.out)
        add_ticket(w, "002-other", 1, "LEAD", "BUILD", "P1", "SENT")
        add_ticket(w, "002-other", 2, "LEAD", "REVIEW", "P1", "SENT")
        self.refused(run("ticket", ["accept", "002-other", "--as", "BUILD"], w), "2 open tickets")

    def test_outdated_close(self):
        w = self.tree("ticket-stale")
        cd = new_card(w, "006-stale")
        wf(os.path.join(P(w, ZONE), "a.py"), "print(1)\n")
        card = "006-stale"
        run("ticket", ["send", card, "--as", "LEAD", "--to", "BUILD", "--phase", "P1"], w)
        run("ticket", ["accept", card, "--as", "BUILD"], w)
        run("manifest", [card, "--baseline", "--as", "BUILD"], w)
        run("ticket", ["done", card, "--as", "BUILD", "--note", "built"], w)
        r = run("ticket", ["send", card, "--as", "LEAD", "--to", "REVIEW", "--phase", "REVIEW", "--freeze"], w)
        d1 = digest(w, card)
        self.assertEqual((r.exit, rj(self.t(w, 2, card))["manifest_digest"]), (0, d1), r.out)
        run("ticket", ["accept", card, "--as", "REVIEW"], w)
        before = rf(self.t(w, 2, card))
        r = run("ticket", ["done", card, "--as", "REVIEW", "--note", "STALE nothing changed"], w)
        self.refused(r, "is not OUTDATED")
        self.assertEqual(rf(self.t(w, 2, card)), before)
        wf(os.path.join(P(w, ZONE), "a.py"), "print(2)\n")
        d2 = digest(w, card)
        run("ticket", ["hold", card, "--as", "REVIEW", "--note", "files changed after the freeze"], w)
        self.refused(run("ticket", ["send", card, "--as", "LEAD", "--to", "REVIEW", "--phase", "REVIEW", "--freeze"], w))
        self.assertFalse(os.path.exists(self.t(w, 3, card)))
        run("ticket", ["accept", card, "--as", "REVIEW"], w)
        self.refused(run("ticket", ["done", card, "--as", "REVIEW", "--note", "PASS"], w), "close it with --note 'OUTDATED")
        self.refused(run("ticket", ["done", card, "--as", "BUILD", "--note", "STALE"], w), "only the receiver")
        run("ticket", ["hold", card, "--as", "REVIEW", "--note", "waiting for LEAD"], w)
        r = run("ticket", ["done", card, "--as", "REVIEW", "--note", "STALE zone changed"], w)
        j6 = rj(self.t(w, 2, card))
        tag = "closed OUTDATED at %s (current %s)" % (d1[:12], d2[:12])
        self.assertEqual((r.exit, j6["state"]), (0, "DONE"), r.out)
        self.assertTrue(j6["history"][-1]["note"].startswith("OUTDATED zone changed"))
        self.assertIn(tag, j6["history"][-1]["note"])
        self.assertIn("no verdict", r.out)
        self.assertIn("REVIEW H-02 %s (no verdict)" % tag, rf(os.path.join(cd, "log.md")))
        r = run("ticket", ["send", card, "--as", "LEAD", "--to", "REVIEW", "--phase", "REVIEW", "--freeze"], w)
        self.assertEqual((r.exit, rj(self.t(w, 3, card))["manifest_digest"]), (0, d2), r.out)
        wf(os.path.join(P(w, ZONE), "a.py"), "print(3)\n")
        r = run("ticket", ["done", card, "--as", "LEAD", "--note", "STALE REVIEW gone"], w)
        j7 = rj(self.t(w, 3, card))
        self.assertEqual((r.exit, j7["state"], j7["history"][-1]["by"]), (0, "DONE", "LEAD"), r.out)
        run("ticket", ["send", card, "--as", "LEAD", "--to", "REVIEW", "--phase", "REVIEW", "--freeze"], w)
        self.refused(run("ticket", ["done", card, "--as", "LEAD", "--note", "PASS"], w), "only the receiver")
        self.refused(run("ticket", ["done", card, "--as", "LEAD", "--note", "STALE"], w), "is not OUTDATED")

    def test_readable_names(self):
        w = self.tree("ticket-names")
        card = "008-names"
        new_card(w, card)
        wf(os.path.join(P(w, ZONE), "a.py"), "print(1)\n")
        add_ticket(w, card, 1, "LEAD", "BUILD", "P1", "HOLD", "",
                   ["2026-01-05T09:00|LEAD|SENT|start", "2026-01-05T09:10|BUILD|HOLD|wait for LEAD"])
        run("manifest", [card, "--baseline", "--as", "BUILD"], w)
        r = run("ticket", ["accept", card, "--as", "BUILD"], w)
        j = rj(self.t(w, 1, card))
        self.assertEqual(r.exit, 0, r.out)
        self.assertIn("ON-HOLD", r.out)
        self.assertEqual((j["state"], j["phase"], j["history"][1]["state"], len(j["history"])),
                         ("ACCEPTED", "P1", "HOLD", 3), "old phase + history lines kept as written")
        run("ticket", ["done", card, "--as", "BUILD", "--note", "built"], w)
        r = run("ticket", ["send", card, "--as", "BUILD", "--to", "REVIEW", "--phase", "VERIFY"], w)
        self.assertEqual((r.exit, rj(self.t(w, 2, card))["phase"]), (0, "VERIFY-FIX"), r.out)
        run("ticket", ["accept", card, "--as", "REVIEW"], w)
        r = run("ticket", ["done", card, "--as", "REVIEW", "--note", "NG 2 findings"], w)
        self.assertEqual((r.exit, rj(self.t(w, 2, card))["history"][-1]["note"]), (0, "FAIL 2 findings"), r.out)
        r = run("ticket", ["send", card, "--as", "REVIEW", "--to", "BUILD", "--phase", "NOPE"], w)
        self.refused(r, "BUILD, TEST-GATE, REVIEW, FIX, VERIFY-FIX, RELEASE, RETRO")
        r = run("ticket", ["send", card, "--as", "REVIEW", "--to", "BUILD", "--phase", "fix"], w)
        self.assertEqual((r.exit, rj(self.t(w, 3, card))["phase"]), (0, "FIX"), r.out)
        run("ticket", ["accept", card, "--as", "BUILD"], w)
        run("ticket", ["done", card, "--as", "BUILD", "--note", "fixed"], w)
        run("ticket", ["send", card, "--as", "BUILD", "--to", "REVIEW", "--phase", "VERIFY-FIX"], w)
        run("ticket", ["accept", card, "--as", "REVIEW"], w)
        r = run("ticket", ["done", card, "--as", "REVIEW", "--note", "FIX-VERIFIED all closed"], w)
        self.assertEqual((r.exit, rj(self.t(w, 4, card))["history"][-1]["note"]), (0, "FIX-VERIFIED all closed"), r.out)
        self.assertFalse(re.search(r'"(NG|FIXES_VERIFIED|STALE)', rf(self.t(w, 4, card))))


if __name__ == "__main__":
    main()
