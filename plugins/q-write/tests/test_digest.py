"""Test the digest skill (skills/digest): frontmatter, the three modes and their reference files, the rules that
keep a digest true to its sources, and the trigger test file.

Run: python -I -B tests/test_digest.py
"""
import json
import os
import re
import unittest

PLUGIN = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SKILL = os.path.join(PLUGIN, "skills", "digest")
MODES = {"summary": "summary.md", "compare": "compare.md", "minutes": "minutes.md"}


def read(*parts):
    with open(os.path.join(*parts), encoding="utf-8") as handle:
        return handle.read()


def frontmatter(text):
    m = re.match(r"^---\n(.*?)\n---\n", text, re.S)
    out = {}
    for line in (m.group(1).splitlines() if m else []):
        key, _, value = line.partition(":")
        out[key.strip()] = value.strip().strip('"')
    return out


class Digest(unittest.TestCase):
    def setUp(self):
        self.text = read(SKILL, "SKILL.md")
        self.meta = frontmatter(self.text)

    def test_frontmatter(self):
        self.assertEqual(self.meta.get("name"), "digest")
        parts = self.meta.get("description", "").split(" | ")
        self.assertGreaterEqual(len(parts), 2)
        self.assertRegex(parts[0], "[ăâđêôơư]")  # Vietnamese first
        self.assertIn("Summaries", parts[1])
        self.assertLessEqual(len(self.meta["description"]), 600)
        self.assertNotIn("disable-model-invocation", self.meta)

    def test_every_mode_has_its_reference_file(self):
        for mode, name in MODES.items():
            self.assertIn("`%s`" % mode, self.text, mode)
            self.assertIn("`references/%s`" % name, self.text, mode)
            self.assertTrue(os.path.isfile(os.path.join(SKILL, "references", name)), name)
        self.assertEqual(sorted(os.listdir(os.path.join(SKILL, "references"))), sorted(MODES.values()))

    def test_rules_keep_the_digest_true_to_the_sources(self):
        for phrase in ("Sources only", "not stated", "Inference:", "Suy luận:", "推測:", "Conflicts are reported",
                       "Do not change the sources"):
            self.assertIn(phrase, self.text, phrase)
        self.assertIn("ask one question", self.text)

    def test_self_check_runs_fact_check_in_summary_mode(self):
        """#9 (2.4.0): numbers, file names and quotes of a digest are checked against the source by machine."""
        self.assertIn("skills/edit/scripts/fact_check.py", self.text)
        self.assertIn("--mode summary", self.text)
        self.assertTrue(os.path.isfile(os.path.join(SKILL, "..", "edit", "scripts", "fact_check.py")))

    def test_reference_templates(self):
        self.assertIn("# Summary: <topic>", read(SKILL, "references", "summary.md"))
        compare = read(SKILL, "references", "compare.md")
        self.assertIn("old → new", compare)
        self.assertIn("| # | Section / ID | Type | Old | New | Possible impact |", compare)
        minutes = read(SKILL, "references", "minutes.md")
        self.assertIn("Never invent an owner or a deadline", minutes)
        self.assertIn("| # | Action | Owner | Deadline | Notes |", minutes)

    def test_no_project_specific_rules(self):
        for name in ["SKILL.md"] + ["references/" + n for n in MODES.values()]:
            text = read(SKILL, *name.split("/"))
            self.assertNotRegex(text, r"\bkb/|CLAUDE\.md|\bin/|\bout/|q-doc-", name)

    def test_trigger_file(self):
        data = json.loads(read(PLUGIN, "evals", "digest.triggers.json"))
        self.assertEqual((data["plugin"], data["skill"], data["invocation"]), ("q-write", "digest", "model"))
        for lang in ("vi", "en", "ja"):
            cases = [c for c in data["cases"] if c["lang"] == lang]
            self.assertGreaterEqual(sum(c["should_trigger"] for c in cases), 5, lang)
            self.assertGreaterEqual(sum(not c["should_trigger"] for c in cases), 3, lang)
        nears = {c.get("near") for c in data["cases"] if not c["should_trigger"]}
        self.assertIn("edit", nears)  # shortening one paragraph belongs to q-write:edit


if __name__ == "__main__":
    unittest.main()
