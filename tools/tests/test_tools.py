"""Tests of the maintainer checks in tools/. Each check passes on the repository and, as red proof, fails on a
copy that was broken on purpose."""
import json
import os
import re
import shutil
import unittest

import helpers

# finding codes and internal work-batch labels do not belong in a public repository
REVIEW_CODES = re.compile(r"\bF-\d{2}\b|\(W\d\b|\bW\d part\b|\btest_f\d{2}_|\bcard \d{3}\b", re.IGNORECASE)
# labels of internal plans and reviews; case-sensitive and never a quoted "c4", so the rule ids C1..C9 of the
# code plugin and its result key "c4" stay allowed
PLAN_CODES = re.compile(r"TARGET-PLAN|\b[FG]-\d\b|(?<![\"'])\bc4\b(?![\"'])|\(A\d")


def has_review_code(line):
    return bool(REVIEW_CODES.search(line) or PLAN_CODES.search(line))


GOOD_SKILL = """---
name: search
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
        skill = os.path.join(root, "plugins", "q-kb", "skills", "search", "SKILL.md")
        helpers.write(skill, GOOD_SKILL)
        self.assert_ok("frontmatter_check.py", root=root)
        helpers.replace_in(skill, "name: search", "name: kb-search")
        self.assert_fail("frontmatter_check.py", root, expect="differs from the folder name")
        helpers.write(skill, GOOD_SKILL.replace("Tra cứu KB kèm nguồn. Dùng khi hỏi về dự án. | ", ""))
        self.assert_fail("frontmatter_check.py", root, expect="ERROR")

    def test_budget_red(self):
        root = helpers.copy_repo(self)
        skill = os.path.join(root, "plugins", "q-kb", "skills", "search", "SKILL.md")
        helpers.write(skill, GOOD_SKILL)
        self.assert_ok("budget_check.py", root=root)
        long_desc = "Tra cứu KB. | " + "x" * 600
        helpers.write(skill, GOOD_SKILL.replace(
            "Tra cứu KB kèm nguồn. Dùng khi hỏi về dự án. | Look up the KB with sources. Use for project questions.",
            long_desc))
        self.assert_fail("budget_check.py", root, expect="ERROR")

    def test_budget_exempt_folder_red(self):
        root = helpers.copy_repo(self)
        kb = os.path.join(root, "plugins", "q-kb")
        helpers.write(os.path.join(kb, "skills", "search", "references", "vendor", "big.md"), "x\n" * 5000)
        with open(os.path.join(helpers.TOOLS, "budget.json"), encoding="utf-8") as handle:
            budget = json.load(handle)
        path = os.path.join(root, "budget.json")
        budget["references"]["exempt"] = []
        helpers.write(path, json.dumps(budget))
        out = self.assert_fail("budget_check.py", root, "--budget", path, "--plugin", kb, expect="deeper than 1 level")
        self.assertIn("bytes > max", out)
        entry = {"folder": "q-kb/skills/search/references/vendor/", "max_depth": 2, "reason": "test copy"}
        budget["references"]["exempt"] = [entry]
        helpers.write(path, json.dumps(budget))
        self.assert_ok("budget_check.py", "--budget", path, "--plugin", kb, root=root)
        budget["references"]["exempt"] = [dict(entry, reason=" ")]
        helpers.write(path, json.dumps(budget))
        self.assert_fail("budget_check.py", root, "--budget", path, "--plugin", kb, expect="needs folder")

    def test_budget_counts_when_to_use_red(self):
        # 3.0.0: Claude Code lists when_to_use after the description, so the always-on sums count it
        root = helpers.copy_repo(self)
        kb = os.path.join(root, "plugins", "q-kb")
        self.assert_ok("budget_check.py", "--plugin", kb, root=root)
        skill = os.path.join(kb, "skills", "search", "SKILL.md")
        text = helpers.read(skill)
        start = text.index("\ndescription:")
        end = text.index("\n", start + 1)
        helpers.write(skill, text[:end + 1] + 'when_to_use: "%s"\n' % ("x" * 1500) + text[end + 1:])
        self.assert_fail("budget_check.py", root, "--plugin", kb, expect="per plugin")

    def test_layout_red(self):
        root = helpers.copy_repo(self)
        readme = os.path.join(root, "README.en.md")   # drop one heading of the English README (any wording)
        heading = next(line for line in helpers.read(readme).splitlines(True) if line.startswith("### "))
        helpers.replace_in(readme, heading, "")
        self.assert_fail("layout_check.py", root, expect="ERROR")
        root = helpers.copy_repo(self)
        path = os.path.join(root, ".claude-plugin", "marketplace.json")
        data = json.loads(helpers.read(path))
        data["name"] = "other"
        helpers.write(path, json.dumps(data))
        self.assert_fail("layout_check.py", root, expect="ERROR")

    def test_versions_red(self):
        root = helpers.copy_repo(self)
        with open(os.path.join(root, "plugins", "q-flow", ".claude-plugin", "plugin.json"), encoding="utf-8") as handle:
            version = json.load(handle)["version"]   # the first CHANGELOG heading must match it
        helpers.replace_in(os.path.join(root, "plugins", "q-flow", "CHANGELOG.md"), "## [%s]" % version, "## [0.0.1]")
        self.assert_fail("version_check.py", root, expect="flow")

    def test_manifest_red(self):
        root = helpers.copy_repo(self)
        helpers.replace_in(os.path.join(root, "plugins", "q-kb", "CHANGELOG.md"), "## [2.0.0]", "## [2.0.0]\n")
        self.assert_fail("build_manifest.py", root, "--check", expect="kb")

    def test_sync_shared_red(self):
        root = helpers.copy_repo(self)
        copy = os.path.join(root, "plugins", "q-write", "lib", "aiskills", "config.py")
        helpers.write(copy, helpers.read(copy) + "\n# edited in the copy\n")
        self.assert_fail("sync_shared.py", root, "--check", expect="q-write")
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
        helpers.replace_in(os.path.join(root, "plugins", "q-flow", "CHANGELOG.md"), "## [2.0.0]", "## [2.0.1]")
        code, out = helpers.run_tool("check.py", "--root", root, "--no-tests")
        self.assertEqual(code, 1, out)
        self.assertIn("check: FAIL", out)

    def test_frontmatter_short_names_red(self):
        # design is a group of skills called /design:<skill>; the folder installer adds the "design-" prefix
        root = helpers.copy_repo(self)
        self.assert_ok("frontmatter_check.py", root=root)
        skills = os.path.join(root, "plugins", "q-design", "skills")
        os.rename(os.path.join(skills, "web"), os.path.join(skills, "q-design-web"))
        helpers.replace_in(os.path.join(skills, "q-design-web", "SKILL.md"), "name: web\n", "name: q-design-web\n")
        self.assert_fail("frontmatter_check.py", root, expect="uses short skill names")

    def test_frontmatter_main_skill_red(self):
        # writing-style keeps its main skill "writing-style"; other skills use short names (digest)
        root = helpers.copy_repo(self)
        skills = os.path.join(root, "plugins", "q-write", "skills")
        if not os.path.isdir(os.path.join(skills, "digest")):
            self.skipTest("writing-style has no digest skill")
        self.assert_ok("frontmatter_check.py", root=root)
        os.rename(os.path.join(skills, "digest"), os.path.join(skills, "q-write-digest"))
        helpers.replace_in(os.path.join(skills, "q-write-digest", "SKILL.md"), "name: digest\n",
                           "name: q-write-digest\n")
        self.assert_fail("frontmatter_check.py", root, expect="uses short skill names")

    def test_rename_map_plugin_skill_form_red(self):
        root = helpers.copy_repo(self)
        self.assert_ok("rename_map_check.py", root=root)
        helpers.replace_in(os.path.join(root, "shared", "rename-map.json"), '"new": "q-design:web"', '"new": "q-design:nope"')
        self.assert_fail("rename_map_check.py", root, expect="q-design:nope")

    def test_rename_map_3_0_rows_red(self):
        # the 3.0 rows (Q Kit): after the folder rename the new skill exists under the new plugin and the rows due
        # at 3.0.0 are still reported (against the folder under its new name); a copy still in the 2.x layout
        # (plugins/design/, skills/report/) waits for the rename and checks the old skill names
        root = helpers.copy_repo(self)
        out = self.assert_ok("rename_map_check.py", root=root)
        self.assertNotIn("wait for the plugin folder rename", out)
        self.assertIn("is due for removal in 3.0.0", out)
        skills = os.path.join(root, "plugins", "q-design", "skills")
        os.rename(os.path.join(skills, "print"), os.path.join(skills, "nope"))
        self.assert_fail("rename_map_check.py", root, expect="new skill q-design:print not found")
        os.rename(os.path.join(skills, "nope"), os.path.join(skills, "report"))
        os.rename(os.path.join(root, "plugins", "q-design"), os.path.join(root, "plugins", "design"))
        out = self.assert_ok("rename_map_check.py", root=root)
        self.assertIn("wait for the plugin folder rename", out)
        path = os.path.join(root, "shared", "rename-map.json")
        helpers.replace_in(path, '"old": "design:report"', '"old": "design:nope"')
        self.assert_fail("rename_map_check.py", root, expect="design:nope")
        helpers.replace_in(path, '"old": "design:nope"', '"old": "design:report"')
        shutil.move(os.path.join(root, "plugins", "design"), os.path.join(root, "design-away"))
        self.assert_fail("rename_map_check.py", root, expect="neither plugins/design/ nor plugins/q-design/")

    def test_rename_map_3_0_rows_complete(self):
        # every skill of 2.x has one 3.0 row; the rows never touch the version 1 migrate step (other package)
        with open(os.path.join(helpers.SHARED, "rename-map.json"), encoding="utf-8") as handle:
            rows = json.load(handle)["entries"]
        new = [r for r in rows if r.get("since") == "3.0.0"]
        skills = sorted(r["old"] for r in new if r["kind"] == "skill")
        self.assertEqual(len(skills), 18, skills)
        self.assertEqual(len(set(skills)), 18)
        self.assertEqual(sorted(r["new"] for r in new if r["kind"] == "skill" and r["new"].split(":")[1] !=
                                r["old"].split(":")[1]), ["q-design:print", "q-write:edit"])
        self.assertTrue(all(r["package"].startswith("q-") or r["package"] == "*" for r in new))
        self.assertTrue(all(r["remove_in"] == "3.1.0" for r in new))
        self.assertEqual(sorted(r["new"] for r in new if r["kind"] == "config" and r["old"].endswith("@ai-skills")),
                         ["q-code@qkit", "q-design@qkit", "q-flow@qkit", "q-kb@qkit", "q-review@qkit",
                          "q-write@qkit"])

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
        helpers.write(os.path.join(root, "plugins", "q-kb", "tests", "test_probe.py"), PROBE_TESTS % "plugin")
        _code, out = helpers.run_tool("check.py", "--root", root)
        self.assertRegex(out, r"\[SKIP\] tests +test_probe\.Probe\.test_skipped: probe reason tool")
        self.assertRegex(out, r"\[ok  \] tests:q-kb +OK \(skipped=1\)")
        self.assertRegex(out, r"\[SKIP\] tests:q-kb +test_probe\.Probe\.test_skipped: probe reason plugin")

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

    def test_review_code_patterns_catch_plan_labels_but_not_rule_ids(self):
        # red proof of the patterns: each planted label is caught, each ordinary text stays allowed
        for line in ("# fix F-12 here", "(card 999)", "(W2 part)", "part A (TARGET-PLAN A6)", "# G-1: two parts",
                     "# F-1 (review)", "# c4 eval: report", "# switches (A2)"):
            self.assertTrue(has_review_code(line), line)
        for line in ('rules.append(("C4", "PASS", "c4"))', '"c4_fail": "FAIL C4 Fix: hint"', 'assertIn("FAIL C4")',
                     "F-key", "SHA-256", "UTF-8", "G-code", "/kb:update", "A4 paper"):
            self.assertFalse(has_review_code(line), line)

    def test_plugin_install_texts_use_no_name_dropped_in_2_3(self):
        # since 2.3.0 the old skill names (rename-map rows "since": "2.3.0") no longer work in a plugin install:
        # strings only a plugin install prints (i18n keys *_plugin) and the flow skills must not name them
        with open(os.path.join(helpers.SHARED, "rename-map.json"), encoding="utf-8") as handle:
            rows = json.load(handle)["entries"]
        old = sorted(r["old"] for r in rows if r.get("kind") == "skill" and r.get("since") == "2.3.0")
        self.assertEqual(len(old), 9, old)
        dropped = re.compile(r"(?<![\w./-])/(%s)(?![\w:/-])" % "|".join(re.escape(o) for o in old))
        self.assertTrue(dropped.search("type /kb-update <project>/<part>"))
        self.assertFalse(dropped.search("type /kb:update or /writing-style:check"))
        texts = []
        plugins = os.path.join(helpers.ROOT, "plugins")
        for plugin in sorted(os.listdir(plugins)):
            folder = os.path.join(plugins, plugin, "i18n")
            for name in sorted(os.listdir(folder)) if os.path.isdir(folder) else ():
                with open(os.path.join(folder, name), encoding="utf-8") as handle:
                    table = json.load(handle)
                texts += [("%s/%s %s" % (plugin, name, k), v) for k, v in table.items() if k.endswith("_plugin")]
        for skill in ("card", "lead", "team"):
            path = os.path.join(plugins, "q-flow", "skills", skill, "SKILL.md")
            texts.append(("q-flow/skills/%s/SKILL.md" % skill, helpers.read(path)))
        self.assertTrue(any(k.startswith("q-kb/") for k, _v in texts), texts)
        self.assertEqual([k for k, v in texts if dropped.search(v)], [])
        # strings both install types print name the plugin command first, then the folder command
        both = {"kb.action.update": "update", "kb.action.request": "request", "kb.guard.search": "search",
                "kb.guard.broad": "search"}
        wrong = []
        for name in ("vi.json", "en.json", "ja.json"):
            with open(os.path.join(plugins, "q-kb", "i18n", name), encoding="utf-8") as handle:
                table = json.load(handle)
            for key, skill in sorted(both.items()):
                text = table[key]
                plugin, folder = "/q-kb:" + skill, "/kb-" + skill
                if not (plugin in text and folder in text and text.index(plugin) < text.index(folder)):
                    wrong.append("%s %s" % (name, key))
        # the kb skills (copied by both install types) name an old command only as the folder-install form
        for skill in ("index", "request", "search", "update"):
            text = helpers.read(os.path.join(plugins, "q-kb", "skills", skill, "SKILL.md"))
            for hit in dropped.finditer(text):
                if not text[:hit.start()].rstrip("`").endswith("folder install: "):
                    wrong.append("q-kb/skills/%s/SKILL.md %s" % (skill, hit.group(0)))
        self.assertEqual(wrong, [])

    def test_no_review_codes_in_the_repository(self):
        found = []
        for folder, dirs, names in os.walk(helpers.ROOT):
            dirs[:] = [d for d in dirs if d not in ("__pycache__", ".git")]
            for name in names:
                if not name.endswith((".py", ".md", ".json", ".sh", ".txt", ".yml", ".yaml")):
                    continue
                path = os.path.join(folder, name)
                for no, line in enumerate(helpers.read(path).splitlines(), 1):
                    if has_review_code(line) and name != "test_tools.py":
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
