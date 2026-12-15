"""Tests of render_check.py (web skill): pure logic always; browser tests skip when no working browser.

Run from the repository root:  python -B plugins/q-design/tests/test_render_check.py
Standard library only.
Red proof: RENDER_PLUGIN_DIR=<a changed copy of plugins/q-design> runs the same tests against that copy.
"""
import contextlib
import importlib.util
import io
import json
import os
import shutil
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
PLUGIN = os.environ.get("RENDER_PLUGIN_DIR") or os.path.dirname(HERE)
SCRIPT = os.path.join(PLUGIN, "skills", "web", "scripts", "render_check.py")

spec = importlib.util.spec_from_file_location("render_check_under_test", SCRIPT)
rc = importlib.util.module_from_spec(spec)
spec.loader.exec_module(rc)

OK_PAGE = "<!doctype html><html><head><title>t</title></head><body><p>hi</p></body></html>"
WIDE_PAGE = ('<!doctype html><html><head><title>t</title></head><body>'
             '<div id="w" style="width:900px;height:20px"></div><script>nope()</script></body></html>')


def run_main(args):
    out = io.StringIO()
    with contextlib.redirect_stdout(out):
        code = rc.main(args)
    return code, out.getvalue()


def probe_dom(**data):
    return '<html data-rc="%s"></html>' % json.dumps(data).replace('"', "&quot;")


class PureLogic(unittest.TestCase):
    def test_inject_keeps_doctype_first_and_adds_probe(self):
        text = rc.inject_probe(OK_PAGE, "file:///x/")
        self.assertTrue(text.startswith("<!doctype html>"))
        self.assertIn("__rcErr", text)
        self.assertIn('<base href="file:///x/">', text)
        self.assertIn("data-rc", text)
        self.assertLess(text.index("__rcErr"), text.index("<title>"))

    def test_inject_without_head_or_body(self):
        text = rc.inject_probe("<p>bare</p>", "file:///x/")
        self.assertIn("__rcErr", text)
        self.assertTrue(text.index("__rcErr") < text.index("<p>"))
        self.assertIn("data-rc", text)

    def test_inject_keeps_existing_base(self):
        text = rc.inject_probe('<html><head><base href="a/"></head><body></body></html>', "file:///x/")
        self.assertEqual(text.count("<base"), 1)

    def test_parse_probe(self):
        data = rc.parse_probe(probe_dom(iw=375, sw=375, off=[], err=[]))
        self.assertEqual(data["iw"], 375)
        self.assertIsNone(rc.parse_probe("<html></html>"))
        self.assertIsNone(rc.parse_probe('<html data-rc="not json"></html>'))

    def test_overflow_is_fail(self):
        lines = rc.judge("p.html", 375, {"iw": 375, "sw": 900, "off": ["div#w"], "err": []})
        self.assertIn("FAIL", [s for s, _, _ in lines])
        self.assertIn("div#w", " ".join(m for _, _, m in lines))

    def test_within_tolerance_is_ok(self):
        lines = rc.judge("p.html", 375, {"iw": 375, "sw": 376, "off": [], "err": []})
        self.assertEqual([s for s, _, _ in lines], ["OK", "OK"])

    def test_errors_are_fail(self):
        lines = rc.judge("p.html", 768, {"iw": 768, "sw": 768, "off": [], "err": ["nope is not defined"]})
        self.assertIn(("FAIL", "R02"), [(s, r) for s, r, _ in lines])

    def test_narrow_window_is_check(self):
        lines = rc.judge("p.html", 375, {"iw": 500, "sw": 500, "off": [], "err": []})
        self.assertIn("CHECK", [s for s, _, _ in lines])
        self.assertNotIn("FAIL", [s for s, _, _ in lines])

    def test_no_probe_is_fail(self):
        self.assertEqual(rc.judge("p.html", 375, None)[0][:2], ("FAIL", "R03"))

    def test_urls_refused(self):
        for bad in ("https://example.com/a.html", "http://localhost/a.html", "file:///c:/a.html",
                    "data:text/html,x", "javascript:alert(1)"):
            self.assertTrue(rc.is_url(bad), bad)
            self.assertIsNone(rc.check_input(bad), bad)
            code, _ = run_main([bad])
            self.assertEqual(code, 2)

    def test_local_paths_are_not_urls(self):
        for good in ("report.html", "out/a.html", "C:" "\\work\\a.html", "./a.htm"):
            self.assertFalse(rc.is_url(good), good)

    def test_missing_and_wrong_suffix_refused(self):
        self.assertIsNone(rc.check_input("missing.html"))
        folder = tempfile.mkdtemp()
        try:
            path = os.path.join(folder, "a.txt")
            with open(path, "w") as handle:
                handle.write("x")
            self.assertIsNone(rc.check_input(path))
        finally:
            shutil.rmtree(folder, ignore_errors=True)

    def test_bad_widths_exit_2(self):
        folder = tempfile.mkdtemp()
        try:
            path = os.path.join(folder, "a.html")
            with open(path, "w") as handle:
                handle.write(OK_PAGE)
            self.assertEqual(run_main([path, "--widths", "abc"])[0], 2)
            self.assertEqual(run_main([path, "--widths", "50"])[0], 2)
        finally:
            shutil.rmtree(folder, ignore_errors=True)

    def fake_browser_run(self, page_ok):
        """main() with a found browser whose render prints nothing; page_ok: the probe page still renders."""
        saved = rc.find_browser, rc.render
        folder = tempfile.mkdtemp()
        try:
            rc.find_browser = lambda arg=None: "fake-browser"
            rc.render = lambda b, s, text, w, t: ({"iw": w, "sw": w, "err": []}
                                                  if page_ok and text == rc.PROBE_PAGE else None)
            path = os.path.join(folder, "a.html")
            with open(path, "w") as handle:
                handle.write(OK_PAGE)
            return run_main([path])
        finally:
            rc.find_browser, rc.render = saved
            shutil.rmtree(folder, ignore_errors=True)

    def test_browser_that_prints_nothing_exit_3(self):
        code, out = self.fake_browser_run(page_ok=False)
        self.assertEqual(code, 3, out)
        self.assertIn("prints nothing", out)
        self.assertNotIn("FAIL R03", out)

    def test_page_that_does_not_render_is_r03(self):
        code, out = self.fake_browser_run(page_ok=True)
        self.assertEqual(code, 1, out)
        self.assertIn("FAIL R03", out)

    def test_no_browser_exit_3(self):
        folder = tempfile.mkdtemp()
        try:
            path = os.path.join(folder, "a.html")
            with open(path, "w") as handle:
                handle.write(OK_PAGE)
            code, out = run_main([path, "--browser", os.path.join(folder, "missing.exe")])
            self.assertEqual(code, 3)
            self.assertIn("no Edge", out)
        finally:
            shutil.rmtree(folder, ignore_errors=True)


def working_browser():
    browser = rc.find_browser()
    if not browser:
        return None
    folder = tempfile.mkdtemp()
    try:
        path = os.path.join(folder, "smoke.html")
        with open(path, "w", encoding="utf-8") as handle:
            handle.write(OK_PAGE)
        data = rc.render(browser, path, OK_PAGE, 800, 60)
        return browser if data else None
    finally:
        shutil.rmtree(folder, ignore_errors=True)


BROWSER = working_browser()


@unittest.skipUnless(BROWSER, "no browser that prints the DOM headless; browser tests skipped")
class WithBrowser(unittest.TestCase):
    def setUp(self):
        self.folder = tempfile.mkdtemp()
        self.addCleanup(shutil.rmtree, self.folder, True)

    def page(self, text):
        path = os.path.join(self.folder, "p.html")
        with open(path, "w", encoding="utf-8") as handle:
            handle.write(text)
        return path

    def test_clean_page_passes(self):
        code, out = run_main([self.page(OK_PAGE), "--widths", "768,1280"])
        self.assertEqual(code, 0, out)

    def test_wide_page_fails_with_error(self):
        code, out = run_main([self.page(WIDE_PAGE), "--widths", "1280"])
        self.assertEqual(code, 1, out)
        self.assertIn("FAIL R02", out)


if __name__ == "__main__":
    unittest.main()
