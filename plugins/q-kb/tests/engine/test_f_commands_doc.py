"""F (3.1.0 item 6): the command reference `skills/index/references/commands.md` and the argument parser of
`qkb.py` do not drift. Every command, sub-command (positional choice) and option documented exists in the parser,
and every one in the parser is documented. The parser list is read from argparse itself, never typed here."""
import argparse
import re
import unittest
from pathlib import Path

from support import SKILL

import qkb

DOC = SKILL.parent / "skills" / "index" / "references" / "commands.md"
COMMON = {"--format", "--max-chars", "--max-tokens"}      # every command; documented once at the top
GLOBAL = {"--root", "--version"}                           # before the command
OPTION = re.compile(r"(?<![\w-])--[a-z][a-z0-9-]*")


def parser_commands():
    """{command: {"options": set, "choices": set}} from the argparse tree of qkb.parser()."""
    p = qkb.parser()
    sub = next(a for a in p._actions if isinstance(a, argparse._SubParsersAction))
    found = {}
    for name, child in sub.choices.items():
        options, choices = set(), set()
        for action in child._actions:
            if isinstance(action, argparse._HelpAction):
                continue
            options.update(o for o in action.option_strings if o.startswith("--"))
            if not action.option_strings and action.choices:
                choices.update(action.choices)
        found[name] = {"options": options - COMMON, "choices": choices}
    return found


def parser_globals():
    return {o for a in qkb.parser()._actions for o in a.option_strings if o.startswith("--") and o != "--help"}


def doc_rows():
    """{command: [row text, ...]} from the command tables (rows whose first cell starts with a backticked command)."""
    rows = {}
    for line in DOC.read_text(encoding="utf-8").splitlines():
        m = re.match(r"^\|\s*`([^`]+)`", line)
        if not m:
            continue
        words = m.group(1).split()
        rows.setdefault(words[0], []).append((words[1:], line))
    return rows


class CommandsDocTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.parsed = parser_commands()
        cls.rows = doc_rows()
        cls.text = DOC.read_text(encoding="utf-8")
        cls.head = cls.text.split("\n## ", 1)[0]

    def test_same_commands(self):
        self.assertEqual(sorted(self.rows), sorted(self.parsed),
                         "commands.md tables and qkb.py sub-parsers list different commands")

    def test_documented_options_exist(self):
        for name, rows in self.rows.items():
            if name not in self.parsed:
                continue
            for _, line in rows:
                for option in OPTION.findall(line):
                    self.assertIn(option, self.parsed[name]["options"] | COMMON,
                                  "%s: documented option %s is not in qkb.py" % (name, option))

    def test_parser_options_documented(self):
        for name, spec in self.parsed.items():
            text = " ".join(line for _, line in self.rows.get(name, []))
            for option in sorted(spec["options"]):
                self.assertRegex(text, r"(?<![\w-])%s(?![\w-])" % re.escape(option),
                                 "%s: option %s of qkb.py is missing in commands.md" % (name, option))

    def test_subcommands_both_ways(self):
        for name, spec in self.parsed.items():
            rows = self.rows.get(name, [])
            text = " ".join(line for _, line in rows)
            for choice in sorted(spec["choices"]):
                self.assertRegex(text, r"(?<![\w-])%s(?![\w-])" % re.escape(choice),
                                 "%s: sub-command %s of qkb.py is missing in commands.md" % (name, choice))
            for words, _ in rows:
                for word in words:
                    if word.startswith(("<", '"', "[")):
                        continue                   # placeholders such as <ID> or "<terms>"
                    self.assertIn(word, spec["choices"], "%s: documented sub-command %s is not in qkb.py" % (name, word))

    def test_common_and_global_options(self):
        for option in sorted(COMMON | GLOBAL):
            self.assertIn(option, self.head, "option %s is not documented at the top of commands.md" % option)
        self.assertEqual(parser_globals(), GLOBAL, "global options of qkb.py changed; update commands.md and this test")
        for name, spec in self.parsed.items():
            child = qkb.parser()._subparsers._group_actions[0].choices[name]
            have = {o for a in child._actions for o in a.option_strings}
            self.assertTrue(COMMON <= have, "%s lacks a common option" % name)

    def test_allowed_tools_exist(self):
        """Every `q kb` command a skill may run without asking (allowed-tools) exists: in the engine's parser, or one of
        the three commands that stand next to it."""
        seen = 0
        for path in sorted((SKILL.parent / "skills").glob("*/SKILL.md")):
            front = path.read_text(encoding="utf-8").split("\n---", 1)[0]
            for name in re.findall(r"q kb ([a-z][a-z-]*)", front):
                seen += 1
                self.assertIn(name, set(self.parsed) | {"scaffold", "scope", "codemap"}, "%s: allowed-tools names an unknown command %s" % (path.parent.name, name))
        self.assertGreater(seen, 0)

    def test_red_proof_detects_drift(self):
        """The checks above fail on a deliberately wrong document (red proof, LESSON-9)."""
        saved = DOC.read_text(encoding="utf-8")
        fake = saved.replace("| `doctor` |", "| `doctorx` |").replace("`--dry-run`", "`--dry-runx`", 1)
        rows = {}
        for line in fake.splitlines():
            m = re.match(r"^\|\s*`([^`]+)`", line)
            if m:
                rows.setdefault(m.group(1).split()[0], []).append(line)
        self.assertNotEqual(sorted(rows), sorted(self.parsed))
        bad = [o for line in rows["init"] for o in OPTION.findall(line) if o not in self.parsed["init"]["options"] | COMMON]
        self.assertEqual(bad, ["--dry-runx"])


if __name__ == "__main__":
    unittest.main()
