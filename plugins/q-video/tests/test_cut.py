"""Tests of q-video `cut` (cutlist_check.py, cut_commands.py). The optional smoke test runs a real ffmpeg when
QVIDEO_FFMPEG points at one (or ffmpeg is on PATH); without it the test is skipped.

Run from the repository root:  python -I -B plugins/q-video/tests/test_cut.py
"""
import os
import shutil
import subprocess
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import _common as c  # noqa: E402

CHECK = c.script("cut", "cutlist_check.py")
COMMANDS = c.script("cut", "cut_commands.py")
FFMPEG = os.environ.get("QVIDEO_FFMPEG") or shutil.which("ffmpeg")


class CutlistTests(unittest.TestCase):
    def go(self, text, *args, script=CHECK):
        d = c.tmpdir()
        self.addCleanup(d.cleanup)
        c.write(os.path.join(d.name, "a.mp4"), "x")
        c.write(os.path.join(d.name, "b.mp4"), "x")
        return c.run(script, c.write(os.path.join(d.name, "cuts.txt"), text), *args)

    def test_good(self):
        code, out = self.go("a.mp4 | 00:00:05 | 00:00:12.5 | intro\nb.mp4 | 1:00 | 1:30\n# comment\n")
        self.assertEqual(code, 0, out)
        self.assertTrue(out.startswith("cutlist_check: OK"), out)

    def test_missing_source(self):
        code, out = self.go("nope.mp4 | 0 | 5\n")
        self.assertEqual(code, 1)
        self.assertIn("FAIL C01", out)

    def test_in_not_before_out(self):
        code, out = self.go("a.mp4 | 10 | 10\n")
        self.assertIn("FAIL C02", out)
        code, out = self.go("a.mp4 | 12 | 10\n")
        self.assertIn("FAIL C02", out)

    def test_overlap_same_source_only(self):
        code, out = self.go("a.mp4 | 0 | 10\na.mp4 | 5 | 15\n")
        self.assertIn("FAIL C03", out)
        code, out = self.go("a.mp4 | 0 | 10\nb.mp4 | 5 | 15\n")
        self.assertEqual(code, 0, out)
        code, out = self.go("a.mp4 | 0 | 10\na.mp4 | 10 | 15\n")
        self.assertEqual(code, 0, out)

    def test_timecode_format(self):
        for bad in ("1:2:3:4", "abc", "00:75:00:00", "1:90", "-5", "5.12345"):
            code, out = self.go("a.mp4 | %s | 99:00:00\n" % bad)
            self.assertIn("FAIL C04", out, bad)

    def test_bad_line(self):
        code, out = self.go("a.mp4 | 5\n")
        self.assertIn("FAIL C05", out)

    def test_commands_print_only(self):
        code, out = self.go("a.mp4 | 0 | 4\nb.mp4 | 2 | 5\n", script=COMMANDS)
        self.assertEqual(code, 0, out)
        self.assertIn("PLAN, nothing runs without --run", out)
        self.assertEqual(out.count("-ss 00:00:00.000"), 1)
        self.assertIn("-f concat", out)
        self.assertIn(" -n ", out)
        self.assertIn("-t 3.000", out)
        self.assertFalse(os.path.exists("cuts"), "nothing may be written without --run")

    def test_commands_copy_mode(self):
        code, out = self.go("a.mp4 | 0 | 4\n", "--copy", script=COMMANDS)
        self.assertIn("-c copy", out)
        self.assertNotIn("concat", out.replace("concat_txt", ""))

    def test_commands_refuse_bad_list(self):
        code, out = self.go("a.mp4 | 9 | 3\n", script=COMMANDS)
        self.assertEqual(code, 1)
        self.assertIn("REFUSED", out)

    def test_run_without_ffmpeg_is_exit_2(self):
        code, out = self.go("a.mp4 | 0 | 4\n", "--run", "--ffmpeg", "no-such-ffmpeg-binary", script=COMMANDS)
        self.assertEqual(code, 2, out)

    @unittest.skipUnless(FFMPEG and os.path.isfile(FFMPEG), "ffmpeg not available (set QVIDEO_FFMPEG)")
    def test_smoke_cut_and_concat(self):
        with c.tmpdir() as d:
            src = os.path.join(d, "src.mp4")
            subprocess.run([FFMPEG, "-hide_banner", "-loglevel", "error", "-f", "lavfi", "-i", "testsrc=size=160x90:rate=10",
                            "-t", "3", "-pix_fmt", "yuv420p", src], check=True, timeout=120)
            cuts = c.write(os.path.join(d, "cuts.txt"), "src.mp4 | 0 | 1\nsrc.mp4 | 1.5 | 2.5\n")
            code, out = c.run(COMMANDS, cuts, "--run", "--ffmpeg", FFMPEG, "--out-dir", os.path.join(d, "o"))
            self.assertEqual(code, 0, out)
            self.assertTrue(os.path.isfile(os.path.join(d, "o", "final.mp4")))


if __name__ == "__main__":
    unittest.main(verbosity=1)
