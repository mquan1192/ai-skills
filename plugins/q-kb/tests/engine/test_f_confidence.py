"""F (3.1.0 item 9): optional five-step confidence of semantic proposals; proposals without one stay readable."""
from support import Fixture
from core import QError, ident, json_text, now
import engine
import semantic


class ConfidenceTests(Fixture):
    def scored(self, value, **kw):
        return dict(self.proposal(**kw), confidence=value)

    def test_only_the_five_steps(self):
        self.assertEqual(sorted(semantic.CONFIDENCE), [0.55, 0.65, 0.75, 0.85, 0.95])
        for value in semantic.CONFIDENCE:
            self.assertEqual(semantic.validate(self.store, self.scored(value))["state"], "VALID", value)
        for value in (0.9, 1, 1.0, 0, True, None, "0.95", [0.95], {}, -0.95):
            result = semantic.validate(self.store, self.scored(value))
            self.assertEqual(result["state"], "INVALID", value)
            self.assertIn("confidence", result["errors"][0])
        self.assertEqual(semantic.validate(self.store, dict(self.proposal(), other=1))["state"], "INVALID")

    def test_old_proposal_without_score_is_read_and_approved(self):
        data = self.proposal()
        id_ = ident("proposal", data)                       # the row exactly as 3.0.1 wrote it
        self.store.db.execute("INSERT INTO proposals VALUES (?,?,?,?,?,?,?,?)",
                              (id_, json_text(data), "PENDING", "VALID", None, None, now(), now()))
        shown = semantic.show(self.store, id_)["proposals"][0]
        self.assertEqual((shown["confidence"], shown["confidence_label"], shown["current_validation"]["state"]), (None, None, "VALID"))
        self.assertEqual(semantic.refresh(self.store), 0)
        semantic.review(self.store, id_, "APPROVED", "Reviewer", "Reviewed", True)
        self.assertIn(id_, [e["id"] for e in engine.graph_edges(self.store)])
        self.assertEqual(self.import_proposal(data), id_)    # same ID as before 3.1.0

    def test_list_order_highest_first_unscored_last(self):
        self.import_proposal(self.proposal(relation="USES"))
        self.import_proposal(self.scored(0.55, relation="REQUIRES"))
        self.import_proposal(self.scored(0.95, relation="IMPLEMENTS"))
        rows = semantic.show(self.store)["proposals"]
        self.assertEqual([(r["confidence"], r["confidence_label"]) for r in rows], [(0.95, "stated"), (0.55, "weak"), (None, None)])

    def test_score_never_approves_and_never_reopens_a_rejection(self):
        id_ = self.import_proposal(self.scored(0.95))
        self.assertNotIn(id_, [e["id"] for e in engine.graph_edges(self.store)])
        with self.assertRaises(QError):
            semantic.review(self.store, id_, "APPROVED", "Reviewer", "Valid", False)
        semantic.review(self.store, id_, "REJECTED", "Reviewer", "Not supported")
        self.assertEqual(self.import_proposal(self.scored(0.85)), id_)
        rows = semantic.show(self.store)["proposals"]
        self.assertEqual([(r["decision"], r["confidence"]) for r in rows], [("REJECTED", 0.95)])
        again = semantic.import_proposals(self.store, ".qkb/proposals/input.json")
        self.assertEqual(again["existing"], [id_])
