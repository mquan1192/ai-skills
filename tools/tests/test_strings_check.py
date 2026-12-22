"""test_strings_check.py - tools/strings_check.py: every string key a script asks for is in the string tables.

The check exists because ``strings.t("some.key")`` returns the key itself when no table holds it: the user then sees
"some.key" on the screen and no other test fails. Each rule has a green case and a red case. Every temporary folder
is made with tempfile.TemporaryDirectory (prefix qk-strkeys-); tearDownModule checks that none is left.
Run: python -I -B -m unittest discover -s tools/tests -p "test_strings_check.py"
"""
import glob
import json
import os
import tempfile
import unittest

import helpers

PREFIX = "qk-strkeys-"


def tearDownModule():
    left = glob.glob(os.path.join(tempfile.gettempdir(), PREFIX + "*"))
    assert not left, "temporary folder left behind: %s" % left


class Fake(unittest.TestCase):
    """A small repository in a temporary folder: plugins/q-x with a script and its tables."""

    def setUp(self):
        holder = tempfile.TemporaryDirectory(prefix=PREFIX)
        self.addCleanup(holder.cleanup)
        self.root = holder.name

    def put(self, rel, text):
        helpers.write(os.path.join(self.root, *rel.split("/")), text)

    def table(self, rel_folder, code, keys):
        self.put(rel_folder + "/" + code + ".json", json.dumps(dict((k, "text") for k in keys)))

    def script(self, body, rel="plugins/q-x/hooks/h.py"):
        self.put(rel, body)

    def run_check(self):
        return helpers.run_tool("strings_check.py", "--root", self.root)


class Keys(Fake):
    def test_key_in_vi_and_en_is_ok(self):
        self.script('print(s.t("x.hello"))\n')
        self.table("plugins/q-x/i18n", "vi", ["x.hello"])
        self.table("plugins/q-x/i18n", "en", ["x.hello"])
        code, out = self.run_check()
        self.assertEqual(code, 0, out)
        self.assertIn("1 key(s) checked", out)

    def test_red_key_in_no_table_is_found_with_file_and_line(self):
        self.script('x = 1\nprint(s.t("x.nowhere"))\n')
        self.table("plugins/q-x/i18n", "vi", ["x.other"])
        self.table("plugins/q-x/i18n", "en", ["x.other"])
        code, out = self.run_check()
        self.assertEqual(code, 1, out)
        self.assertIn("plugins/q-x/hooks/h.py:2 x.nowhere is not in the vi and en table", out)

    def test_red_key_missing_only_in_en_is_found(self):
        self.script('print(s.t("x.hello"))\n')
        self.table("plugins/q-x/i18n", "vi", ["x.hello"])
        self.table("plugins/q-x/i18n", "en", ["x.other"])
        code, out = self.run_check()
        self.assertEqual(code, 1, out)
        self.assertIn("x.hello is not in the en table", out)
        self.assertNotIn("and en table", out)

    def test_ja_table_may_lag_behind(self):
        self.script('print(s.t("x.hello"))\n')
        self.table("plugins/q-x/i18n", "vi", ["x.hello"])
        self.table("plugins/q-x/i18n", "en", ["x.hello"])
        self.table("plugins/q-x/i18n", "ja", [])
        self.assertEqual(self.run_check()[0], 0)

    def test_shared_tables_count_for_every_plugin(self):
        self.script('print(s.t("core.common"))\n')
        self.table("plugins/q-x/i18n", "vi", ["x.other"])
        self.table("plugins/q-x/i18n", "en", ["x.other"])
        self.table("shared/aiskills/i18n", "vi", ["core.common"])
        self.table("shared/aiskills/i18n", "en", ["core.common"])
        self.assertEqual(self.run_check()[0], 0)

    def test_red_a_key_of_another_plugin_does_not_count(self):
        self.script('print(s.t("y.only_in_y"))\n')
        self.table("plugins/q-x/i18n", "vi", ["x.other"])
        self.table("plugins/q-x/i18n", "en", ["x.other"])
        self.table("plugins/q-y/i18n", "vi", ["y.only_in_y"])
        self.table("plugins/q-y/i18n", "en", ["y.only_in_y"])
        code, out = self.run_check()
        self.assertEqual(code, 1, out)
        self.assertIn("y.only_in_y", out)

    def test_script_of_shared_reads_shared_tables_only(self):
        self.script('print(s.t("core.a"))\nprint(s.t("x.b"))\n', "shared/aiskills/mod.py")
        self.table("shared/aiskills/i18n", "vi", ["core.a"])
        self.table("shared/aiskills/i18n", "en", ["core.a"])
        self.table("plugins/q-x/i18n", "vi", ["x.b"])
        self.table("plugins/q-x/i18n", "en", ["x.b"])
        code, out = self.run_check()
        self.assertEqual(code, 1, out)
        self.assertIn("shared/aiskills/mod.py:2 x.b", out)
        self.assertNotIn("core.a is not", out)

    def test_lib_copies_tests_and_comments_are_not_read(self):
        self.script('print(s.t("x.lost"))\n', "plugins/q-x/lib/aiskills/copy.py")
        self.script('print(s.t("x.lost"))\n', "plugins/q-x/tests/test_a.py")
        self.script('# s.t("x.lost") is only a comment\nprint(1)\n')
        self.table("plugins/q-x/i18n", "vi", ["x.other"])
        self.table("plugins/q-x/i18n", "en", ["x.other"])
        code, out = self.run_check()
        self.assertEqual(code, 0, out)
        self.assertIn("0 key(s) checked", out)

    def test_variable_key_is_counted_not_an_error(self):
        self.script('print(s.t(key))\nprint(s.t("x." + name))\nprint(s.t("x.hello"))\n')
        self.table("plugins/q-x/i18n", "vi", ["x.hello"])
        self.table("plugins/q-x/i18n", "en", ["x.hello"])
        code, out = self.run_check()
        self.assertEqual(code, 0, out)
        self.assertIn("1 key(s) checked, 2 call(s) with a variable key not checked", out)

    def test_red_literal_keys_inside_a_condition_are_checked(self):
        self.script('print(s.t("x.keep" if ok else "x.gone", path=p))\n')
        self.table("plugins/q-x/i18n", "vi", ["x.keep"])
        self.table("plugins/q-x/i18n", "en", ["x.keep"])
        code, out = self.run_check()
        self.assertEqual(code, 1, out)
        self.assertIn("x.gone is not in the vi and en table", out)
        self.assertNotIn("x.keep is not", out)

    def test_other_dot_t_calls_are_not_string_keys(self):
        self.script('x = obj.t("hello")\ny = obj.t("a b.c")\n')
        self.table("plugins/q-x/i18n", "vi", ["x.other"])
        self.table("plugins/q-x/i18n", "en", ["x.other"])
        self.assertEqual(self.run_check()[0], 0)

    def test_key_with_fields_and_single_quotes(self):
        self.script("print(s.t('x.count', n=3))\nprint(fc.strings(cfg, text).t(\"x.count\"))\n")
        self.table("plugins/q-x/i18n", "vi", ["x.count"])
        self.table("plugins/q-x/i18n", "en", ["x.count"])
        code, out = self.run_check()
        self.assertEqual(code, 0, out)
        self.assertIn("2 key(s) checked", out)

    def test_sample_plugin_is_read_like_a_plugin(self):
        self.script('print(s.t("probe.line"))\n', "tools/sample-plugin/hooks/probe.py")
        self.table("tools/sample-plugin/i18n", "vi", ["probe.line"])
        self.table("tools/sample-plugin/i18n", "en", [])
        code, out = self.run_check()
        self.assertEqual(code, 1, out)
        self.assertIn("tools/sample-plugin/hooks/probe.py:1 probe.line is not in the en table", out)


class Repository(unittest.TestCase):
    def test_every_key_the_repository_asks_for_is_in_its_tables(self):
        code, out = helpers.run_tool("strings_check.py")
        self.assertEqual(code, 0, out)
        checked = int(out.split(" key(s) checked")[0].split()[-1])
        self.assertGreater(checked, 50, "the scan found almost no key: the call pattern may be broken")

    def test_check_py_runs_the_strings_step(self):
        import sys
        sys.path.insert(0, helpers.TOOLS)
        import check
        self.assertIn("strings", [name for name, _cmd in check.STEPS])


if __name__ == "__main__":
    unittest.main()
