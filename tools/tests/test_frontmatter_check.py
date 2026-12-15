"""frontmatter_check.py: the plugin `review` calls its skill `design` (/q-review:design). Standard library only.

Red proof: the same plugin checked with the old SHORT_NAMES (without "review") must fail on the skill name.
"""
import os
import re
import shutil
import subprocess
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import helpers  # noqa: E402

SKILL = ('---\nname: %s\ndescription: "Mô tả tiếng Việt. | English description."\nargument-hint: "[file]"\n---\n\n# Skill\n')


def make_repo(test, plugin, skill):
    root = helpers.temp_dir(test)
    folder = os.path.join(root, "plugins", plugin)
    os.makedirs(os.path.join(folder, ".claude-plugin"))
    with open(os.path.join(folder, ".claude-plugin", "plugin.json"), "w", encoding="utf-8") as handle:
        handle.write('{"name": "%s", "version": "1.0.0", "description": "x | y", "license": "Apache-2.0"}\n' % plugin)
    os.makedirs(os.path.join(folder, "skills", skill))
    with open(os.path.join(folder, "skills", skill, "SKILL.md"), "w", encoding="utf-8", newline="\n") as handle:
        handle.write(SKILL % skill)
    return root


def run_tool(script, root):
    proc = subprocess.run([sys.executable, "-I", "-B", script, "--root", root], stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
    return proc.returncode, proc.stdout.decode("utf-8", "replace")


class ReviewPluginNameTests(unittest.TestCase):
    def test_review_design_is_accepted(self):
        rc, out = run_tool(os.path.join(helpers.TOOLS, "frontmatter_check.py"), make_repo(self, "q-review", "design"))
        self.assertEqual(rc, 0, out)

    def test_red_old_short_names_reject_the_skill_design_in_review(self):
        tools = helpers.temp_dir(self)
        for name in ("frontmatter_check.py", "repo_lib.py"):
            shutil.copy(os.path.join(helpers.TOOLS, name), os.path.join(tools, name))
        path = os.path.join(tools, "frontmatter_check.py")
        text = open(path, encoding="utf-8").read()
        old = re.sub(r'SHORT_NAMES = \([^)]*\)', 'SHORT_NAMES = ("q-design", "q-write")', text, count=1)
        self.assertNotEqual(old, text)
        with open(path, "w", encoding="utf-8", newline="\n") as handle:
            handle.write(old)
        rc, out = run_tool(path, make_repo(self, "q-review", "design"))
        self.assertEqual(rc, 1, out)
        self.assertIn("name must start with q-review-", out)

    def test_other_names_in_a_short_name_plugin_still_fail(self):
        rc, out = run_tool(os.path.join(helpers.TOOLS, "frontmatter_check.py"), make_repo(self, "q-review", "q-review-design"))
        self.assertEqual(rc, 1, out)
        self.assertIn("must not repeat the plugin name", out)

    def test_a_plugin_not_in_the_list_still_needs_its_prefix(self):
        rc, out = run_tool(os.path.join(helpers.TOOLS, "frontmatter_check.py"), make_repo(self, "other", "design"))
        self.assertEqual(rc, 1, out)
        self.assertIn("name must start with other-", out)


class CodePluginNameTests(unittest.TestCase):
    """The plugin `code` calls its skills /q-code:debug, /q-code:change, /q-code:script."""

    def test_code_debug_is_accepted(self):
        rc, out = run_tool(os.path.join(helpers.TOOLS, "frontmatter_check.py"), make_repo(self, "q-code", "debug"))
        self.assertEqual(rc, 0, out)

    def test_red_short_names_without_code_reject_debug(self):
        tools = helpers.temp_dir(self)
        for name in ("frontmatter_check.py", "repo_lib.py"):
            shutil.copy(os.path.join(helpers.TOOLS, name), os.path.join(tools, name))
        path = os.path.join(tools, "frontmatter_check.py")
        text = open(path, encoding="utf-8").read()
        old = re.sub(r'SHORT_NAMES = \([^)]*\)', 'SHORT_NAMES = ("q-design", "q-write", "q-review")', text, count=1)
        self.assertNotEqual(old, text)
        with open(path, "w", encoding="utf-8", newline="\n") as handle:
            handle.write(old)
        rc, out = run_tool(path, make_repo(self, "q-code", "debug"))
        self.assertEqual(rc, 1, out)
        self.assertIn("name must start with q-code-", out)


if __name__ == "__main__":
    unittest.main(verbosity=1)
