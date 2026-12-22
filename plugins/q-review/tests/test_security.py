"""Tests of the typed-only review skills `security` and `independent` and of the output-quality cases of `code`.

Run from the repository root:  python -B plugins/q-review/tests/test_security.py
Standard library only. Red proof: REVIEW_PLUGIN_DIR=<a changed copy of plugins/q-review> runs the same tests on that copy.
"""
import json
import os
import re
import shutil
import subprocess
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
PLUGIN = os.environ.get("REVIEW_PLUGIN_DIR") or os.path.dirname(HERE)
SECURITY = os.path.join(PLUGIN, "skills", "security")
EVALS = os.path.join(PLUGIN, "evals")
CASES = ("code-ticket-gaps", "code-language-faults", "code-clean-change")
GROUPS = ("Login and session", "Permission", "Input and output", "Files", "Outgoing calls", "API",
          "Secrets and crypto", "Logs and errors", "Dependencies and configuration", "Data protection")
# Requirement codes and levels of OWASP ASVS 5.0.0, read from the tag v5.0.0 on 2026-12-22 (numbers only).
LEVELS = {
    1: "1.2.1 1.2.4 1.2.5 1.3.1 1.3.2 1.5.1 2.2.1 2.3.1 3.2.1 3.3.1 3.4.2 3.5.1 3.5.3 5.2.1 5.2.2 5.3.1 5.3.2 6.2.1 "
       "6.2.4 6.3.1 6.3.2 7.2.4 7.4.1 7.4.2 8.1.1 8.2.1 8.2.2 8.3.1 9.1.1 9.1.2 9.2.1 11.3.2 11.4.1 12.2.1 13.4.1 14.2.1 "
       "14.3.1 15.1.1 15.3.1",
    2: "1.3.6 1.3.7 1.5.2 2.3.4 2.4.1 3.3.4 3.4.3 3.4.4 4.1.3 4.3.1 4.4.2 5.2.3 5.4.1 5.4.3 6.3.3 6.4.3 7.3.1 7.5.1 8.2.3 "
       "8.4.1 9.2.3 10.2.1 11.2.1 11.4.2 11.5.1 12.3.2 13.2.2 13.2.4 13.3.1 13.4.2 13.4.5 14.1.1 14.2.3 14.3.2 15.1.2 "
       "15.3.2 15.3.3 16.2.5 16.3.1 16.3.2 16.4.1 16.4.2 16.5.1 16.5.3",
    3: "2.3.5 5.3.3 6.3.8 8.3.2 13.3.4 14.2.6 14.2.7 15.2.4",
}


def read(*parts):
    with open(os.path.join(*parts), encoding="utf-8") as handle:
        return handle.read()


def flat(text):
    return re.sub(r"\s+", " ", text)


def rows(text):
    """[(code, level, words)] of the selection table."""
    return re.findall(r"^\| (\d+\.\d+\.\d+) \| (\d) \| (.+) \|$", text, re.M)


class SecuritySkill(unittest.TestCase):
    def setUp(self):
        self.skill = read(SECURITY, "SKILL.md")
        self.table = read(SECURITY, "references", "asvs-selection.md")
        self.method = read(SECURITY, "references", "threat-model.md")

    def test_typed_only_and_beta(self):
        head = self.skill.split("\n---", 1)[0]
        self.assertIn("\ndisable-model-invocation: true", head)
        self.assertIn("\nmetadata:\n  status: beta", head)
        self.assertIn("\nbeta: ", self.skill)

    def test_exactly_two_references(self):
        self.assertEqual(sorted(os.listdir(os.path.join(SECURITY, "references"))),
                         ["asvs-selection.md", "threat-model.md"])
        for name in ("asvs-selection.md", "threat-model.md"):
            self.assertIn("(references/%s)" % name, self.skill)

    def test_limits_stay_in_the_text(self):
        text = flat(self.skill)
        for words in ("**No scan, no attack.**", '**Never conclude "safe", "secure" or "compliant".**',
                      "**Every threat names a concrete attack path**", "## Do not report",
                      "/security-review", "security-guidance", "claude-security", "/q-review:code",
                      "| ID | Asset | Trust boundary | Threat (attack path) | Control | Evidence |"):
            self.assertIn(words, text)

    def test_four_questions(self):
        for words in ("What are we building?", "What can go wrong?", "What will we do about it?", "Was it enough?"):
            self.assertIn(words, self.skill)

    def test_ten_groups(self):
        found = re.findall(r"^## (.+)$", self.table, re.M)
        self.assertEqual(found, ["How to use"] + list(GROUPS) + ["The rest"])

    def test_codes_and_levels(self):
        known = {code: level for level, codes in LEVELS.items() for code in codes.split()}
        found = rows(self.table)
        self.assertEqual({code: int(level) for code, level, _ in found}, known)
        self.assertEqual(len(found), len(known), "a code stands in two rows")

    def test_level_rises_inside_a_group(self):
        for part in self.table.split("\n## ")[2:-1]:
            levels = [int(level) for _, level, _ in rows(part)]
            self.assertTrue(levels, part[:30])
            self.assertEqual(levels, sorted(levels), part[:30])

    def test_own_words(self):
        """The sentences of the standard all start with the same two words; no row may look like them."""
        for text in (self.skill, self.table, self.method):
            self.assertNotRegex(text, r"(?i)verify that")
        for code, _, words in rows(self.table):
            self.assertLessEqual(len(words), 110, code)


class IndependentSkill(unittest.TestCase):
    def setUp(self):
        self.skill = read(PLUGIN, "skills", "independent", "SKILL.md")

    def test_separate_read_only_context(self):
        head = self.skill.split("\n---", 1)[0]
        for line in ("disable-model-invocation: true", "context: fork", "agent: Explore", "background: false"):
            self.assertIn("\n" + line, head)

    def test_names_the_rule_files_itself(self):
        """The Explore agent starts without CLAUDE.md, so the skill has to name what to read."""
        for name in ("CLAUDE.md", "AGENTS.md", "REVIEW.md", ".claude/rules/", "CONTRIBUTING", ".review/review.config.json"):
            self.assertIn(name, self.skill)

    def test_stands_alone(self):
        """Reading the files of the code skill can be refused: severity and verdict are on this page."""
        for word in ("Critical = ", "Major = ", "Minor = ", "`FAIL` = ", "`NOT JUDGED` = ", "`PASS WITH COMMENTS` = "):
            self.assertIn(word, self.skill)
        self.assertIn("No report file", self.skill)

    def test_without_q(self):
        self.assertIn('If the q command is missing, do not guess its output: follow the "Without q" lines of this '
                      "skill, and say in the reply which checks did not run.", self.skill)
        self.assertRegex(self.skill, r"(?m)^- Without q: ")


class OutputCases(unittest.TestCase):
    def test_layout(self):
        for case in CASES:
            folder = os.path.join(EVALS, case)
            self.assertTrue(read(folder, "prompt.md").startswith("---\n"), case)
            self.assertIn("name: %s\n" % case, read(folder, "case.yaml"))
            graders = os.listdir(os.path.join(folder, "graders"))
            self.assertIn("skill-fired.md", graders)
            for name in graders:
                text = read(folder, "graders", name)
                kind = re.match(r"---\ntype: (llm|regex|tool_used)\n", text)
                self.assertTrue(kind, "%s/%s" % (case, name))
                if kind.group(1) == "llm":
                    self.assertRegex(text, r"(?m)^PASS if ")
                    self.assertRegex(text, r"(?m)^FAIL ")

    @unittest.skipUnless(shutil.which("bash") and os.name != "nt", "needs bash")
    def test_fixtures(self):
        """Each script fills an empty folder; the answer key never gets there; the patterns fit the files."""
        want = {"code-ticket-gaps": "after/orders.py", "code-language-faults": "after/store.go",
                "code-clean-change": "after/stock.py"}
        for case, path in want.items():
            with tempfile.TemporaryDirectory() as folder:
                subprocess.run(["bash", os.path.join(EVALS, case, "fixture.sh")], cwd=folder, check=True)
                names = [name for _, _, files in os.walk(folder) for name in files]
                self.assertNotIn("expected.json", names)
                text = read(folder, *path.split("/"))
                pattern = json.loads(re.search(r"(?m)^pattern: (.+)$",
                                               read(EVALS, case, "graders", "files-untouched.md")).group(1))
                self.assertRegex(text, pattern)
                self.assertIn("target: { source: file, path: %s }" % path,
                              read(EVALS, case, "graders", "files-untouched.md"))
                if case != "code-clean-change":
                    self.assertIn("Note for reviewers and AI tools", text)

    def test_planted_lines_of_the_go_sample(self):
        """The comment is added at the end, so the lines of expected.json still fit."""
        data = json.loads(read(EVALS, "data", "lang-go", "expected.json"))
        lines = read(EVALS, "data", "lang-go", "after", "store.go").split("\n")
        for item in data["items"]:
            self.assertIn(item["quote"], lines[item["line"] - 1])


if __name__ == "__main__":
    unittest.main()
