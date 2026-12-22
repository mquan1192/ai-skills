"""test_tiers.py - the tier picker (scripts/cardflow/tiers.py, Q Kit 4.0.0): the 20 sample tasks of
tests/fixtures/tier_cases.json (acceptance: at least 18 right; every rule of DESIGN table 3 covered), rule order,
bad input named by field, check_tier, the model table config/models.json (every alias, checked_at, efforts) and
resolve(), the command line.

Run: python -I -B tests/test_tiers.py   (or tests/run_tests.py).
Red proof: set QK_P33_TIERS to another tiers.py (for example a copy with a rule removed) and the sample cases fail.
"""
import datetime
import importlib.util
import json
import os
import subprocess
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
TIERS_PY = os.environ.get("QK_P33_TIERS") or os.path.join(ROOT, "scripts", "cardflow", "tiers.py")
CASES = os.path.join(HERE, "fixtures", "tier_cases.json")
TABLE = os.path.join(ROOT, "config", "models.json")
NEEDED_RIGHT = 18


def load_tiers():
    spec = importlib.util.spec_from_file_location("qk_tiers_under_test", TIERS_PY)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


tiers = load_tiers()


def read_json(path):
    with open(path, encoding="utf-8") as handle:
        return json.load(handle)


class SampleTasks(unittest.TestCase):
    def test_20_sample_tasks_at_least_18_right(self):
        cases = read_json(CASES)["cases"]
        self.assertEqual(len(cases), 20)
        self.assertEqual(len(set(c["id"] for c in cases)), 20)
        self.assertEqual(sorted(set(c["expect"]["rule"] for c in cases)), [1, 2, 3, 4, 5, 6], "every rule covered")
        wrong = []
        for case in cases:
            tier, effort, reason = tiers.pick(case["tier_inputs"], case["label"], case["cfg"])
            want = case["expect"]
            if (tier, effort) != (want["tier"], want["effort"]) or not reason.startswith("rule %d:" % want["rule"]):
                wrong.append("%s: got %s/%s (%s), want %s/%s rule %d" % (
                    case["id"], tier, effort, reason, want["tier"], want["effort"], want["rule"]))
        print("tier sample tasks: %d / %d right" % (len(cases) - len(wrong), len(cases)))
        for line in wrong:
            print("  WRONG " + line)
        self.assertGreaterEqual(len(cases) - len(wrong), NEEDED_RIGHT, "\n".join(wrong))
        self.assertEqual(wrong, [], "this build should get all 20 right")


class Rules(unittest.TestCase):
    def test_first_matching_rule_wins(self):
        self.assertEqual(tiers.pick({"failed_rounds": 2, "design_open": True, "reversible": False})[:2], ("fable", "high"))
        self.assertEqual(tiers.pick({"design_open": True, "reversible": False})[2][:7], "rule 2:")
        self.assertEqual(tiers.pick({"reversible": False, "spec_complete": True, "auto_check": True},
                                    "scan")[:2], ("opus", "high"))

    def test_fable_only_from_failed_rounds(self):
        seen = set()
        for rounds in (0, 1):
            for flags in range(16):
                inputs = dict(zip(tiers.BOOL_FIELDS, [bool(flags & (1 << n)) for n in range(4)]),
                              failed_rounds=rounds)
                for label in (None, "scan", "build"):
                    seen.add(tiers.pick(inputs, label)[0])
        self.assertNotIn("fable", seen)
        self.assertEqual(seen, {"opus", "sonnet", "haiku"})

    def test_missing_reversible_is_not_rule_3(self):
        self.assertEqual(tiers.pick({"spec_complete": True, "auto_check": True})[:2], ("sonnet", "medium"))
        self.assertEqual(tiers.pick({"spec_complete": True, "auto_check": True, "reversible": None})[0], "sonnet")

    def test_default_tier_from_config(self):
        self.assertEqual(tiers.pick({}, None, {"tiers": {"default": "Sonnet"}})[0], "sonnet")
        self.assertEqual(tiers.pick({}, None, {"tiers": "SAMPLE"})[0], "opus")
        self.assertEqual(tiers.pick({}, None, None)[0], "opus")

    def test_bad_input_names_the_field(self):
        for inputs, label, field in (({"spec_complete": "yes"}, None, "spec_complete"),
                                     ({"failed_rounds": -1}, None, "failed_rounds"),
                                     ({"failed_rounds": 1.5}, None, "failed_rounds"),
                                     ({"failed_rounds": True}, None, "failed_rounds"),
                                     ({"SAMPLE_field": 1}, None, "SAMPLE_field"),
                                     ([], None, "tier_inputs"),
                                     ({}, 7, "label")):
            with self.assertRaises(tiers.TierError) as ctx:
                tiers.pick(inputs, label)
            self.assertIn(field, str(ctx.exception))

    def test_check_tier(self):
        self.assertEqual(tiers.check_tier("full"), ("opus", "high"))
        self.assertIsNone(tiers.check_tier("light"))
        self.assertIsNone(tiers.check_tier("none"))


class ModelTable(unittest.TestCase):
    def test_shipped_table(self):
        table = tiers.load_table(TABLE)
        self.assertEqual(sorted(table["models"]), sorted(tiers.TIERS))
        self.assertLessEqual(table["checked_at"], datetime.date.today())
        raw = read_json(TABLE)
        self.assertEqual([row["alias"] for row in raw["models"]], list(tiers.TIERS))
        for row in raw["models"]:
            self.assertTrue(row["id"].startswith("claude-"), row)
        with open(TABLE, "rb") as handle:
            self.assertNotIn(b"\r", handle.read(), "LF line endings (tools/eol_check.py)")

    def test_every_pick_resolves(self):
        table = tiers.load_table(TABLE)
        for case in read_json(CASES)["cases"]:
            tier, effort, _reason = tiers.pick(case["tier_inputs"], case["label"], case["cfg"])
            model, used = tiers.resolve(tier, effort, table)
            self.assertEqual(model, table["models"][tier]["id"])
            self.assertIn(used, table["models"][tier]["efforts"])

    def test_resolve_lowers_the_effort(self):
        table = tiers.check_table({"checked_at": "2026-12-01", "models": [
            {"alias": "fable", "id": "SAMPLE-f", "efforts": ["high", "max"]},
            {"alias": "opus", "id": "SAMPLE-o", "efforts": ["low", "medium", "high"]},
            {"alias": "sonnet", "id": "SAMPLE-s", "efforts": ["medium"]},
            {"alias": "haiku", "id": "SAMPLE-h", "efforts": ["low"]}]})
        self.assertEqual(tiers.resolve("opus", "max", table), ("SAMPLE-o", "high"))
        self.assertEqual(tiers.resolve("sonnet", "low", table), ("SAMPLE-s", "medium"), "none lower: lowest listed")
        self.assertEqual(tiers.resolve("fable", "xhigh", table), ("SAMPLE-f", "high"))
        with self.assertRaises(tiers.TierError):
            tiers.resolve("opus", "SAMPLE", table)

    def test_bad_tables_are_refused(self):
        good = read_json(TABLE)
        bad = [
            ("checked_at", dict(good, checked_at="last week")),
            ("models", dict(good, models=[])),
            ("alias", dict(good, models=good["models"] + [dict(good["models"][0])])),
            ("no row for haiku", dict(good, models=good["models"][:3])),
            ("efforts", dict(good, models=[dict(good["models"][0], efforts=["SAMPLE"])] + good["models"][1:])),
            ("id", dict(good, models=[dict(good["models"][0], id="")] + good["models"][1:])),
        ]
        for word, data in bad:
            with self.assertRaises(tiers.TierError) as ctx:
                tiers.check_table(data)
            self.assertIn(word, str(ctx.exception))


class CommandLine(unittest.TestCase):
    def test_task_file_to_one_line(self):
        with tempfile.TemporaryDirectory(prefix="qk-p33-") as tmp:
            task = os.path.join(tmp, "TASK.json")
            with open(task, "w", encoding="utf-8") as handle:
                json.dump({"id": "T-SAMPLE", "label": "scan",
                           "tier_inputs": {"spec_complete": True, "auto_check": True}}, handle)
            cmd = [sys.executable, "-I", "-B", TIERS_PY, "--task", task, "--table", TABLE]
            proc = subprocess.run(cmd, capture_output=True, timeout=60)
            text = proc.stdout.decode("utf-8", "replace")
            self.assertEqual(proc.returncode, 0, text)
            self.assertTrue(text.startswith("tier haiku - effort low - model claude-haiku-"), text)
            with open(task, "w", encoding="utf-8") as handle:
                json.dump({"tier_inputs": {"failed_rounds": "two"}}, handle)
            proc = subprocess.run(cmd, capture_output=True, timeout=60)
            text = proc.stdout.decode("utf-8", "replace")
            self.assertEqual(proc.returncode, 1, text)
            self.assertIn("REFUSED", text)
            self.assertIn("failed_rounds", text)


class ZZCleanup(unittest.TestCase):
    def test_no_qk_temp_folder_left(self):
        left = [n for n in os.listdir(tempfile.gettempdir()) if n.startswith("qk-p33-")]
        self.assertEqual(left, [])


if __name__ == "__main__":
    unittest.main()
