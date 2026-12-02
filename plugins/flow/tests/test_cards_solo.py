"""test_cards_solo.py - mode solo: role SOLO, tickets to the own role, in-place zones, independent review
(--agent 'subagent:<model>'), release --as SOLO with every refusal shown red first, release.apply (task-folder
zones), paths.tasks, retro cards. Fake projects only (tree(solo=True) = the example config as shipped).
Run: python -I -B tests/test_cards_solo.py"""
import os
import shutil
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from cardtest import TEST_OK, CardCase, P, add_ticket, digest, main, new_card, rf, rj, run, set_cfg, tree_hash, wf  # noqa: E402

C = "001-fake"
REL = [C, "--if-safe", "--as", "SOLO"]
DRY = REL + ["--dry-run"]


class Solo(CardCase):
    def ticket_json(self, w, n):
        return rj(P(w, "docs/cards/%s/handoff/H-%02d.json" % (C, n)))

    def refused_rel(self, w, pattern, args=DRY):
        r = run("release", args, w)
        self.assertEqual(r.exit, 1, r.out)
        self.assertRegex(r.out, pattern)
        return r

    def safe(self, w, extra=""):
        r = run("release", DRY, w)
        self.assertEqual(r.exit, 0, r.out)
        self.assertIn("DRY RUN: all checks pass", r.out)
        if extra:
            self.assertIn(extra, r.out)

    def solo_card(self, tag, until="review", agent="subagent:test-model", zones=("src/app",), protected=(),
                  decisions=(), files=None):
        """A solo card (in-place zone src/app) made with the real commands, ready up to: build | gate | sent | review."""
        w = self.tree(tag, solo=True)
        new_card(w, C, zones, protected, decisions)
        wf(P(w, "src/app/a.txt"), "v1")
        if "CLAUDE.md" in zones:
            shutil.rmtree(P(w, "CLAUDE.md"))
            wf(P(w, "CLAUDE.md"), "rules v1")                      # a one-file zone
        run("manifest", [C, "--baseline", "--as", "SOLO"], w)
        wf(P(w, "src/app/a.txt"), "v2")
        wf(P(w, "src/app/b.txt"), "new")
        wf(P(w, "src/app/tests/test_ok.py"), TEST_OK)
        if files:
            files(w)
        if until == "build":
            return w
        run("gate", [C, "--as", "SOLO"], w)
        if until == "gate":
            return w
        run("ticket", ["send", C, "--as", "SOLO", "--to", "REVIEW", "--phase", "REVIEW"], w)
        if until == "sent":
            return w
        run("ticket", ["accept", C, "--as", "SOLO"], w)
        run("ticket", ["done", C, "--as", "SOLO", "--agent", agent, "--note", "PASS no findings"], w)
        return w

    # ---------------------------------------------------------------- A: the whole flow

    def test_whole_solo_flow(self):
        w = self.tree("solo-flow", solo=True)
        cd = new_card(w, C, ("src/app",))
        wf(P(w, "src/app/a.txt"), "v1")
        r = run("manifest", [C, "--baseline", "--as", "SOLO"], w)
        bl = [l for l in rf(os.path.join(cd, "baseline.manifest")).split("\n") if l]
        self.assertEqual(r.exit, 0, r.out)
        self.assertEqual(len(bl), 1)
        self.assertRegex(bl[0], r"^[0-9a-f]{64}  src/app/a\.txt$")
        wb = self.tree("solo-base-build", solo=True)
        new_card(wb, C, ("src/app",))
        r = run("manifest", [C, "--baseline", "--as", "BUILD"], wb)
        self.assertEqual(r.exit, 1, "--as BUILD in mode solo keeps the turn rule: " + r.out)
        self.assertIn("baseline is written by the turn holder", r.out)
        wf(P(w, "src/app/a.txt"), "v2")
        wf(P(w, "src/app/b.txt"), "new")
        wf(P(w, "src/app/tests/test_ok.py"), TEST_OK)
        wf(P(w, "src/app/__pycache__/x.pyc"), "cache")
        wf(P(w, "src/app/node_modules/dep/index.js"), "dep")
        r = run("manifest", [C], w)
        self.assertEqual(r.exit, 0, r.out)
        self.assertIn("entries: 3 (added 2, changed 1, removed 0)", r.out)
        self.assertRegex(r.out, "src/app . src/app")
        self.assertNotRegex(r.out, "__pycache__|node_modules")
        r = run("checkpoint", [C, "--as", "SOLO", "--done", "baseline", "--doing", "build", "--next", "gate", "--check",
                               "-"], w)
        self.assertEqual(r.exit, 0, r.out)
        self.assertIn("OK: log.md + 1 line", r.out)
        r = run("ticket", ["send", C, "--as", "SOLO", "--to", "SOLO", "--phase", "BUILD", "--note", "build it"], w)
        self.assertEqual(r.exit, 0, r.out)
        self.assertRegex(r.out, r"OK: H-01 written \(SOLO . SOLO, BUILD, SENT")
        self.assertNotRegex(r.out, r"\[TICKET|Ring", "no bell in mode solo")
        r1 = run("ticket", ["accept", C, "--as", "SOLO"], w)
        r2 = run("ticket", ["done", C, "--as", "SOLO", "--note", "built"], w)
        self.assertEqual((r1.exit, r2.exit, self.ticket_json(w, 1)["state"]), (0, 0, "DONE"), r1.out + r2.out)
        self.assertIn("Next: gate %s --as SOLO" % C, run("intake", [C], w).out)
        r = run("gate", [C, "--as", "SOLO"], w)
        g = rj(os.path.join(cd, "receipts", "gate.json"))
        self.assertEqual(r.exit, 0, r.out)
        self.assertEqual((g["by"], len(g["tests"]), g["tests"][0]["host"]), ("SOLO", 1, "python"))
        self.assertRegex(g["tests_sha256"], "^[0-9a-f]{64}$")
        dg = digest(w)
        r = run("ticket", ["send", C, "--as", "SOLO", "--to", "REVIEW", "--phase", "REVIEW"], w)
        self.assertEqual(r.exit, 0, r.out)
        self.assertEqual(self.ticket_json(w, 2)["manifest_digest"], dg)
        self.assertIn("independent read-only sub-agent", r.out)
        self.assertEqual(run("ticket", ["accept", C, "--as", "SOLO"], w).exit, 0)
        r = run("ticket", ["done", C, "--as", "SOLO", "--note", "PASS looks fine"], w)
        self.assertEqual(r.exit, 1, r.out)
        self.assertIn("mode solo: a REVIEW verdict is recorded with --agent 'subagent:<model>'", r.out)
        self.assertEqual(self.ticket_json(w, 2)["state"], "ACCEPTED")
        r = run("ticket", ["done", C, "--as", "SOLO", "--agent", "myself", "--note", "PASS looks fine"], w)
        self.assertEqual(r.exit, 1, r.out)
        self.assertIn("mode solo: a REVIEW verdict", r.out)
        r = run("ticket", ["done", C, "--as", "REVIEW", "--note", "PASS looks fine"], w)
        self.assertEqual(r.exit, 1, "--as REVIEW in mode solo needs the sub-agent too: " + r.out)
        r = run("ticket", ["done", C, "--as", "SOLO", "--agent", "subagent:test-model", "--note", "PASS no findings"], w)
        t2 = self.ticket_json(w, 2)
        self.assertEqual(r.exit, 0, r.out)
        self.assertEqual((t2["state"], t2["history"][-1]["agent"]), ("DONE", "subagent:test-model"))
        self.assertTrue(t2["history"][-1]["note"].startswith("PASS"))
        self.assertIn("logged, not proven", r.out)
        r = run("intake", [C], w)
        self.assertIn("Release dry-run: SAFE", r.out)
        self.assertIn("Next: release %s --if-safe --as SOLO" % C, r.out)
        r = run("release", [C, "--if-safe", "--as", "LEAD"], w)
        self.assertEqual(r.exit, 1, r.out)
        self.assertIn("mode solo: release is --as SOLO", r.out)
        self.assertIn("state: BUILDING", rf(os.path.join(cd, "CARD.md")))
        self.refused_rel(w, "no release without --if-safe", [C, "--as", "SOLO"])
        before = tree_hash(P(w, "src"))
        r = run("release", DRY, w)
        self.assertEqual(r.exit, 0, r.out)
        self.assertIn("review H-02 by subagent:test-model (logged, not proven)", r.out)
        self.assertFalse(os.path.exists(os.path.join(cd, "receipts", "release.json")))
        r = run("release", REL, w)
        card = rf(os.path.join(cd, "CARD.md"))
        rjson = rj(os.path.join(cd, "receipts", "release.json"))
        self.assertEqual(r.exit, 0, r.out)
        self.assertIn("OK: %s RELEASED" % C, r.out)
        self.assertIn("state: RELEASED", card)
        self.assertRegex(card, r"RELEASED . SOLO \(release --if-safe, manifest [0-9a-f]{12}; --as SOLO logged, not proven\)")
        self.assertEqual(tree_hash(P(w, "src")), before, "in-place: nothing copied")
        self.assertEqual((rjson["mode"], rjson["zones_mode"], rjson["applied"], rjson["result"], rjson["manifest_digest"],
                          rjson["review"]), ("solo", "in-place", False, "PASS", dg, "H-02 subagent:test-model"))
        self.assertEqual(list(rjson.keys()), ["card", "manifest_digest", "policy_sha256", "mode", "zones_mode", "review",
                                              "applied", "files", "not_deleted", "result", "by", "at"])
        self.assertIn("in-place zones: nothing to copy", r.out)
        gj = rj(os.path.join(cd, "receipts", "gate.json"))
        self.assertEqual(rjson["policy_sha256"], gj["policy_sha256"])
        self.assertIn("policy " + gj["policy_sha256"][:12], r.out)
        self.refused_rel(w, "card is RELEASED", REL)
        self.assertRegex(rf(P(w, "docs/process/PROGRESS.md")), r"\| %s \| RELEASED \|" % C)

    # ---------------------------------------------------------------- B: release refusals in mode solo

    def test_release_refusals(self):
        w = self.solo_card("solo-nogate")
        os.remove(P(w, "docs/cards/%s/receipts/gate.json" % C))
        self.refused_rel(w, "gate receipt missing")
        run("gate", [C, "--as", "SOLO"], w)
        self.safe(w)
        g = P(w, "docs/cards/%s/receipts/gate.json" % C)
        wf(g, rf(g).replace('"result": "PASS",', '"result": "FAIL",'))
        self.refused_rel(w, "gate result is 'FAIL'")
        w = self.solo_card("solo-outdated")
        wf(P(w, "src/app/b.txt"), "changed after the gate")
        self.refused_rel(w, "gate receipt OUTDATED")
        self.refused_rel(w, r"reviewed manifest [0-9a-f]{12} != current")
        wf(P(w, "src/app/b.txt"), "new")
        self.safe(w)

    def test_independent_review_is_required(self):
        w = self.solo_card("solo-selfreview", "gate")
        dg = digest(w)
        add_ticket(w, C, 1, "SOLO", "REVIEW", "REVIEW", "DONE", dg)
        self.refused_rel(w, "mode solo: no independent review")
        add_ticket(w, C, 1, "SOLO", "REVIEW", "REVIEW", "DONE", dg, verdict_agent="the-same-session")
        self.refused_rel(w, "mode solo: no independent review")
        card = P(w, "docs/cards/%s/CARD.md" % C)
        wf(card, rf(card).replace("## Decisions\n", '## Decisions\n- owner 13/11 16:30: "skip the review" -> waives '
                                                    'review\n'))
        self.refused_rel(w, "review waiver not allowed: H-01 is a REVIEW ticket DONE")
        add_ticket(w, C, 1, "SOLO", "REVIEW", "REVIEW", "DONE", dg, verdict_agent="subagent:test-model")
        self.safe(w)

    def test_waiver_fail_open_protected(self):
        w = self.solo_card("solo-noreview", "gate")
        self.refused_rel(w, "no REVIEW ticket DONE")
        card = P(w, "docs/cards/%s/CARD.md" % C)
        wf(card, rf(card).replace("## Decisions\n", '## Decisions\n- owner 13/11 16:30: "small change, no review" -> '
                                                    'waives review\n'))
        self.safe(w, "review: waived by owner")
        wf(card, rf(card).replace("- owner 13/11 16:30", "- somebody 13/11 16:30"))
        self.refused_rel(w, "no REVIEW ticket DONE")
        w = self.solo_card("solo-fail", "sent")
        run("ticket", ["accept", C, "--as", "SOLO"], w)
        run("ticket", ["done", C, "--as", "SOLO", "--agent", "subagent:test-model", "--note", "FAIL one finding"], w)
        self.refused_rel(w, "REVIEW verdict is 'FAIL'")
        self.assertIn("Next: fix the findings of H-01", run("intake", [C], w).out)
        self.refused_rel(self.solo_card("solo-open", "sent"), "H-01 is open with REVIEW")

        def mk(x):
            wf(P(x, "CLAUDE.md"), "rules v2")
        zones = ("src/app", "CLAUDE.md")
        self.refused_rel(self.solo_card("solo-prot1", zones=zones, files=mk),
                         r"protected path changed but not in protected_paths: CLAUDE\.md")
        self.refused_rel(self.solo_card("solo-prot2", zones=zones, files=mk, protected=("CLAUDE.md",)),
                         r"protected path CLAUDE\.md: no Decisions line with the owner's quoted sentence naming "
                         r"'CLAUDE\.md'")
        approve = 'owner 13/11 16:30: "ok change the rules file" -> approves CLAUDE.md'
        self.safe(self.solo_card("solo-prot3", zones=zones, files=mk, protected=("CLAUDE.md",), decisions=(approve,)))
        w = self.solo_card("solo-prot4", "gate", zones=zones, files=mk, protected=("CLAUDE.md",),
                           decisions=(approve, 'owner 13/11 16:31: "no review" -> waives review'))
        self.refused_rel(w, r"review waiver not allowed: shared / protected path changed \(CLAUDE\.md\)")

    # ---------------------------------------------------------------- C: SOLO in mode team

    def test_solo_in_mode_team(self):
        t = self.release_tree("solo-in-team")
        before = tree_hash(t.w)
        r = run("release", [C, "--if-safe", "--as", "SOLO"], t.w)
        self.assertEqual(r.exit, 1, r.out)
        self.assertIn("release is LEAD only (--as LEAD); --as SOLO is only for mode solo", r.out)
        self.assertEqual(tree_hash(t.w), before)
        self.assertEqual(run("release", [C, "--if-safe", "--as", "LEAD", "--dry-run"], t.w).exit, 0)
        w = self.tree("solo-in-team2")
        new_card(w)
        for cmd, args in (("ticket", ["send", C, "--as", "SOLO", "--to", "BUILD", "--phase", "BUILD"]),
                          ("ticket", ["send", C, "--as", "LEAD", "--to", "SOLO", "--phase", "BUILD"]),
                          ("checkpoint", [C, "--as", "SOLO", "--done", "-", "--doing", "-", "--next", "-", "--check", "-"]),
                          ("manifest", [C, "--baseline", "--as", "SOLO"]),
                          ("gate", [C, "--as", "SOLO"])):
            r = run(cmd, args, w)
            self.assertEqual(r.exit, 1, r.out)
            self.assertIn("SOLO is only for mode solo", r.out, " ".join(args))
        r = run("ticket", ["send", C, "--as", "LEAD", "--to", "LEAD", "--phase", "BUILD"], w)
        self.assertEqual(r.exit, 1, r.out)
        self.assertIn("--to must be another role", r.out)
        self.assertFalse(os.path.exists(P(w, "docs/cards/%s/handoff/H-01.json" % C)))
        w = self.tree("solo-own-role", solo=True)
        new_card(w, C, ("src/app",))
        r = run("ticket", ["send", C, "--as", "LEAD", "--to", "LEAD", "--phase", "BUILD"], w)
        self.assertEqual(r.exit, 0, "mode solo: --to = --as is accepted for any role: " + r.out)
        r = run("ticket", ["accept", C, "--as", "BUILD"], w)
        self.assertEqual(r.exit, 1, r.out)
        self.assertIn("only the receiver (LEAD)", r.out)

    # ---------------------------------------------------------------- D: in-place zones

    def test_in_place_zones(self):
        w = self.tree("solo-zones", solo=True)
        new_card(w, C, ("docs/cards",))
        r = run("manifest", [C, "--baseline", "--as", "SOLO"], w)
        self.assertEqual(r.exit, 1, r.out)
        self.assertIn("overlaps the cards folder 'docs/cards'", r.out)
        new_card(w, "002-up", ("../outside",))
        self.assertIn("plain relative path", run("manifest", ["002-up", "--baseline", "--as", "SOLO"], w).out)
        new_card(w, "003-two", ("src/app", "src/app/sub"))
        self.assertIn("zones overlap", run("manifest", ["003-two", "--baseline", "--as", "SOLO"], w).out)
        new_card(w, "004-ign", ("lib",))
        wf(P(w, "lib/x.txt"), "x")
        wf(P(w, "lib/cache/y.txt"), "y")
        set_cfg(w, lambda c: c["zones"].update(ignore=["cache"]))
        r = run("manifest", ["004-ign", "--baseline", "--as", "SOLO"], w)
        self.assertEqual(r.exit, 0, r.out)
        self.assertIn("1 live target file", r.out)
        set_cfg(w, lambda c: c["zones"].update(ignore=["a/b"]))
        self.assertIn("zones.ignore holds folder names only", run("manifest", ["004-ign"], w).out)
        t = self.release_tree("solo-team-inplace")
        set_cfg(t.w, lambda c: c["zones"].update(mode="in-place"))
        r = run("manifest", [C], t.w)
        self.assertEqual(r.exit, 0, r.out)
        self.assertRegex(r.out, "2026-11/09_01-fake-task/out/tools/fake . 2026-11/09_01-fake-task/out/tools/fake")

    # ---------------------------------------------------------------- E: task-folder zones + release.apply

    def apply_tree(self, tag, apply=True, tasks=""):
        w = self.tree(tag, solo=True)

        def change(c):
            c["zones"]["mode"] = "task-folder"
            c["release"]["apply"] = apply
            c["paths"]["tasks"] = tasks
        set_cfg(w, change)
        z = (tasks + "/" if tasks else "") + "2026-11/09_01-fake-task/out/tools/fake"
        cd = new_card(w, C, (z,))
        wf(P(w, "tools/fake/keep.txt"), "keep v1")
        wf(P(w, "tools/fake/old.txt"), "old")
        run("manifest", [C, "--baseline", "--as", "SOLO"], w)
        wf(P(w, z + "/keep.txt"), "keep v2")
        wf(P(w, z + "/sub/new.txt"), "new file")
        wf(P(w, z + "/tests/test_ok.py"), TEST_OK)
        run("gate", [C, "--as", "SOLO"], w)
        run("ticket", ["send", C, "--as", "SOLO", "--to", "REVIEW", "--phase", "REVIEW"], w)
        run("ticket", ["accept", C, "--as", "SOLO"], w)
        run("ticket", ["done", C, "--as", "SOLO", "--agent", "subagent:test-model", "--note", "PASS"], w)
        from cardtest import core
        return core.Rec(w=w, zone=P(w, z), card=cd)

    def test_release_apply(self):
        a = self.apply_tree("solo-apply")
        r = run("release", DRY, a.w)
        self.assertEqual(r.exit, 0, r.out)
        self.assertIn("A real run copies 3 file(s)", r.out)
        self.assertEqual(rf(P(a.w, "tools/fake/keep.txt")), "keep v1")
        r = run("release", REL, a.w)
        rjson = rj(os.path.join(a.card, "receipts", "release.json"))
        self.assertEqual(r.exit, 0, r.out)
        for f in ("keep.txt", "sub/new.txt", "tests/test_ok.py"):
            self.assertEqual(rf(P(a.w, "tools/fake/" + f)), rf(os.path.join(a.zone, *f.split("/"))))
        self.assertIn("applied: 3 file(s) copied", r.out)
        self.assertTrue(rjson["applied"])
        self.assertEqual(rjson["result"], "PASS")
        self.assertEqual(len(rjson["files"]), 3)
        self.assertTrue(all(f["result"] == "OK" and len(f["sha256"]) == 64 for f in rjson["files"]))
        self.assertTrue(os.path.isfile(P(a.w, "tools/fake/old.txt")), "apply never deletes")
        self.assertIn("not deleted (removed in the manifest; delete by hand if intended): tools/fake/old.txt", r.out)
        self.assertRegex(rf(os.path.join(a.card, "receipts", "release.json")), r'"not_deleted": \[\s+"tools/fake/old\.txt"')
        # RED PROOF: a copy that cannot be verified stops the release (the target path of new.txt is a folder)
        a = self.apply_tree("solo-apply-bad")
        os.makedirs(P(a.w, "tools/fake/sub/new.txt"))
        r = run("release", REL, a.w)
        rjson = rj(os.path.join(a.card, "receipts", "release.json"))
        self.assertEqual(r.exit, 1, r.out)
        self.assertIn("ERROR: release stopped", r.out)
        self.assertIn("state: BUILDING", rf(os.path.join(a.card, "CARD.md")))
        self.assertEqual(rjson["result"], "FAIL")
        self.assertEqual(len([f for f in rjson["files"] if f["result"] == "MISMATCH"]), 1)
        os.rmdir(P(a.w, "tools/fake/sub/new.txt"))
        r = run("release", REL, a.w)
        self.assertEqual(r.exit, 0, "a stopped release can be run again once the cause is fixed: " + r.out)
        self.assertIn("state: RELEASED", rf(os.path.join(a.card, "CARD.md")))
        self.assertEqual(rj(os.path.join(a.card, "receipts", "release.json"))["result"], "PASS")
        self.assertEqual(rf(P(a.w, "tools/fake/sub/new.txt")), "new file")
        a = self.apply_tree("solo-apply-drift")
        wf(P(a.w, "tools/fake/keep.txt"), "edited by someone else")
        self.refused_rel(a.w, r"live target changed since baseline\.manifest \(tools/fake/keep\.txt\)", REL)
        self.assertEqual(rf(P(a.w, "tools/fake/keep.txt")), "edited by someone else")
        a = self.apply_tree("solo-apply-off", apply=False)
        r = run("release", REL, a.w)
        self.assertEqual(r.exit, 0, r.out)
        self.assertEqual(rf(P(a.w, "tools/fake/keep.txt")), "keep v1")
        self.assertFalse(os.path.exists(P(a.w, "tools/fake/sub/new.txt")))
        self.assertIn("release.apply is false: nothing copied", r.out)
        a = self.apply_tree("solo-tasks", tasks="work/tasks")
        r = run("release", REL, a.w)
        self.assertEqual(r.exit, 0, r.out)
        self.assertEqual(rf(P(a.w, "tools/fake/keep.txt")), "keep v2")
        w = self.tree("solo-tasks-bad", solo=True)
        set_cfg(w, lambda c: (c["zones"].update(mode="task-folder"), c["paths"].update(tasks="work/tasks")))
        new_card(w, C, ("2026-11/09_01-fake-task/out/tools/fake",))
        r = run("manifest", [C, "--baseline", "--as", "SOLO"], w)
        self.assertEqual(r.exit, 1, r.out)
        self.assertIn("must be work/tasks/<YYYY-MM>/<DD_NN-task>/out/<target path>", r.out)

    # ---------------------------------------------------------------- F: card names

    def test_card_names(self):
        w = self.tree("solo-retro", solo=True)
        new_card(w, "retro-2031-W07", ("src/app",))
        r = run("ticket", ["send", "retro-2031-W07", "--as", "SOLO", "--to", "SOLO", "--phase", "RETRO"], w)
        self.assertEqual(r.exit, 0, r.out)
        self.assertTrue(os.path.isfile(P(w, "docs/cards/retro-2031-W07/handoff/H-01.json")))
        run("board", [], w)
        self.assertIn("| retro-2031-W07 |", rf(P(w, "docs/process/PROGRESS.md")))
        for bad in ("retro-2031-07", "retro-31-W07", "Retro", "12-short"):
            r = run("intake", [bad], w)
            self.assertEqual(r.exit, 1, r.out)
            self.assertIn("is not NNN-slug (or retro-YYYY-Www)", r.out)


if __name__ == "__main__":
    main()
