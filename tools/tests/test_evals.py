"""Tests of tools/evals/: trigger test files, trigger_eval.py, preload_measure.py, smoke_run.py.

Run: python -I -B -m unittest discover -s tools/tests -p test_evals.py
Hook runs need bash (Git Bash on Windows); without it those tests are skipped with the reason, or fail when
AI_SKILLS_REQUIRE_BASH=1.
"""
import io
import json
import os
import shutil
import subprocess
import sys
import tempfile
import unittest
from contextlib import redirect_stdout

TESTS = os.path.dirname(os.path.abspath(__file__))
TOOLS = os.path.dirname(TESTS)
ROOT = os.path.dirname(TOOLS)
EVALS = os.path.join(TOOLS, "evals")
sys.path.insert(0, TOOLS)
sys.path.insert(0, EVALS)
import trigger_eval  # noqa: E402
import preload_measure  # noqa: E402
import smoke_run  # noqa: E402

SAMPLE = os.path.join(TOOLS, "sample-plugin")
BASH = preload_measure.find_bash()
NEED_BASH = os.environ.get("AI_SKILLS_REQUIRE_BASH") == "1"


def need_bash(test):
    if BASH:
        return test
    if NEED_BASH:
        def fail(self):
            self.fail("bash not found and AI_SKILLS_REQUIRE_BASH=1")
        return fail
    return unittest.skip("bash not found (Git Bash on Windows; set AI_SKILLS_BASH)")(test)


def write(path, text):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w", encoding="utf-8", newline="\n") as handle:
        handle.write(text)


def quiet(func, *args):
    buf = io.StringIO()
    with redirect_stdout(buf):
        code = func(*args)
    return code, buf.getvalue()


def case(skill, lang, kind, n, query, near=None):
    item = {"id": "%s-%s-%s%02d" % (skill, lang, kind, n), "lang": lang, "should_trigger": kind == "t", "query": query}
    if kind == "o":
        item["on_topic"] = True
    if kind != "t":
        item["near"] = near or "none"
    return item


QUERIES = {
    "vi": ["Làm giúp mình màn hình số %d cho đẹp hơn", "Câu hỏi không liên quan số %d về thời tiết hôm nay"],
    "en": ["Please polish screen number %d of the app", "Unrelated question number %d about the weather"],
    "ja": ["画面%dのデザインを整えてください", "今日の天気について質問%dです"],
}


def eval_file(plugin, skill, invocation="model", positives=5, negatives=3):
    cases = []
    for lang in ("vi", "en", "ja"):
        good, bad = QUERIES[lang]
        kind = "t" if invocation == "model" else "o"
        for i in range(1, positives + 1):
            cases.append(case(skill, lang, kind, i, good % (i + 10 * len(skill))))
        for i in range(1, negatives + 1):
            cases.append(case(skill, lang, "n", i, bad % (i + 10 * len(skill))))
    return {"plugin": plugin, "skill": skill, "invocation": invocation, "cases": cases}


class Base(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.mkdtemp(prefix="evals-test-")
        self.addCleanup(shutil.rmtree, self.tmp, True)

    def make_root(self):
        """A repository with plugin 'demo': skill 'show' (model) and 'admin' (manual), and their test files."""
        root = os.path.join(self.tmp, "repo")
        shutil.copytree(TOOLS, os.path.join(root, "tools"), ignore=shutil.ignore_patterns("__pycache__", "*.pyc", "tests"))
        plugin = os.path.join(root, "plugins", "demo")
        write(os.path.join(plugin, ".claude-plugin", "plugin.json"), '{"name": "demo", "version": "1.0.0"}\n')
        write(os.path.join(plugin, "skills", "show", "SKILL.md"), '---\nname: show\ndescription: "Show things."\n---\n\n# show\n')
        write(os.path.join(plugin, "skills", "admin", "SKILL.md"),
              '---\nname: admin\ndescription: "Admin."\ndisable-model-invocation: true\n---\n\n# admin\n')
        self.save(root, eval_file("demo", "show"))
        self.save(root, eval_file("demo", "admin", "manual"))
        return root

    def save(self, root, data, name=None):
        path = os.path.join(root, "plugins", data["plugin"], "evals", (name or data["skill"]) + ".triggers.json")
        write(path, json.dumps(data, ensure_ascii=False, indent=2) + "\n")
        return path

    def errors(self, root):
        errors, _summary = trigger_eval.validate(root)
        return errors


class Validate(Base):
    def test_repository_test_files_are_valid(self):
        errors, summary = trigger_eval.validate(ROOT)
        self.assertEqual(errors, [])
        self.assertTrue(summary, "no trigger test file in the repository")

    def test_good_files_pass(self):
        self.assertEqual(self.errors(self.make_root()), [])

    def test_too_few_cases_in_one_language(self):
        root = self.make_root()
        data = eval_file("demo", "show")
        data["cases"] = [c for c in data["cases"] if not (c["lang"] == "ja" and c["id"].endswith("t05"))]
        self.save(root, data)
        self.assertTrue(any("language ja needs at least" in e for e in self.errors(root)))

    def test_missing_language(self):
        root = self.make_root()
        data = eval_file("demo", "show")
        data["cases"] = [c for c in data["cases"] if c["lang"] != "en"]
        self.save(root, data)
        self.assertTrue(any("language en needs" in e for e in self.errors(root)))

    def test_manual_skill_cannot_expect_a_trigger(self):
        root = self.make_root()
        data = eval_file("demo", "admin", "manual")
        data["cases"][0]["should_trigger"] = True
        self.save(root, data)
        self.assertTrue(any("never called by the model" in e for e in self.errors(root)))

    def test_invocation_must_match_skill_md(self):
        root = self.make_root()
        data = eval_file("demo", "admin", "model")
        self.save(root, data)
        self.assertTrue(any("SKILL.md says 'manual'" in e for e in self.errors(root)))

    def test_vietnamese_without_diacritics_is_refused(self):
        root = self.make_root()
        data = eval_file("demo", "show")
        data["cases"][0]["query"] = "Lam giup minh man hinh nay dep hon"
        self.save(root, data)
        self.assertTrue(any("does not look like Vietnamese" in e for e in self.errors(root)))

    def test_duplicate_query_and_bad_id(self):
        root = self.make_root()
        data = eval_file("demo", "show")
        data["cases"][1]["query"] = data["cases"][0]["query"]
        data["cases"][2]["id"] = "show-en-t03"
        self.save(root, data)
        errs = self.errors(root)
        self.assertTrue(any("same query" in e for e in errs))
        self.assertTrue(any("id must be" in e for e in errs))

    def test_case_ids_are_unique_per_plugin(self):
        root = self.make_root()
        other = os.path.join(root, "plugins", "other")
        write(os.path.join(other, ".claude-plugin", "plugin.json"), '{"name": "other", "version": "1.0.0"}\n')
        write(os.path.join(other, "skills", "show", "SKILL.md"), '---\nname: show\ndescription: "Show."\n---\n\n# show\n')
        self.save(root, eval_file("other", "show"))        # same ids as demo:show, other plugin: allowed
        self.assertFalse([e for e in self.errors(root) if "id also in" in e])
        data = eval_file("demo", "show")
        data["cases"].append(dict(data["cases"][0], query="Một câu hỏi khác hẳn để chỉ id bị trùng"))
        self.save(root, data)                               # same id twice in one plugin: refused
        self.assertTrue(any("id also in" in e for e in self.errors(root)))

    def test_slash_command_in_query(self):
        root = self.make_root()
        data = eval_file("demo", "show")
        data["cases"][5]["query"] = "/demo:show please"
        self.save(root, data)
        self.assertTrue(any("must not call the skill by name" in e for e in self.errors(root)))

    def test_skill_without_test_file(self):
        root = self.make_root()
        os.remove(os.path.join(root, "plugins", "demo", "evals", "show.triggers.json"))
        self.assertTrue(any("no test file" in e for e in self.errors(root)))

    def test_unknown_skill_and_near(self):
        root = self.make_root()
        data = eval_file("demo", "ghost")
        self.save(root, data)
        data2 = eval_file("demo", "show")
        data2["cases"][5]["near"] = "nothing-like-this"
        self.save(root, data2)
        errs = self.errors(root)
        self.assertTrue(any("skill demo:ghost not found" in e for e in errs))
        self.assertTrue(any("near must name a skill" in e for e in errs))


class SmokeConfigs(unittest.TestCase):
    def test_seven_sets(self):
        configs = trigger_eval.load_configs(ROOT)
        four = ["q-design", "q-write", "q-kb", "q-flow"]
        expected = [[p] for p in four] + [four, ["q-flow", "q-write"], ["q-flow", "q-kb"]]
        self.assertEqual(sorted(sorted(v) for v in configs.values()), sorted(sorted(v) for v in expected))
        self.assertIn("all", configs)

    def test_smoke_specs(self):
        for name in ("design", "writing-style", "kb", "flow"):
            path = os.path.join(ROOT, "plugins", name, "tests", "smoke", "smoke.json")
            if not os.path.isfile(path):
                self.skipTest("plugins/%s not merged yet" % name)
            with open(path, encoding="utf-8") as handle:
                spec = json.load(handle)
            self.assertEqual(spec["plugin"], name)
            self.assertTrue(any(c["id"] == "S0-4" for c in spec["claude_checks"]), name)
            for c in spec["claude_checks"]:
                self.assertTrue(c["prompt"].strip() and c["expect"].strip(), c["id"])
            for p in spec.get("hook_probes", []):
                self.assertIn(p["event"], preload_measure.EVENTS)
                self.assertIn(p.get("expect", "any"), ("any", "line", "silent"))


STREAM_HIT = "\n".join([
    '{"type":"system","subtype":"init"}',
    '{"type":"assistant","message":{"content":[{"type":"text","text":"ok"},'
    '{"type":"tool_use","name":"Skill","input":{"skill":"q-design:web"}}]}}',
    'not json',
])
STREAM_OTHER = '{"type":"assistant","message":{"content":[{"type":"tool_use","name":"Read","input":{"file_path":"a"}},' \
               '{"type":"tool_use","name":"Skill","input":{"command":"/q-kb:search"}}]}}'


class TriggerRun(Base):
    def test_skill_call_is_found_in_stream_json(self):
        self.assertEqual(trigger_eval.skills_called(STREAM_HIT), ["q-design:web"])
        self.assertEqual(trigger_eval.skills_called(STREAM_OTHER), ["q-kb:search"])
        self.assertEqual(trigger_eval.skills_called('{"type":"result"}'), [])
        self.assertTrue(trigger_eval.is_skill("q-design:web", "q-design", "web"))
        self.assertFalse(trigger_eval.is_skill("q-design:print", "q-design", "web"))

    def test_score(self):
        report = {"cases": [
            {"plugin": "d", "skill": "web", "id": "web-en-t01", "lang": "en", "should_trigger": True,
             "runs": [{"triggered": True, "skills": ["d:web"]}, {"triggered": True, "skills": ["d:web"]},
                      {"triggered": False, "skills": []}]},
            {"plugin": "d", "skill": "web", "id": "web-en-n01", "lang": "en", "should_trigger": False,
             "runs": [{"triggered": True, "skills": ["d:web"]}, {"triggered": True, "skills": ["d:web"]},
                      {"triggered": False, "skills": ["d:report"]}]},
        ]}
        code, out = quiet(trigger_eval.score, report, 0.8)
        self.assertEqual(code, 1)
        self.assertIn("FAIL web-en-n01", out)
        self.assertIn("d:report x1", out)
        self.assertIn("score: FAIL 1/2", out)
        code, out = quiet(trigger_eval.score, report, 0.5)
        self.assertEqual(code, 0)

    def test_plan_counts_and_run_needs_yes(self):
        root = self.make_root()
        write(os.path.join(root, "tools", "evals", "smoke-configs.json"),
              '{"configs": [{"name": "all", "plugins": ["demo"]}]}\n')
        code, out = quiet(trigger_eval.main, ["plan", "--root", root, "--runs", "3", "--tokens-per-run", "1000"])
        self.assertEqual(code, 0)
        self.assertIn("48 case(s) x 3 run(s) = 144 claude run(s)", out)
        self.assertIn("144,000", out)
        self.assertIn("--plugin-dir", out)
        self.assertIn("--max-turns 1", out)
        self.assertEqual(trigger_eval.main(["run", "--root", root, "--out", os.path.join(self.tmp, "r.json")]), 2)


class Preload(Base):
    def plugin(self, name, hook_body=None, desc="Short.", manual_desc=None):
        folder = os.path.join(self.tmp, name)
        write(os.path.join(folder, ".claude-plugin", "plugin.json"), '{"name": "%s", "version": "1.0.0"}\n' % name)
        write(os.path.join(folder, "skills", "one", "SKILL.md"), '---\nname: one\ndescription: "%s"\n---\n\n# one\n' % desc)
        if manual_desc:
            write(os.path.join(folder, "skills", "two", "SKILL.md"),
                  '---\nname: two\ndescription: "%s"\ndisable-model-invocation: true\n---\n' % manual_desc)
        if hook_body is not None:
            write(os.path.join(folder, "hooks", "say.sh"), hook_body)
            write(os.path.join(folder, "hooks", "hooks.json"), json.dumps({"hooks": {"UserPromptSubmit": [
                {"hooks": [{"type": "command", "command": 'bash "${CLAUDE_PLUGIN_ROOT}/hooks/say.sh"'}]}]}}))
            write(os.path.join(folder, "tests", "smoke", "smoke.json"), json.dumps({"plugin": name, "hook_probes": [
                {"event": "UserPromptSubmit", "prompt": "please write the report", "expect": "line"}]}))
        return folder

    def measure(self, *folders, budget=None):
        argv = sum((["--plugin-dir", f] for f in folders), [])
        if budget:
            path = os.path.join(self.tmp, "budget.json")
            write(path, json.dumps(budget))
            argv += ["--budget", path]
        return quiet(preload_measure.main, argv)

    def test_descriptions_counted_and_manual_apart(self):
        code, out = self.measure(self.plugin("p1", desc="x" * 50, manual_desc="y" * 30))
        self.assertEqual(code, 0, out)
        self.assertIn("descriptions    50  manual-only    30", out)

    def test_description_budget_exceeded(self):
        with open(os.path.join(TOOLS, "budget.json"), encoding="utf-8") as handle:
            budget = json.load(handle)
        budget["always_on_all"]["max_description_chars"] = 70
        code, out = self.measure(self.plugin("p1", desc="x" * 50), self.plugin("p2", desc="z" * 50), budget=budget)
        self.assertEqual(code, 1)
        self.assertIn("descriptions 100 > 70", out)

    @need_bash
    def test_sample_plugin_hook_is_silent_in_a_new_project(self):
        code, out = quiet(preload_measure.main, ["--plugin-dir", SAMPLE])
        self.assertEqual(code, 0, out)
        self.assertIn("SessionStart", out)
        self.assertIn("neutral", out)

    @need_bash
    def test_good_hook_once_per_session(self):
        body = "\n".join([
            "#!/bin/sh",
            "in=$(cat)",
            'case "$in" in *report*) ;; *) exit 0;; esac',
            "sid=$(printf '%s' \"$in\" | tr ',' '\\n' | grep session_id | tr -d '\" {}' | cut -d: -f2)",
            'f="$CLAUDE_PROJECT_DIR/.said-$sid"',
            '[ -f "$f" ] && exit 0',
            ': > "$f"',
            'echo "Use the writing skill."',
            ""])
        code, out = self.measure(self.plugin("p1", hook_body=body))
        self.assertEqual(code, 0, out)
        self.assertIn("probe1", out)
        self.assertIn("repeat1", out)

    @need_bash
    def test_hook_that_talks_on_every_prompt_fails(self):
        code, out = self.measure(self.plugin("p1", hook_body='#!/bin/sh\ncat >/dev/null\necho "Always here."\n'))
        self.assertEqual(code, 1)
        self.assertRegex(out, r"say\.sh\s+neutral\s+\d+ / 160 FAIL must print nothing in this case")
        self.assertRegex(out, r"say\.sh\s+repeat1\s+\d+ / 160 FAIL must print nothing in this case")

    @need_bash
    def test_long_hook_line_fails(self):
        body = '#!/bin/sh\nin=$(cat)\ncase "$in" in *report*) printf "%0200d\\n" 0;; esac\n'
        code, out = self.measure(self.plugin("p1", hook_body=body))
        self.assertEqual(code, 1)
        self.assertIn("200 characters > 160", out)

    @need_bash
    def test_hook_exit_code_must_be_zero(self):
        code, out = self.measure(self.plugin("p1", hook_body='#!/bin/sh\ncat >/dev/null\nexit 3\n'))
        self.assertEqual(code, 1)
        self.assertIn("exit 3", out)


class Smoke(Base):
    def make_root_with_sample(self, keep=None):
        root = os.path.join(self.tmp, "repo")
        shutil.copytree(TOOLS, os.path.join(root, "tools"), ignore=shutil.ignore_patterns("__pycache__", "*.pyc", "tests"))
        plugin = os.path.join(root, "plugins", "probe")
        shutil.copytree(SAMPLE, plugin, ignore=shutil.ignore_patterns("__pycache__", "*.pyc"))
        write(os.path.join(plugin, "tests", "smoke", "smoke.json"), json.dumps({
            "plugin": "probe", "setup": {"args": []}, "keep_after_uninstall": keep or [],
            "hook_probes": [], "claude_checks": [{"id": "S0-4", "prompt": "List the skills.", "expect": "probe:probe-hello"}]}))
        write(os.path.join(root, "tools", "evals", "smoke-configs.json"),
              '{"configs": [{"name": "probe", "plugins": ["probe"]}]}\n')
        return root

    def run_smoke(self, root, *extra):
        return quiet(smoke_run.main, ["--root", root, "--config", "probe"] + list(extra))

    def terms(self, *words):
        path = os.path.join(self.tmp, "solo.txt")
        write(path, "# test words\n" + "\n".join(words) + "\n")
        return path

    # The sample hook writes .probe/hook-runs.log during the PRE step; it is listed here.
    KNOWN_LEFT = [".probe/*"]

    @unittest.skipUnless(shutil.which("git"), "git not found")
    def test_sample_plugin_passes_every_offline_step(self):
        root = self.make_root_with_sample(keep=self.KNOWN_LEFT)
        code, out = self.run_smoke(root, "--solo-terms", self.terms("ZQXVNEVERUSED"))
        self.assertEqual(code, 0, out)
        for step in ("S0-1", "S0-2", "S0-3", "S0-5", "S0-6", "PRE", "S0-7"):
            self.assertIn("[ok  ] " + step, out)
        self.assertIn("smoke probe: OK", out)

    @unittest.skipUnless(shutil.which("git"), "git not found")
    def test_file_left_after_uninstall_fails(self):
        code, out = self.run_smoke(self.make_root_with_sample(keep=["CLAUDE.md"]))
        self.assertEqual(code, 1, out)
        self.assertIn("[FAIL] S0-7", out)
        self.assertIn(".probe/hook-runs.log", out)

    def test_solo_word_in_an_installed_file_fails_and_is_masked(self):
        code, out = self.run_smoke(self.make_root_with_sample(), "--solo-terms", self.terms("probe"))
        self.assertEqual(code, 1, out)
        self.assertIn("[FAIL] S0-5", out)
        self.assertIn("term#1", out)
        self.assertNotIn("CLAUDE.md:1: probe", out)

    def test_solo_word_in_a_script_is_not_counted(self):
        folder = os.path.join(self.tmp, "proj")
        write(os.path.join(folder, "notes.md"), "ask the WORDX first\n")
        write(os.path.join(folder, "run.py"), "role = 'WORDX'\n")
        write(os.path.join(folder, "WORDX.txt"), "fine\n")
        hits = smoke_run.scan_solo(folder, ["WORDX"])
        self.assertEqual(sorted((h[0], h[1]) for h in hits), [("WORDX.txt", 0), ("notes.md", 1)])
        self.assertEqual(smoke_run.scan_solo(folder, ["wordx"]), [])

    def test_without_word_list_the_step_is_skipped(self):
        code, out = self.run_smoke(self.make_root_with_sample())
        self.assertIn("[SKIP] S0-5 no solo word list", out)

    def test_print_claude_runs_nothing(self):
        code, out = self.run_smoke(self.make_root_with_sample(), "--print-claude")
        self.assertEqual(code, 0)
        self.assertIn('claude -p "List the skills."', out)
        self.assertIn("expect: probe:probe-hello", out)
        self.assertNotIn("S0-1", out)

    def test_unknown_set_is_a_usage_error(self):
        self.assertEqual(quiet(smoke_run.main, ["--root", self.make_root_with_sample(), "--config", "nope"])[0], 2)


# ---- run results, validity and resume -------------------------------------------------------------------
VALID_STREAM = '{"type":"system","subtype":"init"}\n{"type":"result","subtype":"success","is_error":false}\n'


class FakeClaude:
    """Stands in for the claude command: the tests never start the real one."""

    def __init__(self, stream=VALID_STREAM, stop_after=None):
        self.stream, self.stop_after, self.calls = stream, stop_after, 0

    def __call__(self, argv, cwd, timeout):
        if self.stop_after is not None and self.calls >= self.stop_after:
            raise KeyboardInterrupt("run interrupted by the test")
        self.calls += 1
        return 0, self.stream


class TriggerRunFix(Base):
    def setUp(self):
        super().setUp()
        saved = (trigger_eval.find_claude, trigger_eval.run_claude)
        self.addCleanup(lambda: (setattr(trigger_eval, "find_claude", saved[0]),
                                 setattr(trigger_eval, "run_claude", saved[1])))
        trigger_eval.find_claude = lambda: "claude-test-stub"
        self.root = self.make_root()
        write(os.path.join(self.root, "tools", "evals", "smoke-configs.json"),
              '{"configs": [{"name": "all", "plugins": ["demo"]}]}\n')
        self.out = os.path.join(self.tmp, "results.jsonl")

    def run_cases(self, fake, *extra):
        trigger_eval.run_claude = fake
        argv = ["run", "--yes", "--root", self.root, "--skill", "show", "--lang", "en", "--runs", "1",
                "--out", self.out] + list(extra)
        return quiet(trigger_eval.main, argv)

    def test_run_never_starts_claude_without_yes_or_with_out_inside_the_repository(self):
        trigger_eval.find_claude = lambda: None
        fake = FakeClaude(stop_after=0)
        trigger_eval.run_claude = fake
        self.assertEqual(quiet(trigger_eval.main, ["run", "--root", self.root, "--out", self.out])[0], 2)
        inside = os.path.join(self.root, "results.jsonl")
        self.assertEqual(quiet(trigger_eval.main, ["run", "--yes", "--root", self.root, "--out", inside])[0], 2)
        self.assertEqual(fake.calls, 0)
        self.assertFalse(os.path.exists(inside))

    def test_run_validity_from_the_stream(self):
        self.assertTrue(trigger_eval.run_valid(VALID_STREAM))
        self.assertTrue(trigger_eval.run_valid('{"type":"result","subtype":"error_max_turns","is_error":true}'))
        self.assertFalse(trigger_eval.run_valid('{"type":"result","subtype":"error_during_execution","is_error":true}'))
        self.assertFalse(trigger_eval.run_valid(""))
        self.assertFalse(trigger_eval.run_valid('{"type":"system","subtype":"init"}'))

    def test_invalid_runs_are_counted_apart_and_fail_the_score(self):
        code, out = self.run_cases(FakeClaude(stream=""))
        self.assertEqual(code, 1, out)
        self.assertIn("invalid runs: 8", out)
        self.assertIn("score: FAIL 0/8", out)
        code, out = quiet(trigger_eval.main, ["score", self.out])
        self.assertIn("invalid runs: 8", out)

    def test_results_are_saved_per_case_and_resume_runs_only_the_rest(self):
        with self.assertRaises(KeyboardInterrupt):
            self.run_cases(FakeClaude(stop_after=3))
        with open(self.out, encoding="utf-8") as handle:
            lines = [json.loads(line) for line in handle if line.strip()]
        self.assertEqual(lines[0]["tool"], "trigger_eval")
        self.assertEqual(len(lines), 4)  # header + the 3 cases paid before the stop
        self.assertEqual(self.run_cases(FakeClaude())[0], 2)  # an existing file is never overwritten
        fake = FakeClaude()
        code, out = self.run_cases(fake, "--resume")
        self.assertEqual(fake.calls, 5, out)
        self.assertIn("resume: 3 case(s) already complete, 5 to run", out)
        self.assertIn("score: FAIL 3/8 case(s)", out)  # no skill called: only the 3 should-not cases pass

    def test_cut_last_line_is_skipped_and_its_case_runs_again(self):
        with self.assertRaises(KeyboardInterrupt):
            self.run_cases(FakeClaude(stop_after=3))
        with open(self.out, encoding="utf-8") as handle:
            text = handle.read()
        write(self.out, text[:len(text) - 25])  # the 3rd case line is cut, no line break at the end
        code, out = quiet(trigger_eval.main, ["score", self.out])
        self.assertNotEqual(code, 2, out)
        fake = FakeClaude()
        code, out = self.run_cases(fake, "--resume")
        self.assertEqual(fake.calls, 6, out)
        self.assertIn("resume: 2 case(s) already complete, 6 to run", out)
        code, out = quiet(trigger_eval.main, ["score", self.out])
        self.assertIn("score: FAIL 3/8 case(s)", out)  # all 8 cases readable again

    def test_resume_with_another_config_is_refused(self):
        write(os.path.join(self.root, "tools", "evals", "smoke-configs.json"),
              '{"configs": [{"name": "all", "plugins": ["demo"]}, {"name": "other", "plugins": ["demo"]}]}\n')
        with self.assertRaises(KeyboardInterrupt):
            self.run_cases(FakeClaude(stop_after=2))
        fake = FakeClaude()
        code, _out = self.run_cases(fake, "--resume", "--config", "other")
        self.assertEqual(code, 2)
        self.assertEqual(fake.calls, 0)

    def test_score_fails_while_a_run_is_invalid_even_when_the_valid_runs_pass(self):
        ok = {"valid": True, "triggered": True, "skills": ["demo:show"]}
        report = {"cases": [{"id": "show-en-t01", "plugin": "demo", "skill": "show", "lang": "en",
                             "should_trigger": True, "runs": [ok, ok, ok, {"valid": False, "error": "timeout"}]}]}
        code, out = quiet(trigger_eval.score, report, 0.5)
        self.assertIn("invalid runs: 1", out)
        self.assertIn("score: FAIL 1/1", out)
        self.assertEqual(code, 1)

    def test_bare_skill_name_is_not_the_plugin_skill(self):
        self.assertFalse(trigger_eval.is_skill("web", "q-design", "web"))
        self.assertTrue(trigger_eval.is_skill("q-design:web", "q-design", "web"))


BAD_INSTALLER = "\n".join([
    "import os, sys",
    "target = sys.argv[sys.argv.index('--target') + 1]",
    "path = os.path.join(target, 'CLAUDE.md')",
    "if '--apply' not in sys.argv and '--uninstall' not in sys.argv and os.path.exists(path):",
    "    with open(path, 'a') as handle:",
    "        handle.write('changed by a dry run\\n')",
    ""])


class SmokeFix(Base):
    make_root_with_sample = Smoke.make_root_with_sample
    run_smoke = Smoke.run_smoke
    KNOWN_LEFT = Smoke.KNOWN_LEFT

    @unittest.skipUnless(shutil.which("git"), "git not found")
    def test_keep_installed_keeps_the_installed_project_with_the_check_files(self):
        root = self.make_root_with_sample()
        spec_path = os.path.join(root, "plugins", "probe", "tests", "smoke", "smoke.json")
        with open(spec_path, encoding="utf-8") as handle:
            spec = json.load(handle)
        spec["claude_checks"].append({"id": "PR-1", "prompt": "Read docs/a.md.", "expect": "its text",
                                      "files": {"docs/a.md": "hello\n", ".probe-settings.json": "{}\n"}})
        write(spec_path, json.dumps(spec))
        code, out = self.run_smoke(root, "--keep-installed")
        kept = [line.split(": ", 1)[1].strip() for line in out.splitlines() if "kept (installed): " in line]
        self.assertEqual(len(kept), 1, out)
        self.addCleanup(shutil.rmtree, kept[0], True)
        self.assertIn("[SKIP] S0-7 not run: project kept installed", out)
        self.assertNotIn("--uninstall", out)
        files = smoke_run.project_files(kept[0])
        self.assertIn("docs/a.md", files)
        self.assertNotIn(".probe-settings.json", files)  # settings files are created by hand just before their step
        self.assertIn("CLAUDE.md", files)
        with open(os.path.join(kept[0], "CLAUDE.md"), encoding="utf-8") as handle:
            self.assertTrue(handle.read().strip(), "CLAUDE.md is empty: the project is not installed")
        self.assertIn('cd "%s" && claude -p "Read docs/a.md."' % kept[0], out)
        self.assertIn('create just before this step, remove after it (changes the other steps): .probe-settings.json', out)

    @unittest.skipUnless(shutil.which("git"), "git not found")
    def test_dry_run_that_changes_a_file_fails(self):
        root = self.make_root_with_sample(keep=self.KNOWN_LEFT)
        bad = os.path.join(root, "plugins", "bad")
        write(os.path.join(bad, ".claude-plugin", "plugin.json"), '{"name": "bad", "version": "1.0.0"}\n')
        write(os.path.join(bad, "setup", "install.py"), BAD_INSTALLER)
        write(os.path.join(bad, "tests", "smoke", "smoke.json"), json.dumps({"plugin": "bad", "setup": {"args": []}}))
        write(os.path.join(root, "tools", "evals", "smoke-configs.json"),
              '{"configs": [{"name": "probe", "plugins": ["probe", "bad"]}]}\n')
        code, out = self.run_smoke(root)
        self.assertEqual(code, 1, out)
        self.assertIn("[FAIL] S0-3 bad: dry run exit 0, WROTE: 0 added, 0 removed, 1 changed", out)

    def test_utf16_text_is_scanned_and_unreadable_text_is_reported(self):
        folder = os.path.join(self.tmp, "proj")
        os.makedirs(folder)
        with open(os.path.join(folder, "notes.md"), "wb") as handle:
            handle.write("first\nask the WORDX\n".encode("utf-16"))
        with open(os.path.join(folder, "broken.txt"), "wb") as handle:
            handle.write(b"abc \xff\xc3 def\n")
        unread = []
        hits = smoke_run.scan_solo(folder, ["WORDX"], unread)
        self.assertEqual([(h[0], h[1]) for h in hits], [("notes.md", 2)])
        self.assertEqual(unread, ["broken.txt"])


if __name__ == "__main__":
    unittest.main()
