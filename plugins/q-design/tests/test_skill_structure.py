"""Structure tests of the web skill files. Read-only, standard library only.

Run from the repository root:  python -B plugins/q-design/tests/test_skill_structure.py
"""
import json
import os
import re
import unicodedata
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
PLUGIN = os.path.dirname(HERE)
SKILL = os.path.join(PLUGIN, "skills", "web")
TEXT = (".md", ".json", ".css", ".js", ".html", ".tsx", ".py")


def read(path):
    with open(path, encoding="utf-8") as handle:
        return handle.read()


def files(folder, suffixes=None):
    for current, dirs, names in os.walk(folder):
        dirs[:] = [d for d in dirs if d != "__pycache__"]
        for name in sorted(names):
            if suffixes is None or name.endswith(suffixes):
                yield os.path.join(current, name)


class StructureTests(unittest.TestCase):
    def test_frontmatter_name_and_parts(self):
        text = read(os.path.join(SKILL, "SKILL.md"))
        match = re.match(r'^---\nname: ([a-z0-9-]+)\ndescription: "(.*)"\nargument-hint: "(.*)"\n---\n', text)
        self.assertIsNotNone(match, "frontmatter shape")
        self.assertEqual(match.group(1), "web")
        parts = match.group(2).split(" | ")
        self.assertEqual(len(parts), 3, "Vietnamese | English | Japanese keywords")
        self.assertLessEqual(len(parts[0]), 220)
        self.assertLessEqual(len(parts[1]), 220)
        self.assertLessEqual(len(parts[2]), 60)
        self.assertLessEqual(len(match.group(2)), 500)

    def test_relative_links_resolve(self):
        bad = []
        for path in files(PLUGIN, (".md",)):
            for link in re.findall(r"\]\(([^)#\s]+)(?:#[^)]*)?\)", read(path)):
                if "://" in link or link.startswith("mailto:"):
                    continue
                if not os.path.exists(os.path.join(os.path.dirname(path), link)):
                    bad.append("%s -> %s" % (os.path.relpath(path, PLUGIN), link))
        self.assertEqual(bad, [])

    def test_utf8_nfc(self):
        for path in files(PLUGIN, TEXT):
            text = read(path)
            self.assertEqual(text, unicodedata.normalize("NFC", text), path)

    def test_json_files_parse(self):
        for path in files(PLUGIN, (".json",)):
            json.loads(read(path))

    def test_script_commands_run_from_any_folder(self):
        for path in files(SKILL, (".md",)):
            text = read(path)
            self.assertNotRegex(text, r"python3? scripts/|py -3 scripts/", os.path.relpath(path, SKILL))
        body = read(os.path.join(SKILL, "SKILL.md"))
        for name in ("ui_lint.py", "contrast_gate.py"):
            self.assertIn('python "<skill dir>/scripts/%s"' % name, body)

    def test_no_unreplaced_skill_dir_variable(self):
        # the skill does not rely on a variable that a Claude Code session may leave unreplaced
        for path in files(PLUGIN, TEXT):
            rel = os.path.relpath(path, PLUGIN).replace(os.sep, "/")
            if rel != "tests/test_skill_structure.py":
                self.assertNotIn("CLAUDE_SKILL_DIR", read(path), rel)

    def test_old_names_are_gone(self):
        # q-webdesign / Q-WebDesign / webdesign-skill-bundle live only in the rename table and the changelog
        for path in files(PLUGIN, TEXT):
            rel = os.path.relpath(path, PLUGIN).replace(os.sep, "/")
            if rel in ("setup/rename-map.json", "CHANGELOG.md", "README.md", "README.en.md", "tests/test_skill_structure.py"):
                continue
            self.assertNotRegex(read(path), r"q-webdesign|Q-WebDesign|webdesign-skill-bundle", rel)

    def test_no_internal_plan_numbers(self):
        # section numbers of unpublished planning documents must not reach users (messages, comments, docs)
        for path in files(PLUGIN, TEXT):
            rel = os.path.relpath(path, PLUGIN).replace(os.sep, "/")
            if rel == "tests/test_skill_structure.py":
                continue
            self.assertNotRegex(read(path), r"\bplan [0-9]+\.[0-9]", rel)

    def test_no_unpublished_study_paths(self):
        for path in files(SKILL, (".md", ".json", ".css")):
            self.assertNotRegex(read(path), r"Research (package|pack)\b|evidence/(cirrel|fernly|prism|ledge|coffer|continuation)|preflight-\d|route-\d{3}",
                                os.path.relpath(path, SKILL))

    def test_references_are_flat(self):
        refs = os.path.join(SKILL, "references")
        self.assertEqual([n for n in os.listdir(refs) if os.path.isdir(os.path.join(refs, n))], [])

    def test_readme_pair_follows_the_plugin_template(self):
        # tools/templates/readme/: plugin card, how it works inside, check that it works; at most 12 KB each
        for name in ("README.md", "README.en.md"):
            text = read(os.path.join(PLUGIN, name))
            headings = [line for line in text.splitlines() if line.startswith("#")]
            for icon in ("\U0001faaa", "\U0001f52c", "✅"):
                self.assertTrue(any(icon in h for h in headings), "%s: no heading with %s" % (name, icon))
            self.assertLessEqual(len(text.encode("utf-8")), 12 * 1024, name)


if __name__ == "__main__":
    unittest.main()
