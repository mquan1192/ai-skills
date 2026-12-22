"""test_cards_config.py - .workflow/workflow.config.json: root detection, refusals, custom paths, approver,
thresholds, purge switch, schema 1 files, schema 2 defaults and the common file. Fake projects only.
Run: python -I -B tests/test_cards_config.py"""
import json
import os
import shutil
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from cardtest import (CONFIG_EXAMPLE, CONFIG_TEAM, CardCase, P, add_ticket, core, main, new_card,  # noqa: E402
                      rf, rj, run, set_cfg, wf, write_gate)

TA = ["send", "001-fake", "--as", "LEAD", "--to", "BUILD", "--phase", "P1"]
DRY = ["001-fake", "--if-safe", "--as", "LEAD", "--dry-run"]
LEGACY = ('{ "schema": 1, "project_name": "demo", "owner_name": "project owner", "approval_name": "chief", '
          '"language": "en", "paths": { "cards": "docs/cards", "process_docs": "docs/process", "lead": "lead", '
          '"tasks": "" }, "protected_paths": ["scripts/process/"], "shared_paths": ["docs/process/"], '
          '"shared_paths_except": [], "gate": { "hosts": ["ps5", "ps7"] }, '
          '"stale": { "sent_minutes": 5, "accepted_hours": 3 } }')


class Config(CardCase):
    def h01(self, w):
        return os.path.isfile(P(w, "docs/cards/001-fake/handoff/H-01.json"))

    def test_missing_unreadable_wrong(self):
        w = self.tree("cfg-missing")
        new_card(w)
        cfg = P(w, ".workflow/workflow.config.json")
        os.remove(cfg)
        r = run("ticket", TA, w)
        self.refused(r, "run the flow installer")
        self.assertFalse(self.h01(w))
        wf(cfg, '{ "schema": 1, "paths": ')
        r = run("ticket", TA, w)
        self.refused(r, "unreadable")
        self.assertIn("run the flow installer", r.out)
        wf(cfg, '{ "schema": 4 }')
        self.refused(run("ticket", TA, w), "schema must be 3")
        for bad in ('{ "schema": 2, "mode": "duo" }', '{ "schema": 2, "zones": { "mode": "copy" } }',
                    '{ "schema": 2, "solo": { "review": "none" } }'):
            wf(cfg, bad)
            r = run("ticket", TA, w)
            self.refused(r, r"REFUSED: \.workflow/workflow\.config\.json: (mode|zones\.mode|solo\.review) must be")
            self.assertFalse(self.h01(w), bad)

    def test_bad_path_and_root_from_cwd(self):
        w = self.tree("cfg-badpath")
        new_card(w)
        set_cfg(w, lambda c: c["paths"].update(cards="../outside"))
        self.refused(run("ticket", TA, w), r"paths\.cards .* plain relative path")
        w = self.tree("cfg-cwd")
        new_card(w)
        r = run("ticket", TA, None, cwd=P(w, "docs/cards"))
        self.assertEqual(r.exit, 0, r.out)
        self.assertTrue(self.h01(w), "no --root: the root is found from the current folder upward")

    def test_custom_paths(self):
        w = self.tree("cfg-paths")
        new_card(w)
        os.makedirs(P(w, "work"))
        shutil.move(P(w, "docs/cards"), P(w, "work/cards"))
        shutil.move(P(w, "docs/process"), P(w, "work/proc"))
        set_cfg(w, lambda c: c["paths"].update(cards="work/cards", process_docs="work/proc"))
        r = run("ticket", TA, w)
        self.assertEqual(r.exit, 0, r.out)
        self.assertTrue(os.path.isfile(P(w, "work/cards/001-fake/handoff/H-01.json")))
        self.assertIn("Card: work/cards/001-fake/CARD.md", r.out)
        self.assertTrue(os.path.isfile(P(w, "work/proc/PROGRESS.md")))
        # custom paths.lead: the steplog alias map reads <lead>/board.md
        w = self.tree("cfg-lead")
        set_cfg(w, lambda c: c["paths"].update(lead="team/lead", process_log="logs/proc"))
        wf(P(w, "team/lead/board.md"), "# board\n\n| Task | What |\n|---|---|\n| T-20260105-07 | card `077-from-board` |\n")
        r = run("steplog", ["start", "077-from-board", "--step", "BUILD", "--as", "Dev"], w)
        self.assertEqual(r.exit, 0, r.out)
        self.assertIn("T-20260105-07", r.out)
        self.assertEqual(len([n for n in os.listdir(P(w, "logs/proc/steps")) if n.endswith(".jsonl")]), 1)

    def test_approver(self):
        t = self.release_tree("cfg-appr", decisions=('boss 09/11 09:40: "ok, build and install it" -> approves '
                                                     'scripts/process/',))
        set_cfg(t.w, lambda c: c.update(approver="boss"))
        write_gate(t.w, t.digest)                 # the approver is a release rule (policy_sha256): gate again
        r = run("release", DRY, t.w)
        self.assertEqual(r.exit, 0, r.out)
        self.assertIn("DRY RUN: all checks pass", r.out)
        t = self.release_tree("cfg-appr-old", decisions=('admin 09/11 09:40: "ok, build and install it" -> approves '
                                                         'scripts/process/',))
        self.refused(run("release", DRY, t.w), "no Decisions line with the owner's quoted sentence")
        t = self.release_tree("cfg-appr-bad")
        set_cfg(t.w, lambda c: c.update(approver="two words"))
        self.refused(run("release", DRY, t.w), "approver .* one word")

    def test_stale_thresholds(self):
        w = self.tree("cfg-stale")
        new_card(w)
        add_ticket(w, "001-fake", 1, "LEAD", "BUILD", "P1", "SENT", "", ["2026-11-09T14:50|LEAD|SENT|go"])
        r = run("stale", ["--now", "2026-11-09T15:00"], w)
        self.assertEqual(r.exit, 0, r.out)
        self.assertNotIn("STALE 001-fake", r.out, "default 30 min: SENT 10 min ago is not stale")
        set_cfg(w, lambda c: c["team"]["stale"].update(sent_minutes=5))
        self.assertIn("STALE 001-fake", run("stale", ["--now", "2026-11-09T15:00"], w).out)

    def test_purge_switch(self):
        w = self.tree("cfg-purge")
        set_cfg(w, lambda c: c["team"]["steplog"].update(purge_enabled=False))
        self.refused(run("steplog", ["purge", "--as", "Dev", "--dry-run"], w), "purge is off")
        set_cfg(w, lambda c: c["team"]["steplog"].update(purge_enabled=True, purge_days=3))
        r = run("steplog", ["purge", "--as", "Dev", "--dry-run"], w)
        self.assertEqual(r.exit, 0, r.out)
        self.assertIn("purge --days 3 ", r.out)
        r = run("steplog", ["purge", "--as", "Dev", "--dry-run"], self.tree("cfg-purge-ex"))
        self.assertIn("purge --days 90 ", r.out, "steplog.purge_days of the team keys")
        set_cfg(w, lambda c: c["team"]["steplog"].pop("purge_days"))
        self.assertIn("purge --days 90 ", run("steplog", ["purge", "--as", "Dev", "--dry-run"], w).out)

    def test_session_map_from_config(self):
        w = self.tree("cfg-map")
        new_card(w)
        wf(P(w, ".workflow/sessions.local.json"), '{ "BUILD": { "title": "Dev main", "id": "dev-42" } }')
        r = run("ticket", TA, w)
        self.assertEqual(r.exit, 0, r.out)
        self.assertIn("Ring (local map, not stored): Dev main dev-42", r.out)

    def test_schema_1(self):
        # no mode / zones / approver keys: mode team, task-folder zones, paths.scripts scripts/process, approval_name,
        # top-level stale / shared_paths / protected_paths
        t = self.release_tree("cfg-legacy", decisions=('chief 09/11 09:40: "ok, build and install it" -> approves '
                                                       'scripts/process/',))
        wf(P(t.w, ".workflow/workflow.config.json"), LEGACY)
        write_gate(t.w, t.digest)
        r = run("release", DRY, t.w)
        self.assertEqual(r.exit, 0, r.out)
        self.assertIn("DRY RUN: all checks pass", r.out)
        r = run("release", ["001-fake", "--if-safe", "--as", "SOLO", "--dry-run"], t.w)
        self.refused(r, "release is LEAD only")
        p = core.Project(t.w)
        self.assertEqual(p.rel("scripts"), "scripts/process")
        # a PowerShell test under scripts/process without '#Requires -Version 7' needs ps5 + ps7: a python-only run
        # is PARTIAL (no PowerShell needed for that)
        wf(os.path.join(t.z2, "tests", "old.Tests.ps1"), "exit 0")
        r = run("gate", ["001-fake", "--hosts", "python"], t.w)
        self.assertEqual(r.exit, 1, r.out)
        self.assertIn("gate: PARTIAL", r.out)
        self.assertRegex(r.out, r"old\.Tests\.ps1 on ps5")
        w = self.tree("cfg-legacy-stale")
        new_card(w)
        wf(P(w, ".workflow/workflow.config.json"), LEGACY)
        add_ticket(w, "001-fake", 1, "LEAD", "BUILD", "P1", "SENT", "", ["2026-11-09T14:50|LEAD|SENT|go"])
        self.assertIn("STALE 001-fake", run("stale", ["--now", "2026-11-09T15:00"], w).out)
        wf(P(w, ".workflow/workflow.config.json"), LEGACY.replace('"approval_name": "chief", ', '')
           .replace('"owner_name": "project owner"', '"owner_name": "lee"'))
        self.assertEqual(core.Project(w).approver(), "lee", "a one-word owner_name is the approver")
        wf(P(w, ".workflow/workflow.config.json"), LEGACY.replace('"approval_name": "chief", ', ''))
        self.assertEqual(core.Project(w).approver(), "owner", "owner_name with a space is not used")

    def test_schema_2_defaults_and_common_file(self):
        w = self.tree("cfg-min")
        wf(P(w, ".workflow/workflow.config.json"), '{ "schema": 2 }')
        p = core.Project(w)
        self.assertEqual((p.mode(), p.zones_mode(), p.rel("scripts"), p.rel("process_log"), p.approver()),
                         ("solo", "in-place", ".workflow/scripts", ".workflow/log", "owner"))
        wf(P(w, ".qkit.json"), '{ "mode": "team", "approver": "pat" }')
        p = core.Project(w)
        self.assertEqual((p.mode(), p.approver()), ("multi", "pat"), "the old value team is read as multi")
        self.assertIn("schema 2", p.old_schema_hint())
        wf(P(w, ".workflow/workflow.config.json"), '{ "schema": 2, "mode": "solo", "approver": "kim" }')
        p = core.Project(w)
        self.assertEqual((p.mode(), p.approver()), ("solo", "kim"), "the project config wins over the common file")
        wf(P(w, ".qkit.json"), '{ "mode": ')
        self.assertEqual(core.Project(w).mode(), "solo", "an unreadable common file is ignored")

    def test_example_as_shipped(self):
        from cardflow import gate
        w = self.tree("cfg-example", solo=True)
        p = core.Project(w)
        ex = rf(CONFIG_EXAMPLE)
        self.assertEqual((p.mode(), p.zones_mode()), ("solo", "in-place"))
        self.assertEqual(gate.gate_tests(p), [])
        self.assertEqual(gate.gate_hosts(p), ["python"])
        self.assertTrue(p.protected(".workflow/scripts/flow.py"))
        self.assertTrue(p.protected(".workflow/scripts/cardflow/gate.py"))
        self.assertTrue(p.protected("CLAUDE.md"))
        for f in (CONFIG_EXAMPLE, CONFIG_TEAM):
            with open(f, "rb") as handle:
                self.assertFalse(any(b > 127 for b in handle.read()), "%s is ASCII only" % f)
        self.assertNotIn('"team"', ex)
        self.assertIsNone(p.get("roles"))
        self.assertEqual(p.old_schema_hint(), "", "the example is schema 3")
        # schema 3: shared_paths at the top level of the example (DESIGN 2.1 Bang 4)
        self.assertTrue(p.shared("docs/process/ROLES.md"))
        self.assertFalse(p.shared("docs/process/STATUS.md"))
        self.assertTrue(p.shared("CLAUDE.md"))
        self.assertEqual(p.number("stale", "sent_minutes", 30), 30)
        team = rj(CONFIG_TEAM)
        set_cfg(w, lambda c: c.update(mode="team", team=team["team"]))
        p = core.Project(w)
        self.assertEqual(p.mode(), "multi")
        self.assertEqual(p.number("stale", "sent_minutes", 1), 30)
        self.assertTrue(p.shared("docs/process/ROLES.md"))
        self.assertFalse(p.shared("docs/process/STATUS.md"))
        self.assertIn(".workflow/workflow.config.json", json.loads(ex)["protected_paths"])


if __name__ == "__main__":
    main()
