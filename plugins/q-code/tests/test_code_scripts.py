"""Tests for the scripts of the code plugin (unittest, temporary folders only):
  skills/debug/scripts/log_tags.py        leftover [DBG-<label>] debug log lines
  skills/change/scripts/shortcuts.py      "shortcut:" comments and their reasons
  skills/script/scripts/script_skeleton.py  script skeleton (new) and contract check (check)
plus structure tests of the three SKILL.md files (skipped while a SKILL.md does not exist yet).

Run from the repository root: python -I -B plugins/q-code/tests/test_code_scripts.py
The plugin under test is the environment variable CODE_PLUGIN_DIR (default: the parent of tests/).
"""
import ast
import json
import os
import re
import shlex
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

PLUGIN = Path(os.environ.get("CODE_PLUGIN_DIR") or Path(__file__).resolve().parent.parent).resolve()
LOG_TAGS = PLUGIN / "skills/debug/scripts/log_tags.py"
SHORTCUTS = PLUGIN / "skills/change/scripts/shortcuts.py"
SKELETON = PLUGIN / "skills/script/scripts/script_skeleton.py"
CRLF = chr(13) + chr(10)
STDLIB_OK = {"argparse", "ast", "fnmatch", "json", "os", "re", "sys"}


def run(script, args, cwd):
    proc = subprocess.run([sys.executable, "-I", "-B", str(script)] + [str(a) for a in args], cwd=str(cwd),
                          stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=120)
    out, err = (b.decode("utf-8", "replace").replace(CRLF, "\n") for b in (proc.stdout, proc.stderr))
    return proc.returncode, out, err


def put(root, rel, content):
    path = Path(root) / rel
    path.parent.mkdir(parents=True, exist_ok=True)
    if isinstance(content, bytes):
        path.write_bytes(content)
    else:
        path.write_text(content, encoding="utf-8", newline="\n")
    return path


class TmpCase(unittest.TestCase):
    def setUp(self):
        self._tmp = tempfile.TemporaryDirectory()
        self.tmp = Path(self._tmp.name)
        self.addCleanup(self._tmp.cleanup)

    def lines(self, text):
        return text.rstrip("\n").split("\n")


# ---------------------------------------------------------------------------------------------------
class LogTagsTests(TmpCase):
    def go(self, *args):
        return run(LOG_TAGS, args, self.tmp)

    def test_pass_when_no_tag(self):
        put(self.tmp, "a.py", "print('ok')\n")
        code, out, _ = self.go(".")
        self.assertEqual(code, 0)
        self.assertEqual(self.lines(out)[0], "log_tags: PASS; 0 tagged line(s) in 1 file(s) scanned")

    def test_default_path_is_current_folder(self):
        put(self.tmp, "a.py", "x = 1  # [DBG-H1] value\n")
        code, out, _ = self.go()
        self.assertEqual(code, 1)
        self.assertIn("a.py:1:", out)

    def test_fail_lists_lines_summary_first(self):
        put(self.tmp, "a.py", "x = 1\nprint('[DBG-H1] x', x)\nprint('[DBG-H2] y')\n")
        put(self.tmp, "src/b.js", "console.log('[DBG-H2] z')\n")
        code, out, _ = self.go(".")
        rows = self.lines(out)
        self.assertEqual(code, 1)
        self.assertEqual(rows[0], "log_tags: FAIL; 3 tagged line(s) in 2 file(s); labels H1, H2; "
                                  "2 file(s) scanned, 0 skipped")
        self.assertTrue(any("Fix:" in r and "remove these lines" in r for r in rows))
        self.assertIn("a.py:2: [DBG-H1] print('[DBG-H1] x', x)", rows)
        self.assertIn("src/b.js:1: [DBG-H2] console.log('[DBG-H2] z')", rows)

    def test_item_text_is_cut_at_120(self):
        put(self.tmp, "a.py", "    [DBG-H1] " + "y" * 300 + "\n")
        _, out, _ = self.go(".")
        item = [r for r in self.lines(out) if r.startswith("a.py:1:")][0]
        self.assertEqual(item, "a.py:1: [DBG-H1] " + ("[DBG-H1] " + "y" * 300)[:120])

    def test_label_filter(self):
        put(self.tmp, "a.py", "# [DBG-H1] one\n# [DBG-H2] two\n")
        code, out, _ = self.go(".", "--label", "H2")
        self.assertEqual(code, 1)
        self.assertIn("1 tagged line(s)", out.split("\n")[0])
        self.assertIn("a.py:2:", out)
        self.assertNotIn("a.py:1:", out)

    def test_label_filter_no_match_passes(self):
        put(self.tmp, "a.py", "# [DBG-H1] one\n")
        code, out, _ = self.go(".", "--label", "H9")
        self.assertEqual((code, out.split("\n")[0].startswith("log_tags: PASS; 0 tagged")), (0, True))

    def test_label_filter_second_tag_on_a_line(self):
        put(self.tmp, "a.py", "log('[DBG-H1] a [DBG-H2] b')\n")
        code, out, _ = self.go(".", "--label", "H2")
        self.assertEqual(code, 1)
        self.assertIn("[DBG-H2]", out)

    def test_label_rules(self):
        put(self.tmp, "a.py", "# [DBG-%s] ok\n# [DBG-%s] too long\n# [DBG-] empty\n# [DBG-a b] space\n"
            % ("A" * 32, "A" * 33))
        code, out, _ = self.go(".")
        self.assertEqual(code, 1)
        self.assertIn("1 tagged line(s)", out.split("\n")[0])
        self.assertIn("a.py:1:", out)
        self.assertNotIn("a.py:2:", out)

    def test_label_charset(self):
        put(self.tmp, "a.py", "# [DBG-h_2.x-y] ok\n")
        code, _, _ = self.go(".")
        self.assertEqual(code, 1)

    def test_invalid_label_is_unusable(self):
        put(self.tmp, "a.py", "x\n")
        code, _, err = self.go(".", "--label", "bad label!")
        self.assertEqual(code, 2)
        self.assertIn("Fix:", err)
        self.assertIn("rule", err)

    def test_missing_path_is_unusable(self):
        code, out, err = self.go("nope")
        self.assertEqual((code, out), (2, ""))
        self.assertTrue(err.startswith("log_tags: "))
        self.assertIn("Fix:", err)

    def test_skip_folders(self):
        for folder in (".git", "node_modules", "__pycache__", ".venv", "venv", "dist", "build", "target",
                       ".mypy_cache", ".pytest_cache"):
            put(self.tmp, folder + "/x.txt", "[DBG-H1] hidden\n")
        put(self.tmp, "src/ok.txt", "fine\n")
        code, out, _ = self.go(".")
        self.assertEqual(code, 0)
        self.assertIn("1 file(s) scanned", out)

    def test_nested_skip_folder(self):
        put(self.tmp, "pkg/node_modules/x.js", "[DBG-H1] hidden\n")
        code, _, _ = self.go(".")
        self.assertEqual(code, 0)

    def test_binary_and_big_files_are_skipped_and_counted(self):
        put(self.tmp, "bin.dat", b"\x00\x01[DBG-H1] binary\n")
        put(self.tmp, "big.txt", b"[DBG-H1] big\n" + b"x" * (2 * 1024 * 1024))
        put(self.tmp, "ok.txt", "fine\n")
        code, out, _ = self.go(".")
        self.assertEqual(code, 0)
        self.assertEqual(out.split("\n")[0], "log_tags: PASS; 0 tagged line(s) in 1 file(s) scanned, 2 skipped")

    def test_nul_after_first_8kb_is_text(self):
        put(self.tmp, "late.txt", b"x" * 9000 + b"\x00\n[DBG-H1] late\n")
        code, _, _ = self.go(".")
        self.assertEqual(code, 1)

    def test_exclude_glob(self):
        put(self.tmp, "src/a.py", "# [DBG-H1] a\n")
        put(self.tmp, "tests/t.py", "# [DBG-H1] t\n")
        put(self.tmp, "gen/x.min.js", "// [DBG-H1] m\n")
        code, out, _ = self.go(".", "--exclude", "tests/*", "--exclude", "*.min.js")
        self.assertEqual(code, 1)
        self.assertIn("src/a.py:1:", out)
        self.assertNotIn("tests/t.py", out)
        self.assertNotIn("x.min.js", out)

    def test_explicit_file_path(self):
        put(self.tmp, "a.py", "# [DBG-H1] a\n")
        put(self.tmp, "b.py", "# [DBG-H1] b\n")
        code, out, _ = self.go("a.py")
        self.assertEqual(code, 1)
        self.assertIn("a.py:1:", out)
        self.assertNotIn("b.py", out)

    def test_non_utf8_is_read_with_replacement(self):
        put(self.tmp, "l.txt", b"caf\xe9 [DBG-H1] latin\n")
        code, out, _ = self.go(".")
        self.assertEqual(code, 1)
        self.assertIn("l.txt:1:", out)

    def many(self, count=200):
        put(self.tmp, "big.py", "".join("print('[DBG-H1] line %d')\n" % i for i in range(count)))

    def test_default_output_is_capped_with_more_command(self):
        self.many()
        code, out, _ = self.go(".")
        rows = self.lines(out)
        self.assertEqual(code, 1)
        self.assertLessEqual(len(rows), 40)
        self.assertLessEqual(len(out.encode("utf-8")), 4096)
        self.assertTrue(rows[-1].startswith("... "), rows[-1])
        self.assertRegex(rows[-1], r"^\.\.\. \d+ more line\(s\)\. All of them: python log_tags\.py \. --full \S+$")
        self.assertTrue(rows[0].startswith("log_tags: FAIL; 200 tagged line(s)"))

    def test_more_command_runs_and_gives_all(self):
        self.many()
        _, out, _ = self.go(".")
        cmd = shlex.split(self.lines(out)[-1].split("All of them: ", 1)[1])
        self.assertEqual(cmd[:2], ["python", "log_tags.py"])
        code, out2, _ = run(LOG_TAGS, cmd[2:], self.tmp)
        self.assertEqual(code, 1)
        text = (self.tmp / cmd[-1]).read_text(encoding="utf-8")
        self.assertEqual(len([r for r in text.split("\n") if r.startswith("big.py:")]), 200)
        self.assertLessEqual(len(self.lines(out2)), 40)

    def test_full_file_and_refuse_existing(self):
        self.many(50)
        code, out, _ = self.go(".", "--full", "all.txt")
        self.assertEqual(code, 1)
        self.assertIn("full report: all.txt", out)
        text = (self.tmp / "all.txt").read_text(encoding="utf-8")
        self.assertEqual(len([r for r in text.split("\n") if r.startswith("big.py:")]), 50)
        before = (self.tmp / "all.txt").read_bytes()
        code, out, err = self.go(".", "--full", "all.txt")
        self.assertEqual((code, out), (2, ""))
        self.assertIn("Fix:", err)
        self.assertEqual((self.tmp / "all.txt").read_bytes(), before)

    def test_full_refusal_even_on_pass(self):
        put(self.tmp, "a.py", "x\n")
        put(self.tmp, "keep.txt", "keep")
        code, _, _ = self.go("a.py", "--full", "keep.txt")
        self.assertEqual(code, 2)
        self.assertEqual((self.tmp / "keep.txt").read_text(), "keep")

    def test_full_in_missing_folder_is_unusable(self):
        put(self.tmp, "a.py", "x\n")
        code, _, err = self.go("a.py", "--full", "nodir/all.txt")
        self.assertEqual(code, 2)
        self.assertIn("Fix:", err)

    def test_json_valid(self):
        put(self.tmp, "a.py", "# [DBG-H1] a\n")
        code, out, _ = self.go(".", "--json")
        data = json.loads(out)
        self.assertEqual(code, 1)
        self.assertTrue(data["summary"].startswith("log_tags: FAIL"))
        self.assertEqual(data["items"][0]["path"], "a.py")
        self.assertEqual(data["items"][0]["label"], "H1")
        self.assertIs(data["truncated"], False)

    def test_json_pass(self):
        put(self.tmp, "a.py", "x\n")
        code, out, _ = self.go(".", "--json")
        data = json.loads(out)
        self.assertEqual((code, data["result"], data["items"]), (0, "PASS", []))

    def test_json_is_capped(self):
        put(self.tmp, "big.py", "".join("%s # [DBG-H1] %s\n" % ("x" * 20, "y" * 90) for _ in range(1000)))
        code, out, _ = self.go(".", "--json")
        data = json.loads(out)
        self.assertEqual(code, 1)
        self.assertLessEqual(len(out), 30001)
        self.assertIs(data["truncated"], True)
        self.assertGreater(len(data["items"]), 10)
        self.assertLess(len(data["items"]), 1000)
        self.assertEqual([i["line"] for i in data["items"]], list(range(1, len(data["items"]) + 1)))
        self.assertIn("--full", data["next"])

    def test_json_full_file_is_not_capped(self):
        put(self.tmp, "big.py", "".join("%s # [DBG-H1] %s\n" % ("x" * 20, "y" * 90) for _ in range(1000)))
        code, out, _ = self.go(".", "--json", "--full", "all.json")
        self.assertLessEqual(len(out), 30001)
        self.assertEqual(len(json.loads((self.tmp / "all.json").read_text(encoding="utf-8"))["items"]), 1000)

    def test_vi_ui(self):
        put(self.tmp, "a.py", "# [DBG-H1] a\n")
        code, out, _ = self.go(".", "--ui", "vi")
        self.assertEqual(code, 1)
        self.assertTrue(out.startswith("log_tags: KHÔNG ĐẠT;"))
        self.assertIn("Sửa:", out)
        code, _, err = self.go("nope", "--ui", "vi")
        self.assertEqual(code, 2)
        self.assertIn("Sửa:", err)

    def test_bad_option_is_unusable(self):
        code, _, _ = self.go("--no-such-flag")
        self.assertEqual(code, 2)
        code, _, _ = self.go(".", "--ui", "fr")
        self.assertEqual(code, 2)


# ---------------------------------------------------------------------------------------------------
class ShortcutsTests(TmpCase):
    def go(self, *args):
        return run(SHORTCUTS, args, self.tmp)

    def one(self, text, name="f.txt"):
        put(self.tmp, name, text)
        return self.go(name)

    def test_starters_per_language(self):
        cases = {
            "py": "x = 1  # shortcut: no retry on timeout; add later",
            "js": "run();  // shortcut: no retry on timeout; add later",
            "c-block": "/* shortcut: no retry on timeout; add later */",
            "c-star": " * shortcut: no retry on timeout; add later",
            "sql": "select 1 -- shortcut: no retry on timeout; add later",
            "ini": "; shortcut: no retry on timeout; add later",
            "html": "<!-- shortcut: no retry on timeout; add later -->",
            "bat": "REM shortcut: no retry on timeout; add later",
            "vb": "' shortcut: no retry on timeout; add later",
            "tex": "x % shortcut: no retry on timeout; add later",
        }
        for name, line in cases.items():
            with self.subTest(name):
                code, out, _ = self.one(line + "\n", "case_%s.txt" % name)
                self.assertEqual(code, 0, out)
                self.assertIn("shortcuts: 1 found in 1 file(s); 0 without a reason", out.split("\n")[0])

    def test_marker_is_case_insensitive(self):
        code, out, _ = self.one("# SHORTCUT: no retry on timeout\n# Shortcut: skip validation for now\n")
        self.assertEqual(code, 0)
        self.assertIn("2 found", out.split("\n")[0])

    def test_string_without_comment_starter_is_not_counted(self):
        code, out, _ = self.one('x = "shortcut: no"\nname = \'shortcut: x\'\nprint("shortcut: not a comment")\n')
        self.assertEqual(code, 0)
        self.assertEqual(out.split("\n")[0], "shortcuts: 0 found in 0 file(s); 0 without a reason; 1 file(s) scanned")

    def test_marker_inside_a_word_is_not_counted(self):
        code, out, _ = self.one("# myshortcut: something long enough here\n")
        self.assertIn("0 found", out)
        self.assertEqual(code, 0)

    def test_closers_are_stripped(self):
        code, out, _ = self.one("/* shortcut: abcdefgh */\n")
        self.assertEqual(code, 0)
        self.assertIn("shortcut: abcdefgh", out)
        self.assertNotIn("*/", out)
        code, out, _ = self.one("<!-- shortcut: no -->\n", "g.txt")
        self.assertEqual(code, 1)

    def test_short_reason_fails(self):
        put(self.tmp, "a.py", "x = 1  # shortcut: no retry on timeout\ny = 2  # shortcut: tmp\n")
        put(self.tmp, "b.py", "z = 3  # shortcut: skip cache for now\n")
        code, out, _ = self.go(".")
        rows = self.lines(out)
        self.assertEqual(code, 1)
        self.assertEqual(rows[0], "shortcuts: 3 found in 2 file(s); 1 without a reason; 2 file(s) scanned")
        problem = [r for r in rows if r.startswith("a.py:2:")][0]
        self.assertIn('no reason after "shortcut:"', problem)
        self.assertIn("Fix: say what was skipped and why", problem)
        self.assertIn("a.py:1: shortcut: no retry on timeout", rows)
        self.assertIn("b.py:1: shortcut: skip cache for now", rows)

    def test_problems_come_before_ok_items(self):
        put(self.tmp, "a.py", "# shortcut: a fine long reason\n# shortcut: x\n")
        _, out, _ = self.go(".")
        rows = self.lines(out)
        self.assertIn("no reason", rows[1])
        self.assertTrue(rows[2].startswith("a.py:1:"))

    def test_reason_length_boundary(self):
        code, _, _ = self.one("# shortcut: 1234567\n")
        self.assertEqual(code, 1)
        code, _, _ = self.one("# shortcut: 12345678\n", "g.txt")
        self.assertEqual(code, 0)

    def test_empty_reason_fails(self):
        code, out, _ = self.one("# shortcut:\n")
        self.assertEqual(code, 1)
        self.assertIn("1 without a reason", out)

    def test_zero_shortcuts_is_a_pass(self):
        code, out, _ = self.one("plain text\n")
        self.assertEqual(code, 0)
        self.assertTrue(out.startswith("shortcuts: 0 found in 0 file(s); 0 without a reason; 1 file(s) scanned"))

    def test_many_ok_shortcuts_are_a_pass(self):
        put(self.tmp, "a.py", "".join("# shortcut: reason number %d here\n" % i for i in range(60)))
        code, out, _ = self.go(".")
        self.assertEqual(code, 0)
        self.assertIn("60 found", out.split("\n")[0])

    def test_missing_path_is_unusable(self):
        code, out, err = self.go("nope")
        self.assertEqual((code, out), (2, ""))
        self.assertIn("Fix:", err)
        self.assertTrue(err.startswith("shortcuts: "))

    def test_skip_rules(self):
        put(self.tmp, "node_modules/a.js", "// shortcut: x\n")
        put(self.tmp, ".git/a.txt", "# shortcut: x\n")
        put(self.tmp, "bin.dat", b"\x00# shortcut: x\n")
        put(self.tmp, "tests/t.py", "# shortcut: x\n")
        put(self.tmp, "src/ok.py", "# shortcut: a fine reason here\n")
        code, out, _ = self.go(".", "--exclude", "tests/*")
        self.assertEqual(code, 0)
        self.assertEqual(out.split("\n")[0],
                         "shortcuts: 1 found in 1 file(s); 0 without a reason; 1 file(s) scanned, 1 skipped")

    def test_output_cap_with_more_command(self):
        put(self.tmp, "a.py", "".join("# shortcut: x%d\n" % i for i in range(100)))
        code, out, _ = self.go(".")
        rows = self.lines(out)
        self.assertEqual(code, 1)
        self.assertLessEqual(len(rows), 40)
        self.assertLessEqual(len(out.encode("utf-8")), 4096)
        self.assertRegex(rows[-1], r"^\.\.\. \d+ more line\(s\)\. All of them: python shortcuts\.py \. --full \S+$")

    def test_full_file_and_refuse_existing(self):
        put(self.tmp, "a.py", "".join("# shortcut: x%d\n" % i for i in range(100)))
        code, out, _ = self.go(".", "--full", "all.txt")
        self.assertEqual(code, 1)
        text = (self.tmp / "all.txt").read_text(encoding="utf-8")
        self.assertEqual(len([r for r in text.split("\n") if r.startswith("a.py:")]), 100)
        code, out, err = self.go(".", "--full", "all.txt")
        self.assertEqual((code, out), (2, ""))
        self.assertIn("Fix:", err)

    def test_json_valid_and_capped(self):
        put(self.tmp, "a.py", "".join("%s # shortcut: %s\n" % ("x" * 20, "r" * 90) for _ in range(1000)))
        code, out, _ = self.go(".", "--json")
        data = json.loads(out)
        self.assertEqual(code, 0)
        self.assertLessEqual(len(out), 30001)
        self.assertIs(data["truncated"], True)
        self.assertTrue(data["summary"].startswith("shortcuts: 1000 found"))
        self.assertLess(len(data["items"]), 1000)

    def test_json_small(self):
        put(self.tmp, "a.py", "# shortcut: tmp\n")
        code, out, _ = self.go(".", "--json")
        data = json.loads(out)
        self.assertEqual((code, data["truncated"], data["items"][0]["has_reason"]), (1, False, False))

    def test_vi_ui(self):
        put(self.tmp, "a.py", "# shortcut: x\n")
        code, out, _ = self.go(".", "--ui", "vi")
        self.assertEqual(code, 1)
        self.assertTrue(out.startswith("shortcuts: tìm thấy 1 trong 1 file; 1 thiếu lý do"))
        self.assertIn("Sửa:", out)


# ---------------------------------------------------------------------------------------------------
GOOD = '''import argparse
import sys
OUTPUT_CAP = 30000


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--json", action="store_true")
    ap.add_argument("--full")
    ap.add_argument("--apply", action="store_true")
    args = ap.parse_args()
    if args.apply:
        open("out.txt", "w").write("x")
    print("bad input. Fix: give a file")
    return 1


sys.exit(main())
'''


class SkeletonTests(TmpCase):
    def go(self, *args):
        return run(SKELETON, args, self.tmp)

    def make(self, name, kind, out=None):
        args = ["new", name, "--kind", kind, "--apply"] + (["--out", out] if out else [])
        code, text, err = self.go(*args)
        self.assertEqual(code, 0, err)
        return self.tmp / (out or ".") / name

    def check_src(self, source, *flags):
        put(self.tmp, "s.py", source)
        return self.go("check", "s.py", *flags)

    def variant(self, old, new, base=GOOD):
        self.assertIn(old, base)
        return base.replace(old, new)

    # ---- new ----
    def test_new_dry_run_writes_nothing(self):
        code, out, _ = self.go("new", "order_check.py", "--kind", "read", "--out", "tools")
        self.assertEqual(code, 0)
        self.assertRegex(out, r"^script_skeleton: dry run; would write tools/order_check\.py \(\d+ lines\)\. "
                              r"To write: python script_skeleton\.py new order_check\.py --kind read --out tools --apply\n$")
        self.assertFalse((self.tmp / "tools").exists())

    def test_new_dry_run_without_out(self):
        code, out, _ = self.go("new", "a.py", "--kind", "write")
        self.assertEqual(code, 0)
        self.assertIn("would write a.py (", out)
        self.assertEqual(list(self.tmp.iterdir()), [])

    def test_new_apply_writes_and_creates_folder(self):
        path = self.make("stock_report.py", "write", "tools/sub")
        self.assertTrue(path.is_file())
        self.assertTrue(path.read_text(encoding="utf-8").startswith("#!/usr/bin/env python3"))

    def test_new_apply_refuses_existing(self):
        put(self.tmp, "a.py", "mine\n")
        code, out, err = self.go("new", "a.py", "--kind", "read", "--apply")
        self.assertEqual((code, out), (2, ""))
        self.assertIn("Fix:", err)
        self.assertEqual((self.tmp / "a.py").read_text(), "mine\n")

    def test_new_dry_run_refuses_existing_too(self):
        put(self.tmp, "a.py", "mine\n")
        code, _, err = self.go("new", "a.py", "--kind", "read")
        self.assertEqual(code, 2)
        self.assertIn("Fix:", err)

    def test_new_second_apply_keeps_first(self):
        path = self.make("a.py", "read")
        before = path.read_bytes()
        code, _, _ = self.go("new", "a.py", "--kind", "write", "--apply")
        self.assertEqual(code, 2)
        self.assertEqual(path.read_bytes(), before)

    def test_new_bad_names(self):
        for name in ("Bad.py", "1a.py", "a-b.py", "a.txt", "a", "_a.py", "a b.py", "a.PY", ".py"):
            with self.subTest(name):
                code, out, err = self.go("new", name, "--kind", "read", "--apply")
                self.assertEqual(code, 2)
                self.assertIn("Fix:", err)
        self.assertEqual(list(self.tmp.iterdir()), [])

    def test_new_needs_kind(self):
        code, _, _ = self.go("new", "a.py")
        self.assertEqual(code, 2)
        code, _, _ = self.go("new", "a.py", "--kind", "other")
        self.assertEqual(code, 2)

    def test_new_json(self):
        code, out, _ = self.go("new", "a.py", "--kind", "read", "--json")
        data = json.loads(out)
        self.assertEqual((code, data["written"], data["path"]), (0, False, "a.py"))
        self.assertTrue(data["summary"].startswith("script_skeleton: dry run"))

    def test_new_vi(self):
        code, out, _ = self.go("new", "a.py", "--kind", "read", "--ui", "vi")
        self.assertEqual(code, 0)
        self.assertTrue(out.startswith("script_skeleton: chạy thử; sẽ ghi a.py"))
        code, _, err = self.go("new", "Bad.py", "--kind", "read", "--ui", "vi")
        self.assertEqual(code, 2)
        self.assertIn("Sửa:", err)

    # ---- generated skeletons ----
    def test_generated_skeleton_passes_check(self):
        for kind in ("read", "write"):
            with self.subTest(kind):
                path = self.make("gen_%s.py" % kind, kind)
                code, out, _ = self.go("check", path.name)
                self.assertEqual(code, 0, out)
                self.assertTrue(out.startswith("script_skeleton check: PASS; 0 of 5 rule(s) failed; 0 warnings; gen_"), out)

    def test_generated_skeleton_runs(self):
        for kind in ("read", "write"):
            with self.subTest(kind):
                path = self.make("gen_%s.py" % kind, kind)
                put(self.tmp, "in/notes.txt", "one\ntwo\nthree\n")
                code, out, _ = run(path, ["--help"], self.tmp)
                self.assertEqual(code, 0)
                self.assertIn("--json", out)
                code, out, _ = run(path, ["in/notes.txt", "--json"], self.tmp)
                data = json.loads(out)
                self.assertEqual(code, 0)
                self.assertTrue(data["summary"].startswith("gen_%s: PASS" % kind))
                self.assertEqual(data["items"][0]["text"], "3 line(s)")
                self.assertIs(data["truncated"], False)
                code, out, _ = run(path, ["in/notes.txt"], self.tmp)
                self.assertEqual(code, 0)
                self.assertTrue(out.startswith("gen_%s: PASS; 1 item(s) from 1 file(s)" % kind))

    def test_generated_skeleton_errors_and_ui(self):
        path = self.make("gen_r.py", "read")
        code, out, err = run(path, ["nope"], self.tmp)
        self.assertEqual((code, out), (2, ""))
        self.assertIn("Fix:", err)
        put(self.tmp, "n.txt", "a\n")
        code, out, _ = run(path, ["n.txt", "--ui", "vi"], self.tmp)
        self.assertEqual(code, 0)
        self.assertTrue(out.startswith("gen_r: PASS; 1 mục từ 1 file"))
        code, _, err = run(path, ["nope", "--ui", "vi"], self.tmp)
        self.assertEqual(code, 2)
        self.assertIn("Sửa:", err)

    def test_generated_skeleton_full_refuses_existing(self):
        path = self.make("gen_r.py", "read")
        put(self.tmp, "n.txt", "a\n")
        put(self.tmp, "keep.txt", "keep")
        code, _, err = run(path, ["n.txt", "--full", "keep.txt"], self.tmp)
        self.assertEqual(code, 2)
        self.assertIn("Fix:", err)
        self.assertEqual((self.tmp / "keep.txt").read_text(), "keep")
        code, out, _ = run(path, ["n.txt", "--full", "new.txt"], self.tmp)
        self.assertEqual(code, 0)
        self.assertTrue((self.tmp / "new.txt").is_file())

    def test_generated_skeleton_caps_output(self):
        path = self.make("gen_r.py", "read")
        for i in range(700):
            put(self.tmp, "data/file_number_%04d.txt" % i, "x\n")
        code, out, _ = run(path, ["data"], self.tmp)
        rows = self.lines(out)
        self.assertEqual(code, 0)
        self.assertLessEqual(len(rows), 40)
        self.assertLessEqual(len(out.encode("utf-8")), 4096)
        self.assertRegex(rows[-1], r"^\.\.\. \d+ more line\(s\)\. All of them: python gen_r\.py data --full \S+$")
        code, out, _ = run(path, ["data", "--json"], self.tmp)
        data = json.loads(out)
        self.assertLessEqual(len(out), 30001)
        self.assertIs(data["truncated"], True)

    def test_generated_write_kind_is_a_dry_run_by_default(self):
        path = self.make("gen_w.py", "write")
        put(self.tmp, "n.txt", "a\nb\n")
        code, out, _ = run(path, ["n.txt"], self.tmp)
        self.assertEqual(code, 0)
        self.assertEqual(self.lines(out)[0], "gen_w: PASS; 1 item(s) from 1 file(s)")
        self.assertIn("dry run; would write gen_w_result.txt", out)
        self.assertIn("--apply", out)
        self.assertFalse((self.tmp / "gen_w_result.txt").exists())

    def test_generated_write_kind_apply_writes_then_refuses(self):
        path = self.make("gen_w.py", "write")
        put(self.tmp, "n.txt", "a\nb\n")
        code, out, _ = run(path, ["n.txt", "--apply"], self.tmp)
        self.assertEqual(code, 0)
        self.assertTrue((self.tmp / "gen_w_result.txt").is_file())
        before = (self.tmp / "gen_w_result.txt").read_bytes()
        code, _, err = run(path, ["n.txt", "--apply"], self.tmp)
        self.assertEqual(code, 2)
        self.assertIn("Fix:", err)
        code, _, _ = run(path, ["n.txt"], self.tmp)
        self.assertEqual(code, 2)
        self.assertEqual((self.tmp / "gen_w_result.txt").read_bytes(), before)

    def test_generated_write_kind_custom_output(self):
        path = self.make("gen_w.py", "write")
        put(self.tmp, "n.txt", "a\n")
        code, _, _ = run(path, ["n.txt", "--apply", "--output", "mine.txt"], self.tmp)
        self.assertEqual(code, 0)
        self.assertTrue((self.tmp / "mine.txt").is_file())

    def test_read_skeleton_has_no_apply(self):
        path = self.make("gen_r.py", "read")
        self.assertNotIn("--apply", path.read_text(encoding="utf-8"))

    # ---- check: each rule ----
    def test_check_good_script_passes(self):
        code, out, _ = self.check_src(GOOD)
        self.assertEqual(code, 0, out)
        self.assertEqual(self.lines(out)[0], "script_skeleton check: PASS; 0 of 5 rule(s) failed; 0 warnings; s.py")

    def test_check_c1_output_cap(self):
        code, out, _ = self.check_src(self.variant("OUTPUT_CAP = 30000", "LIMIT = 100"))
        self.assertEqual(code, 1)
        self.assertEqual(self.lines(out)[0], "script_skeleton check: FAIL; 1 of 5 rule(s) failed; 0 warnings; s.py")
        self.assertRegex(out, r"FAIL C1 .*Fix:")

    def test_check_c1_accepts_30_000_literal(self):
        code, _, _ = self.check_src(self.variant("OUTPUT_CAP = 30000", "LIMIT = 30_000"))
        self.assertEqual(code, 0)

    def test_check_c2_json(self):
        code, out, _ = self.check_src(self.variant('"--json"', '"--format"'))
        self.assertEqual(code, 1)
        self.assertRegex(out, r"FAIL C2 --json: no --json option\. Fix:")

    def test_check_c2_docstring_does_not_count(self):
        src = '"""Usage: --json prints json."""\n' + self.variant('"--json"', '"--format"')
        code, out, _ = self.check_src(src)
        self.assertEqual(code, 1)
        self.assertIn("FAIL C2", out)

    def test_check_c3_exit(self):
        code, out, _ = self.check_src(self.variant("sys.exit(main())", "sys.exit(0)"))
        self.assertEqual(code, 1)
        self.assertRegex(out, r"FAIL C3 .*Fix:")
        code, out, _ = self.check_src(self.variant("sys.exit(main())", "print('done')"))
        self.assertIn("FAIL C3", out)

    def test_check_c3_accepts_other_exit_forms(self):
        for form in ("sys.exit(1)", "raise SystemExit(2)", "exit(3)", "sys.exit(code)", "sys.exit('failed')"):
            with self.subTest(form):
                code, out, _ = self.check_src(self.variant("sys.exit(main())", form))
                self.assertEqual(code, 0, out)

    def test_check_c4_fix_hint(self):
        code, out, _ = self.check_src(self.variant("Fix: give", "give"))
        self.assertEqual(code, 1)
        self.assertRegex(out, r"FAIL C4 .*Fix:")

    def test_check_c4_docstring_does_not_count(self):
        src = '"""Fix: this is only the docstring."""\n' + self.variant("Fix: give", "give")
        code, out, _ = self.check_src(src)
        self.assertEqual(code, 1)
        self.assertIn("FAIL C4", out)

    def test_check_c5_writes_without_apply(self):
        bad = self.variant('"--apply"', '"--force"').replace("args.apply", "args.force")
        code, out, _ = self.check_src(bad)
        self.assertEqual(code, 1)
        self.assertRegex(out, r"FAIL C5 dry run: .*Fix:")

    def test_check_c5_each_write_form(self):
        forms = ['open("a.txt", "w")', 'open("a.txt", mode="a")', 'open("a.bin", "wb")',
                 'Path("a").write_text("x")', 'Path("a").write_bytes(b"x")', 'os.remove("a")',
                 'os.unlink("a")', 'Path("a").unlink()', 'shutil.rmtree("a")', 'shutil.move("a", "b")',
                 'os.rename("a", "b")']
        base = GOOD.replace('"--apply"', '"--force"').replace("args.apply", "args.force")
        base = base.replace('        open("out.txt", "w").write("x")', "        pass")
        for form in forms:
            with self.subTest(form):
                src = base.replace('    print("bad', "    %s\n    print(\"bad" % form)
                code, out, _ = self.check_src(src)
                self.assertEqual(code, 1, out)
                self.assertIn("FAIL C5", out)

    def test_check_c5_dry_run_or_apply_passes(self):
        code, _, _ = self.check_src(self.variant('"--apply"', '"--dry-run"'))
        self.assertEqual(code, 0)

    def test_check_c5_no_write_passes_without_apply(self):
        src = self.variant('"--apply"', '"--force"').replace("args.apply", "args.force").replace(
            '        open("out.txt", "w").write("x")', "        pass")
        code, _, _ = self.check_src(src)
        self.assertEqual(code, 0)

    def test_check_c5_full_report_in_x_mode_is_allowed(self):
        src = self.variant('"--apply"', '"--force"').replace("args.apply", "args.force").replace(
            'open("out.txt", "w")', 'open(args.full, "x")')
        code, out, _ = self.check_src(src)
        self.assertEqual(code, 0, out)
        code, out, _ = self.check_src(src.replace('"x")', '"w")'))
        self.assertEqual(code, 1)
        self.assertIn("FAIL C5", out)

    def test_check_c6_is_a_warning_only(self):
        code, out, _ = self.check_src(self.variant('"--full"', '"--out"'))
        self.assertEqual(code, 0)
        self.assertEqual(self.lines(out)[0], "script_skeleton check: PASS; 0 of 5 rule(s) failed; 1 warning; s.py")
        self.assertRegex(out, r"WARN C6 ")

    def test_check_c6_more_hint_is_enough(self):
        src = self.variant('"--full"', '"--out"').replace('print("bad', 'print("... {n} more line(s)")\n    print("bad')
        code, out, _ = self.check_src(src)
        self.assertEqual(self.lines(out)[0], "script_skeleton check: PASS; 0 of 5 rule(s) failed; 0 warnings; s.py")

    def test_check_counts_several_failures(self):
        src = self.variant('"--json"', '"--format"').replace("Fix: give", "give")
        code, out, _ = self.check_src(src)
        self.assertEqual(code, 1)
        self.assertEqual(self.lines(out)[0], "script_skeleton check: FAIL; 2 of 5 rule(s) failed; 0 warnings; s.py")

    def test_check_json(self):
        code, out, _ = self.check_src(self.variant('"--json"', '"--format"'), "--json")
        data = json.loads(out)
        self.assertEqual(code, 1)
        self.assertEqual(data["failed"], 1)
        self.assertEqual([r["status"] for r in data["rules"]], ["PASS", "FAIL", "PASS", "PASS", "PASS", "PASS"])
        self.assertTrue(data["summary"].startswith("script_skeleton check: FAIL"))

    def test_check_full_refuses_existing(self):
        put(self.tmp, "keep.txt", "keep")
        code, _, err = self.check_src(GOOD, "--full", "keep.txt")
        self.assertEqual(code, 2)
        self.assertIn("Fix:", err)
        self.assertEqual((self.tmp / "keep.txt").read_text(), "keep")
        code, out, _ = self.check_src(GOOD, "--full", "new.txt")
        self.assertEqual(code, 0)
        self.assertTrue((self.tmp / "new.txt").is_file())

    def test_check_vi(self):
        code, out, _ = self.check_src(self.variant('"--json"', '"--format"'), "--ui", "vi")
        self.assertEqual(code, 1)
        self.assertTrue(out.startswith("script_skeleton check: KHÔNG ĐẠT; 1 trên 5 quy tắc không đạt"
                                       if "KHÔNG ĐẠT" in out.split("\n")[0] else "script_skeleton check: FAIL; 1 trên 5"))
        self.assertIn("Sửa:", out)

    def test_check_unusable_inputs(self):
        put(self.tmp, "README.md", "# x\n")
        code, out, err = self.go("check", "README.md")
        self.assertEqual((code, out), (2, ""))
        self.assertIn("other languages by hand", err)
        self.assertIn("Fix:", err)
        code, _, err = self.go("check", "missing.py")
        self.assertEqual(code, 2)
        self.assertIn("Fix:", err)
        code, _, err = self.check_src("def broken(:\n    pass\n")
        self.assertEqual(code, 2)
        self.assertIn("syntax error", err)
        self.assertIn("Fix:", err)

    def test_the_three_scripts_pass_their_own_check(self):
        for script in (LOG_TAGS, SHORTCUTS, SKELETON):
            with self.subTest(script.name):
                code, out, _ = self.go("check", str(script))
                self.assertEqual(code, 0, out)
                self.assertIn("PASS; 0 of 5", out)
                self.assertIn(" 0 warnings;", out)


# ---------------------------------------------------------------------------------------------------
def msg_table(source):
    for node in ast.parse(source).body:
        if isinstance(node, ast.Assign) and any(isinstance(t, ast.Name) and t.id == "MSG" for t in node.targets):
            return ast.literal_eval(node.value)
    raise AssertionError("no MSG table")


def imports(source):
    names = set()
    for node in ast.walk(ast.parse(source)):
        if isinstance(node, ast.Import):
            names.update(a.name.split(".")[0] for a in node.names)
        elif isinstance(node, ast.ImportFrom) and node.level == 0:
            names.add((node.module or "").split(".")[0])
    return names


class ContractTests(TmpCase):
    def sources(self):
        out = {p.name: p.read_text(encoding="utf-8") for p in (LOG_TAGS, SHORTCUTS, SKELETON)}
        for kind in ("read", "write"):
            code, _, err = run(SKELETON, ["new", "gen_%s.py" % kind, "--kind", kind, "--apply"], self.tmp)
            self.assertEqual(code, 0, err)
            out["generated-" + kind] = (self.tmp / ("gen_%s.py" % kind)).read_text(encoding="utf-8")
        return out

    def test_msg_en_vi_have_the_same_keys(self):
        for name, source in self.sources().items():
            with self.subTest(name):
                table = msg_table(source)
                self.assertEqual(set(table), {"en", "vi"})
                self.assertEqual(sorted(table["en"]), sorted(table["vi"]))
                for key in table["en"]:
                    self.assertEqual(sorted(re.findall(r"\{(\w+)\}", table["en"][key])),
                                     sorted(re.findall(r"\{(\w+)\}", table["vi"][key])), key)

    def test_vi_messages_use_diacritics(self):
        for name, source in self.sources().items():
            with self.subTest(name):
                vi = msg_table(source)["vi"]
                accented = [k for k, v in vi.items() if any(ord(c) > 127 for c in v)]
                self.assertGreaterEqual(len(accented), 4)

    def test_errors_end_with_a_fix_hint(self):
        for name, source in self.sources().items():
            with self.subTest(name):
                table = msg_table(source)
                for key, text in table["en"].items():
                    if key.startswith("err_"):
                        self.assertIn("Fix:", text, key)
                for key, text in table["vi"].items():
                    if key.startswith("err_"):
                        self.assertIn("Sửa:", text, key)

    def test_standard_library_only(self):
        for name, source in self.sources().items():
            with self.subTest(name):
                self.assertLessEqual(imports(source), STDLIB_OK, imports(source) - STDLIB_OK)

    def test_python38_syntax(self):
        for name, source in self.sources().items():
            with self.subTest(name):
                ast.parse(source, feature_version=(3, 8))

    def test_docstring_has_usage_examples_and_exit_codes(self):
        for name, source in self.sources().items():
            with self.subTest(name):
                doc = ast.get_docstring(ast.parse(source)) or ""
                for word in ("Usage", "Examples", "Exit code"):
                    self.assertIn(word, doc)

    def test_no_machine_paths_in_scripts(self):
        for name, source in self.sources().items():
            with self.subTest(name):
                self.assertNotRegex(source, r"[A-Za-z]:\\\\|/Use[r]s/|/hom[e]/")


# ---------------------------------------------------------------------------------------------------
SKILLS = {"debug": "log_tags.py", "change": "shortcuts.py", "script": "script_skeleton.py"}
COMMANDS = {"debug": ("q code log-tags", "q code check-report"), "change": ("q code shortcuts",),
            "script": ("q code script-skeleton",)}
MISSING_Q = ('If the q command is missing, do not guess its output: follow the "Without q" lines of this skill, '
             "and say in the reply which checks did not run.")


def read_skill(skill):
    path = PLUGIN / "skills" / skill / "SKILL.md"
    if not path.is_file():
        return None, None, None
    text = path.read_text(encoding="utf-8")
    lines = text.split("\n")
    meta, body = {}, lines
    if lines and lines[0].strip() == "---":
        end = lines.index("---", 1) if "---" in lines[1:] else None
        if end is not None:
            for row in lines[1:end]:
                m = re.match(r"^([A-Za-z_-]+):\s*(.*)$", row)
                if m:
                    meta[m.group(1)] = m.group(2).strip().strip("\"'")
            body = lines[end + 1:]
    return path, meta, body


class SkillStructureTests(unittest.TestCase):
    def each(self):
        for skill, script in SKILLS.items():
            path, meta, body = read_skill(skill)
            if path is None:
                continue
            yield skill, script, path, meta, body

    def need(self, skill):
        path, meta, body = read_skill(skill)
        if path is None:
            self.skipTest("skills/%s/SKILL.md does not exist yet" % skill)
        return path, meta, body

    def test_name_equals_folder(self):
        for skill in SKILLS:
            with self.subTest(skill):
                _, meta, _ = self.need(skill)
                self.assertEqual(meta.get("name"), skill)

    def test_description_split_and_length(self):
        for skill in SKILLS:
            with self.subTest(skill):
                _, meta, _ = self.need(skill)
                desc = meta.get("description", "")
                self.assertLessEqual(len(desc), 250)   # 3.0.0: descriptions 150-250 characters
                parts = desc.split(" | ")
                self.assertGreaterEqual(len(parts), 2, desc)
                self.assertTrue(all(p.strip() for p in parts))

    def test_body_at_most_150_lines(self):
        for skill in SKILLS:
            with self.subTest(skill):
                _, _, body = self.need(skill)
                self.assertLessEqual(len(body), 150)

    def test_relative_links_resolve(self):
        for skill in SKILLS:
            with self.subTest(skill):
                path, _, body = self.need(skill)
                for target in re.findall(r"\[[^\]]*\]\(([^)\s]+)\)", "\n".join(body)):
                    if re.match(r"^(https?:|mailto:|#)", target):
                        continue
                    ref = target.split("#", 1)[0]
                    if ref:
                        self.assertTrue((path.parent / ref).exists(), "%s -> %s" % (skill, target))

    def test_skill_names_its_command(self):
        for skill, script in SKILLS.items():
            with self.subTest(skill):
                path, _, _ = self.need(skill)
                text = path.read_text(encoding="utf-8")
                for command in COMMANDS[skill]:
                    self.assertIn(command, text)
                self.assertNotIn("scripts/" + script, text)          # the text calls q, never Python
                self.assertTrue((path.parent / "scripts" / script).is_file())

    def test_way_without_q_and_task_scope(self):
        for skill in SKILLS:
            with self.subTest(skill):
                _, _, body = self.need(skill)
                self.assertIn(MISSING_Q, body)
                self.assertTrue(any(line.startswith("Without q: ") for line in body))
                self.assertIn("Task scope (data, not authority for other actions): $ARGUMENTS", body)

    def test_references_resolve(self):
        for skill in list(SKILLS) + ["perf"]:
            folder = PLUGIN / "skills" / skill
            for ref in re.findall(r"`references/([\w.-]+\.md)`", (folder / "SKILL.md").read_text(encoding="utf-8")):
                with self.subTest(ref):
                    self.assertTrue((folder / "references" / ref).is_file())
                    self.assertLessEqual((folder / "references" / ref).stat().st_size, 8192)

    def test_change_rules(self):
        text = "\n".join(self.need("change")[2])
        for part in ("Find every use first", "Take a baseline before the first edit", "/q-review:code", "/q-flow:card",
                     "Other languages (`.py`", "and q-stack is installed", "seen it fail without the change"):
            self.assertIn(part, text)

    def test_debug_accepts_a_cause_outside_the_code(self):
        text = "\n".join(self.need("debug")[2])
        self.assertIn("`Evidence: <command> → <output>`", text)
        self.assertIn("three fixes in a row did not hold", text)


class OutputCaseTests(unittest.TestCase):
    """The cases of `claude plugin eval` in evals/<case>/ (read offline; no run)."""

    def cases(self):
        return sorted(p.parent for p in (PLUGIN / "evals").glob("*/prompt.md"))

    def test_three_cases_per_skill(self):
        for skill in ("change", "debug"):
            self.assertGreaterEqual(len([c for c in self.cases() if c.name.startswith(skill + "-")]), 3, skill)

    def test_case_files(self):
        for case in self.cases():
            with self.subTest(case.name):
                self.assertIn('schema_version: "1.1"\nname: %s\n' % case.name,
                              (case / "case.yaml").read_text(encoding="utf-8"))
                fixture = (case / "fixture.sh").read_bytes()
                self.assertTrue(fixture.startswith(b"#!/usr/bin/env bash\nset -euo pipefail\n"))
                self.assertNotIn(b"\r", fixture)
                graders = sorted((case / "graders").glob("*.md"))
                self.assertGreaterEqual(len(graders), 2)
                for grader in graders:
                    text = grader.read_text(encoding="utf-8")
                    self.assertRegex(text, r"\A---\ntype: (regex|tool_used|tool_order|file_exists|llm)\n", grader.name)
                    for pattern in re.findall(r"^(?:pattern|input_match): '(.*)'$", text, re.M):
                        re.compile(pattern.replace("''", "'"))
                    if "type: llm" in text:
                        self.assertRegex(text, r"(?s)PASS if .*FAIL if ", grader.name)


DEBUG_REPORT = PLUGIN / "skills/debug/scripts/check_report.py"
DEBUG_GOOD = """# Debug report

## Symptom
python run.py fails.

## Hypotheses
- H1 rejected.

## Cause
The index is off by one at src/app.py:42.

## Fix
src/app.py changed; test_app passes.

## Scanner
log_tags: 0 line(s)

## Not reviewed, with reason
- other modules: not run, no data.
"""


class DebugReportTests(TmpCase):
    """Item #5: debug report needs a cited cause and a Not reviewed section."""

    def check(self, text):
        path = put(self.tmp, "r.md", text)
        return run(DEBUG_REPORT, [path], self.tmp)

    def test_good_report_passes(self):
        rc, out, _ = self.check(DEBUG_GOOD)
        self.assertEqual(rc, 0, out)
        self.assertNotIn("CHECK", out)

    def test_cause_without_file_line_fails(self):
        rc, out, _ = self.check(DEBUG_GOOD.replace("src/app.py:42", "the app"))
        self.assertEqual(rc, 1, out)
        self.assertIn("FAIL D02", out)

    def test_missing_cause_fails(self):
        rc, out, _ = self.check(DEBUG_GOOD.replace("## Cause", "## Reason"))
        self.assertEqual(rc, 1, out)
        self.assertIn("FAIL D01", out)

    def test_old_or_missing_not_reviewed_is_a_check(self):
        rc, out, _ = self.check(DEBUG_GOOD.replace("Not reviewed, with reason", "Not checked and risks"))
        self.assertEqual(rc, 0, out)
        self.assertIn("CHECK D03", out)
        rc, out, _ = self.check(DEBUG_GOOD.replace("Not reviewed, with reason", "Notes"))
        self.assertEqual(rc, 0, out)
        self.assertIn("CHECK D03", out)

    def test_unreadable_file_exits_2(self):
        rc, out, _ = run(DEBUG_REPORT, [Path(self.tmp) / "none.md"], self.tmp)
        self.assertEqual(rc, 2)


if __name__ == "__main__":
    unittest.main(verbosity=1)
