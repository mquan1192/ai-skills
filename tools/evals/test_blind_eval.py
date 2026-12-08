"""Offline tests of tools/evals/blind_eval.py on made-up data: no claude run, no tokens.

Run: python -I -B -m unittest discover -s tools/evals -p test_blind_eval.py
BLIND_EVAL_FILE=<copy of blind_eval.py> runs the same tests on that copy (red proof of a changed copy).
"""
import importlib.util
import io
import json
import os
import shutil
import tempfile
import unittest
from contextlib import redirect_stderr, redirect_stdout

HERE = os.path.dirname(os.path.abspath(__file__))
_spec = importlib.util.spec_from_file_location(
    "blind_eval", os.environ.get("BLIND_EVAL_FILE") or os.path.join(HERE, "blind_eval.py"))
be = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(be)

SKILL_TEXT = ("# Sample skill\n\nWrite short, plain sentences. Example: the printer in room two jams every "
              "morning and the service contract ends next month.\n")
JA_SKILL = "例：会議の議事録を本日中に共有してください。\n"
WRITER = "Use the skill in {skill_dir}.\n\nTask:\n{task}\n"
JUDGE = "Task:\n{task}\n\n=== A ===\n{answer_a}\n=== B ===\n{answer_b}\n\nWhich answer is better?\n"


def write(path, text):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w", encoding="utf-8", newline="\n") as handle:
        handle.write(text)


def quiet(func, *args, **kwargs):
    out, err = io.StringIO(), io.StringIO()
    with redirect_stdout(out), redirect_stderr(err):
        code = func(*args, **kwargs)
    return code, out.getvalue() + err.getvalue()


class Base(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.mkdtemp(prefix="blindtest-")
        self.addCleanup(shutil.rmtree, self.tmp, True)
        write(os.path.join(self.tmp, "skills", "rel-old", "sample", "SKILL.md"), SKILL_TEXT)
        write(os.path.join(self.tmp, "skills", "rel-new", "sample", "SKILL.md"), SKILL_TEXT + JA_SKILL)
        write(os.path.join(self.tmp, "prompts", "writer.md"), WRITER)
        write(os.path.join(self.tmp, "prompts", "judge.md"), JUDGE)
        self.tasks = []
        for n in range(1, 11):
            self.add_task("T%02d" % n, "Rewrite note number %s about a todo app release so a new user can "
                                       "follow it." % ["one", "two", "three", "four", "five", "six", "seven",
                                                       "eight", "nine", "ten"][n - 1], trap=n in (6, 7, 10))
        self.config = os.path.join(self.tmp, "blind.json")
        self.save()

    def add_task(self, tid, text, trap=False):
        write(os.path.join(self.tmp, "tasks", "%s.md" % tid), text)
        self.tasks = [t for t in self.tasks if t["id"] != tid]
        self.tasks.append({"id": tid, "file": "tasks/%s.md" % tid, "trap": trap})

    def save(self, **extra):
        data = {"name": "sample", "versions": {"base": "skills/rel-old/sample", "candidate": "skills/rel-new/sample"},
                "tasks": self.tasks, "writer_prompt": "prompts/writer.md", "judge_prompt": "prompts/judge.md",
                "blind_terms": ["v9.8.7"], "thresholds": {"min_wins": 7, "max_aa_decisive": 1}}
        data.update(extra)
        write(self.config, json.dumps(data))

    def cfg(self):
        return be.load(self.config)


class TestPlanAndLevel(Base):
    def test_three_levels_and_default_minimal(self):
        self.assertGreaterEqual(len(be.LEVELS), 3)
        self.assertEqual(be.DEFAULT_LEVEL, "minimal")
        counts = {name: be.plan(self.cfg(), name)["agents"] for name in be.LEVELS}
        self.assertLess(counts["minimal"], counts["standard"])

    def test_counts(self):
        cfg = self.cfg()
        p = be.plan(cfg, "minimal")
        self.assertEqual((p["writers"], p["judges"], p["agents"], p["model"]), (21, 11, 33, "sonnet"))
        p = be.plan(cfg, "standard")
        self.assertEqual((p["writers"], p["judges"], p["agents"]), (60, 32, 93))
        p = be.plan(cfg, "full")
        self.assertEqual((p["agents"], p["model"]), (94, "opus"))
        self.assertEqual(p["tokens"], 60 * 30000 + 33 * 58000 + 80000)

    def test_warning_text(self):
        text = be.warning(self.cfg(), "standard")
        for part in ("WARNING tokens", "93 sub-agent(s)", "model sonnet", "3 round(s)", "2 A-A", "tokens"):
            self.assertIn(part, text)
        self.assertIn("(suggested)", be.warning(self.cfg(), "minimal"))

    def test_level_override_in_config(self):
        self.save(levels={"minimal": {"model": "haiku"}})
        self.assertEqual(be.plan(self.cfg(), "minimal")["model"], "haiku")

    def test_choose_level(self):
        cfg = self.cfg()
        with redirect_stdout(io.StringIO()):
            with self.assertRaises(be.Refused):
                be.choose_level(cfg, None, False, None)          # no level, not a terminal
            with self.assertRaises(be.Refused):
                be.choose_level(cfg, None, False, lambda q: "")  # Enter: stop, never a default
            with self.assertRaises(be.Refused):
                be.choose_level(cfg, None, False, lambda q: "maximal")
            self.assertEqual(be.choose_level(cfg, None, False, lambda q: "Standard"), "standard")
            with self.assertRaises(be.Refused):
                be.choose_level(cfg, "full", False, None)        # level but no --yes
            with self.assertRaises(be.Refused):
                be.choose_level(cfg, "full", False, lambda q: "no")
            self.assertEqual(be.choose_level(cfg, "full", True, None), "full")
            with self.assertRaises(be.Refused):
                be.choose_level(cfg, "huge", True, None)

    def test_plan_runs_nothing(self):
        code, text = quiet(be.main, ["plan", self.config])
        self.assertEqual(code, 0)
        self.assertEqual(text.count("WARNING tokens"), len(be.LEVELS))


class TestPairs(Base):
    def test_alternating_positions(self):
        pl = be.pairs(self.cfg(), "standard")
        ab = [p for p in pl if p["kind"] == "ab"]
        self.assertEqual(len(ab), 30)
        cand_a = [p for p in ab if p["A"][0] == "candidate"]
        self.assertEqual(len(cand_a), 15)
        for p in ab:
            n = int(p["task"][1:])
            self.assertEqual(p["A"][0] == "candidate", (n + p["round"]) % 2 == 0)
            self.assertEqual({p["A"][0], p["B"][0]}, {"base", "candidate"})
        for tid in ("T01", "T02"):
            sides = [p["A"][0] for p in ab if p["task"] == tid]
            self.assertEqual(sides[0], sides[2])
            self.assertNotEqual(sides[0], sides[1])

    def test_aa_pairs(self):
        pl = be.pairs(self.cfg(), "standard")
        aa = [p for p in pl if p["kind"] == "aa"]
        self.assertEqual(len(aa), 2)
        for p in aa:
            self.assertEqual((p["A"][0], p["B"][0]), ("candidate", "candidate"))
            self.assertNotEqual(p["A"], p["B"])
        aa = [p for p in be.pairs(self.cfg(), "minimal") if p["kind"] == "aa"]
        self.assertEqual({p["A"][2] for p in aa} | {p["B"][2] for p in aa}, {"1", "aa"})


def verdicts_for(pl, winner_of):
    """{pair: verdict}; winner_of(pair) -> 'candidate' | 'base' | 'tie'."""
    out = {}
    for p in pl:
        want = winner_of(p)
        if want == "tie" or p["kind"] == "aa":
            out[p["pair"]] = {"winner": "tie", "correct": {}}
        else:
            out[p["pair"]] = {"winner": "A" if p["A"][0] == want else "B", "correct": {}}
    return out


class TestTally(Base):
    def run_tally(self, level, winner_of, change=None):
        cfg = self.cfg()
        pl = be.pairs(cfg, level)
        v = verdicts_for(pl, winner_of)
        if change:
            change(pl, v)
        return be.tally(cfg, level, v, pl)

    def test_majority_two_of_three(self):
        # candidate wins rounds 1 and 2 of every task, base round 3: candidate wins each task
        verdict, lines = self.run_tally("standard", lambda p: "candidate" if p["round"] < 3 else "base")
        self.assertEqual(verdict, "PASS", lines)
        self.assertIn("2-1-0", lines[0])

    def test_one_of_three_is_not_a_win(self):
        verdict, lines = self.run_tally("standard", lambda p: "candidate" if p["round"] == 1 else "tie")
        self.assertEqual(verdict, "FAIL")
        self.assertTrue(any("wins 0 task(s), minimum 7" in line for line in lines), lines)

    def test_trap_loss_fails(self):
        verdict, lines = self.run_tally("standard", lambda p: "base" if p["task"] == "T06" else "candidate")
        self.assertEqual(verdict, "FAIL")
        self.assertTrue(any("trap task T06 lost" in line for line in lines), lines)

    def test_correctness_fail(self):
        def bad(pl, v):
            p = pl[0]
            slot = "A" if p["A"][0] == "candidate" else "B"
            v[p["pair"]]["correct"] = {slot: False}
        verdict, lines = self.run_tally("standard", lambda p: "candidate", bad)
        self.assertEqual(verdict, "FAIL")
        self.assertTrue(any("not correct in P01-1" in line for line in lines), lines)

    def test_aa_noise_threshold(self):
        def noisy(pl, v):
            for p in pl:
                if p["kind"] == "aa":
                    v[p["pair"]] = {"winner": "A", "correct": {}}
        verdict, lines = self.run_tally("standard", lambda p: "candidate", noisy)
        self.assertEqual(verdict, "FAIL")
        self.assertTrue(any("2 decisive, maximum 1" in line for line in lines), lines)

    def test_missing_verdict_fails(self):
        def drop(pl, v):
            v[pl[0]["pair"]] = None
        verdict, lines = self.run_tally("standard", lambda p: "candidate", drop)
        self.assertEqual(verdict, "FAIL")

    def test_minimal_is_marked_indicative(self):
        verdict, lines = self.run_tally("minimal", lambda p: "candidate")
        self.assertEqual(verdict, "PASS")
        self.assertIn("indicative", lines[-1])


class TestLeaks(Base):
    def test_clean_tasks_validate(self):
        code, text = quiet(be.main, ["validate", self.config])
        self.assertEqual(code, 0, text)

    def test_verbatim_phrase_leak(self):
        self.add_task("T03", "Tell the office that the printer in room two jams every morning.")
        self.save()
        code, text = quiet(be.main, ["validate", self.config])
        self.assertEqual(code, 1)
        self.assertIn("LEAK task T03", text)

    def test_japanese_run_leak(self):
        self.add_task("T04", "次の依頼文を直してください：会議の議事録を本日中に共有")
        self.save()
        hits = be.task_leaks(self.cfg())
        self.assertIn("T04", hits)
        self.assertTrue(any("Japanese" in h[2] and h[0] == "candidate" for h in hits["T04"]))

    def test_shared_terms_leak(self):
        write(os.path.join(self.tmp, "skills", "rel-new", "sample", "examples.md"),
              "Ticket QA-17 for SampleApp build 2041 in ROOMX.\n")
        self.add_task("T05", "Summarise: SampleApp build 2041 failed QA-17; see ROOMX logs.")
        self.save()
        self.assertIn("T05", be.task_leaks(self.cfg()))

    def test_task_naming_a_version(self):
        self.add_task("T02", "Compare this with the rel-new notes for v9.8.7.")
        self.save()
        errors = be.blinding_errors(self.cfg())
        self.assertTrue(any("task T02" in e for e in errors), errors)

    def test_judge_prompt_naming_a_version(self):
        write(os.path.join(self.tmp, "prompts", "judge.md"), JUDGE + "One answer is from v9.8.7.\n")
        self.assertTrue(any("judge_prompt" in e for e in be.blinding_errors(self.cfg())))

    def test_answer_leak(self):
        cfg = self.cfg()
        out = os.path.join(self.tmp, "out")
        write(be.answer_path(out, ("base", "T01", "1")), "A clean answer.\n")
        write(be.answer_path(out, ("candidate", "T01", "1")), "As the rel-new skill says, keep it short.\n")
        found = be.answer_leaks(out, [("base", "T01", "1"), ("candidate", "T01", "1")], cfg["blind_terms"])
        self.assertEqual([f[0] for f in found], ["answers/candidate/T01-1.md"])


class FakeClaude:
    """Stands in for claude: reads prompt.md in its folder and writes the result file a sub-agent would write."""

    def __init__(self, leak=False, answer_extra=""):
        self.calls = 0
        self.leak = leak
        self.answer_extra = answer_extra

    def __call__(self, argv, cwd, timeout):
        self.calls += 1
        with open(os.path.join(cwd, "prompt.md"), encoding="utf-8") as handle:
            prompt = handle.read()
        if "leak.json" in prompt:
            write(os.path.join(cwd, "leak.json"), json.dumps({"leak": self.leak, "items": []}))
        elif "answer.md" in prompt:
            good = "rel-new" in prompt
            write(os.path.join(cwd, "answer.md"), ("GOOD short answer." if good else "Plain answer.")
                  + (self.answer_extra if good else ""))
        elif "verdict.json" in prompt:
            a_part, b_part = prompt.split("=== B ===", 1)
            a_good, b_good = "GOOD" in a_part.split("=== A ===", 1)[1], "GOOD" in b_part
            winner = "tie" if a_good == b_good else ("A" if a_good else "B")
            write(os.path.join(cwd, "verdict.json"), json.dumps({"winner": winner, "correct": {"A": True, "B": True}}))
        return 0


class TestRunOffline(Base):
    def setUp(self):
        Base.setUp(self)
        self.out = os.path.join(self.tmp, "run-out")
        self._find, self._run, self._ask = be.find_claude, be.run_claude, be.terminal_ask
        be.find_claude = lambda: "claude"
        be.terminal_ask = lambda: None  # as in a script or CI: no one can answer a question
        self.addCleanup(setattr, be, "terminal_ask", self._ask)
        self.addCleanup(setattr, be, "find_claude", self._find)
        self.addCleanup(setattr, be, "run_claude", self._run)

    def fake(self, **kw):
        fake = FakeClaude(**kw)
        be.run_claude = fake
        return fake

    def test_run_without_level_stops(self):
        fake = self.fake()
        code, text = quiet(be.main, ["run", self.config, "--out", self.out, "--yes"], ask=None)
        self.assertEqual(code, 2)
        self.assertIn("no level chosen", text)
        self.assertEqual(fake.calls, 0)
        self.assertFalse(os.path.exists(self.out))

    def test_level_typed_at_terminal(self):
        fake = self.fake()
        code, text = quiet(be.main, ["run", self.config, "--out", self.out], ask=lambda q: "")
        self.assertEqual((code, fake.calls), (2, 0))
        code, text = quiet(be.main, ["run", self.config, "--out", self.out], ask=lambda q: "minimal")
        self.assertEqual(code, 0, text)

    def test_run_without_yes_stops(self):
        fake = self.fake()
        code, text = quiet(be.main, ["run", self.config, "--level", "minimal", "--out", self.out])
        self.assertEqual(code, 2)
        self.assertEqual(fake.calls, 0)

    def test_run_with_task_leak_stops(self):
        fake = self.fake()
        self.add_task("T03", "Tell the office that the printer in room two jams every morning.")
        self.save()
        code, text = quiet(be.main, ["run", self.config, "--level", "minimal", "--yes", "--out", self.out])
        self.assertEqual(code, 1)
        self.assertIn("LEAK task T03", text)
        self.assertEqual(fake.calls, 0)

    def test_run_with_semantic_leak_stops(self):
        fake = self.fake(leak=True)
        code, text = quiet(be.main, ["run", self.config, "--level", "minimal", "--yes", "--out", self.out])
        self.assertEqual(code, 1)
        self.assertIn("layer 2", text)
        self.assertEqual(fake.calls, 1)  # the leak check only; no writer ran

    def test_run_with_answer_leak_stops(self):
        fake = self.fake(answer_extra=" (rel-new)")
        code, text = quiet(be.main, ["run", self.config, "--level", "minimal", "--yes", "--out", self.out])
        self.assertEqual(code, 1)
        self.assertIn("ANSWER-LEAK", text)
        self.assertFalse(os.path.isdir(os.path.join(self.out, "verdicts")))

    def test_full_offline_run_resume_and_tally(self):
        fake = self.fake()
        code, text = quiet(be.main, ["run", self.config, "--level", "minimal", "--yes", "--out", self.out])
        self.assertEqual(code, 0, text)
        self.assertIn("blind: PASS level minimal, candidate 10 win(s)", text)
        self.assertEqual(fake.calls, be.plan(self.cfg(), "minimal")["agents"])
        key = json.load(open(os.path.join(self.out, "key.json"), encoding="utf-8"))
        self.assertEqual(key["level"], "minimal")
        calls = fake.calls
        code, text = quiet(be.main, ["run", self.config, "--level", "minimal", "--yes", "--out", self.out])
        self.assertEqual((code, fake.calls), (0, calls))  # nothing paid twice
        code, text = quiet(be.main, ["tally", self.config, "--level", "minimal", "--out", self.out])
        self.assertEqual(code, 0, text)
        code, text = quiet(be.main, ["tally", self.config, "--level", "full", "--out", self.out])
        self.assertEqual(code, 2)

    def test_judge_prompt_has_no_key(self):
        fake = self.fake()
        seen = []

        def spy(argv, cwd, timeout):
            prompt = open(os.path.join(cwd, "prompt.md"), encoding="utf-8").read()
            if "verdict.json" in prompt:
                seen.append(prompt)
            return fake(argv, cwd, timeout)
        be.run_claude = spy
        quiet(be.main, ["run", self.config, "--level", "minimal", "--yes", "--out", self.out])
        self.assertTrue(seen)
        for prompt in seen:
            for word in ("rel-old", "rel-new", "base", "candidate", "key.json", self.out):
                self.assertNotIn(word, prompt)

    def test_out_inside_a_version_refused(self):
        fake = self.fake()
        inner = os.path.join(self.tmp, "skills", "rel-new", "sample", "out")
        code, text = quiet(be.main, ["run", self.config, "--level", "minimal", "--yes", "--out", inner])
        self.assertEqual(code, 2)
        self.assertEqual(fake.calls, 0)

    def test_bad_config(self):
        self.save(versions={"base": "skills/rel-old/sample"})
        code, text = quiet(be.main, ["validate", self.config])
        self.assertEqual(code, 2)


if __name__ == "__main__":
    unittest.main()
