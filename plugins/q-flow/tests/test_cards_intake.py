"""test_cards_intake.py - intake: read-only, the same reasons as release --if-safe --dry-run, a suggested next step.
Run: python -I -B tests/test_cards_intake.py"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from cardtest import CardCase, add_ticket, main, new_card, reasons, run, tree_hash, wf  # noqa: E402

RS = ["001-fake", "--if-safe", "--as", "LEAD", "--dry-run"]


class Intake(CardCase):
    def test_refusing_and_safe_card(self):
        t = self.release_tree("intake-refuse", protected=(), verdict="NG")
        h0 = tree_hash(t.w)
        r = run("intake", ["001-fake"], t.w)
        rd = run("release", RS, t.w)
        self.assertEqual(r.exit, 0, r.out)
        self.assertEqual(tree_hash(t.w), h0, "intake writes nothing")
        self.assertEqual(reasons(r.out), reasons(rd.out), "intake reasons = release --if-safe --dry-run reasons")
        self.assertGreaterEqual(len(reasons(r.out)), 2)
        self.assertIn("Open ticket: none", r.out)
        self.assertRegex(r.out, "last frozen .* MATCH")
        self.assertIn("Gate: PASS", r.out)
        self.assertIn("Protected changed: scripts/process/a.py (added): NOT in protected_paths", r.out)
        self.assertIn("Next: LEAD: send the FIX ticket to BUILD (ticket send --to BUILD --phase FIX)", r.out)
        t = self.release_tree("intake-safe")
        h0 = tree_hash(t.w)
        r = run("intake", ["001-fake"], t.w)
        self.assertEqual(r.exit, 0, r.out)
        self.assertIn("Release dry-run: SAFE", r.out)
        self.assertIn("Next: LEAD: release 001-fake --if-safe --as LEAD", r.out)
        self.assertEqual(tree_hash(t.w), h0)

    def test_early_and_unknown_card(self):
        w = self.tree("intake-early")
        new_card(w)
        add_ticket(w, "001-fake", 1, "LEAD", "BUILD", "P1", "SENT")
        h0 = tree_hash(w)
        r = run("intake", ["001-fake"], w)
        self.assertEqual(r.exit, 0, r.out)
        self.assertIn("Manifest: not available", r.out)
        self.assertIn("Next: BUILD: manifest 001-fake --baseline", r.out)
        self.assertEqual(tree_hash(w), h0)
        self.refused(run("intake", ["999-none"], w), "not found")

    def test_outdated_review_ticket(self):
        # open REVIEW ticket at an old digest -> next step = OUTDATED close; that close is not a review result
        t = self.release_tree("intake-stale")
        run("ticket", ["send", "001-fake", "--as", "LEAD", "--to", "REVIEW", "--phase", "VERIFY", "--freeze"], t.w)
        run("ticket", ["accept", "001-fake", "--as", "REVIEW"], t.w)
        wf(os.path.join(t.z2, "a.py"), "print(61)\n")
        r = run("intake", ["001-fake"], t.w)
        self.assertEqual(r.exit, 0, r.out)
        self.assertRegex(r.out, r"Next: REVIEW \(or LEAD\): H-03 is OUTDATED .* ticket done --note 'OUTDATED")
        run("ticket", ["done", "001-fake", "--as", "REVIEW", "--note", "STALE"], t.w)
        r = run("intake", ["001-fake"], t.w)
        self.assertEqual(r.exit, 0, r.out)
        self.assertIn("Release dry-run: REFUSED", r.out)
        self.assertNotIn("verdict is 'STALE'", r.out)
        self.assertNotIn("verdict is 'OUTDATED'", r.out)
        self.assertIn("files changed after review", r.out)
        for state in ("SENT", "ON-HOLD"):
            t = self.release_tree("intake-out-" + state.lower())
            run("ticket", ["send", "001-fake", "--as", "LEAD", "--to", "REVIEW", "--phase", "VERIFY-FIX", "--freeze"],
                t.w)
            if state == "ON-HOLD":
                run("ticket", ["hold", "001-fake", "--as", "REVIEW", "--note", "waiting"], t.w)
            wf(os.path.join(t.z2, "a.py"), "print(65)\n")
            r = run("intake", ["001-fake"], t.w)
            self.assertEqual(r.exit, 0, r.out)
            self.assertIn("Next: REVIEW (or LEAD): H-03 is OUTDATED", r.out, state)


if __name__ == "__main__":
    main()
