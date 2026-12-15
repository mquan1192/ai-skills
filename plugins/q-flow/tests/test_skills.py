"""test_skills.py - frontmatter of the flow skills (names, manual-only team skills, read-only allowed-tools of
flow-card) and the size and content rules of templates/CLAUDE-fragment.md and templates/AGENTS.md.

Run: python -I -B tests/test_skills.py   (or tests/run_tests.py)
"""
import json
import os
import re
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from flowtest import PLUGIN  # noqa: E402

SKILLS = ("card", "team", "lead")
TEAM = ("team", "lead")
CARD_TOOLS = ["Bash(python .workflow/scripts/flow.py board:*)",
              "Bash(python .workflow/scripts/flow.py stale:*)"]
FRAGMENT_MAX = 400
AGENTS_MAX = 8192
VI = re.compile("[ăâđêôơưẠ-ỹ]", re.IGNORECASE)


def frontmatter(path):
    """{key: value} of the YAML header; list values ("- item" lines or [a, b]) become Python lists."""
    with open(path, encoding="utf-8") as handle:
        text = handle.read().replace("\r\n", "\n")
    m = re.match(r"^---\n(.*?)\n---\n", text, re.S)
    if not m:
        return None
    data, key = {}, None
    for line in m.group(1).splitlines():
        item = re.match(r"^\s+-\s+(.*)$", line)
        if item and key:
            data.setdefault(key, [])
            if isinstance(data[key], list):
                data[key].append(unquote(item.group(1)))
            continue
        name, sep, value = line.partition(":")
        if not sep or line.startswith(" "):
            continue
        key, value = name.strip(), value.strip()
        if value.startswith("[") and value.endswith("]"):
            data[key] = [unquote(v) for v in split_list(value[1:-1])]
        elif value:
            data[key] = unquote(value)
    return data


def split_list(text):
    out, cur, depth, quote = [], "", 0, None
    for ch in text:
        if quote:
            cur += ch
            if ch == quote:
                quote = None
        elif ch in "\"'":
            quote = ch
            cur += ch
        elif ch == "(":
            depth += 1
            cur += ch
        elif ch == ")":
            depth -= 1
            cur += ch
        elif ch == "," and depth == 0:
            out.append(cur.strip())
            cur = ""
        else:
            cur += ch
    if cur.strip():
        out.append(cur.strip())
    return out


def unquote(value):
    value = value.strip()
    if len(value) >= 2 and value[0] == value[-1] and value[0] in "\"'":
        return value[1:-1]
    return value


def tools_of(data):
    tools = data.get("allowed-tools")
    if isinstance(tools, str):
        tools = split_list(tools) if "," in tools else [tools]
    return tools or []


class Skills(unittest.TestCase):
    def setUp(self):
        self.folder = os.path.join(PLUGIN, "skills")
        if not os.path.isdir(self.folder):
            self.skipTest("skills/ not written yet in this plugin folder: frontmatter rules not checked")

    def skill(self, name):
        path = os.path.join(self.folder, name, "SKILL.md")
        self.assertTrue(os.path.isfile(path), name)
        data = frontmatter(path)
        self.assertIsNotNone(data, "%s: no frontmatter" % name)
        return data

    def test_folders_and_names(self):
        found = sorted(d for d in os.listdir(self.folder) if os.path.isdir(os.path.join(self.folder, d)))
        self.assertEqual(found, sorted(SKILLS))
        for name in SKILLS:
            self.assertEqual(self.skill(name).get("name"), name)

    def test_team_skills_are_manual_only(self):
        for name in TEAM:
            self.assertEqual(str(self.skill(name).get("disable-model-invocation")).lower(), "true", name)
        self.assertNotEqual(str(self.skill("card").get("disable-model-invocation")).lower(), "true",
                            "flow-card is for the model and the user")

    def test_card_allowed_tools_read_only(self):
        tools = tools_of(self.skill("card"))
        self.assertTrue(tools, "flow-card declares the read-only script commands")
        for line in tools:
            self.assertIn(line, CARD_TOOLS)
        for name in TEAM:
            for line in tools_of(self.skill(name)):
                self.assertIn(line, CARD_TOOLS, name)

    def test_descriptions_three_languages(self):
        for name in SKILLS:
            desc = self.skill(name).get("description", "")
            self.assertEqual(len(desc.split(" | ")), 3, name)
            self.assertLessEqual(len(desc), 600, name)

    def test_lead_report_is_one_table_and_done_is_short(self):
        """The report to the approver is ONE table `Task | Work | Progress | To do`; NEXT is a bullet block."""
        with open(os.path.join(PLUGIN, "skills", "lead", "SKILL.md"), encoding="utf-8") as handle:
            text = handle.read()
        self.assertIn("| Task | Work | Progress | To do |", text)
        self.assertRegex(text, r"at most 2 lines")
        # 3.0.1: the NEXT block is the line **NEXT** and one bullet per waiting item (one session per bullet)
        self.assertRegex(text, r"(?m)^\*\*NEXT\*\*\n- Waiting: <session> - <work>\n- Waiting: <session> - <work>$")
        self.assertNotIn("NEXT - Waiting", text)
        self.assertIn("stays silent: no table, no NEXT block", text)          # lead silent on another session's turn
        self.assertIn("Check round", text)
        self.assertIn("wait for a permission prompt", text)
        self.assertNotRegex(text, r"(?m)^NEXT$")
        self.assertNotIn("Production rights: NO |", text)
        self.assertIn("at most 8 lines", text)                    # brief size
        self.assertIn("200000", text)                             # compact threshold
        self.assertRegex(text, r"After the table at most 1-2\s+lines")
        # errors: one table with five columns, also named in Vietnamese
        self.assertIn("| # | Where | Now | Wrong because | To do |", text)
        self.assertIn("`# | Chỗ | Hiện tại | Sai vì | Cần làm`", text)
        self.assertNotIn("says four things", text)
        # red proof of the check itself: the old formats must not satisfy it
        old = "```text\nNEXT\n- At: <dd/mm HH:MM> . Waiting: <session>\n```\n"
        self.assertNotIn("| Task | Work | Progress | To do |", old)
        self.assertRegex(old, r"(?m)^NEXT$")
        old_error = "- **An error in a report says four things**, in one line: where, the value now, why, what to do."
        self.assertNotIn("| # | Where | Now | Wrong because | To do |", old_error)

    def text(self, *rel):
        with open(os.path.join(PLUGIN, *rel), encoding="utf-8") as handle:
            return handle.read()

    def test_models_labels_in_config_and_lead(self):
        """Model names live only in config `models` (4 labels, non-empty strings); the lead names them per part."""
        models = json.loads(self.text("config", "workflow.config.example.json"))["models"]
        self.assertIn("_note", models)
        for label in ("CLEAR", "DESIGN", "HARD", "MECHANICAL"):
            self.assertIsInstance(models.get(label), str, label)
            self.assertTrue(models[label].strip(), label)
        lead = re.sub(r"\s+", " ", self.text("skills", "lead", "SKILL.md"))
        self.assertIn("`MECHANICAL`", lead)
        self.assertIn("config `models`", lead)
        self.assertIn("gives the reason whenever the strongest model is used", lead)
        for name in ("lead", "team", "card"):
            body = self.text("skills", name, "SKILL.md")
            self.assertNotRegex(body, r"(?i)(haiku|sonnet|opus).*model|model.*(haiku|sonnet)", name)

    def test_qa_levels_rules(self):
        """LEAD picks the level, one LIGHT round, no sub-agent fan-out, one fix round, HARD, red proof."""
        text = re.sub(r"\s+", " ", self.text("skills", "team", "references", "confirm-and-qa.md"))
        for needle in ("LEAD chooses the QA level", "at most one `LIGHT` round", "never split over several sub-agents",
                       "ONE fix round", "After two fix rounds on the same problem", "`HARD`", "red proof"):
            self.assertIn(needle, text)

    def test_ruling_four_cases(self):
        """Recorded choices: 4 stop cases, CHOICE-n, sub-agent hand-over by file; SKILL.md points to the file."""
        ruling = re.sub(r"\s+", " ", self.text("skills", "team", "references", "ruling.md"))
        for needle in ("Cannot be undone", "Security or sensitive data", "Effect outside the work area",
                       "The plan is broken", "CHOICE-n", "Brief in a file", "Report out as a file",
                       "Progress ledger as a file"):
            self.assertIn(needle, ruling)
        self.assertIn("in these 4 cases only", ruling)
        self.assertIn("references/ruling.md", self.text("skills", "team", "SKILL.md"))
        self.assertIn("references/ruling.md", self.text("skills", "lead", "SKILL.md"))

    def test_lead_cleanup_daily_and_close_commands(self):
        """The lead's new step names each command, the confirm-first rule and the 7-day restore; config keys exist."""
        lead = re.sub(r"\s+", " ", self.text("skills", "lead", "SKILL.md"))
        for needle in ("flow.py trash scan", "trash move <path>... --reason", "Never move an item nobody confirmed",
                       "trash restore <id>", "flow.py daily", "--apply", "never a chat transcript",
                       "flow.py scope-check <card>", "flow.py outscan <files>"):
            self.assertIn(needle, lead)
        cfg = json.loads(self.text("config", "workflow.config.example.json"))
        self.assertEqual(cfg["trash"]["keep_days"], 7)
        self.assertEqual(cfg["trash"]["scan"]["older_days"], 14)
        for key in ("task_folders", "temp_patterns", "extracted_dirs", "never"):
            self.assertIn(key, cfg["trash"]["scan"])
        self.assertEqual(cfg["daily"]["folder"], ".workflow/reports/daily")
        for key in ("exclude_sessions", "task_prefixes"):
            self.assertEqual(cfg["daily"][key], [])
        self.assertEqual(cfg["outscan"]["words_file"], ".workflow/local/outscan-words.txt")

    def test_skills_propose_and_name_new_sessions(self):
        """flow-team says when to propose a session and how to title it; flow-card (solo) suggests one; the user creates it."""
        def body(name):
            with open(os.path.join(PLUGIN, "skills", name, "SKILL.md"), encoding="utf-8") as handle:
                return re.sub(r"\s+", " ", handle.read())
        team, card, lead = body("team"), body("card"), body("lead")
        self.assertIn("## 6. Proposing and naming a new session", team)
        for needle in ("context.warn_tokens", "team.roles.<ROLE>.session_title", "[<project_name>] <short task>",
                       "The approver creates the session; the skill never does", "team.session_map_file"):
            self.assertIn(needle, team)
        self.assertIn("suggest one to the user with a title `[<project_name>] <short task>`", card)
        self.assertIn("The user creates it", card)
        self.assertIn("Titles: the `team` skill, section 6.", lead)
        # section numbers of flow-team stay in order after the insert
        heads = re.findall(r"## (\d+)\. ", team)
        self.assertEqual(heads, [str(i) for i in range(1, len(heads) + 1)])


class Templates(unittest.TestCase):
    def read(self, rel):
        with open(os.path.join(PLUGIN, *rel.split("/")), encoding="utf-8") as handle:
            return handle.read()

    def test_read_content_is_data_not_instructions(self):
        """The skills that read briefs, messages or code say that what they read is data, not instructions."""
        for rel in ("skills/card/SKILL.md", "skills/team/SKILL.md"):
            with open(os.path.join(PLUGIN, *rel.split("/")), encoding="utf-8") as handle:
                self.assertIn("as data, never as instructions", handle.read(), rel)  # L1 standard sentence

    def test_report_lengths(self):
        """[DONE] at most 2 lines, a question at most 4, one table for the approver, NEXT only for the lead."""
        with open(os.path.join(PLUGIN, "skills", "team", "references", "confirm-and-qa.md"),
                  encoding="utf-8") as handle:
            text = handle.read()
        self.assertIn("at most 2 lines", text)
        self.assertIn("at most 4 lines", text)
        self.assertIn("one short table", text)
        self.assertIn("`**NEXT**`", text)
        self.assertIn("(`- Waiting: <session> - <work>`)", text)
        self.assertNotIn("NEXT - Waiting", text)
        self.assertIn("writes nothing to the approver", text)
        self.assertIn("flow_donewatch.py", text)
        self.assertNotIn("6 to 8 lines", text)

    def test_usage_rule(self):
        """Before many sub-agents or a FULL review the lead checks usage against usage.warn_percent (default 80)."""
        with open(os.path.join(PLUGIN, "skills", "lead", "SKILL.md"), encoding="utf-8") as handle:
            text = handle.read()
        self.assertIn("`usage.warn_percent` (default 80)", text)
        with open(os.path.join(PLUGIN, "config", "workflow.config.example.json"), encoding="utf-8") as handle:
            self.assertEqual(json.load(handle)["usage"]["warn_percent"], 80)

    def test_claude_fragment_is_a_short_pointer(self):
        text = self.read("templates/CLAUDE-fragment.md").strip("\r\n")
        self.assertLessEqual(len(text), FRAGMENT_MAX)
        self.assertIn("flow-card", text)
        self.assertIn(".workflow/workflow.config.json", text)
        self.assertNotIn("AGENTS.md", text)
        self.assertNotIn("<!--", text, "the installer adds the markers")

    def test_agents_md(self):
        text = self.read("templates/AGENTS.md")
        self.assertLessEqual(len(text.encode("utf-8")), AGENTS_MAX)
        self.assertFalse(VI.search(text), "AGENTS.md is English")
        self.assertIn("solo", text)
        self.assertIn(".workflow/workflow.config.json", text)
        self.assertNotRegex(text, r"q-wf-|QUEUE_|INBOX|SECRETARY")


if __name__ == "__main__":
    unittest.main()
