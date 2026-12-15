"""Tests for skills/edit/scripts/fact_check.py (unittest, temporary folders only).
Run: python -I -B tests/test_fact_check.py
Cases marked "false alarm" are texts that must NOT be reported (number formats that change with the language)."""
import contextlib
import importlib.util
import io
import json
import os
import re
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SCRIPT = ROOT / "skills/edit/scripts/fact_check.py"
_spec = importlib.util.spec_from_file_location("fact_check", SCRIPT)
fc = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(fc)

VI = ("# Báo cáo tuần\n"
      "Ngày 07/12/2026, nhóm chạy 1.234 ca kiểm thử, 12,5% lỗi.\n"
      "Ngân sách 1,35 triệu đồng; phiên bản v2.2.0, mã DEMO0315-01.\n"
      "Họp lúc 11:24 ngày 8 tháng 12 năm 2026. Có 3 việc mở.\n")
EN = ("# Weekly report\n"
      "On 7 December 2026 the team ran 1,234 test cases, 12.5% failed.\n"
      "Budget 1.35 million dong; version v2.2.0, ID DEMO0315-01.\n"
      "Meeting at 11:24 on Dec 8, 2026. Three items are open.\n")
JA = ("# 週報\n"
      "2026年12月7日、チームはテストを１，２３４件実行し、12.5%が失敗した。\n"
      "予算は135万ドン、バージョンv2.2.0、ID DEMO0315-01。\n"
      "会議は2026年12月8日11時24分。未完了は3件。\n")


def run(src, out, *flags):
    with tempfile.TemporaryDirectory() as d:
        a, b = Path(d) / "src.md", Path(d) / "out.md"
        a.write_text(src, encoding="utf-8")
        b.write_text(out, encoding="utf-8")
        buf = io.StringIO()
        with contextlib.redirect_stdout(buf), contextlib.redirect_stderr(io.StringIO()):
            code = fc.main([str(a), str(b), "--json"] + list(flags))
        return code, json.loads(buf.getvalue())


def errors(data):
    return sorted((i["type"], i["text"]) for i in data["items"] if i["level"] == "error")


class FactCheckTests(unittest.TestCase):
    # ---- the same facts across languages: no error (false alarm cases) ----
    def test_vi_to_en_same_facts(self):
        code, data = run(VI, EN)
        self.assertEqual((code, errors(data)), (0, []))
        self.assertEqual((data["source_lang"], data["output_lang"]), ("vi", "en"))

    def test_vi_to_ja_full_width_and_man(self):
        code, data = run(VI, JA)
        self.assertEqual((code, errors(data)), (0, []))

    def test_false_alarm_thousands_and_decimal_separators(self):
        code, data = run("Có 3.996 ký tự, tăng 0,5%.\n", "There are 3,996 characters, up 0.5%.\n", "--from", "vi", "--to", "en")
        self.assertEqual((code, errors(data)), (0, []))

    def test_false_alarm_version_is_not_a_number(self):
        self.assertEqual(fc.parse_number("2.2.0", "vi"), ("id", "2.2.0"))
        self.assertEqual(fc.parse_number("1.234.567", "vi"), ("number", [1234567.0]))
        self.assertEqual(fc.parse_number("1,234,567", "en"), ("number", [1234567.0]))

    def test_false_alarm_small_number_written_as_word(self):
        code, data = run("Có 3 việc mở.\n", "Three items are open.\n", "--from", "vi", "--to", "en")
        self.assertEqual(code, 0)
        self.assertEqual([i["level"] for i in data["items"]], ["hint"])

    def test_false_alarm_ambiguous_slash_date_in_english(self):
        code, data = run("Hạn 12/07/2026.\n", "Due 12/07/2026.\n", "--from", "vi", "--to", "en")
        self.assertEqual((code, errors(data)), (0, []))

    def test_false_alarm_vi_tech_decimal_with_dot(self):
        code, data = run("Thời gian 1.5 giây.\n", "Time 1.5 seconds.\n", "--from", "vi", "--to", "en")
        self.assertEqual((code, errors(data)), (0, []))

    def test_known_false_alarm_vi_dot_with_three_digits(self):
        # vi reads "1.234" as one thousand two hundred thirty-four; a vi text that means 1.234 is reported,
        # and --from en is the documented way out
        code, _ = run("Độ trễ 1.234 giây.\n", "Latency 1.234 seconds.\n", "--from", "vi", "--to", "en")
        self.assertEqual(code, 1)
        code, _ = run("Độ trễ 1.234 giây.\n", "Latency 1.234 seconds.\n", "--from", "en", "--to", "en")
        self.assertEqual(code, 0)

    def test_language_detection_by_share(self):
        self.assertEqual(fc.detect("Ngày 07/12/2026 chạy 1.234 ca, 12,5% lỗi, bản v2.2.0."), "vi")
        self.assertEqual(fc.detect("The review was led by Nguyễn Văn An and the team ran 1,234 test cases "
                                   "over two weeks before the release candidate was approved."), "en")
        self.assertEqual(fc.detect("会議は11時24分。"), "ja")

    def test_hours_duration_is_not_a_time(self):
        self.assertEqual([f["kind"] for f in fc.extract("作業は3時間かかった。", "ja")], ["number"])
        self.assertEqual([f["kind"] for f in fc.extract("会議は11時24分。", "ja")], ["time"])

    def test_hash_and_ids(self):
        kinds = [(f["kind"], f["text"]) for f in fc.extract("manifest 3fa9c1e07b2d, card TKT-0042, UTF-8, 5ms", "en")]
        self.assertIn(("id", "3fa9c1e07b2d"), kinds)
        self.assertIn(("id", "TKT-0042"), kinds)
        self.assertIn(("number", "5"), kinds)

    # ---- real changes: reported ----
    def test_changed_number_date_id_time(self):
        bad = ("On 7 December 2026 the team ran 1,243 test cases, 12.5% failed.\n"
               "Budget 1.35 million dong; version v2.2.1, ID DEMO0315-01. Deadline 15/12.\n")
        code, data = run(VI, bad)
        self.assertEqual(code, 1)
        found = errors(data)
        for item in [("added", "1,243"), ("added", "v2.2.1"), ("added", "15/12"), ("missing", "1.234"),
                     ("missing", "v2.2.0"), ("missing", "11:24"), ("missing", "ngày 8 tháng 12 năm 2026")]:
            self.assertIn(item, found)

    def test_scale_word_changed(self):
        code, data = run("Ngân sách 1,35 triệu.\n", "Budget 1.35 billion.\n", "--from", "vi", "--to", "en")
        self.assertEqual(code, 1)
        self.assertEqual([i["type"] for i in data["items"]], ["added", "missing"])

    def test_dropped_year_is_reported(self):
        code, _ = run("Ngày 07/12/2026.\n", "On 7 December.\n", "--from", "vi", "--to", "en")
        self.assertEqual(code, 1)

    def test_summary_mode_allows_drop_not_add(self):
        src = "Chạy 48 ca, 2 ca lỗi, mất 41 phút.\n"
        code, data = run(src, "48 cases ran.\n", "--mode", "summary", "--from", "vi", "--to", "en")
        self.assertEqual(code, 0)
        self.assertTrue(all(i["level"] == "hint" for i in data["items"]))
        code, _ = run(src, "48 cases ran in 45 minutes.\n", "--mode", "summary", "--from", "vi", "--to", "en")
        self.assertEqual(code, 1)

    def test_strict_makes_hints_fail(self):
        code, _ = run("Có 3 việc mở.\n", "Three items are open.\n", "--strict", "--from", "vi", "--to", "en")
        self.assertEqual(code, 1)

    def test_ignore_pattern(self):
        code, _ = run("Bản 1.234 dòng.\n", "Version with lines.\n", "--ignore", r"^1\.234$", "--from", "vi", "--to", "en")
        self.assertEqual(code, 0)

    # ---- output contract (PROPOSAL 4.1) ----
    def test_summary_first_and_limit_with_next_command(self):
        src = "\n".join("Mục %d: giá trị %d,5" % (i, 1000 + i) for i in range(11, 111)) + "\n"
        with tempfile.TemporaryDirectory() as d:
            a, b = Path(d) / "a.md", Path(d) / "b.md"
            a.write_text(src, encoding="utf-8")
            b.write_text("empty\n", encoding="utf-8")
            buf = io.StringIO()
            with contextlib.redirect_stdout(buf):
                code = fc.main([str(a), str(b), "--from", "vi", "--to", "en"])
            lines = buf.getvalue().splitlines()
        self.assertEqual(code, 1)
        self.assertTrue(lines[0].startswith("fact_check: FAIL;"))
        self.assertLessEqual(len(lines), 40)
        self.assertIn("--full", lines[-1])

    def test_json_never_over_cap_and_full_file(self):
        src = "\n".join("Mã ABC-%05d giá %d,25" % (i, 100000 + i) for i in range(3000)) + "\n"
        with tempfile.TemporaryDirectory() as d:
            a, b, full = Path(d) / "a.md", Path(d) / "b.md", Path(d) / "full.json"
            a.write_text(src, encoding="utf-8")
            b.write_text("empty\n", encoding="utf-8")
            buf = io.StringIO()
            with contextlib.redirect_stdout(buf):
                fc.main([str(a), str(b), "--json", "--from", "vi", "--to", "en", "--full", str(full)])
            self.assertLessEqual(len(buf.getvalue()), fc.OUTPUT_CAP + 1)
            data = json.loads(buf.getvalue())
            self.assertTrue(data["truncated"])
            self.assertEqual(len(json.loads(full.read_text(encoding="utf-8"))["items"]), 6000)
            with contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(io.StringIO()) as err:
                self.assertEqual(fc.main([str(a), str(b), "--full", str(full)]), 2)
            self.assertIn("Fix:", err.getvalue())

    def test_binary_and_missing_file_errors_say_how_to_fix(self):
        with tempfile.TemporaryDirectory() as d:
            p = Path(d) / "a.pptx"
            p.write_bytes(b"PK")
            for argv in ([str(p), str(p)], [os.path.join(d, "none.md"), str(p)]):
                err = io.StringIO()
                with contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(err):
                    self.assertEqual(fc.main(argv), 2)
                self.assertIn("Fix:", err.getvalue())

    def test_ui_messages_vi_en_match(self):
        self.assertEqual(set(fc.MSG["vi"]), set(fc.MSG["en"]))
        for key in fc.MSG["en"]:
            fields = lambda s: sorted(set(re.findall(r"\{(\w+)\}", s)))
            self.assertEqual(fields(fc.MSG["vi"][key]), fields(fc.MSG["en"][key]), key)
        self.assertEqual(set(fc.KIND["vi"]), set(fc.KIND["en"]))
        code, data = run(VI, EN, "--ui", "vi")
        self.assertEqual(code, 0)


class SummaryClaimsTests(unittest.TestCase):
    """#9 (2.4.0): in mode summary, file names and quotes of the output must occur in the source;
    an added number that is a rounded or unit-changed source number is a hint."""
    SRC = ("Họp ngày 07/12/2026. Bản spec_v2.pdf và docs/plan.md được duyệt.\n"
           "Tỷ lệ lỗi 12,46%, thời gian chạy 1.500 ms, 41 ca kiểm thử.\n"
           "Kết luận: \u201cgiữ nguyên kiến trúc hiện tại\u201d theo `report_check.py`.\n")

    def summary(self, out, *flags):
        return run(self.SRC, out, "--mode", "summary", *flags)

    def test_file_named_in_source_passes(self):
        code, data = self.summary("Duyệt spec_v2.pdf và docs/plan.md.\n")
        self.assertEqual(code, 0, data["items"])

    def test_file_not_in_source_fails(self):
        code, data = self.summary("Duyệt spec_v3.pdf và docs\\design.md.\n")
        self.assertEqual(code, 1)
        self.assertIn(("added", "spec_v3.pdf"), errors(data))
        self.assertIn(("added", "docs\\design.md"), errors(data))
        self.assertEqual(sum(1 for i in data["items"] if i["text"] == "spec_v3.pdf"), 1)   # id + file: one item

    def test_false_alarm_not_file_names(self):
        code, data = self.summary("Họp 07/12/2026, e.g. bản v2.2.0 hay 1.5 lần.\n")
        self.assertFalse([i for i in data["items"] if i["kind"] in ("file", "quote")], data["items"])

    def test_quote_must_be_in_source(self):
        code, data = self.summary("Kết luận: \u201cgiữ nguyên  kiến trúc hiện tại\u201d.\n")
        self.assertEqual(code, 0, data["items"])
        code, data = self.summary("Kết luận: \u201cthay toàn bộ kiến trúc\u201d.\n")
        self.assertEqual(code, 1)
        self.assertIn(("added", "thay toàn bộ kiến trúc"), errors(data))
        for q in ('"thay toàn bộ kiến trúc"', "\u300cthay toàn bộ kiến trúc\u300d"):
            self.assertEqual(self.summary("Kết luận: %s.\n" % q)[0], 1, q)

    def test_backtick_span_must_be_in_source(self):
        self.assertEqual(self.summary("Dùng `report_check.py`.\n")[0], 0)
        code, data = self.summary("Dùng `--force-all` cho mọi file.\n")
        self.assertEqual(code, 1)
        self.assertIn(("added", "--force-all"), errors(data))

    def test_short_quote_and_other_language_not_checked(self):
        self.assertEqual(self.summary('Họp "ngắn".\n')[0], 0)
        code, data = run(self.SRC, 'Decision: "keep the current architecture" (spec_v2.pdf).\n',
                         "--mode", "summary", "--to", "en")
        self.assertEqual(code, 0, data["items"])
        code, data = run(self.SRC, "Approved spec_v9.pdf.\n", "--mode", "summary", "--to", "en")
        self.assertIn(("added", "spec_v9.pdf"), errors(data))

    def test_keep_mode_has_no_file_or_quote_check(self):
        code, data = run("Ghi chú.\n", 'Note "a quote that is new" in new_file.md.\n', "--from", "vi", "--to", "en")
        self.assertFalse([i for i in data["items"] if i["kind"] in ("file", "quote")])

    def test_rounded_or_unit_changed_number_is_hint(self):
        code, data = self.summary("Tỷ lệ lỗi 12,5%, chạy 1,5 giây, 41 ca.\n")
        self.assertEqual(code, 0, data["items"])
        hints = sorted(i["text"] for i in data["items"] if i["level"] == "hint" and i["type"] == "added")
        self.assertEqual(hints, ["1,5", "12,5"])
        code, data = self.summary("Có 45 ca kiểm thử.\n")
        self.assertIn(("added", "45"), errors(data))
        self.assertEqual(run("Chạy 1.500 ms.\n", "Chạy 1,5 giây.\n", "--from", "vi", "--to", "vi")[0], 1)  # keep: error

    def test_rounded_hint_message_names_source_number(self):
        for ui, word in (("en", "near source number 12.46"), ("vi", "gần số nguồn 12.46")):
            with tempfile.TemporaryDirectory() as d:
                a, b = Path(d) / "s.md", Path(d) / "o.md"
                a.write_text(self.SRC, encoding="utf-8")
                b.write_text("Tỷ lệ lỗi 12,5%.\n", encoding="utf-8")
                buf = io.StringIO()
                with contextlib.redirect_stdout(buf):
                    fc.main([str(a), str(b), "--mode", "summary", "--ui", ui])
                self.assertIn(word, buf.getvalue())

    def test_ignore_skips_file_and_quote(self):
        code, _ = self.summary("Xem spec_v3.pdf.\n", "--ignore", r"spec_v3")
        self.assertEqual(code, 0)


class OutputContractOtherScripts(unittest.TestCase):
    """lint_text.py and pptx_check.py: summary line first, --limit, next command (PROPOSAL 4.1, A-2)."""

    def load(self, name):
        spec = importlib.util.spec_from_file_location(name, ROOT / "skills/edit/scripts" / (name + ".py"))
        mod = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(mod)
        return mod

    def test_lint_text_summary_first_and_limit(self):
        lint = self.load("lint_text")
        with tempfile.TemporaryDirectory() as d:
            p = Path(d) / "a.md"
            p.write_text("".join("Dòng %d — có gạch — dài.\n" % i for i in range(60)), encoding="utf-8")
            buf = io.StringIO()
            with contextlib.redirect_stdout(buf):
                lint.main([str(p), "--lang", "vi", "--limit", "5"])
            lines = buf.getvalue().splitlines()
        self.assertTrue(lines[0].startswith("lint_text: 60 gợi ý"))
        self.assertEqual(len(lines), 7)
        self.assertIn("--full", lines[-1])

    def test_pptx_check_has_limit_and_full(self):
        pptx = self.load("pptx_check")
        with self.assertRaises(SystemExit):
            with contextlib.redirect_stderr(io.StringIO()), contextlib.redirect_stdout(io.StringIO()):
                pptx.main(["--help"])
        self.assertEqual(pptx.OUTPUT_CAP, 30000)


if __name__ == "__main__":
    unittest.main()
