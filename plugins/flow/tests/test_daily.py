#!/usr/bin/env python3
"""test_daily.py - tests of scripts/cardflow/daily.py: one-day report from the step log, cards and tickets.

Usage: python -I -B tests/test_daily.py
The plugin folder is FLOW_PLUGIN_ROOT when set (a red-proof runner may point it at a mutated copy), else the parent
of tests/. Every test works in its own temporary project; test data is recognisable (demo-*, DEMO-TRANSCRIPT-MARKER).
"""
import contextlib
import importlib
import io
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
PLUGIN = os.environ.get("FLOW_PLUGIN_ROOT") or os.path.dirname(HERE)
SCRIPTS = os.path.join(PLUGIN, "scripts")
SCRIPT = os.path.join(SCRIPTS, "cardflow", "daily.py")
if SCRIPTS not in sys.path:
    sys.path.insert(0, SCRIPTS)
daily = importlib.import_module("cardflow.daily")

MARKER = "DEMO-TRANSCRIPT-MARKER"
DAY = "2026-12-07"
T1, T2, T3 = "T-20261207-01", "T-20261207-02", "T-20261206-03"
CONFIG = {"schema": 2, "mode": "solo"}


def ev(at, event, task, step="", session="demo-session-a", result="", note=""):
    return {"at": at, "event": event, "task": task, "step": step, "type": "", "session": session, "model": "",
            "result": result, "note": note}


STEPS = [
    ev("2026-12-07T09:00:00", "start", T1, "BUILD"), ev("2026-12-07T10:00:00", "end", T1, "BUILD", result="OK"),
    ev("2026-12-07T10:00:00", "start", T1, "QA"), ev("2026-12-07T10:30:00", "end", T1, "QA", result="OK"),
    ev("2026-12-07T11:00:00", "start", T2, "READ", session="demo-session-b"),
    ev("2026-12-07T11:30:00", "end", T2, "READ", session="demo-session-b", result="OK"),
    ev("2026-12-06T15:00:00", "start", T3, "PLAN"), ev("2026-12-06T16:00:00", "end", T3, "PLAN", result="OK"),
]


class DailyCase(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.mkdtemp(prefix="daily-test-")
        self.root = os.path.join(self.tmp, "project")
        os.makedirs(self.root)
        self.write(".workflow/workflow.config.json", json.dumps(CONFIG))
        self.steps(STEPS)
        self.card("001-demo-alpha", T1, "BUILDING", ["07/12 09:00 DRAFT > BUILDING LEAD", "06/12 08:00 DRAFT - LEAD"])
        self.card("002-demo-beta", T3, "READY", ["06/12 08:00 DRAFT - LEAD"])
        self.ticket("001-demo-alpha", 1, "LEAD", "BUILD", [("2026-12-07T09:05", "LEAD", "SENT"),
                                                           ("2026-12-07T09:50", "BUILD", "DONE")])
        self.ticket("001-demo-alpha", 2, "LEAD", "BUILD", [("2026-12-06T09:05", "LEAD", "SENT")])
        # a fake transcript and a turn file that must never be read
        self.write(".claude/projects/demo/x.jsonl", json.dumps({"text": MARKER}) + "\n")
        self.write(".workflow/log/turns/2026-12-07.jsonl", json.dumps({"text": MARKER}) + "\n")

    def tearDown(self):
        shutil.rmtree(self.tmp, ignore_errors=True)

    # helpers -----------------------------------------------------------------------------------------------
    def p(self, rel):
        return os.path.join(self.root, *rel.split("/"))

    def write(self, rel, text):
        path = self.p(rel)
        os.makedirs(os.path.dirname(path), exist_ok=True)
        with open(path, "w", encoding="utf-8", newline="\n") as handle:
            handle.write(text)

    def steps(self, events):
        self.write(".workflow/log/steps/2026-12.jsonl", "".join(json.dumps(e) + "\n" for e in events))

    def card(self, name, task, state, log):
        self.write("docs/cards/%s/CARD.md" % name,
                   "---\ncard: %s\ntask: %s\nstate: %s\n---\n\n# demo\n\n## State log\n%s\n\n## NEXT\n- x\n"
                   % (name, task, state, "\n".join("- " + x for x in log)))

    def ticket(self, card, n, frm, to, hist):
        data = {"card": card, "n": n, "from": frm, "to": to, "phase": "BUILD", "manifest_digest": "",
                "state": hist[-1][2], "agent": "",
                "history": [{"at": a, "by": b, "state": s, "note": "demo"} for a, b, s in hist]}
        self.write("docs/cards/%s/handoff/H-%02d.json" % (card, n), json.dumps(data))

    def config(self, **daily_cfg):
        self.write(".workflow/workflow.config.json", json.dumps(dict(CONFIG, daily=daily_cfg)))

    def run_cmd(self, *argv):
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            code = daily.main(list(argv), self.root)
        text = out.getvalue()
        self.assertNotIn(MARKER, text, "transcript text reached the output")
        self.assertLessEqual(len(text), 30000)
        return code, text

    def data(self, *argv):
        code, text = self.run_cmd("--date", DAY, "--json", *argv)
        self.assertEqual(code, 0, text)
        return json.loads(text)


class CollectTests(DailyCase):
    def test_counts_only_that_day(self):
        d = self.data()
        rows = dict((t["task"], t) for t in d["tasks"])
        self.assertEqual(sorted(rows), [T1, T2])
        self.assertEqual(rows[T1]["steps"], 2)
        self.assertEqual(rows[T1]["last_step"], "QA")
        self.assertEqual(rows[T2]["steps"], 1)
        self.assertEqual(d["totals"]["steps"], 3)
        self.assertEqual([c["card"] for c in d["cards"]], ["001-demo-alpha"])
        self.assertEqual(d["cards"][0]["state"], "BUILDING")
        self.assertEqual(len(d["cards"][0]["changes"]), 1)
        self.assertEqual([t["ticket"] for t in d["tickets"]], ["H-01"])
        self.assertEqual((d["totals"]["tickets_sent"], d["totals"]["tickets_done"]), (1, 1))

    def test_other_day_has_its_own_data(self):
        code, text = self.run_cmd("--date", "2026-12-06", "--json")
        d = json.loads(text)
        self.assertEqual([t["task"] for t in d["tasks"]], [T3])
        self.assertEqual([c["card"] for c in d["cards"]], ["001-demo-alpha", "002-demo-beta"])
        self.assertEqual((d["totals"]["tickets_sent"], d["totals"]["tickets_done"]), (1, 0))

    def test_percent_from_minutes(self):
        rows = dict((t["task"], t["percent"]) for t in self.data()["tasks"])
        self.assertEqual(rows, {T1: 75, T2: 25})

    def test_empty_day(self):
        code, text = self.run_cmd("--date", "2026-01-02")
        self.assertEqual(code, 0)
        self.assertIn("nothing to report", text)
        code, text = self.run_cmd("--date", "2026-01-02", "--apply")
        self.assertFalse(os.path.exists(self.p(".workflow/reports")))


class PercentTests(unittest.TestCase):
    def test_sum_is_100_and_multiples_of_5(self):
        for weights in ([90, 30], [1, 1, 1], [7, 3, 1, 1, 1, 1], [1.0] * 20, [100, 1, 1, 1, 1, 1, 1, 1],
                        [5.5, 0.3, 12, 99, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 400]):
            got = daily.percentages(weights)
            self.assertEqual(sum(got), 100, weights)
            self.assertTrue(all(x % 5 == 0 and x >= 5 for x in got), got)

    def test_largest_remainder(self):
        self.assertEqual(daily.percentages([90, 30]), [75, 25])
        self.assertEqual(daily.percentages([1, 1, 1]), [35, 35, 30])
        self.assertEqual(daily.percentages([100, 1, 1, 1]), [85, 5, 5, 5])


class FilterTests(DailyCase):
    def test_exclude_sessions(self):
        self.config(exclude_sessions=["Demo-Session-B"])
        d = self.data()
        self.assertEqual([t["task"] for t in d["tasks"]], [T1])
        self.assertEqual(d["tasks"][0]["percent"], 100)

    def test_task_prefixes(self):
        self.config(task_prefixes=[T2.lower()])
        d = self.data()
        self.assertEqual([t["task"] for t in d["tasks"]], [T2])
        self.assertEqual(d["cards"], [])
        self.assertEqual(d["tickets"], [])

    def test_exclude_covers_ticket_by(self):
        self.config(exclude_sessions=["BUILD"])
        d = self.data()
        self.assertEqual(d["totals"]["tickets_done"], 0)
        self.assertEqual(d["totals"]["tickets_sent"], 1)

    def test_bad_config_is_refused(self):
        self.config(exclude_sessions="demo-session-b")
        code, text = self.run_cmd("--date", DAY)
        self.assertEqual(code, 1)
        self.assertIn("daily.exclude_sessions must be a list", text)
        self.config(folder="../elsewhere")
        code, text = self.run_cmd("--date", DAY)
        self.assertEqual(code, 1)
        self.assertIn("plain relative path", text)


class ApplyTests(DailyCase):
    def test_dry_run_writes_nothing(self):
        code, text = self.run_cmd("--date", DAY)
        self.assertEqual(code, 0, text)
        self.assertIn(".workflow/reports/daily/%s.md" % DAY, text)
        self.assertIn("dry run", text)
        self.assertIn("next: flow.py daily --date %s --apply" % DAY, text)
        self.assertFalse(os.path.exists(self.p(".workflow/reports")))

    def test_apply_writes_the_default_path(self):
        code, text = self.run_cmd("--date", DAY, "--apply")
        self.assertEqual(code, 0, text)
        path = self.p(".workflow/reports/daily/%s.md" % DAY)
        self.assertTrue(os.path.isfile(path))
        with open(path, encoding="utf-8") as handle:
            body = handle.read()
        self.assertNotIn(MARKER, body)
        self.assertIn("# Daily report %s" % DAY, body)
        self.assertIn("| %s | 2 | QA | 75%% |" % T1, body)
        self.assertIn("## Cards that changed state", body)
        self.assertIn("| 001-demo-alpha | BUILDING |", body)
        self.assertIn("H-01", body)

    def test_apply_uses_configured_folder(self):
        self.config(folder="out/demo-daily")
        self.run_cmd("--date", DAY, "--apply")
        self.assertTrue(os.path.isfile(self.p("out/demo-daily/%s.md" % DAY)))

    def test_out_inside_and_outside(self):
        code, _t = self.run_cmd("--date", DAY, "--apply", "--out", "notes/demo-day.md")
        self.assertEqual(code, 0)
        self.assertTrue(os.path.isfile(self.p("notes/demo-day.md")))
        outside = os.path.join(self.tmp, "demo-outside.md")
        code, text = self.run_cmd("--date", DAY, "--apply", "--out", outside)
        self.assertEqual(code, 2, text)
        self.assertIn("outside the project", text)
        self.assertFalse(os.path.exists(outside))
        code, text = self.run_cmd("--date", DAY, "--apply", "--out", "../demo-up.md")
        self.assertEqual(code, 2, text)
        self.assertFalse(os.path.exists(os.path.join(self.tmp, "demo-up.md")))

    def test_script_entry_with_root(self):
        proc = subprocess.run([sys.executable, "-I", "-B", SCRIPT, "--root", self.root, "--date", DAY, "--apply"],
                              cwd=self.root, capture_output=True, timeout=120)
        text = proc.stdout.decode("utf-8", "replace")
        self.assertEqual(proc.returncode, 0, text + proc.stderr.decode("utf-8", "replace"))
        self.assertTrue(os.path.isfile(self.p(".workflow/reports/daily/%s.md" % DAY)))
        self.assertNotIn(MARKER, text)


class NoTranscriptTests(DailyCase):
    def test_marker_never_appears_anywhere(self):
        self.config(folder="out/demo-daily")
        for argv in (("--date", DAY), ("--date", DAY, "--json"), ("--date", DAY, "--apply")):
            self.run_cmd(*argv)
        with open(self.p("out/demo-daily/%s.md" % DAY), encoding="utf-8") as handle:
            self.assertNotIn(MARKER, handle.read())

    def test_never_opens_files_outside_the_three_sources(self):
        opened = []
        real_open = open

        def spy(path, *args, **kw):
            opened.append(os.path.abspath(str(path)))
            return real_open(path, *args, **kw)
        import builtins
        old = builtins.open
        builtins.open = spy
        try:
            self.run_cmd("--date", DAY, "--json")
        finally:
            builtins.open = old
        for path in opened:
            norm = path.replace("\\", "/")
            if not norm.startswith(self.root.replace("\\", "/")):
                continue
            self.assertNotIn("/.claude/", norm)
            self.assertNotIn("/turns/", norm)


class JsonAndLimitTests(DailyCase):
    def test_json_shape(self):
        d = self.data()
        for key in ("date", "tasks", "folded", "cards", "tickets", "totals", "truncated", "report"):
            self.assertIn(key, d)
        self.assertEqual(d["date"], DAY)
        self.assertFalse(d["report"]["written"])

    def test_screen_summary_is_capped(self):
        events = []
        for i in range(60):
            task = "T-20261207-%02d" % (i + 1)
            events += [ev("2026-12-07T09:%02d:00" % i, "start", task, "BUILD"),
                       ev("2026-12-07T09:%02d:30" % i, "end", task, "BUILD", result="OK")]
        self.steps(events)
        for i in range(30):
            self.card("%03d-demo-card-%02d" % (i + 1, i), T1, "BUILDING", ["07/12 09:00 DRAFT > BUILDING LEAD"])
            self.ticket("%03d-demo-card-%02d" % (i + 1, i), 1, "LEAD", "BUILD", [("2026-12-07T09:05", "LEAD", "SENT")])
        code, text = self.run_cmd("--date", DAY)
        self.assertEqual(code, 0)
        self.assertLessEqual(len(text.splitlines()), 40)
        self.assertIn("more row(s) in the report", text)
        self.assertTrue(text.splitlines()[-1].startswith("next:"))
        # each section has its own cap (12 task rows on screen), the 40-line cut is only a backstop
        task_rows = [ln for ln in text.splitlines() if re.match(r"^\s+\d+%\s", ln)]
        self.assertLessEqual(len(task_rows), 12)
        d = self.data()
        self.assertEqual(len(d["tasks"]), 20)
        self.assertEqual(sum(t["percent"] for t in d["tasks"]), 100)
        self.assertEqual(d["tasks"][-1]["task"], "(other 41 tasks)")
        self.assertEqual(len(d["folded"]), 41)

    def test_json_is_capped_at_30000_characters(self):
        for i in range(400):
            name = "%03d-demo-big-%03d" % (i + 1, i)
            self.card(name, T1, "BUILDING", ["07/12 09:%02d DRAFT > BUILDING LEAD %s" % (i % 60, "x" * 70)])
        code, text = self.run_cmd("--date", DAY, "--json")
        self.assertEqual(code, 0)
        self.assertLessEqual(len(text), 30000)
        d = json.loads(text)
        self.assertTrue(d["truncated"])
        self.assertEqual(d["totals"]["cards_changed"], 401)           # the totals still count everything


class UsageTests(DailyCase):
    def test_bad_date_exit_2_with_fix(self):
        for bad in ("07/12/2026", "2026-12-7", "2026-13-45", "yesterday", "2026-02-30"):
            code, text = self.run_cmd("--date", bad)
            self.assertEqual(code, 2, bad)
            self.assertIn("yyyy-MM-dd", text)
            self.assertIn("for example --date 2026-12-07", text)
        self.assertFalse(os.path.exists(self.p(".workflow/reports")))

    def test_missing_config_is_an_error(self):
        os.remove(self.p(".workflow/workflow.config.json"))
        code, text = self.run_cmd("--date", DAY)
        self.assertEqual(code, 1)
        self.assertIn("workflow.config.json", text)

    def test_unknown_option_exit_2(self):
        out = io.StringIO()
        with contextlib.redirect_stderr(out):
            code = daily.main(["--transcripts"], self.root)
        self.assertEqual(code, 2)

    def test_default_date_is_today(self):
        import datetime
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            code = daily.main(["--json"], self.root, today=datetime.date(2026, 12, 7))
        self.assertEqual(code, 0)
        self.assertEqual(json.loads(out.getvalue())["date"], DAY)


def main():
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    suite = unittest.defaultTestLoader.loadTestsFromModule(sys.modules[__name__])
    result = unittest.TextTestRunner(verbosity=1).run(suite)
    print("ran %d test(s), %d skipped" % (result.testsRun, len(result.skipped)))
    return 0 if result.wasSuccessful() else 1


if __name__ == "__main__":
    sys.exit(main())
