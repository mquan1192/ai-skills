"""test_cards_release.py - release: only --if-safe, LEAD only (mode team), every refusal leaves the project untouched,
dry run = same reasons, happy path, the approver's lines, the review waiver, OUTDATED closes.
Run: python -I -B tests/test_cards_release.py"""
import datetime
import os
import re
import shutil
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from cardtest import (ARROW, DASH, TEST_OK, CardCase, P, add_ticket, cli, digest, main, new_card, reasons,  # noqa: E402
                      rf, rj, run, set_cfg, sha, tree_hash, wf, write_gate)
from flowtest import make_dir_link  # noqa: E402

RS = ["001-fake", "--if-safe", "--as", "LEAD"]
DRY = RS + ["--dry-run"]
WL = 'owner 16/11 10:00: "ok, release without review" -> waives review'
AT = (datetime.datetime.now() - datetime.timedelta(minutes=5)).strftime("%Y-%m-%dT%H:%M")


class Release(CardCase):
    def refused_unchanged(self, w, pattern, args=RS):
        h0 = tree_hash(w)
        r = run("release", args, w)
        self.assertEqual(r.exit, 1, r.out)
        self.assertIn("REFUSED", r.out)
        self.assertRegex(r.out, pattern)
        self.assertEqual(tree_hash(w), h0, "a refusal writes nothing")
        return r

    def safe(self, w, extra=""):
        r = run("release", DRY, w)
        self.assertEqual(r.exit, 0, r.out)
        self.assertIn("DRY RUN: all checks pass", r.out)
        if extra:
            self.assertIn(extra, r.out)
        return r

    # ---------------------------------------------------------------- options and basic refusals

    def test_options_cannot_skip_a_check(self):
        parser = cli.build_parser()
        sub = next(a for a in parser._actions if a.dest == "command").choices["release"]
        dests = sorted(a.dest for a in sub._actions if a.dest != "help")
        self.assertEqual(dests, ["as_", "card", "dry_run", "if_safe", "root"], "no --force / --skip-* option")
        t = self.release_tree("rel-flags")
        self.refused_unchanged(t.w, "no release without --if-safe", ["001-fake", "--as", "LEAD"])
        self.refused_unchanged(t.w, "logged, not proven", ["001-fake", "--if-safe", "--as", "BUILD"])
        self.refused_unchanged(t.w, "unrecognized arguments", RS + ["--force"])

    def test_review_state(self):
        t = self.release_tree("rel-norev")
        add_ticket(t.w, "001-fake", 2, "BUILD", "REVIEW", "REVIEW", "ACCEPTED", t.digest)
        self.refused_unchanged(t.w, "no REVIEW ticket DONE")
        t = self.release_tree("rel-ng", verdict="NG")
        self.refused_unchanged(t.w, "verdict is 'FAIL'")
        t = self.release_tree("rel-old")
        wf(os.path.join(t.z2, "a.py"), "print(3)\n")
        write_gate(t.w, digest(t.w))
        self.refused_unchanged(t.w, "files changed after review")

    def test_gate_receipt(self):
        t = self.release_tree("rel-nogate", no_gate=True)
        self.refused_unchanged(t.w, "gate receipt missing")
        t = self.release_tree("rel-stale")
        write_gate(t.w, "0" * 64)
        self.refused_unchanged(t.w, "gate receipt OUTDATED")
        t = self.release_tree("rel-gfail")
        write_gate(t.w, t.digest, "FAIL")
        self.refused_unchanged(t.w, "gate result is 'FAIL'")
        t = self.release_tree("rel-partial")
        write_gate(t.w, t.digest, "PARTIAL")
        self.refused_unchanged(t.w, "gate result is 'PARTIAL'")
        t = self.release_tree("rel-nopy")
        write_gate(t.w, t.digest, python=False)
        self.refused_unchanged(t.w, r"gate receipt has no python PASS for .*test_ok\.py")

    def test_powershell_test_hosts_in_the_receipt(self):
        # gate.hosts ps5 + ps7: a *.Tests.ps1 under paths.scripts that declares '#Requires -Version 7' needs a ps7
        # PASS only; the same line in a test OUTSIDE paths.scripts still needs ps5 (red-proof partner)
        t = self.release_tree("rel-ps7only", no_gate=True)
        set_cfg(t.w, lambda c: c["gate"].update(hosts=["ps5", "ps7"]))
        wf(os.path.join(t.z2, "tests", "p.Tests.ps1"), "#Requires -Version 7\nexit 0\n")
        dg = digest(t.w)
        add_ticket(t.w, "001-fake", 2, "BUILD", "REVIEW", "REVIEW", "DONE", dg)
        write_gate(t.w, dg, ps_hosts=("ps7",))
        self.safe(t.w)
        wf(os.path.join(t.z1, "tests", "x.Tests.ps1"), "#Requires -Version 7\nexit 0\n")
        dg = digest(t.w)
        add_ticket(t.w, "001-fake", 2, "BUILD", "REVIEW", "REVIEW", "DONE", dg)
        write_gate(t.w, dg, ps_hosts=("ps7",))
        self.refused_unchanged(t.w, r"gate receipt has no ps5 PASS for .*tools/fake/tests/x\.Tests\.ps1")
        write_gate(t.w, dg, ps_hosts=("ps5", "ps7"))
        self.safe(t.w)

    def test_old_card_states_and_misnamed_ticket(self):
        for old, new in (("MERGED", "RELEASED"), ("CLOSED", "CANCELLED")):
            t = self.release_tree("rel-old-" + old.lower())
            cm = os.path.join(t.card, "CARD.md")
            wf(cm, re.sub(r"(?m)^state:[ \t]*[A-Za-z_\-]+", "state: " + old, rf(cm)))
            self.refused_unchanged(t.w, "card is " + new)
        t = self.release_tree("rel-misnamed")
        wf(os.path.join(t.card, "handoff", "H-3.json"),
           '{ "card": "001-fake", "n": 3, "from": "REVIEW", "to": "BUILD", "phase": "FIXES", "manifest_digest": "", '
           '"state": "SENT", "agent": "x", "history": [ { "at": "2026-11-09T09:00", "by": "REVIEW", "state": "SENT", '
           '"note": "x" } ] }')
        self.refused_unchanged(t.w, r"handoff/H-3\.json is not a ticket name")

    # ---------------------------------------------------------------- protected paths

    def protected_tree(self, tag, zone, files):
        w = self.tree(tag)
        cd = new_card(w, "001-fake", (zone,))
        wf(os.path.join(cd, "baseline.manifest"), "")
        for rel, text in files:
            wf(os.path.join(P(w, zone), *rel.split("/")), text)
        dg = digest(w)
        add_ticket(w, "001-fake", 1, "LEAD", "BUILD", "P1", "DONE")
        add_ticket(w, "001-fake", 2, "BUILD", "REVIEW", "REVIEW", "DONE", dg)
        write_gate(w, dg)
        return w

    def test_protected_paths(self):
        w = self.protected_tree("rel-workflows", "2026-11/09_01-fake-task/out/.github/workflows",
                                (("ci.yml", "on: push"), ("t/test_ok.py", TEST_OK)))
        self.refused_unchanged(w, r"not in protected_paths: \.github/workflows/ci\.yml")
        w = self.protected_tree("rel-claude", "2026-11/09_01-fake-task/out/.Claude/skills/x",
                                (("SKILL.md", "x"), ("t/test_ok.py", TEST_OK)))
        self.refused_unchanged(w, r"not in protected_paths: \.Claude/skills/x/SKILL\.md")
        t = self.release_tree("rel-notlisted", protected=())
        self.refused_unchanged(t.w, r"not in protected_paths: scripts/process/a\.py")
        for tag, decision in (("rel-nosentence", "2026-11-09 LEAD: scripts/process/ is the install target"),
                              ("rel-notapproved", '2026-11-09 owner has NOT approved "install later" for scripts/process/'),
                              ("rel-otherpath", 'owner 09/11 09:40: "ok, build and install it" -> approves scripts/other/'),
                              ("rel-trailing", 'owner 09/11 09:40: "ok, build and install it" -> approves '
                                               'scripts/process/ but not yet'),
                              ("rel-short", 'owner 09/11 09:40: "ok" -> approves scripts/process/'),
                              ("rel-other-name", 'boss 09/11 09:40: "ok, build and install it" -> approves '
                                                 'scripts/process/')):
            t = self.release_tree(tag, decisions=(decision,))
            self.refused_unchanged(t.w, "no Decisions line with the owner's quoted sentence")
        uq = "owner 09/11 09:40: “duoc, cai dat di” → approves tools/fake/, scripts/process/"
        self.safe(self.release_tree("rel-unicode", decisions=(uq,)).w)
        t = self.release_tree("rel-case", protected=("Scripts/Process/",),
                              decisions=('owner 09/11 09:40: "ok, go ahead" -> approves SCRIPTS\\PROCESS\\',))
        self.safe(t.w)

    def test_protected_file_moved_out(self):
        t = self.release_tree("rel-moved", protected=())
        os.remove(os.path.join(t.z2, "a.py"))
        wf(P(t.w, "scripts/process/guard.py"), "guard")
        wf(os.path.join(t.card, "baseline.manifest"), "%s  scripts/process/guard.py\n" % sha("guard"))
        wf(os.path.join(t.z1, "guard.py"), "guard")                 # moved out of scripts/process/ into tools/fake/
        shutil.rmtree(os.path.join(t.z2, "tests"))
        wf(os.path.join(t.z1, "tests", "test_ok.py"), TEST_OK)
        dg = digest(t.w)
        add_ticket(t.w, "001-fake", 2, "BUILD", "REVIEW", "REVIEW", "DONE", dg)
        write_gate(t.w, dg)
        self.refused_unchanged(t.w, r"scripts/process/guard\.py \(removed\)")

    def test_link_drift_open_ticket(self):
        t = self.release_tree("rel-junction")
        os.makedirs(P(t.w, ".claude/skills"))
        if make_dir_link(os.path.join(t.z1, "j"), P(t.w, ".claude/skills")):
            self.refused_unchanged(t.w, "junction / symlink")
        t = self.release_tree("rel-drift")
        wf(P(t.w, "tools/fake/sneaky.txt"), "added by someone else")
        self.refused_unchanged(t.w, "live target changed since baseline")
        t = self.release_tree("rel-open")
        add_ticket(t.w, "001-fake", 3, "REVIEW", "BUILD", "FIXES", "SENT")
        self.refused_unchanged(t.w, "H-03 is open with BUILD")

    def test_dry_run_gives_the_same_reasons(self):
        t = self.release_tree("rel-same", protected=(), no_gate=True)
        h0 = tree_hash(t.w)
        rd = run("release", DRY, t.w)
        rr = run("release", RS, t.w)
        self.assertEqual(rd.exit, 1, rd.out)
        self.assertEqual(reasons(rd.out), reasons(rr.out))
        self.assertEqual(len(reasons(rd.out)), 3, rd.out)
        self.assertIn("dry run, nothing written", rd.out)
        self.assertEqual(tree_hash(t.w), h0)

    def test_happy_path(self):
        t = self.release_tree("rel-happy")
        add_ticket(t.w, "001-fake", 3, "REVIEW", "LEAD", "RELEASE", "ACCEPTED")
        h0 = tree_hash(t.w)
        rd = self.safe(t.w)
        self.assertEqual(tree_hash(t.w), h0, "a dry run writes nothing")
        self.assertIn("release --if-safe 001-fake (DRY RUN)", rd.out)
        r = run("release", RS, t.w)
        card = rf(os.path.join(t.card, "CARD.md"))
        t3 = rj(os.path.join(t.card, "handoff", "H-03.json"))
        log = rf(os.path.join(t.card, "log.md"))
        self.assertEqual(r.exit, 0, r.out)
        self.assertRegex(card, "(?m)^state: RELEASED$")
        self.assertRegex(card, r"(?ms)## State log\n- 09/11 09:00 DRAFT - LEAD\n- \d\d/\d\d \d{2}:\d{2} BUILDING %s "
                               r"RELEASED %s LEAD \(release --if-safe, manifest %s; --as LEAD logged, not proven\)\n\n## NEXT"
                         % (ARROW, DASH, t.digest[:12]))
        self.assertEqual((t3["state"], t3["history"][-1]["by"]), ("DONE", "LEAD"))
        self.assertRegex(log, r"LEAD . done: release --if-safe \(--as LEAD\) at " + t.digest[:12])
        self.assertIn("install card %s" % "001-fake", r.out)
        self.assertIn(t.digest, r.out)
        self.assertIn("  scripts/process/a.py", r.out)
        self.assertFalse(os.path.exists(P(t.w, "scripts/process")), "nothing copied in mode team")
        self.refused_unchanged(t.w, "card is RELEASED")

    # ---------------------------------------------------------------- the review waiver

    def waiver_tree(self, tag, decisions=(WL,), extra="", protected=(), no_gate=False, live=""):
        w = self.tree(tag)
        if live:
            os.makedirs(P(w, live), exist_ok=True)               # an existing (empty) live folder
        z1 = "2026-11/09_01-fake-task/out/bundle_JP"                # live target bundle_JP/ does not exist
        zones = [z1] + (["2026-11/09_01-fake-task/out/" + extra] if extra else [])
        cd = new_card(w, "001-fake", zones, protected, decisions)
        wf(os.path.join(cd, "baseline.manifest"), "")
        wf(os.path.join(P(w, z1), "report.md"), "deliverable")
        wf(os.path.join(P(w, z1), "tests", "test_ok.py"), TEST_OK)
        if extra:
            wf(os.path.join(P(w, zones[1]), "x.md"), "x")
        dg = digest(w)
        add_ticket(w, "001-fake", 1, "LEAD", "BUILD", "P1", "DONE")
        add_ticket(w, "001-fake", 2, "BUILD", "LEAD", "RELEASE", "ACCEPTED")
        if not no_gate:
            write_gate(w, dg)
        from cardtest import core
        return core.Rec(w=w, digest=dg, card=cd)

    def test_waiver(self):
        t = self.waiver_tree("rel-waive")
        h0 = tree_hash(t.w)
        self.safe(t.w, "review: waived by owner")
        self.assertEqual(tree_hash(t.w), h0)
        r = run("release", RS, t.w)
        card, log = rf(os.path.join(t.card, "CARD.md")), rf(os.path.join(t.card, "log.md"))
        t2 = rj(os.path.join(t.card, "handoff", "H-02.json"))
        self.assertEqual(r.exit, 0, r.out)
        self.assertRegex(card, "(?m)^state: RELEASED$")
        self.assertRegex(card, r"(?m)^- .*RELEASED .*released without review \(waived by owner\)")
        self.assertRegex(log, r"release --if-safe \(--as LEAD\) at \w+; released without review \(waived by owner\)")
        self.assertEqual(t2["state"], "DONE")
        self.assertIn("waived by owner", t2["history"][-1]["note"])
        uw = "owner 16/11 10:00: “khong can review” → waives review"
        self.safe(self.waiver_tree("rel-waive-uni", (uw,)).w, "review: waived by owner")
        for tag, line in (("rel-waive-form", 'owner 16/11 10:00: "ok, release without review" -> waives the review'),
                          ("rel-waive-notime", 'owner: "ok, release without review" -> waives review'),
                          ("rel-waive-lead", 'LEAD 16/11 10:00: "ok, release without review" -> waives review')):
            self.refused_unchanged(self.waiver_tree(tag, (line,)).w, "no REVIEW ticket DONE")

    def test_waiver_limits(self):
        t = self.waiver_tree("rel-waive-prot", extra="scripts/process", protected=("scripts/process/",),
                             decisions=(WL, 'owner 16/11 10:00: "ok, install it" -> approves scripts/process/'))
        self.refused_unchanged(t.w, r"review waiver not allowed: shared / protected or existing path changed "
                                    r"\(scripts/process/x\.md\)")
        t = self.waiver_tree("rel-waive-shared", extra="docs/process/rules")
        self.refused_unchanged(t.w, r"review waiver not allowed: (live target exists in the workspace \(docs/process|"
                                    r"shared / protected or existing path changed \(docs/process/rules/x\.md)")
        for ex, live in (("projects/demo/core/src", "projects/demo"), ("tools/fake", "tools/fake"),
                         ("lead/tasks", "lead"), ("docs/cards/002-other", ""), ("2026-11/09_02-deliv/in", "")):
            t = self.waiver_tree("rel-waive-live-" + ex.split("/")[0], extra=ex, live=live)
            self.refused_unchanged(t.w, r"review waiver not allowed: live target exists in the workspace \(.*"
                                        + re.escape(ex))
        self.safe(self.waiver_tree("rel-waive-two", extra="bundle_EN").w, "review: waived by owner")
        # a recorded review (DONE) is never overridden; PASS at the current digest is used as before
        t = self.waiver_tree("rel-waive-ng")
        add_ticket(t.w, "001-fake", 2, "BUILD", "REVIEW", "REVIEW", "DONE", t.digest, verdict="NG")
        add_ticket(t.w, "001-fake", 3, "REVIEW", "LEAD", "RELEASE", "ACCEPTED")
        self.refused_unchanged(t.w, r"review waiver not allowed: H-02 is a REVIEW ticket DONE \('FAIL'\)")
        t = self.waiver_tree("rel-waive-oldpass")
        add_ticket(t.w, "001-fake", 2, "BUILD", "REVIEW", "REVIEW", "DONE", "1" * 64)
        add_ticket(t.w, "001-fake", 3, "REVIEW", "LEAD", "RELEASE", "ACCEPTED")
        self.refused_unchanged(t.w, r"review waiver not allowed: H-02 is a REVIEW ticket DONE \('PASS'\)")
        t = self.waiver_tree("rel-waive-pass")
        add_ticket(t.w, "001-fake", 2, "BUILD", "REVIEW", "REVIEW", "DONE", t.digest)
        add_ticket(t.w, "001-fake", 3, "REVIEW", "LEAD", "RELEASE", "ACCEPTED")
        r = run("release", RS, t.w)
        card = rf(os.path.join(t.card, "CARD.md"))
        self.assertEqual(r.exit, 0, r.out)
        self.assertRegex(card, "(?m)^state: RELEASED$")
        self.assertNotIn("waived", r.out)
        self.assertNotIn("waived by owner)", card)
        self.refused_unchanged(self.waiver_tree("rel-waive-nogate", no_gate=True).w, "gate receipt missing")
        t = self.waiver_tree("rel-waive-gfail")
        write_gate(t.w, t.digest, "FAIL")
        self.refused_unchanged(t.w, "gate result is 'FAIL'")

    def test_waiver_and_held_review_ticket(self):
        def held(tag, hist, decisions=(WL,)):
            t = self.waiver_tree(tag, decisions)
            os.remove(os.path.join(t.card, "handoff", "H-02.json"))
            add_ticket(t.w, "001-fake", 2, "BUILD", "REVIEW", "REVIEW", "HOLD", t.digest, hist)
            return t
        t = held("rel-waive-hold", ["%s|BUILD|SENT|sent" % AT, "%s|REVIEW|ACCEPTED|ok" % AT,
                                    "%s|REVIEW|HOLD|review waived by owner 16/11" % AT])
        r = run("release", RS, t.w)
        t2 = rj(os.path.join(t.card, "handoff", "H-02.json"))
        self.assertEqual(r.exit, 0, r.out)
        self.assertEqual((t2["state"], t2["history"][-1]["by"]), ("DONE", "LEAD"))
        self.assertIn("waived by owner", t2["history"][-1]["note"])
        t = held("rel-waive-intake", ["%s|BUILD|SENT|sent" % AT, "%s|REVIEW|HOLD|review waived by owner" % AT])
        r = run("intake", ["001-fake"], t.w)
        self.assertIn("Next: LEAD: release 001-fake --if-safe --as LEAD (review waived by owner)", r.out)
        self.assertNotIn("resolve the ON-HOLD", r.out)
        # an older REVIEW FAIL, then the latest REVIEW ticket ON-HOLD "review waived" -> waiver allowed
        t = self.waiver_tree("rel-waive-ng-hold")
        os.remove(os.path.join(t.card, "handoff", "H-02.json"))
        add_ticket(t.w, "001-fake", 2, "BUILD", "REVIEW", "REVIEW", "DONE", "1" * 64, verdict="NG")
        add_ticket(t.w, "001-fake", 3, "REVIEW", "BUILD", "FIXES", "DONE")
        add_ticket(t.w, "001-fake", 4, "BUILD", "REVIEW", "VERIFY", "HOLD", t.digest,
                   ["%s|BUILD|SENT|sent" % AT, "%s|REVIEW|HOLD|review waived by owner" % AT])
        self.safe(t.w, "review: waived by owner")
        # the note must START with "review waived" and be the last history entry
        for tag, hist, state in (
                ("rel-waive-notnote", ["%s|BUILD|SENT|sent" % AT, "%s|REVIEW|HOLD|NOT review waived yet" % AT], "HOLD"),
                ("rel-waive-lastnote", ["%s|BUILD|SENT|sent" % AT, "%s|REVIEW|HOLD|review waived" % AT,
                                        "%s|REVIEW|ACCEPTED|resumed" % AT, "%s|REVIEW|HOLD|waiting" % AT], "HOLD"),
                ("rel-waive-holdx", ["%s|BUILD|SENT|sent" % AT, "%s|REVIEW|HOLD|waiting for the owner" % AT], "HOLD")):
            self.refused_unchanged(held(tag, hist).w, r"H-02 is open with REVIEW \(ON-HOLD\)")
        t = self.waiver_tree("rel-waive-acc")
        os.remove(os.path.join(t.card, "handoff", "H-02.json"))
        add_ticket(t.w, "001-fake", 2, "BUILD", "REVIEW", "REVIEW", "ACCEPTED", t.digest,
                   ["%s|BUILD|SENT|sent" % AT, "%s|REVIEW|ACCEPTED|review waived" % AT])
        self.refused_unchanged(t.w, r"H-02 is open with REVIEW \(ACCEPTED\)")
        t = held("rel-waive-holdnoline", ["%s|BUILD|SENT|sent" % AT, "%s|REVIEW|HOLD|review waived" % AT], ())
        self.refused_unchanged(t.w, r"H-02 is open with REVIEW \(ON-HOLD\)")

    # ---------------------------------------------------------------- OUTDATED closes

    def test_outdated_close_is_no_review(self):
        t = self.release_tree("rel-staleclose", verdict="STALE")
        self.refused_unchanged(t.w, "no REVIEW ticket DONE")
        t = self.waiver_tree("rel-waive-stale")
        add_ticket(t.w, "001-fake", 2, "BUILD", "REVIEW", "REVIEW", "DONE", "0" * 64, verdict="STALE")
        self.safe(t.w, "review: waived by owner")

    def test_freeze_change_outdated_refreeze_release(self):
        t = self.release_tree("rel-refreeze")
        run("ticket", ["send", "001-fake", "--as", "LEAD", "--to", "REVIEW", "--phase", "VERIFY", "--freeze"], t.w)
        run("ticket", ["accept", "001-fake", "--as", "REVIEW"], t.w)
        wf(os.path.join(t.z2, "a.py"), "print(59)\n")
        write_gate(t.w, digest(t.w))
        run("ticket", ["hold", "001-fake", "--as", "REVIEW", "--note", "STALE files changed"], t.w)
        r = run("release", DRY, t.w)
        self.assertEqual(r.exit, 1, r.out)
        self.assertIn("H-03 is open with REVIEW", r.out)
        r1 = run("ticket", ["done", "001-fake", "--as", "REVIEW", "--note", "STALE zone changed after freeze"], t.w)
        r = run("release", DRY, t.w)
        self.assertEqual(r1.exit, 0, r1.out)
        self.assertEqual(r.exit, 1, r.out)
        self.assertIn("files changed after review", r.out)
        self.assertNotRegex(r.out, "verdict is '(STALE|OUTDATED)'")
        r2 = run("ticket", ["send", "001-fake", "--as", "LEAD", "--to", "REVIEW", "--phase", "VERIFY", "--freeze"], t.w)
        run("ticket", ["accept", "001-fake", "--as", "REVIEW"], t.w)
        r3 = run("ticket", ["done", "001-fake", "--as", "REVIEW", "--note", "PASS refrozen"], t.w)
        r = run("release", RS, t.w)
        self.assertEqual((r2.exit, r3.exit, r.exit), (0, 0, 0), r2.out + r3.out + r.out)
        self.assertRegex(rf(os.path.join(t.card, "CARD.md")), "(?m)^state: RELEASED$")


if __name__ == "__main__":
    main()
