"""test_cards_steplog.py - steplog: named steps per task (start / end / wait / resume), report (tables, filters, CSV),
task-id aliases, purge (whole pairs only, to the trash with TRASH-LOG.md). Fake projects only.
Run: python -I -B tests/test_cards_steplog.py"""
import datetime
import json
import os
import sys
import uuid

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from cardtest import CardCase, P, main, new_card, rf, run, tree_hash, wf  # noqa: E402

T = "T-20260112-99"


def lines_of(f):
    if not os.path.isfile(f):
        return []
    return [l for l in rf(f).split("\n") if l]


def ev(at, event, task, step="", ty="", ses="S1", res="", note=""):
    def v(x):
        return "null" if x == "" else '"%s"' % x
    return ('{"at":"%s","event":"%s","task":"%s","step":%s,"type":%s,"session":%s,"model":null,"result":%s,"note":%s}'
            % (at, event, task, v(step), v(ty), v(ses), v(res), v(note)))


class StepLog(CardCase):
    def step(self, w, *args):
        return run("steplog", list(args), w)

    def test_start_end_wait_resume(self):
        w = self.tree("steplog")
        log = P(w, "process-log/steps/%s.jsonl" % datetime.datetime.now().strftime("%Y-%m"))
        self.refused(self.step(w, "start", T, "--step", "FOO", "--as", "Dev"), "unknown step code")
        self.refused(self.step(w, "start", "T-1", "--step", "BUILD", "--as", "Dev"), "is not a T-ID")
        self.refused(self.step(w, "start", T, "--step", "BUILD"), "--as")
        self.refused(self.step(w, "start", T, "--step", "OTHER", "--as", "Dev"), "OTHER needs --note")
        self.refused(self.step(w, "start", T, "--step", "BUILD", "--as", "Dev", "--type", "Bad Type"))
        secret = "Zq" + "x9Abcdefgh12345"
        r = self.step(w, "start", T, "--step", "BUILD", "--as", "Dev", "--note", "pass" + "word = \"" + secret + "\"")
        self.refused(r, "secret")
        self.assertNotIn(secret, r.out)
        self.refused(self.step(w, "start", T, "--step", "BUILD", "--as", "Dev", "--note",
                               "ring lo" + "cal_" + str(uuid.uuid4())), "session-id")
        self.refused(self.step(w, "start", T, "--step", "BUILD", "--as", "Dev", "--note", "x" * 301), "longer than 300")
        self.refused(self.step(w, "jump", T), "not start, end")
        self.assertFalse(os.path.exists(log), "no log written by a refusal")
        before = datetime.datetime.now().replace(microsecond=0)
        r = self.step(w, "start", T, "--step", "build", "--as", "Dev-1", "--type", "card", "--model", "Opus high",
                      "--note", "two\nlines")
        after = datetime.datetime.now()
        lines = lines_of(log)
        self.assertEqual(r.exit, 0, r.out)
        self.assertEqual(len(lines), 1)
        o = json.loads(lines[0])
        self.assertEqual(list(o.keys()), ["at", "event", "task", "step", "type", "session", "model", "result", "note"])
        at = datetime.datetime.strptime(o["at"], "%Y-%m-%dT%H:%M:%S")
        self.assertTrue(before - datetime.timedelta(seconds=1) <= at <= after + datetime.timedelta(seconds=1))
        self.assertEqual((o["event"], o["step"], o["type"], o["session"], o["model"], o["note"], o["result"]),
                         ("start", "BUILD", "card", "Dev-1", "Opus high", "two lines", None))
        with open(log, "rb") as handle:
            raw = handle.read()
        self.assertEqual(raw[:1], b"{", "UTF-8 without BOM")
        self.assertTrue(raw.endswith(b"}\n"), "LF line end")
        b1 = rf(log)
        r = self.step(w, "start", T, "--step", "BUILD", "--as", "Dev-1")
        self.refused(r, "already started")
        self.assertEqual(rf(log), b1)
        self.assertEqual(self.step(w, "start", T, "--step", "BUILD", "--as", "Dev-2").exit, 0, "a parallel part")
        self.refused(self.step(w, "wait", T), "wait needs --note")
        self.refused(self.step(w, "resume", T), "not waiting")
        self.assertEqual(self.step(w, "wait", T, "--note", "owner chooses A or B", "--as", "Lead-1").exit, 0)
        self.refused(self.step(w, "wait", T, "--note", "again"), "already waiting")
        r = self.step(w, "resume", T)
        self.assertEqual(r.exit, 0, r.out)
        self.assertIn("waited", r.out)
        b2 = rf(log)
        self.refused(self.step(w, "end", T, "--step", "BUILD"), "give --as")
        self.refused(self.step(w, "end", T, "--step", "BUILD", "--as", "Dev-2", "--result", "maybe"))
        self.assertEqual(rf(log), b2)
        r = self.step(w, "end", T, "--step", "BUILD", "--as", "Dev-2", "--result", "partial")
        last = json.loads(lines_of(log)[-1])
        self.assertEqual(r.exit, 0, r.out)
        self.assertEqual((last["event"], last["result"], last["session"]), ("end", "PARTIAL", "Dev-2"))
        r = self.step(w, "end", T, "--step", "BUILD")
        last = json.loads(lines_of(log)[-1])
        self.assertEqual(r.exit, 0, r.out)
        self.assertEqual((last["session"], last["result"], last["type"], last["model"]), ("Dev-1", "OK", "card",
                                                                                           "Opus high"))
        b3 = rf(log)
        self.refused(self.step(w, "end", T, "--step", "BUILD"), "no open start")
        self.assertEqual(rf(log), b3)
        all_lines = lines_of(log)
        self.assertEqual(len([json.loads(l) for l in all_lines]), 6)
        self.assertTrue(b3.startswith(b1), "append-only")

    def report_tree(self):
        w = self.tree("steplog-report")
        d = P(w, "process-log/steps")
        oct_ = [ev("2026-10-31T23:50:00", "start", "31_01-late-task", "INTAKE", "translate"),
                ev("2026-10-31T23:58:00", "end", "31_01-late-task", "INTAKE", "translate", "S1", "OK")]
        nov = [ev("2026-10-31T23:59:00", "start", "31_01-late-task", "BUILD", "translate"),
               ev("2026-11-01T00:09:00", "end", "31_01-late-task", "BUILD", "translate", "S1", "OK"),
               ev("2026-11-05T10:00:00", "start", "T-20260105-01", "INTAKE", "card"),
               ev("2026-11-05T10:05:00", "end", "T-20260105-01", "INTAKE", "card", "S1", "OK"),
               ev("2026-11-05T10:05:00", "start", "T-20260105-01", "BUILD", "card"),
               ev("2026-11-05T10:20:00", "wait", "T-20260105-01", "", "", "S1", "", "owner: A or B"),
               ev("2026-11-05T10:30:00", "resume", "T-20260105-01"),
               ev("2026-11-05T10:45:00", "end", "T-20260105-01", "BUILD", "card", "S1", "OK"),
               ev("2026-11-05T10:45:00", "start", "T-20260105-01", "QA", "card", "S2"),
               ev("2026-11-05T11:00:00", "end", "T-20260105-01", "QA", "card", "S2", "NG"),
               ev("2026-11-06T09:00:00", "start", "024-other-card", "INTAKE", "card"),
               ev("2026-11-06T09:10:00", "end", "024-other-card", "INTAKE", "card", "S1", "OK"),
               ev("2026-11-06T09:10:00", "start", "024-other-card", "BUILD", "card"),
               ev("2026-11-06T09:40:00", "end", "024-other-card", "BUILD", "card", "S1", "OK"),
               ev("2026-11-06T09:40:00", "start", "024-other-card", "QA", "card", "S2"),
               ev("2026-11-06T09:50:00", "end", "024-other-card", "QA", "card", "S2", "OK"),
               ev("2026-11-07T08:00:00", "start", "07_01-odd-task", "READ", "report"),
               ev("2026-11-07T08:30:00", "end", "07_01-odd-task", "PLAN", "report", "S1", "OK"),
               ev("2026-11-07T08:40:00", "wait", "07_01-odd-task", "", "", "S1", "", "q"),
               "this is { not json",
               ev("2026-11-07T09:00:00", "resume", "024-other-card")]
        wf(os.path.join(d, "2026-10.jsonl"), "\n".join(oct_) + "\n")
        wf(os.path.join(d, "2026-11.jsonl"), "\n".join(nov) + "\n")
        wf(os.path.join(d, "notes.txt"), "not a log")
        return w

    def test_report(self):
        w = self.report_tree()
        r = self.step(w, "report")
        o = r.out
        self.assertEqual(r.exit, 0, o)
        for want in ("| T-20260105-01 | card | BUILD | S1 | 2026-11-05 10:05 | 2026-11-05 10:45 | 40.0 | 10.0 | OK |",
                     "| T-20260105-01 | card | QA | S2 | 2026-11-05 10:45 | 2026-11-05 11:00 | 15.0 | 0.0 | NG |",
                     "| 31_01-late-task | translate | BUILD | S1 | 2026-10-31 23:59 | 2026-11-01 00:09 | 10.0 |",
                     "| T-20260105-01 | card | 3 | 2026-11-05 10:00 | 2026-11-05 11:00 | 60.0 | 60.0 | 10.0 | 50.0 |",
                     "| card | 2 | usual: INTAKE > BUILD > QA |",
                     "| card | BUILD | 2 | 35.0 | 5.0 |",
                     "start without end: start 07_01-odd-task READ at 2026-11-07 08:00",
                     "end without start: end 07_01-odd-task PLAN",
                     "wait without resume: wait 07_01-odd-task",
                     "resume without wait: resume 024-other-card",
                     "unreadable line: process-log/steps/2026-11.jsonl:20"):
            self.assertIn(want, o)
        self.assertNotRegex(o, r"\| 07_01-odd-task \| report \| (READ|PLAN) \|")
        r = self.step(w, "report", "--task", "024-other-card")
        self.assertIn("| 024-other-card | card | BUILD", r.out)
        self.assertNotIn("| T-20260105-01 |", r.out)
        r = self.step(w, "report", "--type", "translate")
        self.assertIn("31_01-late-task", r.out)
        self.assertNotIn("| T-20260105-01 |", r.out)
        self.assertIn("| translate | 1 | usual: INTAKE > BUILD |", r.out)
        r = self.step(w, "report", "--from", "2026-11-06", "--to", "2026-11-06")
        self.assertIn("| 024-other-card |", r.out)
        self.assertNotIn("| T-20260105-01 |", r.out)
        self.assertNotIn("31_01-late-task", r.out)
        self.refused(self.step(w, "report", "--from", "06/11/2026"), "yyyy-MM-dd")
        csv = P(w, "out/steps report.csv")
        os.makedirs(os.path.dirname(csv))
        r = self.step(w, "report", "--csv", csv)
        with open(csv, "rb") as handle:
            raw = handle.read()
        text = raw[3:].decode("utf-8")
        rows = [l for l in text.split("\n") if l.strip()]
        self.assertEqual(r.exit, 0, r.out)
        self.assertEqual(raw[:3], b"\xef\xbb\xbf")
        self.assertEqual(len(rows), 9)
        self.assertEqual(rows[0].strip(), "task,type,step,session,model,start,end,minutes,waiting_minutes,result")
        self.assertRegex(text, r"(?m)^T-20260105-01,card,BUILD,S1,,2026-11-05 10:05,2026-11-05 10:45,40\.0,10\.0,OK\r?$")
        self.assertIn("4 unpaired event(s), 1 unreadable line", r.out)
        r = self.step(w, "report", "--csv", csv)
        self.refused(r, "never overwrites")
        with open(csv, "rb") as handle:
            self.assertEqual(handle.read(), raw)
        r = self.step(self.tree("steplog-empty"), "report")
        self.assertEqual(r.exit, 0, r.out)
        self.assertIn("- none", r.out)

    def test_aliases_and_csv_formula_guard(self):
        w = self.tree("steplog-alias")
        new_card(w, "024-fake-card", ("2026-11/12_05-fake-folder/out/tools/x",))     # CARD.md task: T-20260109-99
        wf(P(w, "lead/board.md"), "# board\n\n| Task | What | Who | State | QA | Folder | Note |\n|---|---|---|---|---|---|---|\n"
           "| T-20260110-05 | thing → card `030-board-card` | x | doing | no | `2026-11/10_04-board-folder/out/` | x |\n"
           "| T-20260110-06 | dup one | x | doing | no | `2026-11/10_09-dup-folder/out/` | x |\n"
           "| T-20260110-07 | dup two | x | doing | no | `2026-11/10_09-dup-folder/out/` | x |\n")
        log = P(w, "process-log/steps/%s.jsonl" % datetime.datetime.now().strftime("%Y-%m"))
        r = self.step(w, "start", "024-FAKE-CARD", "--step", "INTAKE", "--as", "S1", "--type", "card")
        self.assertEqual(r.exit, 0, r.out)
        self.assertEqual(json.loads(lines_of(log)[0])["task"], "024-fake-card")
        self.assertIn("(= T-20260109-99)", r.out)
        self.assertEqual(self.step(w, "end", "T-20260109-99", "--step", "INTAKE").exit, 0)
        r = self.step(w, "start", "12_05-Fake-Folder", "--step", "BUILD", "--as", "S1")
        r2 = self.step(w, "end", "t-20260109-99", "--step", "BUILD")
        self.assertEqual((r.exit, r2.exit), (0, 0), r.out + r2.out)
        self.assertEqual(json.loads(lines_of(log)[-1])["task"], "T-20260109-99")
        r = self.step(w, "start", "030-board-card", "--step", "QA", "--as", '=HYPERLINK("x")')
        r2 = self.step(w, "end", "T-20260110-05", "--step", "QA", "--as", '=HYPERLINK("x")')
        self.assertEqual((r.exit, r2.exit), (0, 0), r.out + r2.out)
        r = self.step(w, "start", "10_09-dup-folder", "--step", "READ", "--as", "@S2")
        r2 = self.step(w, "end", "T-20260110-06", "--step", "READ")
        self.assertEqual(r.exit, 0, r.out)
        self.assertNotIn("(= ", r.out)
        self.refused(r2, "no open start")
        self.step(w, "end", "10_09-dup-folder", "--step", "READ")
        o = self.step(w, "report").out
        for want in ("| T-20260109-99 | card | INTAKE |", "| T-20260109-99 | card | BUILD |", "| T-20260110-05 | - | QA |",
                     "| 10_09-dup-folder | - | READ |", "| T-20260109-99 | card | 2 |", "- 024-fake-card -> T-20260109-99",
                     "- 12_05-fake-folder -> T-20260109-99", "- 030-board-card -> T-20260110-05"):
            self.assertIn(want, o)
        self.assertNotIn("10_09-dup-folder ->", o)
        r = self.step(w, "report", "--task", "024-Fake-Card")
        self.assertIn("| T-20260109-99 | card | BUILD |", r.out)
        self.assertNotIn("T-20260110-05 |", r.out)
        csv = P(w, "r.csv")
        r = self.step(w, "report", "--csv", csv)
        c7 = rf(csv)
        self.assertEqual(r.exit, 0, r.out)
        self.assertIn(",\"'=HYPERLINK(\"\"x\"\")\",", c7)
        self.assertIn(",'@S2,", c7)
        self.assertNotRegex(c7, ",=|,@")

    def test_purge(self):
        w = self.tree("steplog-purge")
        today = datetime.datetime.combine(datetime.date.today(), datetime.time())

        def at(dd, hh, mm=0):
            return today - datetime.timedelta(days=dd) + datetime.timedelta(hours=hh, minutes=mm)

        def fmt(d):
            return d.strftime("%Y-%m-%dT%H:%M:%S")
        evs = [(at(20, 10), ev(fmt(at(20, 10)), "start", "T-20260101-01", "BUILD", "card"), True),     # A pair, old
               (at(20, 10, 30), ev(fmt(at(20, 10, 30)), "end", "T-20260101-01", "BUILD", "card", "S1", "OK"), True),
               (at(15, 9), ev(fmt(at(15, 9)), "start", "T-20260101-02", "BUILD", "card"), False),         # B new end
               (at(2, 9), ev(fmt(at(2, 9)), "end", "T-20260101-02", "BUILD", "card", "S1", "OK"), False),
               (at(14, 9), ev(fmt(at(14, 9)), "wait", "T-20260101-03", "", "", "S1", "", "q"), True),      # C old
               (at(13, 9), ev(fmt(at(13, 9)), "resume", "T-20260101-03"), True),
               (at(30, 9), ev(fmt(at(30, 9)), "start", "T-20260101-04", "READ", "card"), False),           # D open
               (at(25, 9), ev(fmt(at(25, 9)), "end", "T-20260101-05", "PLAN", "card", "S1", "OK"), True),  # E orphan
               (at(1, 9), ev(fmt(at(1, 9)), "start", "T-20260101-06", "QA", "card"), False),               # F recent
               (at(1, 10), ev(fmt(at(1, 10)), "end", "T-20260101-06", "QA", "card", "S1", "OK"), False)]
        sd = P(w, "process-log/steps")
        files = {}
        for t, line, _move in sorted(evs, key=lambda x: x[0]):
            files.setdefault(t.strftime("%Y-%m"), []).append(line)
        files[at(20, 10).strftime("%Y-%m")].append("this is { not json")
        for m, ls in files.items():
            wf(os.path.join(sd, m + ".jsonl"), "\n".join(ls) + "\n")
        td = P(w, "process-log/turns")
        days = {}
        for dd in (12, 11, 10, 3):
            days[dd] = (today - datetime.timedelta(days=dd)).strftime("%Y-%m-%d") + ".jsonl"
            wf(os.path.join(td, days[dd]), '{"at":"x","event":"Stop","session_id":"s","cwd":"d%d"}\n' % dd)
        wf(os.path.join(td, "notes.txt"), "not a day file")
        wf(P(w, "process-log/other.txt"), "outside steps / turns")
        tree0 = tree_hash(w)
        r = self.step(w, "purge")
        self.refused(r, "--as")
        self.assertEqual(tree_hash(w), tree0)
        self.refused(self.step(w, "purge", "--days", "0", "--as", "Tester"), "--days")
        r = self.step(w, "purge", "--days", "10", "--dry-run")
        self.assertEqual(r.exit, 0, r.out)
        self.assertIn("DRY RUN", r.out)
        self.assertRegex(r.out, r": 5 step line\(s\) from \d month file\(s\), 2 turn file\(s\)")
        self.assertEqual(tree_hash(w), tree0)
        self.assertFalse(os.path.exists(P(w, "_trash")))
        r = self.step(w, "purge", "--days", "10", "--as", "Tester")
        stamp = datetime.datetime.now().strftime("%Y%m%d")
        tb = P(w, "_trash/%s/process-log" % stamp)
        src_lines, tr_lines = [], []
        for m in files:
            src_lines += lines_of(os.path.join(sd, m + ".jsonl"))
            tr_lines += lines_of(os.path.join(tb, "steps", m + ".jsonl"))
        self.assertEqual(r.exit, 0, r.out)
        self.assertRegex(r.out, r"(?m)^OK: purge --days 10")
        self.assertIn(": 5 step line(s)", r.out)
        self.assertIn("2 turn file(s)", r.out)
        self.assertEqual(sorted(tr_lines), sorted(l for _t, l, mv in evs if mv))
        self.assertEqual(sorted(src_lines), sorted([l for _t, l, mv in evs if not mv] + ["this is { not json"]))
        self.assertEqual(sorted(os.listdir(os.path.join(tb, "turns"))), sorted([days[11], days[12]]))
        self.assertEqual(sorted(os.listdir(td)), sorted([days[10], days[3], "notes.txt"]))
        self.assertEqual(rf(P(w, "process-log/other.txt")), "outside steps / turns")
        self.assertIn('"cwd":"d12"', rf(os.path.join(tb, "turns", days[12])))
        tl = rf(P(w, "_trash/TRASH-LOG.md"))
        self.assertTrue(tl.startswith("# TRASH-LOG\n\nWritten by flow trash, one line per action. Size is in bytes.\n\n"
                                      "| Time | Action | Id | Original path | Trash path | Size | Reason | By |\n"),
                        "the table of the trash command")
        import re
        rows = [l for l in tl.split("\n") if re.match(r"^\| \d{4}-\d\d-\d\d \d{2}:\d{2}:\d\d \| (Move|MoveLines) \| - \| "
                                                      r"process-log/(steps|turns)/[^|]+ \| %s/process-log/(steps|turns)/"
                                                      r"[^|]+ \| \d+ \| process-log retention 10 days \| Tester \|$"
                                                      % stamp, l)]
        moved_months = set(t.strftime("%Y-%m") for t, _l, mv in evs if mv)
        self.assertEqual(len(rows), len(moved_months) + 2, tl)
        self.assertIn("| MoveLines |", tl)
        self.assertNotIn(w, tl, "TRASH-LOG.md holds project paths, not machine paths")
        r = self.step(w, "report")
        self.assertIn("| T-20260101-02 | card | BUILD |", r.out)
        self.assertIn("start without end: start T-20260101-04 READ", r.out)
        tree1 = tree_hash(w)
        r = self.step(w, "purge", "--days", "10", "--as", "Tester")
        self.assertEqual(r.exit, 0, r.out)
        self.assertIn(": 0 step line(s) from 0 month file(s), 0 turn file(s)", r.out)
        self.assertIn("1 open start", r.out)
        self.assertEqual(tree_hash(w), tree1)


if __name__ == "__main__":
    main()
