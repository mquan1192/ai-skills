"""test_cards_checkpoint.py - checkpoint: turn holder only, LEAD only without an open ticket, append-only, one line.
Run: python -I -B tests/test_cards_checkpoint.py"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from cardtest import DOT, CardCase, add_ticket, main, new_card, rf, run, wf  # noqa: E402


def args(as_role, done):
    return ["001-fake", "--as", as_role, "--done", done, "--doing", "b", "--next", "c", "--check", "d"]


class Checkpoint(CardCase):
    def test_checkpoint(self):
        w = self.tree("checkpoint")
        cd = new_card(w)
        log = os.path.join(cd, "log.md")
        b0 = rf(log)
        r = run("checkpoint", args("BUILD", "x"), w)
        self.refused(r)
        self.assertEqual(rf(log), b0, "no open ticket: BUILD -> refused, log.md byte-identical")
        r = run("checkpoint", args("LEAD", "card start"), w)
        b1 = rf(log)
        self.assertEqual(r.exit, 0, r.out)
        self.assertTrue(b1.startswith(b0))
        self.assertEqual(len([l for l in b1[len(b0):].split("\n") if l]), 1, "exactly one new line")
        self.assertRegex(b1, r"(?m)^- \d\d/\d\d \d{2}:\d{2} LEAD %s done: card start %s doing: b %s next: c %s check: d$"
                         % (DOT, DOT, DOT, DOT))
        # open ticket with BUILD
        add_ticket(w, "001-fake", 1, "LEAD", "BUILD", "P1", "ACCEPTED")
        r = run("checkpoint", args("LEAD", "x"), w)
        self.refused(r)
        self.assertEqual(rf(log), b1, "LEAD exception only without an open ticket")
        r = run("checkpoint", args("REVIEW", "x"), w)
        self.refused(r)
        self.assertEqual(rf(log), b1)
        r = run("checkpoint", args("BUILD", "line one\nline two\r\nthree"), w)
        b2 = rf(log)
        new = [l for l in b2[len(b1):].split("\n") if l]
        self.assertEqual(r.exit, 0, r.out)
        self.assertTrue(b2.startswith(b1))
        self.assertEqual(len(new), 1)
        self.assertIn("done: line one line two three ", new[0])
        # missing / bad parameters
        r = run("checkpoint", ["001-fake", "--as", "BUILD", "--done", "a", "--doing", "b", "--next", "c"], w)
        self.refused(r, "--check is required")
        self.assertEqual(rf(log), b2)
        r = run("checkpoint", ["001-fake", "--as", "BUILD", "--done", "   ", "--doing", "b", "--next", "c", "--check", "d"],
                w)
        self.refused(r)
        r = run("checkpoint", args("BOSS", "a"), w)
        self.refused(r, "not a role")
        secret = "pass" + "word = \"" + "Abcdefgh12345" + "\""
        r = run("checkpoint", args("BUILD", secret), w)
        self.refused(r, "looks like a secret")
        self.assertNotIn("Abcdefgh12345", r.out)
        self.assertEqual(rf(log), b2)
        # log.md without a trailing newline: still one clean line
        wf(log, b2.rstrip("\n"))
        r = run("checkpoint", args("BUILD", "z"), w)
        self.assertEqual(r.exit, 0, r.out)
        self.assertTrue(rf(log).startswith(b2.rstrip("\n") + "\n- "))


if __name__ == "__main__":
    main()
