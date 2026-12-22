"""test_skills.py - structure of the kb skills: frontmatter, description budget, allowed-tools for the engine,
manual-only writer, references present and small, string keys used in code exist, no fixed reply language.

Run: python -I -B tests/test_skills.py   (or tests/run_tests.py)
"""
import json
import os
import re
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from kbtest import PLUGIN  # noqa: E402

SKILLS = ("search", "update", "index", "request")
MANUAL = ("update", "request")             # side effects / team only: never in the model's skill list
MISSING_Q = ('If the q command is missing, do not guess its output: follow the "Without q" lines of this skill, '
             'and say in the reply which checks did not run.')
VI = re.compile("[ăâđêôơưẠ-ỹ]", re.IGNORECASE)


def frontmatter(path):
    with open(path, encoding="utf-8") as handle:
        text = handle.read()
    m = re.match(r"^---\n(.*?)\n---\n(.*)$", text, re.S)
    data = {}
    for line in m.group(1).splitlines():
        key, _, value = line.partition(":")
        value = value.strip()
        if value.startswith('"') and value.endswith('"'):
            value = value[1:-1]
        data[key.strip()] = value
    return data, m.group(2), text


def skill_paths():
    return [(n, os.path.join(PLUGIN, "skills", n, "SKILL.md")) for n in SKILLS]


class Frontmatter(unittest.TestCase):
    def test_folders(self):
        found = sorted(d for d in os.listdir(os.path.join(PLUGIN, "skills")))
        self.assertEqual(found, sorted(SKILLS))

    def test_names_and_descriptions(self):
        total = 0
        for name, path in skill_paths():
            data, body, _text = frontmatter(path)
            self.assertEqual(data["name"], name)
            desc = data["description"]
            parts = desc.split(" | ")
            self.assertEqual(len(parts), 3, name)
            self.assertTrue(VI.search(parts[0]), name)
            self.assertFalse(VI.search(parts[1]), name)
            self.assertLessEqual(len(parts[0]), 220, name)
            self.assertLessEqual(len(parts[1]), 220, name)
            self.assertLessEqual(len(parts[2]), 60, name)
            self.assertLessEqual(len(desc), 500, name)
            self.assertNotRegex(desc, "[<>]")
            self.assertNotRegex(desc.lower(), r"chỉ dùng trong phiên|only (use )?in the .*session")
            self.assertFalse(VI.search(body), "%s: the body is in English" % name)
            total += len(desc)
        self.assertLessEqual(total, 1800)

    def test_engine_callers_declare_allowed_tools(self):
        for name, path in skill_paths():
            data, body, _text = frontmatter(path)
            self.assertNotRegex(body, r"qkb\.py|kb_scaffold\.py|codemap\.py|python", "%s: 4.0 commands are `q ...`" % name)
            if re.search(r"`q kb ", body):
                tools = data.get("allowed-tools", "")
                self.assertRegex(tools, r"Bash\(q kb [a-z]+ \*\)", name)
                self.assertNotRegex(tools, r"Bash\(q (kb )?\*\)|python", name)
                self.assertIn(MISSING_Q, body.splitlines(), name)
                self.assertRegex(body, r"(?m)^Without q: ", name)

    def test_search_is_read_only(self):
        tools = frontmatter(os.path.join(PLUGIN, "skills", "search", "SKILL.md"))[0]["allowed-tools"]
        self.assertNotIn("Write", tools)
        self.assertNotIn("Edit", tools)
        commands = set(re.findall(r"Bash\(q kb ([a-z-]+) \*\)", tools))
        self.assertEqual(commands, {"status", "query", "search", "read", "related", "path", "impact", "explore"})
        self.assertEqual(re.findall(r"Bash\((?!q kb [a-z-]+ \*\))", tools), [])

    def test_engine_skill_lists_commands_one_by_one(self):
        """kb-index may be called by the model: only listed commands run without a prompt."""
        tools = frontmatter(os.path.join(PLUGIN, "skills", "index", "SKILL.md"))[0]["allowed-tools"]
        self.assertNotRegex(tools, r"Bash\(q (kb )?\*\)")
        for command in ("build", "semantic", "maintain", "migrate", "export", "init", "benchmark", "embed", "backup"):
            self.assertNotIn("q kb %s" % command, tools)
        for command in ("status", "changes", "update", "verify", "impact", "related", "doctor"):
            self.assertIn("Bash(q kb %s *)" % command, tools)

    def test_request_write_is_not_pre_approved(self):
        """kb-request writes one file; Claude Code asks before it is saved."""
        tools = frontmatter(os.path.join(PLUGIN, "skills", "request", "SKILL.md"))[0]["allowed-tools"]
        self.assertNotIn("Write", tools)
        self.assertNotIn("Edit", tools)

    def test_writer_and_request_are_manual_only(self):
        for name in SKILLS:
            data = frontmatter(os.path.join(PLUGIN, "skills", name, "SKILL.md"))[0]
            self.assertEqual(data.get("disable-model-invocation") == "true", name in MANUAL, name)

    def test_body_size(self):
        for name, path in skill_paths():
            _data, _body, text = frontmatter(path)
            self.assertLessEqual(len(text.encode("utf-8")), 20000, name)
            self.assertLessEqual(text.count("\n"), 150, name)


class References(unittest.TestCase):
    def test_named_references_exist_and_are_small(self):
        for name in SKILLS:
            folder = os.path.join(PLUGIN, "skills", name)
            _data, body, _text = frontmatter(os.path.join(folder, "SKILL.md"))
            named = set(re.findall(r"`references/([\w.-]+\.md)`", body))
            refs = os.path.join(folder, "references")
            have = set(os.listdir(refs)) if os.path.isdir(refs) else set()
            self.assertLessEqual(named, have, name)
            self.assertEqual(have - named, set(), "%s: reference files nobody points to" % name)
            for ref in have:
                path = os.path.join(folder, "references", ref)
                self.assertLessEqual(os.path.getsize(path), 8192, ref)
                with open(path, encoding="utf-8") as handle:
                    head = handle.read().split("\n", 3)
                self.assertTrue(head[2].startswith("Read when") or head[2].startswith("Read before"),
                                "%s: says when to read it" % ref)

    def test_page_templates_have_front_matter(self):
        """`page_frontmatter` of a fresh install (`q setup plugin kb`) lists these keys; `q kb verify` warns when one is missing."""
        need = {"document": ("type", "owner", "verified"), "module": ("type", "owner", "verified"),
                "topic": ("type", "owner", "verified"), "decision": ("type", "status", "date", "owner", "supersedes")}
        for kind, keys in need.items():
            data = frontmatter(os.path.join(PLUGIN, "templates", "pages", kind + ".md"))[0]
            self.assertEqual(data["type"], kind)
            for key in keys:
                self.assertTrue(data.get(key), "%s: %s" % (kind, key))

    def test_templates_used_by_scripts_exist(self):
        for rel in ("pages/INDEX.md", "pages/_sources.md", "pages/notes.md", "pages/project-README.md", "pages/decision.md", "kb/VERSION",
                    "kb/CHANGELOG.md", "kb-policy.default.md", "request.md"):
            self.assertTrue(os.path.isfile(os.path.join(PLUGIN, "templates", *rel.split("/"))), rel)


class StringKeys(unittest.TestCase):
    def test_every_key_used_in_code_exists(self):
        used = set()
        for folder in ("hooks", "scripts", "setup"):
            for name in os.listdir(os.path.join(PLUGIN, folder)):
                if name.endswith(".py"):
                    with open(os.path.join(PLUGIN, folder, name), encoding="utf-8") as handle:
                        used.update(re.findall(r'"(kb\.(?:session|action|route|guard|scope|scaffold|install)\.[a-z_]+)"',
                                               handle.read()))
        self.assertTrue(used)
        for code in ("vi", "en"):
            with open(os.path.join(PLUGIN, "i18n", code + ".json"), encoding="utf-8") as handle:
                keys = set(json.load(handle))
            self.assertEqual(sorted(used - keys), [], code)

    def test_no_vietnamese_text_in_code(self):
        for folder in ("hooks", "scripts", "setup"):
            for name in os.listdir(os.path.join(PLUGIN, folder)):
                if name.endswith(".py"):
                    with open(os.path.join(PLUGIN, folder, name), encoding="utf-8") as handle:
                        self.assertFalse(VI.search(handle.read()), "%s/%s: fixed text belongs in i18n/" % (folder, name))


class HookRegistration(unittest.TestCase):
    def test_plugin_hooks(self):
        with open(os.path.join(PLUGIN, "hooks", "hooks.json"), encoding="utf-8") as handle:
            hooks = json.load(handle)["hooks"]
        # 3.0: kb records itself at SessionStart (--register); the q-core router gives the KB-first line
        self.assertEqual(set(hooks), {"SessionStart"})
        self.assertEqual(hooks["SessionStart"][0]["matcher"], "startup|clear|compact|fork")
        for groups in hooks.values():
            for group in groups:
                for entry in group["hooks"]:
                    self.assertRegex(entry["command"], r'^bash "\$\{CLAUDE_PLUGIN_ROOT\}/hooks/run-hook\.sh" '
                                     r'(kb_session\.py|auto\.py hook --plugin q-kb --register)$')
                    script = entry["command"].split(" ")[2]
                    self.assertTrue(os.path.isfile(os.path.join(PLUGIN, "hooks", script)), script)


if __name__ == "__main__":
    unittest.main()
