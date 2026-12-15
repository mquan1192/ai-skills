"""test_cards_names.py - to_name maps the old script values (templates NAMES, old names table) to the new names.
Part A: the pure function. Part B: the commands read old values from the files and write only the new ones (old
records are not rewritten). Run: python -I -B tests/test_cards_names.py"""
import os
import re
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from cardtest import DOT, CardCase, P, add_ticket, core, digest, main, new_card, rf, rj, run, wf  # noqa: E402

TABLE = {
    "CardState": [("DRAFT", "DRAFT"), ("READY", "READY"), ("BUILDING", "BUILDING"), ("CANDIDATE", "IN-REVIEW"),
                  ("FIXES", "FIXING"), ("MERGED", "RELEASED"), ("CLOSED", "CANCELLED")],
    "Phase": [("P1", "BUILD"), ("GATE", "TEST-GATE"), ("REVIEW", "REVIEW"), ("RELEASE", "RELEASE"), ("RETRO", "RETRO"),
              ("FIXES", "FIX"), ("VERIFY", "VERIFY-FIX")],
    "TicketState": [("SENT", "SENT"), ("ACCEPTED", "ACCEPTED"), ("DONE", "DONE"), ("HOLD", "ON-HOLD"),
                    ("TAKEOVER", "TAKEN-OVER")],
    "Verdict": [("PASS", "PASS"), ("NG", "FAIL"), ("FIXES_VERIFIED", "FIX-VERIFIED")],
    "Receipt": [("STALE", "OUTDATED"), ("PARTIAL", "PARTIAL")],
}


class Names(CardCase):
    def test_table(self):
        for kind, pairs in TABLE.items():
            for old, new in pairs:
                self.assertEqual(core.to_name(kind, old), new, "%s old %s" % (kind, old))
                self.assertEqual(core.to_name(kind, new), new, "%s new %s -> itself" % (kind, new))
            self.assertEqual(core.to_name(kind, "NO-SUCH-VALUE"), "NO-SUCH-VALUE", kind)
        self.assertEqual((core.to_name("CardState", "FIXES"), core.to_name("Phase", "FIXES")), ("FIXING", "FIX"))
        self.assertEqual(core.to_name("TicketState", "P1"), "P1")
        self.assertEqual(core.to_name("Receipt", "MERGED"), "MERGED")
        news = sorted(set(n for pairs in TABLE.values() for _o, n in pairs))
        self.assertEqual(news, sorted(["ACCEPTED", "BUILD", "BUILDING", "CANCELLED", "DONE", "DRAFT", "FAIL", "FIX",
                                       "FIX-VERIFIED", "FIXING", "IN-REVIEW", "ON-HOLD", "OUTDATED", "PARTIAL", "PASS",
                                       "READY", "RELEASE", "RELEASED", "RETRO", "REVIEW", "SENT", "TAKEN-OVER",
                                       "TEST-GATE", "VERIFY-FIX"]))
        with self.assertRaises(core.CfError):
            core.to_name("Nope", "x")

    def test_commands_read_old_write_new(self):
        w = self.tree("names-scripts")
        cd = new_card(w, "001-fake", state="CANDIDATE")
        wf(os.path.join(cd, "baseline.manifest"), "")
        wf(P(w, "2026-11/09_01-fake-task/out/tools/fake/a.py"), "print(1)\n")
        dg = digest(w)
        add_ticket(w, "001-fake", 1, "LEAD", "BUILD", "P1", "DONE")
        add_ticket(w, "001-fake", 2, "BUILD", "REVIEW", "REVIEW", "DONE", dg, verdict="NG")
        t2_before = rf(os.path.join(cd, "handoff", "H-02.json"))
        r = run("board", [], w)
        prog = rf(P(w, "docs/process/PROGRESS.md"))
        self.assertEqual(r.exit, 0, r.out)
        self.assertIn("| 001-fake | IN-REVIEW |", prog)
        self.assertIn("H-02 REVIEW DONE FAIL", prog)
        r = run("intake", ["001-fake"], w)
        self.assertIn("state IN-REVIEW", r.out)
        self.assertIn("--phase FIX)", r.out)
        self.assertEqual(rf(os.path.join(cd, "handoff", "H-02.json")), t2_before, "old records are not rewritten")
        self.assertRegex(rf(os.path.join(cd, "CARD.md")), "(?m)^state: CANDIDATE$")
        r = run("ticket", ["send", "001-fake", "--as", "LEAD", "--to", "BUILD", "--phase", "FIXES"], w)
        j3 = rj(os.path.join(cd, "handoff", "H-03.json"))
        self.assertEqual(r.exit, 0, r.out)
        self.assertEqual(j3["phase"], "FIX")
        self.assertIn("BUILD %s FIX" % DOT, r.out)
        written = rf(os.path.join(cd, "handoff", "H-03.json")) + rf(P(w, "docs/process/PROGRESS.md"))
        self.assertFalse(re.search(r'"(P1|FIXES|VERIFY|HOLD|TAKEOVER|NG|FIXES_VERIFIED|STALE)"', written))
        self.assertFalse(re.search(r"\| (CANDIDATE|MERGED|CLOSED|FIXES) \|", prog))


if __name__ == "__main__":
    main()
