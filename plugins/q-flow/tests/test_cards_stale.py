"""test_cards_stale.py - stale: SENT > 30 min, ACCEPTED with no zone change > 3 h, RELEASED / CANCELLED (old MERGED /
CLOSED) skipped, read-only. Run: python -I -B tests/test_cards_stale.py"""
import datetime
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from cardtest import CardCase, P, add_ticket, main, new_card, run, tree_hash, wf  # noqa: E402

NOW = datetime.datetime(2026, 11, 9, 15, 0)


class Stale(CardCase):
    def mk(self, w, card, state, t_state, age_min, file_age_min, to="BUILD"):
        z = "2026-11/09_01-fake-task/out/tools/" + card
        new_card(w, card, (z,), state=state)
        at = (NOW - datetime.timedelta(minutes=age_min)).strftime("%Y-%m-%dT%H:%M")
        hist = ["%s|LEAD|SENT|go" % at]
        if t_state != "SENT":
            hist.append("%s|%s|%s|ok" % (at, to, t_state))
        add_ticket(w, card, 1, "LEAD", to, "P1", t_state, "", hist)
        f = os.path.join(P(w, z), "work.txt")
        wf(f, "w")
        stamp = (NOW - datetime.timedelta(minutes=file_age_min)).timestamp()
        os.utime(f, (stamp, stamp))

    def test_stale(self):
        w = self.tree("stale")
        self.mk(w, "001-sent29", "BUILDING", "SENT", 29, 600)
        self.mk(w, "002-sent31", "BUILDING", "SENT", 31, 600)
        self.mk(w, "003-acc-quiet", "BUILDING", "ACCEPTED", 240, 240)
        self.mk(w, "004-acc-busy", "BUILDING", "ACCEPTED", 240, 60)
        self.mk(w, "005-merged", "MERGED", "SENT", 120, 600)
        self.mk(w, "006-closed", "CLOSED", "ACCEPTED", 600, 600)
        self.mk(w, "007-acc-new", "BUILDING", "ACCEPTED", 179, 600)
        self.mk(w, "008-takeover", "BUILDING", "TAKEOVER", 200, 200, "REVIEW")
        self.mk(w, "009-hold", "BUILDING", "HOLD", 600, 600)
        h0 = tree_hash(w)
        r = run("stale", ["--now", "2026-11-09T15:00"], w)
        o = r.out
        self.assertNotIn("001-sent29", o)
        self.assertIn("STALE 002-sent31 H-01 SENT BUILD", o)
        self.assertIn("STALE 003-acc-quiet H-01 ACCEPTED BUILD", o)
        self.assertNotIn("004-acc-busy", o)
        self.assertNotIn("007-acc-new", o)
        self.assertIn("STALE 008-takeover H-01 TAKEN-OVER REVIEW", o)
        for name in ("005-merged", "006-closed", "009-hold"):
            self.assertNotIn(name, o)
        self.assertEqual(r.exit, 0, o)
        self.assertIn("time base: local clock", o)
        self.assertEqual(tree_hash(w), h0, "stale writes nothing")
        r = run("stale", ["--now", "2026-11-09T15:00"], self.tree("stale-empty"))
        self.assertEqual(r.exit, 0, r.out)
        self.assertIn("nothing stale", r.out)
        self.refused(run("stale", ["--now", "09/11/2026"], w), "--now")


if __name__ == "__main__":
    main()
