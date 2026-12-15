"""Tests of q-video `subtitle` (srt_check.py).

Run from the repository root:  python -I -B plugins/q-video/tests/test_subtitle.py
"""
import json
import os
import sys
import unittest
import unicodedata

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import _common as c  # noqa: E402

CHECK = c.script("subtitle", "srt_check.py")
GOOD = """1
00:00:01,000 --> 00:00:03,500
Hello and welcome
to the demo.

2
00:00:04,000 --> 00:00:07,000
This is the second cue.
"""


class SrtTests(unittest.TestCase):
    def go(self, text, *args, name="s.srt"):
        with c.tmpdir() as d:
            return c.run(CHECK, c.write(os.path.join(d, name), text), *args)

    def test_good(self):
        code, out = self.go(GOOD)
        self.assertEqual(code, 0, out)
        self.assertTrue(out.startswith("srt_check: OK"), out)

    def test_numbering(self):
        code, out = self.go(GOOD.replace("\n2\n00:00:04", "\n5\n00:00:04"))
        self.assertEqual(code, 1)
        self.assertIn("FAIL T01", out)

    def test_missing_number(self):
        code, out = self.go(GOOD.replace("\n2\n00:00:04", "\n00:00:04"))
        self.assertIn("FAIL T01", out)
        self.assertIn("has no number line", out)

    def test_bad_timing(self):
        code, out = self.go(GOOD.replace("00:00:04,000 --> 00:00:07,000", "00:00:04,000 --> soon"))
        self.assertEqual(code, 1)
        self.assertIn("FAIL T02", out)

    def test_end_before_start(self):
        code, out = self.go(GOOD.replace("00:00:04,000 --> 00:00:07,000", "00:00:06,000 --> 00:00:05,000"))
        self.assertIn("FAIL T03", out)

    def test_overlap(self):
        code, out = self.go(GOOD.replace("00:00:04,000 --> 00:00:07,000", "00:00:03,000 --> 00:00:06,000"))
        self.assertIn("FAIL T04", out)

    def test_too_short(self):
        code, out = self.go(GOOD.replace("00:00:04,000 --> 00:00:07,000", "00:00:04,000 --> 00:00:04,500"))
        self.assertIn("FAIL T05", out)

    def test_too_long(self):
        code, out = self.go(GOOD.replace("00:00:04,000 --> 00:00:07,000", "00:00:04,000 --> 00:00:12,000"))
        self.assertIn("FAIL T05", out)

    def test_empty_text(self):
        code, out = self.go("1\n00:00:01,000 --> 00:00:03,000\n\n")
        self.assertIn("FAIL T0", out)

    def test_three_lines(self):
        code, out = self.go(GOOD.replace("to the demo.", "to the demo.\nand more."))
        self.assertIn("FAIL T07", out)

    def test_long_line(self):
        code, out = self.go(GOOD.replace("to the demo.", "x" * 43))
        self.assertIn("FAIL T08", out)
        code, out = self.go(GOOD.replace("to the demo.", "x" * 42))
        self.assertNotIn("FAIL T08", out)

    def test_japanese_line_limit(self):
        text = "1\n00:00:01,000 --> 00:00:05,000\n" + "あ" * 17 + "\n"
        code, out = self.go(text, "--lang", "ja")
        self.assertIn("FAIL T08", out)

    def test_nfc(self):
        nfd = unicodedata.normalize("NFD", "Tiếng Việt")
        code, out = self.go("1\n00:00:01,000 --> 00:00:04,000\n" + nfd + "\n", "--lang", "vi")
        self.assertIn("FAIL T09", out)
        nfc = unicodedata.normalize("NFC", "Tiếng Việt")
        code, out = self.go("1\n00:00:01,000 --> 00:00:04,000\n" + nfc + "\n", "--lang", "vi")
        self.assertNotIn("T09", out)

    def test_reading_speed_is_check_not_fail(self):
        text = "1\n00:00:01,000 --> 00:00:02,000\n" + "a" * 30 + "\n"
        code, out = self.go(text)
        self.assertEqual(code, 0, out)
        self.assertIn("CHECK T10", out)

    def test_japanese_speed_limits(self):
        fast = "1\n00:00:01,000 --> 00:00:02,000\n" + "あ" * 12 + "\n"
        code, out = self.go(fast, "--lang", "ja")
        self.assertIn("CHECK T10", out)
        slow = "1\n00:00:01,000 --> 00:00:05,000\nあ\n"
        code, out = self.go(slow, "--lang", "ja")
        self.assertIn("CHECK T10", out)

    def test_vtt(self):
        vtt = "WEBVTT\n\nNOTE a note\n\n00:01.000 --> 00:03.500\nHello there\n\n00:04.000 --> 00:07.000\nSecond cue\n"
        code, out = self.go(vtt, name="s.vtt")
        self.assertEqual(code, 0, out)
        self.assertIn("VTT", out)

    def test_crlf_and_bom(self):
        with c.tmpdir() as d:
            path = os.path.join(d, "s.srt")
            with open(path, "wb") as handle:
                handle.write(b"\xef\xbb\xbf" + GOOD.replace("\n", "\r\n").encode("utf-8"))
            code, out = c.run(CHECK, path)
        self.assertEqual(code, 0, out)

    def test_json(self):
        code, out = self.go(GOOD.replace("\n2\n00:00:04", "\n5\n00:00:04"), "--json")
        data = json.loads(out)
        self.assertEqual(data["result"], "FAIL")
        self.assertEqual(data["findings"][0]["code"], "T01")

    def test_not_a_subtitle_file_and_missing_file(self):
        code, out = self.go("just text\n")
        self.assertEqual(code, 1)
        code, out = self.go("")
        self.assertEqual(code, 1)
        self.assertIn("no cue found", out)
        code, out = c.run(CHECK, "missing.srt")
        self.assertEqual(code, 2)


if __name__ == "__main__":
    unittest.main(verbosity=1)
