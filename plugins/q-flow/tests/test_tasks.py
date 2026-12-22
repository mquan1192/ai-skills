"""test_tasks.py - the task protocol of mode multi (cardflow/tasks.py, flow.py task ...): new, claim (atomic between
two processes; red proof by a mutated copy without the lock), write-set overlap, one task per worker, lease and
takeover, fencing token, stop / cancel, done with receipt and choices, status files, tier, two copies of a project
(cloud branches), abandoned lock, and preload on a schema 2 and a schema 3 config.
Run: python -I -B tests/test_tasks.py"""
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from cardtest import SCRIPTS, CardCase, P, main, rf, rj, run, set_cfg, wf  # noqa: E402

T0 = "2026-12-18T03:00:00Z"
T1 = "2026-12-18T04:00:00Z"          # 60 min later: still inside the 120 min lease
T3 = "2026-12-18T06:00:01Z"          # lease of a claim at T0 is over
T9 = "2026-12-28T03:00:00Z"          # 10 days later
TMP_PREFIX = "qk-tasks-"
FLOW = os.path.join(SCRIPTS, "flow.py")


def token(out):
    m = re.search(r"TOKEN ([0-9a-f]{32})", out)
    return m.group(1) if m else "(no token: %s)" % out.strip()


class Tasks(CardCase):
    def multi(self, tag="tasks"):
        w = self.tree(tag, solo=True)
        set_cfg(w, lambda c: c.update(mode="multi"))
        return w

    def new(self, w, tid="T1", ws=("src/a",), *extra):
        args = ["new", tid, "--title", "task " + tid, "--done-when", "tests pass", "--now", T0]
        for x in ws:
            args += ["--write-set", x]
        r = run("task", args + list(extra), w)
        self.assertEqual(r.exit, 0, r.out)
        return r

    def claim(self, w, tid="T1", worker="w1", now=T0, code=0, *extra):
        r = run("task", ["claim", tid, "--worker", worker, "--context", "1000", "--now", now] + list(extra), w)
        self.assertEqual(r.exit, code, r.out)
        return r

    def tdir(self, w, tid="T1"):
        return P(w, ".workflow/tasks/" + tid)

    # ---------------------------------------------------------------- new

    def test_new_fields_and_refusals(self):
        w = self.multi("new")
        r = run("task", ["new", "T1", "--title", "x"], w)
        self.refused(r, "missing --write-set, --done-when")
        self.refused(run("task", ["new", "bad id", "--title", "x", "--write-set", "a", "--done-when", "d"], w),
                     "must be letters")
        self.refused(run("task", ["new", "T1", "--title", "x", "--write-set", "src/*.py", "--done-when", "d"], w),
                     "no wildcards")
        self.refused(run("task", ["new", "T1", "--title", "x", "--write-set", "../up", "--done-when", "d"], w),
                     "plain path")
        wf(P(w, "in/spec.md"), "spec\n")
        self.refused(run("task", ["new", "T1", "--title", "x", "--write-set", "a", "--done-when", "d", "--input",
                                  "in/spec.md@" + "0" * 64], w), "SHA-256 differs")
        self.refused(run("task", ["new", "T1", "--title", "x", "--write-set", "a", "--done-when", "d", "--input",
                                  "in/spec.md"], w), "<path>@<sha256 or version>")
        self.assertFalse(os.path.exists(self.tdir(w)), "nothing written on a refusal")
        import hashlib
        sha = hashlib.sha256(b"spec\n").hexdigest()
        self.new(w, "T1", ("src/a/", "./docs\\b"), "--input", "in/spec.md@" + sha, "--input", "kb/x.md@v2",
                 "--label", "scan", "--check-level", "light", "--spec-complete", "--auto-check", "--card", "001-fake")
        meta = rj(P(self.tdir(w), "TASK.json"))
        self.assertEqual(meta["write_set"], ["src/a", "./docs/b"])
        self.assertEqual(meta["inputs"], [{"path": "in/spec.md", "sha256": sha}, {"path": "kb/x.md", "version": "v2"}])
        self.assertEqual((meta["check_level"], meta["created_at"], meta["card"]), ("light", T0, "001-fake"))
        self.assertEqual(meta["tier_inputs"], {"spec_complete": True, "auto_check": True, "reversible": True,
                                               "design_open": False, "failed_rounds": 0})
        self.refused(run("task", ["new", "T1", "--title", "x", "--write-set", "a", "--done-when", "d"], w),
                     "exists already")
        r = run("task", ["tier", "T1"], w)
        self.assertEqual(r.exit, 0, r.out)
        self.assertIn("tier haiku - effort low", r.out)
        self.assertIn("rule 4", r.out)

    # ---------------------------------------------------------------- claim

    def test_claim_overlap_worker_limit_context(self):
        w = self.multi("claim")
        self.new(w, "T1", ("src/a",))
        self.new(w, "T2", ("SRC/A/deep/file.py",))
        self.new(w, "T3", ("src/ab",))
        self.new(w, "T4", ("docs",))
        r = self.claim(w, "T1", "w1")
        tok = token(r.out)
        self.assertEqual(len(tok), 32, r.out)
        claim = rj(P(self.tdir(w), "CLAIM.json"))
        self.assertEqual((claim["worker"], claim["claim_token"], claim["lease_until"]), ("w1", tok,
                                                                                          "2026-12-18T05:00:00Z"))
        self.refused(self.claim(w, "T1", "w2", T0, 1), "is CLAIMED")
        if os.name == "nt":
            self.refused(self.claim(w, "T2", "w2", T0, 1), "overlaps")
        self.claim(w, "T3", "w2")                         # src/ab does not overlap src/a
        self.refused(self.claim(w, "T4", "w1", T0, 1), "already holds T1")
        r = run("task", ["claim", "T4", "--worker", "w3", "--context", "250000", "--now", T0], w)
        self.refused(r, "above context.warn_tokens")
        r = run("task", ["claim", "T4", "--worker", "w3", "--context", "unknown", "--now", T0], w)
        self.assertEqual(r.exit, 0, r.out)
        self.refused(run("task", ["claim", "T9", "--worker", "w9", "--context", "1"], w), "not found")
        lines = rf(P(w, ".workflow/log/models.jsonl")).strip().split("\n")
        self.assertEqual(len(lines), 3)
        self.assertEqual(json.loads(lines[0])["tier_wanted"], "opus")
        self.assertIn("claim T1 w1 CLAIMED", rf(P(w, ".workflow/log/tasks.log")))
        r = run("task", ["list", "--now", T0], w)
        self.assertIn("tasks: 4 shown, 4 in all (OPEN 1, CLAIMED 3)", r.out)

    def race(self, w, scripts, tasks, hold_ms=300, tag=""):
        """Two processes claim at the same moment (task a / task b): exit codes in order."""
        flow = os.path.join(scripts, "flow.py")
        procs = []
        for n, tid in enumerate(tasks):
            procs.append(subprocess.Popen(
                [sys.executable, "-I", "-B", flow, "task", "claim", tid, "--worker", "p%s%d" % (tag, n), "--context", "1",
                 "--now", T0, "--hold-ms", str(hold_ms), "--root", w],
                stdout=subprocess.PIPE, stderr=subprocess.STDOUT))
        outs = [p.communicate(timeout=60)[0].decode("utf-8", "replace") for p in procs]
        return [p.returncode for p in procs], outs

    def test_two_processes_one_wins(self):
        w = self.multi("race")
        for n in range(3):
            self.new(w, "S%d" % n, ("same/%d" % n,))
            codes, outs = self.race(w, SCRIPTS, ("S%d" % n, "S%d" % n), tag=str(n))
            self.assertEqual(sorted(codes), [0, 1], outs)
            self.assertEqual(sum("TOKEN" in o for o in outs), 1, outs)
        self.new(w, "A", ("lib",))
        self.new(w, "B", ("lib/x.py",))
        codes, outs = self.race(w, SCRIPTS, ("A", "B"), tag="ab")
        self.assertEqual(sorted(codes), [0, 1], outs)
        self.assertTrue(any("overlaps" in o for o in outs), outs)
        self.assertFalse(os.path.exists(P(w, ".workflow/tasks/.lock")), "lock removed")

    def test_red_proof_without_the_lock(self):
        """A copy of the scripts whose lock does nothing lets two processes claim overlapping write sets (red proof
        of the lock; the same task stays safe without it because CLAIM.json is created exclusively)."""
        with tempfile.TemporaryDirectory(prefix=TMP_PREFIX) as tmp:
            mut = os.path.join(tmp, "scripts")
            shutil.copytree(SCRIPTS, mut, ignore=shutil.ignore_patterns("__pycache__"))
            f = os.path.join(mut, "cardflow", "tasks.py")
            text = rf(f)
            needle = "                self.fd = os.open(self.path, os.O_CREAT | os.O_EXCL | os.O_WRONLY, 0o644)\n"
            self.assertEqual(text.count(needle), 1)
            text = text.replace(needle, "                self.fd = os.open(os.devnull, os.O_WRONLY)\n")
            text = text.replace("                os.remove(self.path)\n            except OSError:\n                pass\n"
                                "        return False", "                pass\n            except OSError:\n"
                                "                pass\n        return False")
            wf(f, text)
            w = self.multi("red")
            wins = 0
            for n in range(3):
                self.new(w, "RA%d" % n, ("lib%d" % n,))
                self.new(w, "RB%d" % n, ("lib%d/x.py" % n,))
                codes, _outs = self.race(w, mut, ("RA%d" % n, "RB%d" % n), hold_ms=600, tag=str(n))
                wins = max(wins, codes.count(0))
            self.assertEqual(wins, 2, "without the lock both overlapping claims win (red proof)")

    def test_two_copies_like_two_branches(self):
        """Cloud: each session on its own branch. The later push is refused, the session pulls and claims again."""
        a = self.multi("copy-a")
        self.new(a, "T1", ("src",))
        b = self.multi("copy-b")
        shutil.copytree(P(a, ".workflow/tasks"), P(b, ".workflow/tasks"))
        self.claim(a, "T1", "cloud-a")
        self.claim(b, "T1", "cloud-b")                    # its own copy: allowed until the push
        shutil.copyfile(P(self.tdir(a), "CLAIM.json"), P(self.tdir(b), "CLAIM.json"))   # pull of A's commit
        self.refused(self.claim(b, "T1", "cloud-b", T0, 1), r"is CLAIMED \(worker cloud-a\)")

    def test_abandoned_lock_is_removed(self):
        w = self.multi("lock")
        self.new(w, "T1", ("src",))
        lock = P(w, ".workflow/tasks/.lock")
        wf(lock, "123 old\n")
        old = time.time() - 120
        os.utime(lock, (old, old))
        self.claim(w, "T1", "w1")
        self.assertIn("removed an abandoned lock", rf(P(w, ".workflow/log/tasks.log")))
        self.assertFalse(os.path.exists(lock))

    # ---------------------------------------------------------------- lease, takeover, fencing

    def test_lease_takeover_and_fencing(self):
        w = self.multi("lease")
        self.new(w, "T1", ("src",))
        old = token(self.claim(w, "T1", "w1").out)
        r = run("task", ["renew", "T1", "--token", old, "--now", T1], w)
        self.assertEqual(r.exit, 0, r.out)
        self.assertEqual(rj(P(self.tdir(w), "CLAIM.json"))["lease_until"], "2026-12-18T06:00:00Z")
        r = run("task", ["takeover", "T1", "--worker", "w2", "--context", "5", "--checked", "branch", "--now", T1], w)
        self.refused(r, "only an EXPIRED task")
        r = run("task", ["claim", "T1", "--worker", "w2", "--context", "5", "--now", T3], w)
        self.refused(r, "is EXPIRED")
        r = run("task", ["takeover", "T1", "--worker", "w2", "--context", "5", "--now", T3], w)
        self.refused(r, "--checked is missing")
        r = run("task", ["takeover", "T1", "--worker", "w2", "--context", "5", "--checked",
                         "branch, PR and out/ files of w1", "--now", T3], w)
        self.assertEqual(r.exit, 0, r.out)
        new = token(r.out)
        hist = os.listdir(P(self.tdir(w), "history"))
        self.assertEqual(hist, ["CLAIM-20261218T060001Z.json"])
        self.assertEqual(rj(os.path.join(self.tdir(w), "history", hist[0]))["worker"], "w1")
        wf(P(w, "src/out.txt"), "x\n")
        for cmd in (["renew", "T1", "--token", old], ["note", "T1", "--token", old, "--text", "late"],
                    ["release", "T1", "--token", old],
                    ["done", "T1", "--token", old, "--file", "src/out.txt", "--report", "late"]):
            self.refused(run("task", cmd + ["--now", T3], w), "wrong token")
        self.assertFalse(os.path.exists(P(self.tdir(w), "RESULT.json")))
        r = run("task", ["note", "T1", "--token", new, "--text", "half done", "--now", T3], w)
        self.assertEqual(r.exit, 0, r.out)
        self.assertEqual(rj(P(self.tdir(w), "CLAIM.json"))["notes"][0]["text"], "half done")
        self.assertEqual(rj(P(self.tdir(w), "CLAIM.json"))["checked"], "branch, PR and out/ files of w1")
        r = run("task", ["release", "T1", "--token", new, "--now", T3], w)
        self.assertEqual(r.exit, 0, r.out)
        self.assertRegex(run("task", ["list", "--open", "--now", T3], w).out, r"(?m)^T1 +OPEN ")
        self.claim(w, "T1", "w3", T3)

    # ---------------------------------------------------------------- stop / cancel

    def test_stop_blocks_done_and_cancel_is_final(self):
        w = self.multi("stop")
        self.new(w, "T1", ("src",))
        self.refused(run("task", ["stop", "T1", "--reason", "x", "--now", T0], w), "use cancel")
        tok = token(self.claim(w, "T1", "w1").out)
        r = run("task", ["stop", "T1", "--reason", "plan changed", "--by", "coord", "--now", T0], w)
        self.assertEqual(r.exit, 0, r.out)
        r = run("task", ["renew", "T1", "--token", tok, "--now", T1], w)
        self.assertEqual(r.exit, 4, r.out)
        self.assertIn("STOP T1: plan changed (stop by coord", r.out)
        self.assertEqual(rj(P(self.tdir(w), "CLAIM.json"))["lease_until"], "2026-12-18T06:00:00Z", "renew still ran")
        wf(P(w, "src/out.txt"), "x\n")
        r = run("task", ["done", "T1", "--token", tok, "--file", "src/out.txt", "--report", "x", "--now", T1], w)
        self.assertEqual(r.exit, 4, r.out)
        self.assertFalse(os.path.exists(P(self.tdir(w), "RESULT.json")))
        self.assertIn("STOP T1", run("task", ["status", "--now", T1], w).out)
        r = run("task", ["release", "T1", "--token", tok, "--now", T1], w)
        self.assertEqual(r.exit, 0, r.out)
        self.assertIn("stop order is handled", r.out)
        self.assertEqual(sorted(os.listdir(P(self.tdir(w), "history")))[1], "STOP-20261218T040000Z.json")
        self.claim(w, "T1", "w2", T1)
        r = run("task", ["cancel", "T1", "--reason", "dropped", "--now", T1], w)
        self.assertEqual(r.exit, 0, r.out)
        self.assertIn("CANCELLED", run("task", ["list", "--now", T1], w).out)
        self.new(w, "T2", ("other",))
        self.assertEqual(run("task", ["cancel", "T2", "--reason", "not needed", "--now", T1], w).exit, 0)
        self.refused(self.claim(w, "T2", "w9", T1, 1), "cancel order")
        self.refused(run("task", ["takeover", "T1", "--worker", "w9", "--context", "1", "--checked", "x",
                                  "--now", T9], w), "CANCELLED")

    # ---------------------------------------------------------------- done

    def test_done_receipt_files_choices(self):
        w = self.multi("done")
        self.new(w, "T1", ("src",), "--check-level", "light")
        tok = token(self.claim(w, "T1", "w1").out)
        wf(P(w, "src/a.py"), "print(1)\n")
        wf(P(w, "other/b.py"), "print(2)\n")
        base = ["done", "T1", "--token", tok, "--now", T1]
        self.refused(run("task", base + ["--file", "other/b.py", "--report", "x"], w), "outside the write set")
        self.refused(run("task", base + ["--file", "src/a.py", "--report", "x"], w), "give --check")
        wf(P(w, "qa/r.json"), json.dumps({"result": "FAIL"}))
        self.refused(run("task", base + ["--file", "src/a.py", "--report", "x", "--check", "qa/r.json"], w),
                     "not PASS / OK")
        wf(P(w, "qa/r.json"), json.dumps({"result": "PASS"}))
        self.refused(run("task", base + ["--file", "src/a.py", "--report", "a\nb\nc", "--check", "qa/r.json"], w),
                     "more than 2 lines")
        self.refused(run("task", base + ["--file", "src/a.py", "--report", "x", "--check", "qa/r.json",
                                         "--choice", "kept the old name | fewer changes"], w), "missing: undo")
        r = run("task", base + ["--file", "src/a.py", "--report", "built a\n12/12 tests", "--check", "qa/r.json",
                                "--choice", "kept the old name | fewer changes | rename in a later task",
                                "--choice", "CHOICE-7: no cache | simpler | add one"], w)
        self.assertEqual(r.exit, 0, r.out)
        res = rj(P(self.tdir(w), "RESULT.json"))
        self.assertEqual(res["files"][0]["path"], "src/a.py")
        self.assertEqual([c["id"] for c in res["choices"]], ["CHOICE-1", "CHOICE-7"])
        self.assertEqual((res["check"], res["report"]), ("qa/r.json", "built a\n12/12 tests"))
        self.refused(run("task", base + ["--file", "src/a.py", "--report", "x", "--check", "qa/r.json"], w),
                     "DONE already")
        self.refused(run("task", ["release", "T1", "--token", tok, "--now", T1], w), "is DONE")
        self.assertEqual(len(rf(P(w, ".workflow/log/models.jsonl")).strip().split("\n")), 2)
        self.claim(w, "T1", "w2", T1, 1)

    # ---------------------------------------------------------------- status

    def test_status_files_waiting_and_decisions(self):
        w = self.multi("status")
        set_cfg(w, lambda c: c["report"].update(max_waiting_items=2))
        for n in range(1, 5):
            self.new(w, "T%d" % n, ("p%d" % n,))
        tok = token(self.claim(w, "T1", "w1").out)
        wf(P(w, "p1/x"), "x")
        r = run("task", ["done", "T1", "--token", tok, "--file", "p1/x", "--report", "ok", "--now", T1,
                         "--choice", "a | b | c", "--choice", "d | e | f"], w)
        self.assertEqual(r.exit, 0, r.out)
        wf(P(self.tdir(w, "T1"), "DECISIONS.json"), json.dumps(
            {"task": "T1", "decisions": [{"choice": "CHOICE-1", "verdict": "accept", "by": "coord", "at": T1}]}))
        self.claim(w, "T2", "w2", T0)
        r = run("task", ["status", "--write", "--now", T9], w)
        self.assertEqual(r.exit, 0, r.out)
        self.assertIn("#1 T1 CHOICE-2: accept or reject - d", r.out)
        self.assertIn("#2 T2: lease over since", r.out)
        self.assertIn("status: 4 task(s) (OPEN 2, EXPIRED 1, DONE 1), 0 stop order(s), 2 item(s) for the owner", r.out)
        data = rj(P(w, ".workflow/status.json"))
        self.assertEqual(data["generated_at"], T9)
        self.assertEqual([d["verdict"] for d in data["decisions"]], ["accept", ""])
        self.assertEqual(sorted(o["task"] for o in data["old"]), ["T2", "T3", "T4"])
        self.assertEqual(len(data["tasks"][0]["task_sha256"]), 64)
        md = rf(P(w, ".workflow/STATUS.md"))
        self.assertIn("do not edit", md)
        self.assertIn("| T1 | CHOICE-1 | a | b | c | accept |", md)
        self.assertIn("- #2 T2: lease over", md)

    def test_decide_without_module_says_so(self):
        w = self.multi("decide")
        self.new(w, "T1", ("src",))
        r = run("task", ["decide", "T1", "CHOICE-1", "accept"], w)
        if os.path.isfile(os.path.join(SCRIPTS, "cardflow", "decisions.py")):
            self.skipTest("decisions.py exists (P4-1): its own tests cover decide")
        self.assertEqual(r.exit, 1, r.out)
        self.assertIn("not available yet", r.out)

    # ---------------------------------------------------------------- config read-back and preload

    def test_preload_on_schema_2_and_3(self):
        w = self.multi("preload")
        wf(P(w, "CLAUDE.md"), "# rules\n")
        r = run("preload", [], w)
        self.assertEqual(r.exit, 0, r.out)
        self.assertNotIn("NOTE:", r.out)
        old = {"schema": 2, "mode": "team", "team": {"limits": {"start_file_kb": 9}, "stale": {"sent_minutes": 5}}}
        wf(P(w, ".workflow/workflow.config.json"), json.dumps(old))
        r = run("preload", [], w)
        self.assertEqual(r.exit, 0, r.out)
        self.assertIn("NOTE: .workflow/workflow.config.json is schema 2", r.out)
        from cardflow import core
        p = core.Project(w)
        self.assertEqual((p.mode(), p.number("limits", "start_file_kb", 1), p.number("stale", "sent_minutes", 30)),
                         ("multi", 9, 5))
        new = {"schema": 3, "mode": "multi", "limits": {"start_file_kb": 8}, "steplog": {"purge_days": 3}}
        wf(P(w, ".workflow/workflow.config.json"), json.dumps(new))
        p = core.Project(w)
        self.assertEqual((p.mode(), p.number("limits", "start_file_kb", 1), p.number("steplog", "purge_days", 90),
                          p.number("stale", "sent_minutes", 30)), ("multi", 8, 3, 30))
        self.assertEqual(run("task", ["list"], w).exit, 0)

    def test_zz_no_temp_folder_left(self):
        left = [n for n in os.listdir(tempfile.gettempdir()) if n.startswith(TMP_PREFIX)]
        self.assertEqual(left, [], "temporary folders left: %s" % left)


if __name__ == "__main__":
    main()
