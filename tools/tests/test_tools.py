"""Tests of the maintainer checks in tools/. Each check passes on the repository and, as red proof, fails on a
copy that was broken on purpose."""
import json
import os
import re
import shutil
import unittest

import helpers

GOOD_SKILL = """---
name: kb-search
description: "Tra cứu KB kèm nguồn. Dùng khi hỏi về dự án. | Look up the KB with sources. Use for project questions."
---

# kb-search

Body.
"""


class Tools(unittest.TestCase):
    def assert_ok(self, script, *args, root=None):
        code, out = helpers.run_tool(script, "--root", root or helpers.ROOT, *args)
        self.assertEqual(code, 0, out)
        return out

    def assert_fail(self, script, root, *args, expect=None):
        code, out = helpers.run_tool(script, "--root", root, *args)
        self.assertEqual(code, 1, out)
        if expect:
            self.assertIn(expect, out)
        return out

    # ------------------------------------------------------------ green on the repository
    def test_all_checks_pass_on_repository(self):
        for script, args in (("frontmatter_check.py", []), ("budget_check.py", []), ("layout_check.py", []),
                             ("version_check.py", []), ("build_manifest.py", ["--check"]),
                             ("sync_shared.py", ["--check"]), ("rename_map_check.py", [])):
            with self.subTest(script=script):
                self.assert_ok(script, *args)

    # ------------------------------------------------------------ red proofs
    def test_frontmatter_red(self):
        root = helpers.copy_repo(self)
        skill = os.path.join(root, "plugins", "kb", "skills", "kb-search", "SKILL.md")
        helpers.write(skill, GOOD_SKILL)
        self.assert_ok("frontmatter_check.py", root=root)
        helpers.replace_in(skill, "name: kb-search", "name: search")
        self.assert_fail("frontmatter_check.py", root, expect="differs from the folder name")
        helpers.write(skill, GOOD_SKILL.replace("Tra cứu KB kèm nguồn. Dùng khi hỏi về dự án. | ", ""))
        self.assert_fail("frontmatter_check.py", root, expect="ERROR")

    def test_budget_red(self):
        root = helpers.copy_repo(self)
        skill = os.path.join(root, "plugins", "kb", "skills", "kb-search", "SKILL.md")
        helpers.write(skill, GOOD_SKILL)
        self.assert_ok("budget_check.py", root=root)
        long_desc = "Tra cứu KB. | " + "x" * 600
        helpers.write(skill, GOOD_SKILL.replace(
            "Tra cứu KB kèm nguồn. Dùng khi hỏi về dự án. | Look up the KB with sources. Use for project questions.",
            long_desc))
        self.assert_fail("budget_check.py", root, expect="ERROR")

    def test_layout_red(self):
        root = helpers.copy_repo(self)
        helpers.replace_in(os.path.join(root, "README.en.md"), "### License\n", "")
        self.assert_fail("layout_check.py", root, expect="ERROR")
        root = helpers.copy_repo(self)
        path = os.path.join(root, ".claude-plugin", "marketplace.json")
        data = json.loads(helpers.read(path))
        data["name"] = "other"
        helpers.write(path, json.dumps(data))
        self.assert_fail("layout_check.py", root, expect="ERROR")

    def test_versions_red(self):
        root = helpers.copy_repo(self)
        with open(os.path.join(root, "plugins", "flow", ".claude-plugin", "plugin.json"), encoding="utf-8") as handle:
            version = json.load(handle)["version"]   # the first CHANGELOG heading must match it
        helpers.replace_in(os.path.join(root, "plugins", "flow", "CHANGELOG.md"), "## [%s]" % version, "## [0.0.1]")
        self.assert_fail("version_check.py", root, expect="flow")

    def test_manifest_red(self):
        root = helpers.copy_repo(self)
        helpers.replace_in(os.path.join(root, "plugins", "kb", "CHANGELOG.md"), "## [2.0.0]", "## [2.0.0]\n")
        self.assert_fail("build_manifest.py", root, "--check", expect="kb")

    def test_sync_shared_red(self):
        root = helpers.copy_repo(self)
        copy = os.path.join(root, "plugins", "writing-style", "lib", "aiskills", "config.py")
        helpers.write(copy, helpers.read(copy) + "\n# edited in the copy\n")
        self.assert_fail("sync_shared.py", root, "--check", expect="writing-style")
        helpers.write(os.path.join(root, "tools", "sample-plugin", "lib", "aiskills", "extra.py"), "x = 1\n")
        self.assert_fail("sync_shared.py", root, "--check", expect="extra file")

    def test_rename_map_red(self):
        root = helpers.copy_repo(self)
        path = os.path.join(root, "shared", "rename-map.json")
        data = json.loads(helpers.read(path))
        data["entries"].append(dict(data["entries"][0]))
        helpers.write(path, json.dumps(data))
        self.assert_fail("rename_map_check.py", root, expect="ERROR")

    def test_check_py_reports_failure(self):
        root = helpers.copy_repo(self)
        helpers.replace_in(os.path.join(root, "plugins", "flow", "CHANGELOG.md"), "## [2.0.0]", "## [2.0.1]")
        code, out = helpers.run_tool("check.py", "--root", root, "--no-tests")
        self.assertEqual(code, 1, out)
        self.assertIn("check: FAIL", out)

    def test_frontmatter_short_names_red(self):
        # design is a group of skills called /design:<skill>; the folder installer adds the "design-" prefix
        root = helpers.copy_repo(self)
        self.assert_ok("frontmatter_check.py", root=root)
        skills = os.path.join(root, "plugins", "design", "skills")
        os.rename(os.path.join(skills, "web"), os.path.join(skills, "design-web"))
        helpers.replace_in(os.path.join(skills, "design-web", "SKILL.md"), "name: web\n", "name: design-web\n")
        self.assert_fail("frontmatter_check.py", root, expect="uses short skill names")

    def test_frontmatter_main_skill_red(self):
        # writing-style keeps its main skill "writing-style"; other skills use short names (digest)
        root = helpers.copy_repo(self)
        skills = os.path.join(root, "plugins", "writing-style", "skills")
        if not os.path.isdir(os.path.join(skills, "digest")):
            self.skipTest("writing-style has no digest skill")
        self.assert_ok("frontmatter_check.py", root=root)
        os.rename(os.path.join(skills, "digest"), os.path.join(skills, "writing-style-digest"))
        helpers.replace_in(os.path.join(skills, "writing-style-digest", "SKILL.md"), "name: digest\n",
                           "name: writing-style-digest\n")
        self.assert_fail("frontmatter_check.py", root, expect="uses short skill names")

    def test_rename_map_plugin_skill_form_red(self):
        root = helpers.copy_repo(self)
        self.assert_ok("rename_map_check.py", root=root)
        helpers.replace_in(os.path.join(root, "shared", "rename-map.json"), '"new": "design:web"', '"new": "design:nope"')
        self.assert_fail("rename_map_check.py", root, expect="design:nope")

    def test_check_py_names_skipped_tests_and_runs_plugin_tests(self):
        # a skipped test must print "[SKIP] <step> <test>: <reason>", never only "OK (skipped=n)"
        root = helpers.copy_repo(self)
        tests = os.path.join(root, "tools", "tests")
        for name in os.listdir(tests):
            if name.startswith("test_"):
                os.remove(os.path.join(tests, name))
        helpers.write(os.path.join(tests, "test_probe.py"), PROBE_TESTS % "tool")
        for name in os.listdir(os.path.join(root, "plugins")):
            folder = os.path.join(root, "plugins", name, "tests")
            if os.path.isdir(folder):
                shutil.rmtree(folder)
        helpers.write(os.path.join(root, "plugins", "kb", "tests", "test_probe.py"), PROBE_TESTS % "plugin")
        _code, out = helpers.run_tool("check.py", "--root", root)
        self.assertRegex(out, r"\[SKIP\] tests +test_probe\.Probe\.test_skipped: probe reason tool")
        self.assertRegex(out, r"\[ok  \] tests:kb +OK \(skipped=1\)")
        self.assertRegex(out, r"\[SKIP\] tests:kb +test_probe\.Probe\.test_skipped: probe reason plugin")

    def test_check_py_names_a_skipped_test_that_has_a_docstring(self):
        # unittest -v prints such a test on two lines: its name, then "<docstring> ... skipped '<reason>'"
        root = helpers.copy_repo(self)
        tests = os.path.join(root, "tools", "tests")
        for name in os.listdir(tests):
            if name.startswith("test_"):
                os.remove(os.path.join(tests, name))
        helpers.write(os.path.join(tests, "test_probe.py"), PROBE_TESTS % "plain" + DOC_TEST)
        _code, out = helpers.run_tool("check.py", "--root", root, "--no-tests")
        self.assertNotIn("[SKIP] tests", out)
        _code, out = helpers.run_tool("check.py", "--root", root)
        self.assertRegex(out, r"\[SKIP\] tests +test_probe\.Probe\.test_skipped: probe reason plain")
        self.assertRegex(out, r"\[SKIP\] tests +test_probe\.Probe\.test_with_doc: doc reason")

    def test_check_py_require_terms_fails_when_the_git_hooks_are_off(self):
        import subprocess
        if not shutil.which("git"):
            self.skipTest("git not found")
        root = helpers.copy_repo(self)
        terms = os.path.join(helpers.temp_dir(self), "terms.txt")
        helpers.write(terms, "zyxwvu-not-in-the-repo\n")
        _code, out = helpers.run_tool("check.py", "--root", root, "--no-tests", "--require-terms", "--terms", terms)
        self.assertIn("hooks: SKIP - not a git clone", out)
        subprocess.run(["git", "init", "-q", root], stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
        code, out = helpers.run_tool("check.py", "--root", root, "--no-tests", "--require-terms", "--terms", terms)
        self.assertNotEqual(code, 0, out)
        self.assertRegex(out, r"hooks: FAIL - git config core.hooksPath is (not set|another folder), not tools/githooks")
        subprocess.run(["git", "-C", root, "config", "core.hooksPath", "tools/githooks"],
                       stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
        if os.name != "nt":
            for name in ("pre-commit", "commit-msg", "pre-push"):
                os.chmod(os.path.join(root, "tools", "githooks", name), 0o755)
        _code, out = helpers.run_tool("check.py", "--root", root, "--no-tests", "--require-terms", "--terms", terms)
        self.assertIn("hooks: OK", out)

    def test_no_review_codes_in_the_repository(self):
        # finding codes and internal work-batch labels do not belong in a public repository
        bad = re.compile(r"\bF-\d{2}\b|\(W\d\b|\bW\d part\b|\btest_f\d{2}_|\bcard \d{3}\b", re.IGNORECASE)
        found = []
        for folder, dirs, names in os.walk(helpers.ROOT):
            dirs[:] = [d for d in dirs if d not in ("__pycache__", ".git")]
            for name in names:
                if not name.endswith((".py", ".md", ".json", ".sh", ".txt", ".yml", ".yaml")):
                    continue
                path = os.path.join(folder, name)
                for no, line in enumerate(helpers.read(path).splitlines(), 1):
                    if bad.search(line) and name != "test_tools.py":
                        found.append("%s:%d" % (os.path.relpath(path, helpers.ROOT), no))
        self.assertEqual(found, [])


DOC_TEST = '''
    def test_with_doc(self):
        """A test with a docstring."""
        self.skipTest("doc reason")
'''


PROBE_TESTS = '''import unittest


class Probe(unittest.TestCase):
    def test_passes(self):
        self.assertTrue(True)

    def test_skipped(self):
        self.skipTest("probe reason %s")
'''


class ScanTerms(unittest.TestCase):
    def test_hit_is_reported_without_the_word(self):
        folder = helpers.temp_dir(self)
        word = "Zyxwvu" + "Corp"
        helpers.write(os.path.join(folder, "repo", "a.md"), "clean line\nmade for %s here\n" % word)
        helpers.write(os.path.join(folder, "terms.txt"), "# private list\n%s\n" % word.lower())
        code, out = helpers.run_tool("scan_terms.py", os.path.join(folder, "repo"),
                                     "--terms", os.path.join(folder, "terms.txt"))
        self.assertEqual(code, 1, out)
        self.assertIn("a.md:2: term#1", out)
        self.assertNotIn(word.lower(), out.lower())

    def test_clean_folder_passes(self):
        folder = helpers.temp_dir(self)
        helpers.write(os.path.join(folder, "repo", "a.md"), "clean line\n")
        helpers.write(os.path.join(folder, "terms.txt"), "secretword\n")
        code, out = helpers.run_tool("scan_terms.py", os.path.join(folder, "repo"),
                                     "--terms", os.path.join(folder, "terms.txt"))
        self.assertEqual(code, 0, out)


if __name__ == "__main__":
    unittest.main()
