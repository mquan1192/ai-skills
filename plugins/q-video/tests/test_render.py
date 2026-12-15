"""Tests of q-video `render` (render_plan.py). No test needs a real browser: the browser lookup is faked with a dummy
file or an empty PATH. The optional smoke test renders 1 s of a tiny scene when an installed Edge / Chrome and ffmpeg
are found (ffmpeg: QVIDEO_FFMPEG or PATH; browser: QVIDEO_BROWSER or the standard install folders) and is skipped otherwise.

Run from the repository root:  python -I -B plugins/q-video/tests/test_render.py
"""
import importlib.util
import json
import os
import shutil
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import _common as c  # noqa: E402

PLAN = c.script("render", "render_plan.py")
SCENE = """<!doctype html><meta charset="utf-8"><body style="margin:0"><div id="b" style="width:40px;height:40px;background:#e33;position:absolute"></div>
<script>var t=parseFloat(new URLSearchParams(location.search).get('t')||0);document.getElementById('b').style.left=(t*100)+'px';</script>
"""


def load():
    spec = importlib.util.spec_from_file_location("render_plan_under_test", PLAN)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def real_browser():
    mod = load()
    given = os.environ.get("QVIDEO_BROWSER")
    return mod.find_browser(given) if given else mod.find_browser()


FFMPEG = os.environ.get("QVIDEO_FFMPEG") or shutil.which("ffmpeg")


class PlanTests(unittest.TestCase):
    def setUp(self):
        self.d = c.tmpdir()
        self.addCleanup(self.d.cleanup)
        self.scene = c.write(os.path.join(self.d.name, "scene.html"), SCENE)
        self.fake = c.write(os.path.join(self.d.name, "fake-browser.exe"), "not a browser")

    def go(self, *args, scene=None):
        return c.run(PLAN, scene or self.scene, *args)

    def test_plan_prints_commands_and_runs_nothing(self):
        code, out = self.go("--browser", self.fake, "--duration", "2", "--fps", "10")
        self.assertEqual(code, 0, out)
        self.assertIn("PLAN, nothing runs without --run", out)
        self.assertIn("20 frame(s)", out)
        self.assertIn("--headless", out)
        self.assertIn("--disable-gpu", out)
        self.assertIn("--no-first-run", out)
        self.assertIn("--user-data-dir=", out)
        self.assertIn("19 more", out)
        self.assertIn("libx264", out)
        self.assertIn("--host-resolver-rules", out)
        self.assertIn(" -n ", out)
        self.assertIn("yuv420p", out)
        self.assertNotIn("chromium-158", out)
        self.assertFalse(os.path.exists("render-frames"))

    def test_browser_option_alias_chrome(self):
        code, out = self.go("--chrome", self.fake)
        self.assertEqual(code, 0, out)

    def test_no_browser_is_exit_3(self):
        code, out = self.go("--browser", os.path.join(self.d.name, "missing-browser"))
        self.assertEqual(code, 3, out)
        self.assertIn("--browser", out)

    def test_lookup_standard_paths_and_path(self):
        mod = load()
        old = (mod.STANDARD_PATHS, mod.BROWSER_NAMES)
        try:
            mod.STANDARD_PATHS, mod.BROWSER_NAMES = (self.fake,), ("no-such-name-xyz",)
            self.assertEqual(mod.find_browser(), self.fake)
            mod.STANDARD_PATHS = (os.path.join(self.d.name, "absent"),)
            self.assertIsNone(mod.find_browser())
            self.assertEqual(mod.find_browser(self.fake), self.fake)
            self.assertIsNone(mod.find_browser(os.path.join(self.d.name, "absent")))
        finally:
            mod.STANDARD_PATHS, mod.BROWSER_NAMES = old

    def test_lookup_on_path(self):
        mod = load()
        folder = os.path.join(self.d.name, "bin")
        name = "qvideofakebrowser"
        exe = c.write(os.path.join(folder, name + (".exe" if os.name == "nt" else "")), "x")
        os.chmod(exe, 0o755)
        old = (mod.STANDARD_PATHS, mod.BROWSER_NAMES, os.environ.get("PATH", ""))
        try:
            mod.STANDARD_PATHS, mod.BROWSER_NAMES = (), (name,)
            os.environ["PATH"] = folder + os.pathsep + old[2]
            self.assertTrue(mod.find_browser())
            os.environ["PATH"] = old[2]
            self.assertIsNone(mod.find_browser())
        finally:
            mod.STANDARD_PATHS, mod.BROWSER_NAMES = old[0], old[1]
            os.environ["PATH"] = old[2]

    def test_external_url_fails(self):
        bad = c.write(os.path.join(self.d.name, "bad.html"), SCENE + '<img src="https://example.invalid/x.png">\n')
        code, out = self.go("--browser", self.fake, scene=bad)
        self.assertEqual(code, 1)
        self.assertIn("FAIL R03", out)

    def test_css_import_and_url_fail(self):
        bad = c.write(os.path.join(self.d.name, "bad2.html"), SCENE + "<style>body{background:url(//cdn.invalid/a.png)}</style>\n")
        code, out = self.go("--browser", self.fake, scene=bad)
        self.assertIn("FAIL R03", out)

    def test_static_scene_is_check(self):
        static = c.write(os.path.join(self.d.name, "static.html"), "<!doctype html><p>hi</p>\n")
        code, out = self.go("--browser", self.fake, scene=static)
        self.assertEqual(code, 0, out)
        self.assertIn("CHECK R04", out)

    def test_bad_arguments_exit_2(self):
        for args in (("--fps", "0"), ("--width", "321"), ("--duration", "0"), ("--durations", "1,2")):
            code, out = self.go("--browser", self.fake, *args)
            self.assertEqual(code, 2, (args, out))

    def test_json(self):
        code, out = self.go("--browser", self.fake, "--json", "--duration", "1", "--fps", "4")
        data = json.loads(out)
        self.assertEqual((data["result"], data["frames"]), ("PLAN", 4))

    def test_two_scenes_durations(self):
        other = c.write(os.path.join(self.d.name, "two.html"), SCENE)
        code, out = c.run(PLAN, self.scene, other, "--browser", self.fake, "--durations", "1,2", "--fps", "10")
        self.assertIn("30 frame(s)", out)

    def test_run_without_ffmpeg_is_exit_2(self):
        code, out = self.go("--browser", self.fake, "--run", "--ffmpeg", os.path.join(self.d.name, "no-ffmpeg"))
        self.assertEqual(code, 2, out)

    @unittest.skipUnless(real_browser() and FFMPEG and os.path.isfile(FFMPEG), "Edge / Chrome or ffmpeg not found (QVIDEO_BROWSER, QVIDEO_FFMPEG)")
    def test_smoke_render_one_second(self):
        out_file = os.path.join(self.d.name, "o.mp4")
        code, out = c.run(PLAN, self.scene, "--duration", "1", "--fps", "5", "--width", "320", "--height", "180", "--run",
                          "--browser", real_browser(), "--ffmpeg", FFMPEG, "--work", os.path.join(self.d.name, "fr"), "--out", out_file)
        self.assertEqual(code, 0, out)
        self.assertGreater(os.path.getsize(out_file), 500)
        self.assertEqual(len([f for f in os.listdir(os.path.join(self.d.name, "fr")) if f.endswith(".png")]), 5)


if __name__ == "__main__":
    unittest.main(verbosity=1)
