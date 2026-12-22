"""test_decisions.py - P4-1 of Q Kit 4.0.0: the decision table (flow.py task decide, cardflow/decisions.py) and the
autonomy level (cardflow/autonomy.py): accept / reject of CHOICE-n into DECISIONS.json in the layout task status reads,
refusals, autonomy.level standard / cautious for file changes, flow.py commands and merging alone after repo-check
(a fake repo-check answer, no network), the environment question, and red proofs on mutated copies of both modules.
Run: python -I -B tests/test_decisions.py"""
import contextlib
import io
import json
import os
import shutil
import subprocess
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from cardtest import SCRIPTS, CardCase, P, main, rf, rj, run, set_cfg, wf  # noqa: E402
from cardflow import autonomy, repocheck  # noqa: E402

T0 = "2026-12-18T03:00:00Z"
T1 = "2026-12-18T04:00:00Z"
T2 = "2026-12-18T04:30:00Z"
TMP_PREFIX = "qk-decide-"


def token(out):
    for word in out.split():
        if len(word) == 32 and all(c in "0123456789abcdef" for c in word):
            return word
    return "(no token: %s)" % out.strip()


def answers(required="OK", code=None):
    """A fake repo-check runner: the repository, its rules and its protection, as gh would answer them."""
    def run_(path):
        if code:
            return repocheck.Answer(error="HTTP %d" % code)
        if path.endswith("/rules/branches/main"):
            if required == "OK":
                return repocheck.Answer(data=[{"type": "required_status_checks", "parameters": {
                    "required_status_checks": [{"context": "qkit-check"}]}}])
            return repocheck.Answer(data=[])
        if path.endswith("/required_status_checks"):
            return repocheck.Answer(error="HTTP 404") if required == "OK" else repocheck.Answer(data={"contexts": []})
        return repocheck.Answer(data={"allow_auto_merge": True, "delete_branch_on_merge": True,
                                      "default_branch": "main"})
    return run_


def auto(argv, w, runner=None):
    buf = io.StringIO()
    with contextlib.redirect_stdout(buf), contextlib.redirect_stderr(buf):
        code = autonomy.main(argv, w, runner=runner)
    return code, buf.getvalue()


class Decisions(CardCase):
    def multi(self, tag="decide", level=None):
        w = self.tree(tag, solo=True)

        def change(c):
            c["mode"] = "multi"
            if level is not None:
                c["autonomy"] = {"level": level}
        set_cfg(w, change)
        return w

    def done_task(self, w, tid="T1", choices=("kept the old name | fewer changes | rename later",
                                              "CHOICE-3: no cache | simpler | add one")):
        r = run("task", ["new", tid, "--title", "t " + tid, "--write-set", "src/" + tid, "--done-when", "ok",
                         "--now", T0], w)
        self.assertEqual(r.exit, 0, r.out)
        r = run("task", ["claim", tid, "--worker", "w-" + tid, "--context", "1000", "--now", T0], w)
        self.assertEqual(r.exit, 0, r.out)
        wf(P(w, "src/%s/a.py" % tid), "print(1)\n")
        args = ["done", tid, "--token", token(r.out), "--file", "src/%s/a.py" % tid, "--report", "ok", "--now", T1]
        for c in choices:
            args += ["--choice", c]
        r = run("task", args, w)
        self.assertEqual(r.exit, 0, r.out)

    def dfile(self, w, tid="T1"):
        return P(w, ".workflow/tasks/%s/DECISIONS.json" % tid)

    # ---------------------------------------------------------------- decide

    def test_accept_reject_layout_and_status(self):
        w = self.multi()
        self.done_task(w)
        r = run("task", ["decide", "T1", "CHOICE-1", "accept", "--by", "coord", "--now", T1], w)
        self.assertEqual(r.exit, 0, r.out)
        self.assertIn("OK: task T1 CHOICE-1 accepted by coord.", r.out)
        r = run("task", ["decide", "T1", "choice-3", "REJECT", "--now", T2], w)
        self.assertEqual(r.exit, 0, r.out)
        self.assertIn("CHOICE-3 rejected by coordinator - undo: add one", r.out)
        self.assertEqual(rj(self.dfile(w)), {"task": "T1", "decisions": [
            {"choice": "CHOICE-1", "verdict": "accept", "by": "coord", "at": T1},
            {"choice": "CHOICE-3", "verdict": "reject", "by": "coordinator", "at": T2}]})
        r = run("task", ["status", "--write", "--now", T2], w)
        self.assertEqual(r.exit, 0, r.out)
        self.assertIn("0 item(s) for the owner", r.out)
        md = rf(P(w, ".workflow/STATUS.md"))
        self.assertIn("| T1 | CHOICE-1 | kept the old name | fewer changes | rename later | accept |", md)
        self.assertIn("| T1 | CHOICE-3 | no cache | simpler | add one | reject |", md)
        log = rf(P(w, ".workflow/log/tasks.log"))
        self.assertIn("decide T1 coord CHOICE-1 accept", log)

    def test_change_of_verdict_last_wins_and_same_verdict_writes_nothing(self):
        w = self.multi()
        self.done_task(w)
        self.assertEqual(run("task", ["decide", "T1", "CHOICE-1", "reject", "--now", T1], w).exit, 0)
        before = rf(self.dfile(w))
        r = run("task", ["decide", "T1", "CHOICE-1", "reject", "--now", T2], w)
        self.assertEqual(r.exit, 0, r.out)
        self.assertIn("already rejected; nothing written", r.out)
        self.assertEqual(rf(self.dfile(w)), before)
        r = run("task", ["decide", "T1", "CHOICE-1", "accept", "--now", T2], w)
        self.assertIn("accepted (was reject)", r.out)
        self.assertEqual([d["verdict"] for d in rj(self.dfile(w))["decisions"]], ["reject", "accept"])
        data = rj(P(w, ".workflow/status.json")) if os.path.exists(P(w, ".workflow/status.json")) else None
        self.assertIsNone(data)
        run("task", ["status", "--write", "--now", T2], w)
        verdicts = dict((d["choice"], d["verdict"]) for d in rj(P(w, ".workflow/status.json"))["decisions"])
        self.assertEqual(verdicts, {"CHOICE-1": "accept", "CHOICE-3": ""})

    def test_list_mode(self):
        w = self.multi()
        self.done_task(w)
        run("task", ["decide", "T1", "CHOICE-3", "accept", "--now", T1], w)
        r = run("task", ["decide", "T1"], w)
        self.assertEqual(r.exit, 0, r.out)
        self.assertIn("T1 CHOICE-1: waiting - kept the old name (undo: rename later)", r.out)
        self.assertIn("T1 CHOICE-3: accept - no cache", r.out)
        self.assertIn("decide: task T1 - 2 choice(s), 1 waiting", r.out)

    def test_refusals(self):
        w = self.multi()
        self.done_task(w)
        self.refused(run("task", ["decide", "T1", "CHOICE-2", "accept"], w), "no CHOICE-2 in RESULT.json")
        self.refused(run("task", ["decide", "T1", "CHOICE-1", "maybe"], w), "must be accept or reject")
        self.refused(run("task", ["decide", "T1", "C-1", "accept"], w), "is not CHOICE-n")
        self.refused(run("task", ["decide", "T1", "CHOICE-1"], w), "must be accept or reject")
        self.refused(run("task", ["decide", "T9", "CHOICE-1", "accept"], w), "not found")
        self.refused(run("task", ["decide"], w), "give the task ID")
        self.refused(run("task", ["decide", "T1", "CHOICE-1", "accept", "--by", "bad|name"], w), "--by")
        self.assertFalse(os.path.exists(self.dfile(w)), "nothing written on a refusal")
        # not DONE: open, held, cancelled
        run("task", ["new", "T2", "--title", "x", "--write-set", "src/T2", "--done-when", "d", "--now", T0], w)
        self.refused(run("task", ["decide", "T2", "CHOICE-1", "accept"], w), "T2 is OPEN; only a DONE task")
        run("task", ["claim", "T2", "--worker", "w2", "--context", "1", "--now", T0], w)
        self.refused(run("task", ["decide", "T2", "CHOICE-1", "accept", "--now", T1], w), "T2 is CLAIMED")
        # a DONE task cannot be cancelled by a command; a cancel order written by hand still wins
        wf(P(w, ".workflow/tasks/T1/STOP.json"), json.dumps({"kind": "cancel", "reason": "x", "by": "o", "at": T1}))
        self.refused(run("task", ["decide", "T1", "CHOICE-1", "accept", "--now", T1], w), "T1 is CANCELLED")

    def test_foreign_layout_is_refused_not_rewritten(self):
        w = self.multi()
        self.done_task(w)
        wf(self.dfile(w), json.dumps({"task": "OTHER", "decisions": []}))
        before = rf(self.dfile(w))
        self.refused(run("task", ["decide", "T1", "CHOICE-1", "accept"], w), "is not .*fix or move it by hand")
        self.assertEqual(rf(self.dfile(w)), before)

    def test_through_flow_py_as_a_program(self):
        w = self.multi()
        self.done_task(w)
        proc = subprocess.run([sys.executable, "-I", "-B", os.path.join(SCRIPTS, "flow.py"), "task", "decide", "T1",
                               "CHOICE-1", "accept", "--root", w], capture_output=True, timeout=60)
        out = proc.stdout.decode("utf-8", "replace")
        self.assertEqual(proc.returncode, 0, out + proc.stderr.decode("utf-8", "replace"))
        self.assertIn("CHOICE-1 accepted", out)
        self.assertEqual(rj(self.dfile(w))["decisions"][0]["choice"], "CHOICE-1")

    def test_autonomy_is_a_flow_py_command(self):
        """P4-1b: flow.py autonomy ... reaches cardflow/autonomy.py (cli.MODULES), exit codes kept."""
        w = self.multi("cli", level="cautious")
        flow = os.path.join(SCRIPTS, "flow.py")

        def prog(*args):
            proc = subprocess.run([sys.executable, "-I", "-B", flow, "autonomy"] + list(args) + ["--root", w],
                                  capture_output=True, timeout=60)
            return proc.returncode, proc.stdout.decode("utf-8", "replace") + proc.stderr.decode("utf-8", "replace")
        code, out = prog("level")
        self.assertEqual((code, out.split(" - ")[0]), (0, "autonomy: level cautious"), out)
        code, out = prog("command", "--", "task", "claim", "T1")
        self.assertEqual(code, 1, out)
        self.assertIn("autonomy: ASK - autonomy.level cautious: flow.py task claim writes", out)
        code, out = prog("env")
        self.assertEqual((code, out.strip()), (0, "env: local (environment.kind)"))
        r = run("autonomy", ["--help"], w)
        self.assertEqual(r.exit, 0, r.out)
        self.assertIn("level", r.out)

    # ---------------------------------------------------------------- autonomy: level

    def test_level(self):
        w = self.multi("lvl")
        self.assertEqual(auto(["level"], w), (0, "autonomy: level standard - work inside the task's write set goes "
                                                "on; the four stops ask; merge alone only when repo-check finds a "
                                                "required check\n"))
        set_cfg(w, lambda c: c.pop("autonomy"))
        self.assertIn("level standard", auto(["level"], w)[1])
        set_cfg(w, lambda c: c.update(autonomy={"level": "cautious"}))
        self.assertIn("level cautious - ask before every command that writes", auto(["level"], w)[1])
        set_cfg(w, lambda c: c.update(autonomy={"level": "yolo"}))
        code, out = auto(["level"], w)
        self.assertEqual(code, 0)
        self.assertIn("WARN autonomy: autonomy.level 'yolo' is not standard or cautious; read as cautious", out)
        self.assertIn("level cautious", out)

    # ---------------------------------------------------------------- autonomy: write

    def test_write_inside_outside_and_stops(self):
        w = self.multi("write")
        run("task", ["new", "T1", "--title", "x", "--write-set", "src/a", "--write-set", "docs/b.md",
                     "--done-when", "d", "--now", T0], w)
        code, out = auto(["write", "--task", "T1", "--path", "src/a/x.py", "--path", "./docs/b.md"], w)
        self.assertEqual((code, out.strip()), (0, "autonomy: GO - 2 file(s) inside the write set"))
        code, out = auto(["write", "--task", "T1", "--path", "src/ab/x.py"], w)
        self.assertEqual((code, out.strip()), (1, "autonomy: ASK - outside the write set: src/ab/x.py"))
        for flag, why in (("--irreversible", "cannot be undone"), ("--sensitive", "sensitive data"),
                          ("--outside", "outside the work zone"), ("--plan-broken", "plan no longer holds")):
            code, out = auto(["write", "--task", "T1", "--path", "src/a/x.py", flag], w)
            self.assertEqual(code, 1, out)
            self.assertIn("ASK - stop case: ", out)
            self.assertIn(why, out)
        code, out = auto(["write", "--write-set", "src/a", "--path", "src/a/x.py"], w)
        self.assertEqual(code, 0, out)
        self.assertEqual(auto(["write", "--path", "src/a/x.py"], w)[0], 2)
        self.assertEqual(auto(["write", "--task", "T1"], w)[0], 2)
        self.assertEqual(auto(["write", "--task", "T9", "--path", "x"], w)[0], 2)
        set_cfg(w, lambda c: c.update(autonomy={"level": "cautious"}))
        code, out = auto(["write", "--task", "T1", "--path", "src/a/x.py"], w)
        self.assertEqual(code, 1, out)
        self.assertIn("ASK - autonomy.level cautious: ask before every file change", out)

    # ---------------------------------------------------------------- autonomy: command (cautious asks before writes)

    def test_cautious_asks_before_every_write_command(self):
        w = self.multi("cmd", level="cautious")
        writing = (["task", "claim", "T1", "--worker", "w1"], ["task", "new", "T1"], ["task", "done", "T1"],
                   ["task", "decide", "T1", "CHOICE-1", "accept"], ["task", "status", "--write"],
                   ["ticket", "send", "001-x"], ["gate", "001-x"], ["release", "001-x", "--if-safe"],
                   ["trash", "move", "a"], ["daily", "--apply"], ["outscan", "out", "--out", "r.json"],
                   ["board"], ["steplog", "start", "T-20261218-01"], ["something-new"])
        for argv in writing:
            code, out = auto(["command", "--"] + argv, w)
            self.assertEqual(code, 1, "%s: %s" % (argv, out))
            self.assertIn("ASK - autonomy.level cautious: flow.py", out)
        reading = (["task", "list"], ["task", "status"], ["task", "tier", "T1"], ["task", "decide", "T1"],
                   ["repo-check"], ["ci-check"], ["intake", "001-x"], ["preload"], ["stale"], ["outscan", "out"],
                   ["scope-check", "001-x"], ["trash", "list"], ["trash", "purge", "--dry-run"],
                   ["release", "001-x", "--if-safe", "--dry-run"], ["task", "claim", "--help"])
        for argv in reading:
            code, out = auto(["command", "--"] + argv, w)
            self.assertEqual(code, 0, "%s: %s" % (argv, out))
            self.assertIn("does not write", out)
        self.assertEqual(auto(["command", "--"], w)[0], 2)

    def test_standard_command_goes_on_and_stops_still_ask(self):
        w = self.multi("cmd2")
        code, out = auto(["command", "--", "task", "claim", "T1", "--worker", "w1"], w)
        self.assertEqual((code, out.strip()), (0, "autonomy: GO - flow.py task claim writes inside the protocol "
                                                  "(autonomy.level standard)"))
        code, out = auto(["command", "--irreversible", "--", "trash", "purge"], w)
        self.assertEqual(code, 1, out)
        self.assertIn("stop case: cannot be undone", out)

    # ---------------------------------------------------------------- autonomy: merge only when repo-check is OK

    def test_merge_only_when_required_checks_ok(self):
        w = self.multi("merge")
        code, out = auto(["merge", "--repo", "qkit-owner/sample-project"], w, answers("OK"))
        self.assertEqual(code, 0, out)
        self.assertIn("GO - repo-check required_checks OK (required on main: qkit-check)", out)
        code, out = auto(["merge", "--repo", "qkit-owner/sample-project"], w, answers("NONE"))
        self.assertEqual(code, 1, out)
        self.assertIn("ASK - repo-check required_checks WARN", out)
        for http in (403, 404):
            code, out = auto(["merge", "--repo", "qkit-owner/sample-project"], w, answers(code=http))
            self.assertEqual(code, 1, out)
            self.assertIn("ASK - repo-check required_checks UNKNOWN (HTTP %d" % http, out)
        missing = os.path.join(tempfile.gettempdir(), "qk-decide-no-such-gh.py")
        code, out = auto(["merge", "--gh", missing], w)
        self.assertEqual(code, 1, out)
        self.assertIn("UNKNOWN (gh not found", out)
        code, out = auto(["merge", "--plan-broken"], w, answers("OK"))
        self.assertEqual(code, 1, out)
        self.assertIn("stop case: the plan no longer holds", out)
        self.assertEqual(auto(["merge", "--repo", "not a repo"], w, answers("OK"))[0], 2)
        set_cfg(w, lambda c: c.update(autonomy={"level": "cautious"}))
        calls = []

        def counting(path):
            calls.append(path)
            return answers("OK")(path)
        code, out = auto(["merge"], w, counting)
        self.assertEqual(code, 1, out)
        self.assertIn("ASK - autonomy.level cautious: never merge alone", out)
        self.assertEqual(calls, [], "cautious does not even ask GitHub")

    def test_decide_merge_library(self):
        self.assertEqual(autonomy.decide_merge("standard", [])[0], "ASK")
        ok = [{"item": "required_checks", "state": "OK", "reason": "r"}]
        self.assertEqual(autonomy.decide_merge("standard", ok)[0], "GO")
        self.assertEqual(autonomy.decide_merge("standard", ok, {"sensitive": True})[0], "ASK")
        self.assertEqual(autonomy.decide_merge("cautious", ok)[0], "ASK")

    # ---------------------------------------------------------------- environment question

    def test_environment_question_once(self):
        w = self.multi("env")
        self.assertEqual(auto(["env"], w), (0, "env: local (environment.kind)\n"))
        set_cfg(w, lambda c: c.pop("environment"))
        code, out = auto(["env"], w)
        self.assertEqual(code, 1, out)
        self.assertTrue(out.startswith("QUESTION env: does this project run on this machine (local) or in a cloud"),
                        out)
        set_cfg(w, lambda c: c.update(environment={"kind": "laptop"}))
        self.assertEqual(auto(["env"], w)[0], 1)
        cfg = rj(P(w, ".workflow/workflow.config.json"))
        new = autonomy.with_environment(cfg, "Cloud")
        self.assertEqual(new["environment"], {"kind": "cloud"})
        self.assertEqual(dict((k, v) for k, v in new.items() if k != "environment"),
                         dict((k, v) for k, v in cfg.items() if k != "environment"))
        self.assertEqual(cfg["environment"], {"kind": "laptop"}, "the input dict is not changed")
        with self.assertRaises(autonomy.Usage):
            autonomy.with_environment(cfg, "server")
        self.assertEqual(rj(P(w, ".workflow/workflow.config.json")), cfg, "env never writes the config")

    def test_wrong_input(self):
        w = self.multi("usage")
        self.assertEqual(auto([], w)[0], 2)
        self.assertEqual(auto(["fly"], w)[0], 2)
        code, out = auto(["level"], os.path.join(w, "no-project-here"))
        self.assertEqual(code, 2, out)

    # ---------------------------------------------------------------- red proofs (LESSON-9)

    def red_copy(self, tmp, name, old, new):
        scripts = os.path.join(tmp, "scripts")
        shutil.copytree(SCRIPTS, scripts, ignore=shutil.ignore_patterns("__pycache__"))
        path = os.path.join(scripts, "cardflow", name)
        text = rf(path)
        self.assertEqual(text.count(old), 1, "the mutation point moved in %s: %r" % (name, old))
        wf(path, text.replace(old, new))
        return scripts

    def prog(self, scripts, args):
        proc = subprocess.run([sys.executable, "-I", "-B"] + args, capture_output=True, timeout=60,
                              cwd=os.path.dirname(scripts))
        return proc.returncode, proc.stdout.decode("utf-8", "replace") + proc.stderr.decode("utf-8", "replace")

    def test_red_proof_decide_without_the_choice_check(self):
        w = self.multi("red1")
        self.done_task(w)
        self.refused(run("task", ["decide", "T1", "CHOICE-9", "accept"], w), "no CHOICE-9 in RESULT.json")
        self.assertFalse(os.path.exists(self.dfile(w)))
        with tempfile.TemporaryDirectory(prefix=TMP_PREFIX) as tmp:
            scripts = self.red_copy(tmp, "decisions.py", "if cid not in choices:", "if False:")
            code, out = self.prog(scripts, [os.path.join(scripts, "flow.py"), "task", "decide", "T1", "CHOICE-9",
                                            "accept", "--root", w])
        # without the check the mutated copy records a verdict for a choice the holder never made
        self.assertNotEqual(code, 1, "the mutated copy should not refuse: " + out)
        self.assertTrue(os.path.exists(self.dfile(w)), out)

    def test_red_proof_decide_without_the_done_check(self):
        w = self.multi("red4")
        run("task", ["new", "T2", "--title", "x", "--write-set", "src/T2", "--done-when", "d", "--now", T0], w)
        wf(P(w, ".workflow/tasks/T2/RESULT.json"), json.dumps({"choices": [{"id": "CHOICE-1", "what": "a",
                                                                          "why": "b", "undo": "c"}]}))
        wf(P(w, ".workflow/tasks/T2/STOP.json"), json.dumps({"kind": "cancel", "reason": "x", "by": "o", "at": T1}))
        self.refused(run("task", ["decide", "T2", "CHOICE-1", "accept"], w), "T2 is CANCELLED")
        with tempfile.TemporaryDirectory(prefix=TMP_PREFIX) as tmp:
            scripts = self.red_copy(tmp, "decisions.py", 'if st != "DONE":', "if False:")
            code, out = self.prog(scripts, [os.path.join(scripts, "flow.py"), "task", "decide", "T2", "CHOICE-1",
                                            "accept", "--root", w])
        self.assertEqual(code, 0, "the mutated copy decides on a cancelled task: " + out)
        self.assertTrue(os.path.exists(self.dfile(w, "T2")))

    def test_red_proof_merge_without_repo_check(self):
        w = self.multi("red2")
        with tempfile.TemporaryDirectory(prefix=TMP_PREFIX) as tmp:
            scripts = self.red_copy(tmp, "autonomy.py", "if repocheck.auto_merge_allowed(items):", "if True:")
            missing = os.path.join(tmp, "no-gh.py")
            code, out = self.prog(scripts, [os.path.join(scripts, "cardflow", "autonomy.py"), "--root", w,
                                            "merge", "--gh", missing])
            self.assertEqual(code, 0, "the mutated copy merges alone without a required check: " + out)
            self.assertIn("autonomy: GO", out)
        code, out = auto(["merge", "--gh", missing], w)
        self.assertEqual(code, 1, out)

    def test_red_proof_cautious_without_its_check(self):
        w = self.multi("red3", level="cautious")
        with tempfile.TemporaryDirectory(prefix=TMP_PREFIX) as tmp:
            scripts = self.red_copy(tmp, "autonomy.py",
                                    '    if level == "cautious":\n        return ASK, "autonomy.level cautious: flow.py',
                                    '    if False:\n        return ASK, "autonomy.level cautious: flow.py')
            code, out = self.prog(scripts, [os.path.join(scripts, "cardflow", "autonomy.py"), "--root", w,
                                            "command", "--", "task", "claim", "T1"])
            self.assertEqual(code, 0, "the mutated copy lets cautious write without asking: " + out)
        self.assertEqual(auto(["command", "--", "task", "claim", "T1"], w)[0], 1)

    def test_zz_no_temporary_folders_left(self):
        left = [n for n in os.listdir(tempfile.gettempdir()) if n.startswith(TMP_PREFIX)]
        self.assertEqual(left, [])


if __name__ == "__main__":
    main()
