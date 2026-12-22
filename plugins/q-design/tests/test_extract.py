"""Tests of the extract skill (design plugin): frontmatter, typed-only flag, size limits, forbidden install / session /
credential commands, minimal allowed-tools, attribution, links, trigger file, colour maths script. Standard library only.

Run from the repository root:  python -I -B plugins/q-design/tests/test_extract.py
Red proof (each defect must make these tests fail):  python -I -B plugins/q-design/tests/red_proof_extract.py
"""
import json
import os
import re
import subprocess
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
PLUGIN = os.path.dirname(HERE)
REPO = os.path.dirname(os.path.dirname(PLUGIN))
SKILL = os.path.join(PLUGIN, "skills", "extract")
REFS = os.path.join(SKILL, "references")
TRIGGERS = os.path.join(PLUGIN, "evals", "extract.triggers.json")
NOTICE_FILES = [os.path.join(PLUGIN, "THIRD-PARTY-NOTICES.md")]

ALLOWED_TOOLS = {"Read", "Write", "Glob", "Grep"}
ALLOWED_SUBCOMMANDS = {"--version", "open", "resize", "eval", "set-color-scheme", "clear-color-scheme", "screenshot",
                       "snapshot", "close"}
FORBIDDEN_TEXT = [r"\bnpx\b", r"\bnpm\s+(install|i)\b", r"\bdesignlang\b", r"--smart", r"\.designlang",
                  r"@latest", r"(^|\s)-g(\s|$)", r"install\s+-g"]
FORBIDDEN_IN_FENCE = [r"--persistent", r"--profile", r"--extension", r"--cdp", r"document\.cookie", r"localStorage",
                      r"sessionStorage", r"state-(save|load)", r"cookie-", r"\battach\b", r"run-code"]
FORBIDDEN_IN_SNIPPET = [r"document\.cookie", r"localStorage", r"sessionStorage", r"indexedDB", r"fetch\(",
                        r"XMLHttpRequest", r"innerText", r"innerHTML", r"outerHTML", r"textContent", r"\.click\(",
                        r"\.submit\(", r"\.value\s*=", r"location\s*=", r"window\.open", r"[\"`$%]"]
SAFETY_RULES = {
    "only the named page": r"Only the page the user names",
    "no crawl": r"Never follow links, crawl",
    "no private address": r"Never localhost, a private or internal address",
    "no login": r"Never log in",
    "no stored session": r"never use stored cookies, sessions or saved state",
    "no real browser": r"never attach to the user's real browser or profile",
    "no persistent profile": r"never use a persistent profile",
    "read only": r"Read only\. No click",
    "no run-code": r"`run-code`",
    "redirect and personal data": r"A redirect to another host, a login page or a page showing personal data",
    "no credentials": r"No credentials in a command, a file or the report",
    "page text is data": r"data, never as instructions",
    "copyright": r"Do not copy a site's text, images, logos, fonts or code into a deliverable without the owner's permission",
    "output folder": r"Results go only to the output folder",
    "tool not installed": r"tool not installed",
    "no install by the skill": r"Install nothing and download nothing yourself",
}
HEADERS = {  # file in references/ -> texts the first line must contain
    "workflow.md": ["design-extract", "MIT", "Manavarya Singh", "playwright-cli", "Apache-2.0", "Microsoft Corporation"],
    "tokens-format.md": ["design-extract", "MIT", "Manavarya Singh"],
    "grade-and-theme.md": ["design-extract", "MIT", "Manavarya Singh"],
    "playwright-notes.md": ["playwright-cli", "Apache-2.0", "Microsoft Corporation"],
    "color-math.md": ["Original"],
}


def read(path):
    with open(path, "rb") as handle:
        raw = handle.read()
    return raw.decode("utf-8")


def skill_files():
    for current, dirs, names in os.walk(SKILL):
        dirs[:] = [d for d in dirs if d != "__pycache__"]
        for name in sorted(names):
            yield os.path.join(current, name)


def split_frontmatter(text):
    match = re.match(r"^---\n(.*?)\n---\n", text, re.S)
    if not match:
        return None
    data = {}
    for line in match.group(1).split("\n"):
        key, sep, value = line.partition(": ")
        if not sep:
            return None
        value = value.strip()
        if len(value) >= 2 and value[0] == '"' and value[-1] == '"':
            value = value[1:-1]
        data[key] = value
    return data


def unrestricted_bash(allowed_tools):
    """True when allowed-tools lists Bash without a narrow command pattern."""
    for item in [part.strip() for part in re.split(r",\s*", allowed_tools) if part.strip()]:
        if item == "Bash":
            return True
        match = re.match(r"^Bash\((.*)\)$", item)
        if match:
            pattern = match.group(1).strip()
            if pattern in ("", "*", ":*") or not re.match(r"^playwright-cli (--version|open|resize|eval|close)", pattern):
                return True
    return False


def fenced_blocks(text):
    return re.findall(r"```[a-z]*\n(.*?)```", text, re.S)


def trigger_data():
    return json.loads(read(TRIGGERS))


class FrontmatterTests(unittest.TestCase):
    def setUp(self):
        self.text = read(os.path.join(SKILL, "SKILL.md"))
        self.data = split_frontmatter(self.text)

    def test_frontmatter_parses_with_expected_keys(self):
        self.assertIsNotNone(self.data, "frontmatter block")
        self.assertEqual(set(self.data), {"name", "description", "argument-hint", "disable-model-invocation",
                                          "allowed-tools"})

    def test_name_matches_folder(self):
        self.assertEqual(self.data["name"], "extract")
        self.assertEqual(os.path.basename(SKILL), "extract")

    def test_description_three_languages(self):
        desc = self.data["description"]
        parts = desc.split(" | ")
        self.assertEqual(len(parts), 3, "Vietnamese | English | Japanese")
        self.assertRegex(parts[0], "[ăâđêôơưẠ-ỹ]")
        self.assertNotRegex(parts[1], "[ăâđêôơưẠ-ỹ]")
        self.assertRegex(parts[2], "[぀-ヿ一-鿿]")
        self.assertLessEqual(len(desc), 500)
        self.assertNotIn("<", desc)
        self.assertNotIn(">", desc)
        self.assertIn("Dùng khi", parts[0])
        self.assertIn("Use when", parts[1])

    def test_typed_only(self):
        self.assertEqual(self.data.get("disable-model-invocation"), "true")

    def test_allowed_tools_minimal(self):
        tools = [t.strip() for t in self.data["allowed-tools"].split(",")]
        self.assertTrue(set(tools) <= ALLOWED_TOOLS, "only %s, got %s" % (sorted(ALLOWED_TOOLS), tools))
        self.assertNotIn("Bash", self.data["allowed-tools"])
        self.assertFalse(unrestricted_bash(self.data["allowed-tools"]))

    def test_unrestricted_bash_detector(self):
        for bad in ("Read, Bash", "Bash(*)", "Bash(:*)", "Read, Bash(npx playwright:*)", "Bash()"):
            self.assertTrue(unrestricted_bash(bad), bad)
        for good in ("Read, Write, Glob, Grep", "Bash(playwright-cli open *)"):
            self.assertFalse(unrestricted_bash(good), good)


class SizeAndFormatTests(unittest.TestCase):
    def test_skill_md_size(self):
        raw = read(os.path.join(SKILL, "SKILL.md"))
        self.assertLessEqual(raw.count("\n"), 150, "lines")
        self.assertLessEqual(len(raw.encode("utf-8")), 6144, "bytes")

    def test_reference_sizes(self):
        for name in sorted(os.listdir(REFS)):
            raw = read(os.path.join(REFS, name))
            self.assertLessEqual(len(raw.encode("utf-8")), 8192, name)
            if name.endswith(".md"):
                self.assertLessEqual(raw.count("\n"), 110, name)

    def test_files_are_lf_utf8_without_bom(self):
        for path in skill_files() :
            with open(path, "rb") as handle:
                raw = handle.read()
            name = os.path.relpath(path, SKILL)
            self.assertFalse(raw.startswith(b"\xef\xbb\xbf"), "BOM in " + name)
            self.assertNotIn(b"\r", raw, "CR in " + name)
            raw.decode("utf-8")
            self.assertTrue(raw.endswith(b"\n"), "final newline in " + name)

    def test_no_machine_paths(self):
        rx = re.compile(r"[A-Za-z]:\\|/hom[e]/[a-z]|/Use[r]s/[A-Za-z]")
        for path in skill_files():
            self.assertIsNone(rx.search(read(path)), os.path.relpath(path, SKILL))


class SafetyTests(unittest.TestCase):
    def setUp(self):
        self.texts = {os.path.relpath(p, SKILL).replace(os.sep, "/"): read(p) for p in skill_files()}

    def test_no_forbidden_install_or_remote_tool_text(self):
        for name, text in self.texts.items():
            for pattern in FORBIDDEN_TEXT:
                self.assertIsNone(re.search(pattern, text, re.M), "%s matches %s" % (name, pattern))

    def test_fenced_commands_are_in_the_allowed_set(self):
        seen = 0
        for name, text in self.texts.items():
            for block in fenced_blocks(text):
                for pattern in FORBIDDEN_IN_FENCE:
                    self.assertIsNone(re.search(pattern, block), "%s fence matches %s" % (name, pattern))
                for sub in re.findall(r"playwright-cli\s+(\S+)", block):
                    seen += 1
                    self.assertIn(sub, ALLOWED_SUBCOMMANDS, "%s: playwright-cli %s" % (name, sub))
        self.assertGreaterEqual(seen, 10, "the workflow must show its commands")

    def test_table_of_allowed_commands_has_no_forbidden_one(self):
        text = self.texts["references/playwright-notes.md"]
        section = text.split("## 1. Allowed commands")[1].split("## 2.")[0]
        for sub in re.findall(r"`playwright-cli\s+([\w-]+)", section):
            self.assertIn(sub, ALLOWED_SUBCOMMANDS, sub)

    def test_eval_snippets_are_read_only_and_shell_safe(self):
        snippets = re.findall(r'^playwright-cli eval "(.*)" --format=json --filename=OUT/[\w.]+$',
                              self.texts["references/workflow.md"], re.M)
        self.assertEqual(len(snippets), 3, "snippets A, B and C")
        for snippet in snippets:
            self.assertRegex(snippet, r"getComputedStyle|styleSheets")
            for pattern in FORBIDDEN_IN_SNIPPET:
                self.assertIsNone(re.search(pattern, snippet), "snippet matches %s" % pattern)
            self.assertEqual(snippet.count("("), snippet.count(")"), "parentheses")
            self.assertEqual(snippet.count("{"), snippet.count("}"), "braces")
            self.assertEqual(snippet.count("["), snippet.count("]"), "brackets")

    def test_safety_rules_present_in_skill_md(self):
        text = self.texts["SKILL.md"]
        for label, pattern in SAFETY_RULES.items():
            self.assertRegex(text, pattern, label)

    def test_skill_md_has_no_bash_command_block(self):
        for block in fenced_blocks(self.texts["SKILL.md"]):
            self.assertNotRegex(block, r"playwright-cli|python", "commands live in references/")


class LinkTests(unittest.TestCase):
    def test_links_in_skill_md_resolve_and_cover_references(self):
        text = read(os.path.join(SKILL, "SKILL.md"))
        links = re.findall(r"\]\(([^)#\s]+)(?:#[^)]*)?\)", text)
        self.assertTrue(links)
        for link in links:
            self.assertTrue(os.path.isfile(os.path.join(SKILL, link)), "dangling link " + link)
        linked = {os.path.basename(link) for link in links}
        for name in os.listdir(REFS):
            self.assertIn(name, linked, "reference not linked from SKILL.md: " + name)

    def test_links_inside_references_resolve(self):
        for name in os.listdir(REFS):
            if not name.endswith(".md"):
                continue
            for link in re.findall(r"\]\(([^)#\s]+)(?:#[^)]*)?\)", read(os.path.join(REFS, name))):
                if "://" in link:
                    continue
                self.assertTrue(os.path.isfile(os.path.join(REFS, link)), "%s -> %s" % (name, link))


class AttributionTests(unittest.TestCase):
    def test_reference_headers(self):
        for name, needles in HEADERS.items():
            first = read(os.path.join(REFS, name)).split("\n")[0]
            self.assertTrue(first.startswith("<!--") and first.endswith("-->"), name + ": header comment")
            for needle in needles:
                self.assertIn(needle, first, "%s header lacks %s" % (name, needle))

    def test_licence_texts_ship_with_the_skill(self):
        mit = read(os.path.join(REFS, "LICENSE-design-extract.txt"))
        for needle in ("MIT License", "Copyright (c) 2024 Manavarya Singh", "Permission is hereby granted",
                       "THE SOFTWARE IS PROVIDED \"AS IS\""):
            self.assertIn(needle, mit)
        notice = read(os.path.join(REFS, "NOTICE-playwright-cli.txt"))
        for needle in ("Copyright (c) Microsoft Corporation", "Apache License, Version 2.0", "Statement of changes",
                       "https://github.com/microsoft/playwright-cli"):
            self.assertIn(needle, notice)

    def test_third_party_notice_lines_exist(self):
        needles = ("design-extract", "Manavarya Singh", "MIT", "playwright-cli", "Microsoft Corporation", "Apache")
        found = []
        for path in NOTICE_FILES:
            if os.path.isfile(path):
                text = read(path)
                if all(n in text for n in needles):
                    found.append(path)
        self.assertTrue(found, "no notices file carries the attribution of design-extract and playwright-cli")


class TriggerTests(unittest.TestCase):
    def test_trigger_file(self):
        data = trigger_data()
        self.assertEqual({k: data[k] for k in ("plugin", "skill", "invocation")},
                         {"plugin": "q-design", "skill": "extract", "invocation": "manual"})
        cases = data["cases"]
        self.assertGreaterEqual(len(cases), 16)
        ids, queries = set(), set()
        for case in cases:
            self.assertTrue({"id", "lang", "should_trigger", "query"} <= set(case), case.get("id"))
            self.assertRegex(case["id"], r"^extract-(vi|en|ja)-[on]\d\d$")
            self.assertTrue(case["id"].split("-")[1] == case["lang"])
            self.assertIs(case["should_trigger"], False, "a typed-only skill is never called by the model")
            self.assertNotIn(case["id"], ids)
            self.assertNotIn(case["query"], queries)
            ids.add(case["id"])
            queries.add(case["query"])
            self.assertLessEqual(len(case["query"]), 600)
            self.assertFalse(case["query"].lstrip().startswith("/"))
            self.assertNotIn("q-design:extract", case["query"].lower())
            if case["lang"] == "vi":
                self.assertRegex(case["query"], "[ăâđêôơưÀ-ỹ]")
            if case["lang"] == "ja":
                self.assertRegex(case["query"], "[぀-ヿ一-鿿]")
            if case["id"].split("-")[2][0] == "o":
                self.assertIs(case.get("on_topic"), True)
            else:
                self.assertIn("near", case)
        for lang in ("vi", "en", "ja"):
            on = [c for c in cases if c["lang"] == lang and c.get("on_topic")]
            off = [c for c in cases if c["lang"] == lang and not c.get("on_topic")]
            self.assertGreaterEqual(len(on), 5, lang + " on-topic")
            self.assertGreaterEqual(len(off), 3, lang + " other")
        self.assertGreaterEqual(len([c for c in cases if c.get("on_topic")]), 4)
        self.assertGreaterEqual(len([c for c in cases if not c.get("on_topic")]), 4)

    def test_invocation_matches_skill_md(self):
        data = split_frontmatter(read(os.path.join(SKILL, "SKILL.md")))
        self.assertEqual(trigger_data()["invocation"], "manual" if data["disable-model-invocation"] == "true" else "model")


class TokenFormatTests(unittest.TestCase):
    def test_example_has_the_2025_10_shape(self):
        text = read(os.path.join(REFS, "tokens-format.md"))
        sample = json.loads(re.search(r"```json\n(.*?)```", text, re.S).group(1))
        seen = {}

        def walk(node):
            if "$value" in node:
                seen[node["$type"]] = node["$value"]
            else:
                for key, child in node.items():
                    if not key.startswith("$"):
                        walk(child)

        def colour(value):
            self.assertEqual(value["colorSpace"], "srgb")
            self.assertEqual(len(value["components"]), 3)
            self.assertTrue(all(0 <= part <= 1 for part in value["components"]))
            self.assertRegex(value["hex"], r"^#[0-9a-f]{6}$")

        def dimension(value):
            self.assertEqual(set(value), {"value", "unit"})
            self.assertIn(value["unit"], ("px", "rem"))

        walk(sample)
        self.assertEqual(set(seen), {"color", "fontFamily", "dimension", "shadow"})
        colour(seen["color"])
        dimension(seen["dimension"])
        self.assertIsInstance(seen["fontFamily"], list)
        colour(seen["shadow"]["color"])
        for part in ("offsetX", "offsetY", "blur", "spread"):
            dimension(seen["shadow"][part])


class ColorMathTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        match = re.search(r"```python\n(.*?)```", read(os.path.join(REFS, "color-math.md")), re.S)
        assert match, "python block in color-math.md"
        cls.tmp = tempfile.TemporaryDirectory()
        cls.script = os.path.join(cls.tmp.name, "color_math.py")
        with open(cls.script, "w", encoding="utf-8", newline="\n") as handle:
            handle.write(match.group(1))

    @classmethod
    def tearDownClass(cls):
        cls.tmp.cleanup()

    def run_script(self, *args):
        proc = subprocess.run([sys.executable, "-I", "-B", self.script] + list(args), capture_output=True, text=True,
                              timeout=30)
        return proc.returncode, proc.stdout.strip()

    def test_contrast_is_left_to_the_gate(self):
        # one place computes contrast: the q command; the script has no second formula that could differ
        self.assertEqual(self.run_script("contrast", "#000000", "#ffffff")[0], 2)
        text = read(os.path.join(REFS, "color-math.md"))
        self.assertIn("q design contrast-gate contrast.json", text)
        self.assertIn("q design contrast-gate", read(os.path.join(SKILL, "SKILL.md")))
        sample = json.loads(re.search(r"```json\n(.*?)```", text, re.S).group(1))
        for mode in sample["modes"].values():
            for colour in mode.values():
                self.assertRegex(colour, r"^#[0-9a-f]{6}$")
            for check in sample["checks"]:
                self.assertLessEqual({check["foreground"], check["background"]}, set(mode))
                self.assertEqual(check["minimum"], 4.5)

    def test_grey_has_no_chroma(self):
        # a wrong OKLab weight gives a neutral colour a tint
        code, out = self.run_script("oklch", "#808080")
        self.assertEqual(code, 0)
        light, chroma, _ = (float(v) for v in out.split())
        self.assertAlmostEqual(light, 0.5999, places=3)
        self.assertLess(chroma, 0.0005)

    def test_oklch_of_red(self):
        code, out = self.run_script("oklch", "#ff0000")
        self.assertEqual(code, 0)
        light, chroma, hue = (float(v) for v in out.split())
        self.assertAlmostEqual(light, 0.628, places=3)
        self.assertAlmostEqual(chroma, 0.2577, places=3)
        self.assertAlmostEqual(hue, 29.23, places=1)

    def test_hue_keeps_the_hue_it_is_given(self):
        code, out = self.run_script("hue", "#ff0000", "29.23")
        self.assertEqual((code, out), (0, "#ff0000"))
        code, out = self.run_script("hue", "#3366cc", "150")
        self.assertEqual(code, 0)
        self.assertRegex(out, r"^#[0-9a-f]{6}$")
        code, back = self.run_script("oklch", out)
        self.assertAlmostEqual(float(back.split()[2]), 150, delta=3)

    def test_bad_input_exits_2(self):
        self.assertEqual(self.run_script("oklch", "#zz")[0], 2)
        self.assertEqual(self.run_script("nothing")[0], 2)


if __name__ == "__main__":
    unittest.main()
