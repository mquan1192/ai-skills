"""test_cards_board.py - board: PROGRESS.md from cards + tickets; errors are warnings only, also when another command
refreshes the board. Run: python -I -B tests/test_cards_board.py"""
import os
import shutil
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from cardtest import CardCase, P, add_ticket, main, new_card, rf, run, tree_hash, wf  # noqa: E402


class Board(CardCase):
    def test_board(self):
        w = self.tree("board")
        new_card(w, "001-good")
        add_ticket(w, "001-good", 1, "LEAD", "BUILD", "P1", "ACCEPTED")
        cd2 = new_card(w, "002-broken")
        wf(os.path.join(cd2, "handoff", "H-01.json"), "{ broken")
        prog = P(w, "docs/process/PROGRESS.md")
        h0 = tree_hash(w)
        r = run("board", [], w)
        p = rf(prog) if os.path.isfile(prog) else ""
        self.assertEqual(r.exit, 0, r.out)
        self.assertIn("board: card %s skipped" % "002-broken", r.out)
        self.assertRegex(p, r"\| 001-good \| BUILDING \| H-01 LEAD.BUILD ACCEPTED")
        self.assertRegex(p, r"\| 002-broken \| \(unreadable")
        before = dict(l.split("|") for l in h0.split("\n") if l)
        after = dict(l.split("|") for l in tree_hash(w).split("\n") if l)
        diff = sorted(k for k in set(before) | set(after) if before.get(k) != after.get(k))
        self.assertEqual(len(diff), 1, diff)
        self.assertTrue(diff[0].endswith("PROGRESS.md"), diff)

        # board failure inside another command must not change that command's exit code
        os.remove(prog)
        os.makedirs(prog)                                   # PROGRESS.md is now a folder -> board cannot write
        r = run("ticket", ["done", "001-good", "--as", "BUILD", "--note", "ok"], w)
        self.assertEqual(r.exit, 0, r.out)
        self.assertIn("OK: H-01 ACCEPTED", r.out)
        self.assertIn("board: not refreshed", r.out)
        r = run("checkpoint", ["001-good", "--as", "LEAD", "--done", "a", "--doing", "b", "--next", "c", "--check", "d"], w)
        self.assertEqual(r.exit, 0, r.out)
        self.assertIn("board: not refreshed", r.out)
        r = run("checkpoint", ["001-good", "--as", "BUILD", "--done", "a", "--doing", "b", "--next", "c", "--check", "d"],
                w)
        self.assertEqual(r.exit, 1, "a refusal stays exit 1 (board does not mask it): " + r.out)
        r = run("board", [], w)
        self.assertEqual(r.exit, 0, "board itself failing to write -> still exit 0: " + r.out)
        self.assertIn("WARNING", r.out)
        r = run("board", [], P(w, "kb"))
        self.assertEqual(r.exit, 0, "board with a wrong root -> exit 0 (warning): " + r.out)
        shutil.rmtree(prog)


if __name__ == "__main__":
    main()
