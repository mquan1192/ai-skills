"""test_cards_policy.py - policy_sha256: the release rules of the config are bound to the gate receipt (mode, approver,
solo, zones, gate.hosts, protected_paths, release, team.shared_paths, team.shared_paths_except). A rule changed after
the gate (or a receipt made before this check) -> release refused until gate runs again. Other keys and the layout of
the file do not count. The hash is the one flow 2.0 wrote, so 2.0 receipts stay valid.
Run: python -I -B tests/test_cards_policy.py"""
import json
import os
import re
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from cardtest import CONFIG_EXAMPLE, CardCase, P, core, gate, main, rf, rj, run, set_cfg, wf  # noqa: E402

DRY = ["001-fake", "--if-safe", "--as", "LEAD", "--dry-run"]
DRY_SOLO = ["001-fake", "--if-safe", "--as", "SOLO", "--dry-run"]
CHANGED = r"policy keys changed since the gate \(receipt [0-9a-f]{12} != config [0-9a-f]{12}\) - run gate again"


class Policy(CardCase):
    def setUp(self):
        t = self.release_tree("pol", no_gate=True)
        self.w = t.w
        r = run("gate", ["001-fake", "--as", "BUILD"], self.w)
        self.rec = os.path.join(t.card, "receipts", "gate.json")
        self.g = rj(self.rec)
        self.assertEqual(r.exit, 0, r.out)
        self.cfg = P(self.w, ".workflow/workflow.config.json")
        self.orig = rf(self.cfg)

    def safe(self, name):
        r = run("release", DRY, self.w)
        self.assertEqual(r.exit, 0, name + ": " + r.out)
        self.assertIn("DRY RUN: all checks pass", r.out)

    def refused_policy(self, name, args=DRY, pattern=CHANGED):
        r = run("release", args, self.w)
        self.assertEqual(r.exit, 1, name + ": " + r.out)
        self.assertRegex(r.out, pattern, name)

    def test_gate_writes_release_shows(self):
        self.assertRegex(self.g["policy_sha256"], "^[0-9a-f]{64}$")
        r = run("release", DRY, self.w)
        self.assertEqual(r.exit, 0, r.out)
        self.assertIn("policy " + self.g["policy_sha256"][:12], r.out)

    def test_rule_changes_after_the_gate(self):
        for name, change, args in (
                ("protected_paths", lambda c: c.update(protected_paths=["AGENTS.md"]), DRY),
                ("zones.ignore", lambda c: c["zones"].update(ignore=[".git", "node_modules", "tools"]), DRY),
                ("mode team -> solo", lambda c: c.update(mode="solo"), DRY_SOLO),
                ("approver", lambda c: c.update(approver="someone"), DRY),
                ("team.shared_paths", lambda c: c["team"].update(shared_paths=["docs/"]), DRY),
                ("gate.hosts", lambda c: c["gate"].update(hosts=["python", "ps7"]), DRY),
                ("release.apply", lambda c: c["release"].update(apply=False), DRY)):
            set_cfg(self.w, change)
            self.refused_policy("RED PROOF %s changed after the gate" % name, args)
            wf(self.cfg, self.orig)
            self.safe("config back as at the gate (%s)" % name)

    def test_other_keys_and_layout_do_not_count(self):
        set_cfg(self.w, lambda c: c.update(project_name="other name", language="vi"))
        self.safe("project_name / language changed (not release rules)")
        wf(self.cfg, json.dumps(json.loads(self.orig), separators=(",", ":")))
        self.safe("config rewritten on one line, same values")
        data = json.loads(self.orig)
        wf(self.cfg, json.dumps(dict(reversed(list(data.items()))), indent=4))
        self.safe("keys in another order")

    def test_receipts(self):
        good = rf(self.rec)
        wf(self.rec, re.sub(r'(?m)^\s*"policy_sha256": "[0-9a-f]{64}",\r?\n', "", good))
        self.refused_policy("RED PROOF receipt without policy_sha256", pattern=r"gate receipt has no policy_sha256 "
                                                                                 r"\(made before the policy check\)")
        wf(self.rec, re.sub(r'"policy_sha256": "[0-9a-f]{64}"', '"policy_sha256": "%s"' % ("0" * 64), good))
        self.refused_policy("RED PROOF receipt with another policy_sha256")
        wf(self.rec, good)
        self.safe("the receipt written by gate")
        set_cfg(self.w, lambda c: c.update(protected_paths=["AGENTS.md", "scripts/process/"]))
        r = run("gate", ["001-fake", "--as", "BUILD"], self.w)
        self.assertEqual(r.exit, 0, r.out)
        self.assertNotEqual(rj(self.rec)["policy_sha256"], self.g["policy_sha256"])
        self.safe("changed rule + new gate")

    def test_same_hash_as_flow_2_0(self):
        """Hashes computed by the 2.0 PowerShell scripts for fixed configs (the formula must not drift).
        The first case is the shipped example: 4.0.0 moved it to schema 3 (shared_paths at the top level), so its hash
        changed; the 3.1.0 example still gives 0bab26c1... with this formula (checked at 4.0.0)."""
        cases = (
            (json.loads(rf(CONFIG_EXAMPLE).replace('"hosts": ["python"]', '"hosts": ["ps7"]')),
             "7b571c6eb87e909c729b624b1262fa221bbcbd3d590768f3994bf5c0968909c6"),
            ({"schema": 2, "mode": "team", "zones": {"mode": "task-folder", "Ignore": ["b", "a"]},
              "gate": {"tests": [{"name": "unit", "run": "exit 0"}, {"name": "x", "run": "py -c 1", "cwd": "./sub/",
                                                                      "timeout_s": 12.0}]},
              "release": {"apply": False, "x": 1.5}, "team": {"shared_paths": ["docs/"]}, "approver": "two words"},
             "50e47777fe90a96ad4058c4eef772b28b162b788d4c74e4706e67c4428192dc8"),
            ({"schema": 1, "approval_name": "chief", "protected_paths": ["scripts/process/"]},
             "8e644726fe500627522f3ca24b813e70570bc7524df63be3974364518b256dca"),
            ({"schema": 2, "gate": {"hosts": []}, "zones": {"mode": "in-place", "ignore": None},
              "solo": {"review": "SubAgent"}, "release": {"apply": True}},
             "6fd5f4fdd34647a3435101e378a8e204c439f118830602f4ea482fd7ea959e52"))
        for data, want in cases:
            wf(self.cfg, json.dumps(data))
            self.assertEqual(gate.policy_hash(core.Project(self.w)), want, data)
        # schema 3 mode multi hashes like schema 2 mode team: a receipt made before the upgrade stays valid
        moved = dict(cases[1][0], schema=3, mode="multi", shared_paths=["docs/"])
        moved.pop("team")
        wf(self.cfg, json.dumps(moved))
        self.assertEqual(gate.policy_hash(core.Project(self.w)), cases[1][1], moved)
        wf(self.cfg, json.dumps(cases[1][0]))
        self.assertEqual(gate.tests_hash(gate.gate_tests(core.Project(self.w))),
                         "dc7ddc33936988af16ddd0eb573e2810b8919d4daeeb06b2d6c3e1278d892206")
        self.assertEqual(gate.tests_hash([]), "4f53cda18c2baa0c0354bb5f9a3ecbe5ed12ab4d8e11ba873c2f11161202b945")

    def test_default_protects_the_config(self):
        self.assertIn(".workflow/workflow.config.json", rj(CONFIG_EXAMPLE)["protected_paths"])


if __name__ == "__main__":
    main()
