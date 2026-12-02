"""Tests of the web skill scripts: ui_lint.py (every rule QL01-QL22, options, exit codes) and a
smoke run of contrast_gate.py. Standard library only. Run from the repository root:

    python -B plugins/design/tests/test_ui_lint.py

The scripts are started the way the skill starts them: as a separate process, with their absolute path,
from a folder that is not the skill folder.

Red proof: ``RedProofTests`` breaks a copy of ui_lint.py (it always exits 0, or it is blind to one rule)
and shows that the checks used by the tests above FAIL on the broken copy.
"""
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
PLUGIN = os.path.dirname(HERE)
SKILL = os.path.join(PLUGIN, "skills", "web")
SCRIPTS = os.path.join(SKILL, "scripts")
UI_LINT = os.path.join(SCRIPTS, "ui_lint.py")
CONTRAST = os.path.join(SCRIPTS, "contrast_gate.py")

# One minimal input per rule: (file name, text). The rule must be reported and the exit code must be 1.
RULE_CASES = {
    "QL01": ("a.css", ".a { transition: all .2s; }\n"),
    "QL02": ("a.css", ".a { transition: width .2s ease; }\n"),
    "QL03": ("a.css", "button { outline: none; }\n"),
    "QL04": ("a.css", ".g { backdrop-filter: blur(8px); }\n"),
    "QL05": ("a.css", "@supports (backdrop-filter: blur(1px)) { .g { -webkit-backdrop-filter: blur(40px); "
                      "backdrop-filter: blur(40px); } }\n"),
    "QL06": ("a.css", "@supports (backdrop-filter: blur(1px)) {\n"
                      + "".join(".%s{-webkit-backdrop-filter:blur(8px);backdrop-filter:blur(8px)}\n" % c for c in "abcd")
                      + "}\n"),
    "QL07": ("a.css", "@keyframes spin { to { transform: rotate(1turn); } }\n.a { animation: spin 1s linear 2; }\n"),
    "QL08": ("a.css", ".a { will-change: transform; }\n"),
    "QL09": ("a.css", ".a { font-size: 10px; }\n"),
    "QL10": ("a.css", ".a { min-height: 100vh; }\n"),
    "QL11": ("a.css", "input { font-size: 13px; }\n"),
    "QL12": ("a.css", ".a:hover { transform: translateY(-2px); }\n"),
    "QL13": ("a.html", '<html><head><meta name="viewport" content="width=device-width, user-scalable=no"></head>'
                       "<body></body></html>\n"),
    "QL14": ("a.css", "@keyframes p { to { opacity: .5; } }\n"
                      "@media (prefers-reduced-motion: reduce) { .a { animation: none; } }\n"
                      ".a { animation: p 1s infinite; }\n"),
    "QL15": ("a.html", '<body><header><img src="a.png" width="10" height="10" loading="lazy"></header></body>\n'),
    "QL16": ("a.html", '<body><img src="a.png"></body>\n'),
    "QL17": ("a.html", '<body><video autoplay src="a.mp4"></video></body>\n'),
    "QL18": ("a.css", ".a { opacity: 0; }\n"),
    "QL19": ("a.js", "window.addEventListener('scroll', function () {});\n"),
    "QL20": ("a.css", ".hero { min-height: 100vh; }\n"),
    "QL21": ("a.css", "@keyframes m { to { transform: translateX(-50%); } }\n"
                      "@media (prefers-reduced-motion: reduce) { .marquee { animation: none; } }\n"
                      ".marquee { animation: m 20s linear infinite; }\n"),
}
# QL22 needs the CSS and the HTML of one run.
QL22_FILES = {
    "a.css": ".field { font-size: 13px; }\nselect { font: inherit; }\n",
    "a.html": '<div class="field"><select><option>1</option></select></div>\n',
}
CLEAN_CSS = (".a { transition: opacity .2s ease; }\n"
             "button:focus-visible { outline: 2px solid; }\n"
             ".b { font-size: 16px; min-height: 100dvh; }\n")


def make_dir(test):
    path = tempfile.mkdtemp(prefix="design-web-test-")
    test.addCleanup(shutil.rmtree, path, True)
    return path


def put(folder, name, text):
    path = os.path.join(folder, name)
    with open(path, "w", encoding="utf-8", newline="\n") as handle:
        handle.write(text)
    return path


def run_py(script, *args, cwd=None):
    """(exit code, stdout, stderr) of python -I -B <script> <args>, started outside the skill folder."""
    env = dict(os.environ)
    env["PYTHONUTF8"] = "1"
    env["PYTHONIOENCODING"] = "utf-8"
    proc = subprocess.run([sys.executable, "-I", "-B", script] + list(args), cwd=cwd or tempfile.gettempdir(),
                          env=env, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    return proc.returncode, proc.stdout.decode("utf-8", "replace"), proc.stderr.decode("utf-8", "replace")


def found_rules(stdout):
    return sorted(set(re.findall(r"^\S+:\d+ (QL\d\d) ", stdout, re.MULTILINE)))


def check_rule(test, script, rule, name, text):
    """The shared check: the rule is reported, nothing else is, and the exit code is 1."""
    folder = make_dir(test)
    code, out, err = run_py(script, put(folder, name, text))
    test.assertEqual(code, 1, "%s: exit %s\n%s%s" % (rule, code, out, err))
    test.assertEqual(found_rules(out), [rule], "%s: %s" % (rule, out))


class UiLintTests(unittest.TestCase):
    def test_list_rules(self):
        code, out, _ = run_py(UI_LINT, "--list-rules")
        self.assertEqual(code, 0)
        ids = re.findall(r"^(QL\d\d) ", out, re.MULTILINE)
        self.assertEqual(ids, ["QL%02d" % n for n in range(1, 23)])

    def test_each_rule_is_found(self):
        for rule, (name, text) in sorted(RULE_CASES.items()):
            with self.subTest(rule=rule):
                check_rule(self, UI_LINT, rule, name, text)

    def test_ql22_needs_css_and_html_together(self):
        folder = make_dir(self)
        for name, text in QL22_FILES.items():
            put(folder, name, text)
        code, out, _ = run_py(UI_LINT, folder)
        self.assertEqual(code, 1, out)
        self.assertEqual(found_rules(out), ["QL22"], out)

    def test_clean_input_passes(self):
        folder = make_dir(self)
        code, out, err = run_py(UI_LINT, put(folder, "ok.css", CLEAN_CSS))
        self.assertEqual(code, 0, out + err)
        self.assertEqual(found_rules(out), [])

    def test_shipped_examples_and_tokens_are_clean(self):
        code, out, err = run_py(UI_LINT, os.path.join(SKILL, "examples"), os.path.join(SKILL, "tokens"))
        self.assertEqual(code, 0, out + err)

    def test_finding_line_format(self):
        folder = make_dir(self)
        path = put(folder, "a.css", ".ok { color: red; }\n.a { transition: all .2s; }\n")
        code, out, _ = run_py(UI_LINT, path)
        self.assertEqual(code, 1)
        self.assertRegex(out, r"a\.css:2 QL01 transition-all: ")

    def test_ignore_comment_same_line_and_line_above(self):
        folder = make_dir(self)
        same = put(folder, "same.css", ".a { transition: all .2s; } /* ui-lint-ignore QL01 */\n")
        above = put(folder, "above.css", "/* ui-lint-ignore QL01 */\n.a { transition: all .2s; }\n")
        self.assertEqual(run_py(UI_LINT, same)[0], 0)
        self.assertEqual(run_py(UI_LINT, above)[0], 0)
        wrong = put(folder, "wrong.css", ".a { transition: all .2s; } /* ui-lint-ignore QL02 */\n")
        self.assertEqual(run_py(UI_LINT, wrong)[0], 1)

    def test_ignore_option(self):
        folder = make_dir(self)
        path = put(folder, "a.css", ".a { transition: all .2s; font-size: 10px; }\n")
        code, out, _ = run_py(UI_LINT, "--ignore", "QL01", path)
        self.assertEqual(code, 1)
        self.assertEqual(found_rules(out), ["QL09"])
        self.assertEqual(run_py(UI_LINT, "--ignore", "QL01,QL09", path)[0], 0)

    def test_warn_only_prints_but_exits_zero(self):
        folder = make_dir(self)
        code, out, _ = run_py(UI_LINT, "--warn-only", put(folder, "a.css", ".a { transition: all .2s; }\n"))
        self.assertEqual(code, 0)
        self.assertEqual(found_rules(out), ["QL01"])

    def test_usage_errors_exit_two(self):
        folder = make_dir(self)
        self.assertEqual(run_py(UI_LINT)[0], 2)
        self.assertEqual(run_py(UI_LINT, "--ignore", "QL99", put(folder, "a.css", CLEAN_CSS))[0], 2)
        self.assertEqual(run_py(UI_LINT, os.path.join(folder, "missing.css"))[0], 2)
        empty = os.path.join(folder, "empty")
        os.makedirs(empty)
        self.assertEqual(run_py(UI_LINT, empty)[0], 2)

    def test_folder_scan_skips_node_modules_and_min_files(self):
        folder = make_dir(self)
        bad = ".a { transition: all .2s; }\n"
        os.makedirs(os.path.join(folder, "node_modules"))
        put(folder, os.path.join("node_modules", "x.css"), bad)
        put(folder, "app.min.css", bad)
        put(folder, "ok.css", CLEAN_CSS)
        code, out, err = run_py(UI_LINT, folder)
        self.assertEqual(code, 0, out + err)

    def test_reads_only_and_writes_nothing(self):
        folder = make_dir(self)
        put(folder, "a.css", ".a { transition: all .2s; }\n")
        before = sorted(os.listdir(folder))
        run_py(UI_LINT, folder)
        self.assertEqual(sorted(os.listdir(folder)), before)


class ContrastGateTests(unittest.TestCase):
    EXAMPLES = ("landing-contrast-light", "landing-contrast-dark", "glass-contrast-light", "glass-contrast-dark")

    def test_shipped_examples_pass(self):
        folder = make_dir(self)
        for name in self.EXAMPLES:
            receipt = os.path.join(folder, name + ".receipt.json")
            code, out, err = run_py(CONTRAST, os.path.join(SKILL, "examples", name + ".json"), "--output", receipt)
            self.assertEqual(code, 0, name + out + err)
            with open(receipt, encoding="utf-8") as handle:
                json.load(handle)

    def test_failing_pair_exits_nonzero(self):
        folder = make_dir(self)
        bad = {"modes": {"light": {"fg": "#777777", "bg": "#808080"}},
               "checks": [{"id": "low", "foreground": "fg", "background": "bg", "minimum": 4.5}]}
        path = put(folder, "bad.json", json.dumps(bad))
        code, _out, _err = run_py(CONTRAST, path)
        self.assertNotEqual(code, 0)


class RedProofTests(unittest.TestCase):
    """The checks of the tests above must fail on a broken ui_lint.py."""

    def broken_copy(self, old, new):
        folder = make_dir(self)
        with open(UI_LINT, encoding="utf-8") as handle:
            text = handle.read()
        self.assertIn(old, text, "the red proof needs the line it breaks; update it with ui_lint.py")
        path = put(folder, "ui_lint_broken.py", text.replace(old, new, 1))
        return path

    def test_linter_that_always_exits_zero_is_caught(self):
        script = self.broken_copy("if findings and not args.warn_only:\n        return 1",
                                  "if False:\n        return 1")
        with self.assertRaises(AssertionError):
            check_rule(self, script, "QL01", *RULE_CASES["QL01"])

    def test_linter_blind_to_one_rule_is_caught(self):
        # the size limit of QL09 becomes unreachable: the rule is listed but never raised
        script = self.broken_copy("MIN_FONT_PX = 12", "MIN_FONT_PX = 0")
        with self.assertRaises(AssertionError):
            check_rule(self, script, "QL09", *RULE_CASES["QL09"])
        # the same input and the same check pass on the real script
        check_rule(self, UI_LINT, "QL09", *RULE_CASES["QL09"])

    def test_rule_list_check_is_caught(self):
        script = self.broken_copy('    "QL22": "input-inherits-small-font",\n', "")
        code, out, _ = run_py(script, "--list-rules")
        ids = re.findall(r"^(QL\d\d) ", out, re.MULTILINE)
        self.assertNotEqual(ids, ["QL%02d" % n for n in range(1, 23)])


if __name__ == "__main__":
    unittest.main()
