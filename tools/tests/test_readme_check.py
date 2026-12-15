"""test_readme_check.py - the README limits of tools/readme_check.py (budget.json key "readme").

Each check passes on a small right repository and is shown to report a deliberately wrong one: a 13 KB README,
a VI / EN pair with another number of headings, an image without spec, a plugin README without the plugin card,
a heading icon outside the set, "Phiên bản 2.2.1" when marketplace.json says 2.3.0. A check at level "error" gives
exit code 1, at level "warn" exit code 0 and a WARN line. Also: the README template passes the section, icon and
pair checks; the icon list of budget.json equals the table of docs/maintainers/STANDARDS.md; the repository
itself gives warnings only. Run: python -I -B -m unittest discover -s tools/tests -p "test_readme_check.py"
"""
import json
import os
import re
import shutil
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from helpers import ROOT, TOOLS, read, replace_in, run_tool, temp_dir, write  # noqa: E402

VERSION = "2.3.0"
ROOT_VI = ("Tiếng Việt · [English](README.en.md)\n\n# ai-skills: 2 gói skill\n\nPhiên bản %s · Gói: `q-kb`, `q-flow`.\n\n"
           "## ⏱️ Tóm tắt 2–3 phút\n\nBộ này gồm hai gói.\n\n## 🧩 Các gói\n\n| Gói | Việc |\n|---|---|\n"
           "| `q-kb` | tra cứu |\n" % VERSION)
ROOT_EN = ("[Tiếng Việt](README.md) · English\n\n# ai-skills: 2 plugins\n\nVersion %s · Plugins: `q-kb`, `q-flow`.\n\n"
           "## ⏱️ Summary in 2–3 minutes\n\nThis set has two plugins.\n\n## 🧩 The plugins\n\n| Plugin | Job |\n"
           "|---|---|\n| `q-kb` | look up |\n" % VERSION)
PLUGIN = ("{first}\n\n# 📚 q-kb: {one}\n\n{ver} {v} · Apache License 2.0\n\n## 🪪 {card}\n\n| A | B |\n|---|---|\n"
          "| x | y |\n\n## 🔬 {inside}\n\n![{alt}](docs/img/k1.{lang}.svg)\n\n1. `qkb status`\n\n## 📦 {inst}\n\n"
          "Unzip `q-kb-v{v}.zip`.\n\n### ✅ {check}\n\n- [ ] ok\n\n## {more}\n\n{ver} 2.2.0 added a line.\n")
SVG = '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><rect width="10" height="10"/></svg>\n'


def plugin_readme(lang):
    if lang == "vi":
        return PLUGIN.format(first="Tiếng Việt · [English](README.en.md)", one="tri thức", ver="Phiên bản",
                             v=VERSION, card="Phiếu gói", inside="Bên trong chạy thế nào", alt="Hình K1", lang="vi",
                             inst="Cài", check="Kiểm đã chạy", more="Chi tiết thêm")
    return PLUGIN.format(first="[Tiếng Việt](README.md) · English", one="knowledge", ver="Version", v=VERSION,
                         card="Plugin card", inside="How it works inside", alt="Figure K1", lang="en",
                         inst="Install", check="Check that it works", more="More details")


def set_level(root, **levels):
    path = os.path.join(root, "tools", "budget.json")
    data = json.loads(read(path))
    data["readme"]["level"].update(levels)
    write(path, json.dumps(data, ensure_ascii=False, indent=2) + "\n")


def good_repo(test):
    """Root README pair, plugin q-kb with a README pair and a figure with spec, plugin q-flow without README."""
    root = os.path.join(temp_dir(test), "repo")
    write(os.path.join(root, ".claude-plugin", "marketplace.json"), json.dumps({
        "name": "ai-skills", "metadata": {"description": "x", "version": VERSION},
        "plugins": [{"name": n, "source": "./plugins/" + n, "description": n} for n in ("q-kb", "q-flow")]}))
    for name in ("q-kb", "q-flow"):
        write(os.path.join(root, "plugins", name, ".claude-plugin", "plugin.json"),
              json.dumps({"name": name, "version": VERSION}))
    write(os.path.join(root, "README.md"), ROOT_VI)
    write(os.path.join(root, "README.en.md"), ROOT_EN)
    kb = os.path.join(root, "plugins", "q-kb")
    write(os.path.join(kb, "README.md"), plugin_readme("vi"))
    write(os.path.join(kb, "README.en.md"), plugin_readme("en"))
    for lang in ("vi", "en"):
        write(os.path.join(kb, "docs", "img", "k1.%s.svg" % lang), SVG)
        write(os.path.join(kb, "docs", "img", "k1.%s.json" % lang), "{}\n")
    os.makedirs(os.path.join(root, "tools"))
    shutil.copy(os.path.join(TOOLS, "budget.json"), os.path.join(root, "tools", "budget.json"))
    # every test starts from level "warn" and sets "error" itself, whatever the repository's own levels are
    set_level(root, **{key: "warn" for key in ("size", "skill_size", "pair", "images", "sections", "icons", "version")})
    return root


def check(root, *args):
    return run_tool("readme_check.py", "--root", root, *args)


class Green(unittest.TestCase):
    def test_right_repository_passes_strict_without_warning(self):
        root = good_repo(self)
        code, out = check(root, "--strict")
        self.assertEqual(code, 0, out)
        self.assertIn("readme: OK (0 error(s), 0 warning(s))", out)
        self.assertIn("4 README file(s)", out)

    def test_spec_without_language_part_is_accepted(self):
        root = good_repo(self)
        img = os.path.join(root, "plugins", "q-kb", "docs", "img")
        os.rename(os.path.join(img, "k1.vi.json"), os.path.join(img, "k1.csv"))
        code, out = check(root, "--strict")
        self.assertEqual(code, 0, out)

    def test_template_passes_sections_icons_and_pair(self):
        root = good_repo(self)
        kb = os.path.join(root, "plugins", "q-kb")
        for name in ("README.md", "README.en.md"):
            shutil.copy(os.path.join(TOOLS, "templates", "readme", name), os.path.join(kb, name))
        set_level(root, size="error", pair="error", sections="error", icons="error", version="error")
        code, out = check(root)
        self.assertEqual(code, 0, out)
        self.assertNotIn("ERROR", out)
        self.assertNotRegex(out, r"no heading with|icon set|headings, figures, tables")


class Size(unittest.TestCase):
    def test_red_13_kb_readme_is_reported(self):
        root = good_repo(self)
        path = os.path.join(root, "README.md")
        with open(path, "a", encoding="utf-8", newline="\n") as handle:
            handle.write("x" * (13 * 1024 - 1 - os.path.getsize(path)) + "\n")
        code, out = check(root)
        self.assertEqual(code, 0, out)
        self.assertIn("WARN  README.md: 13312 bytes > 12288 (budget.json readme.max_bytes)", out)
        set_level(root, size="error")
        code, out = check(root)
        self.assertEqual(code, 1, out)
        self.assertIn("ERROR README.md: 13312 bytes > 12288", out)

    def test_skill_readme_size_stays_a_warning_with_strict(self):
        root = good_repo(self)
        skill = os.path.join(root, "plugins", "q-kb", "skills", "search")
        for name in ("README.md", "README.en.md"):
            write(os.path.join(skill, name), "# s\n\n" + "x" * 17000 + "\n")
        code, out = check(root, "--strict")
        self.assertEqual(code, 0, out)
        self.assertIn("WARN  plugins/q-kb/skills/search/README.md: 17006 bytes > 16384", out)
        set_level(root, skill_size="error")
        code, out = check(root)
        self.assertEqual(code, 1, out)


class Pair(unittest.TestCase):
    def test_red_pair_with_another_number_of_headings(self):
        root = good_repo(self)
        replace_in(os.path.join(root, "README.en.md"), "## 🧩 The plugins\n", "The plugins:\n")
        code, out = check(root)
        self.assertEqual(code, 0, out)
        self.assertIn("WARN  README.md / README.en.md: headings, figures, tables 3 / 0 / 1 vs 2 / 0 / 1", out)
        code, out = check(root, "--strict")
        self.assertEqual(code, 1, out)

    def test_red_pair_with_another_number_of_tables_and_figures(self):
        root = good_repo(self)
        replace_in(os.path.join(root, "plugins", "q-kb", "README.md"), "1. `qkb status`",
                   "```mermaid\nflowchart LR\n  a --> b\n```\n\n| X |\n|---|\n| y |")
        code, out = check(root)
        self.assertIn("plugins/q-kb/README.md / README.en.md: headings, figures, tables 6 / 2 / 2 vs 6 / 1 / 1", out)

    def test_red_page_without_english_pair(self):
        root = good_repo(self)
        write(os.path.join(root, "docs", "guide", "auto.md"), "# Tự động\n")
        code, out = check(root)
        self.assertIn("WARN  docs/guide/auto.md: no auto.en.md next to it", out)


class Images(unittest.TestCase):
    def test_red_image_without_spec(self):
        root = good_repo(self)
        os.remove(os.path.join(root, "plugins", "q-kb", "docs", "img", "k1.en.json"))
        code, out = check(root)
        self.assertEqual(code, 0, out)
        self.assertIn("WARN  plugins/q-kb/README.en.md:15: image docs/img/k1.en.svg has no spec next to it "
                      "(k1.en.json or k1.en.csv)", out)
        set_level(root, images="error")
        code, out = check(root)
        self.assertEqual(code, 1, out)

    def test_red_missing_image_file(self):
        root = good_repo(self)
        replace_in(os.path.join(root, "README.md"), "Bộ này gồm hai gói.", "![Hình H1](docs/img/h1.vi.svg)")
        replace_in(os.path.join(root, "README.en.md"), "This set has two plugins.", "![H1](docs/img/h1.en.svg)")
        code, out = check(root)
        self.assertIn("README.md:9: image docs/img/h1.vi.svg not found", out)
        self.assertIn("README.en.md:9: image docs/img/h1.en.svg not found", out)

    def test_image_in_code_or_on_the_web_is_not_a_file(self):
        root = good_repo(self)
        replace_in(os.path.join(root, "README.md"), "Bộ này gồm hai gói.",
                   "Nhúng bằng `![x](docs/img/no.svg)`. ![web](https://example.com/a.svg)")
        replace_in(os.path.join(root, "README.en.md"), "This set has two plugins.", "![web](https://example.com/a.svg)")
        code, out = check(root, "--strict")
        self.assertEqual(code, 0, out)

    def test_large_svg_is_a_warning(self):
        root = good_repo(self)
        write(os.path.join(root, "plugins", "q-kb", "docs", "img", "k1.vi.svg"),
              SVG.replace("</svg>", "<!-- %s --></svg>" % ("x" * 13000)))
        code, out = check(root, "--strict")
        self.assertEqual(code, 0, out)
        self.assertIn("WARN  plugins/q-kb/docs/img/k1.vi.svg: SVG 13", out)


class Sections(unittest.TestCase):
    def test_red_plugin_readme_without_plugin_card(self):
        root = good_repo(self)
        for name, title in (("README.md", "Phiếu gói"), ("README.en.md", "Plugin card")):
            replace_in(os.path.join(root, "plugins", "q-kb", name), "## 🪪 " + title, "## " + title)
        code, out = check(root)
        self.assertEqual(code, 0, out)
        self.assertIn("WARN  plugins/q-kb/README.md: no heading with 🪪 (plugin card)", out)
        self.assertIn("WARN  plugins/q-kb/README.en.md: no heading with 🪪 (plugin card)", out)
        set_level(root, sections="error")
        code, out = check(root)
        self.assertEqual(code, 1, out)
        self.assertIn("ERROR plugins/q-kb/README.md: no heading with 🪪", out)


class Icons(unittest.TestCase):
    def test_red_unknown_icon_and_two_icons(self):
        root = good_repo(self)
        replace_in(os.path.join(root, "README.md"), "## 🧩 Các gói", "## 🐍 Các gói")
        replace_in(os.path.join(root, "README.en.md"), "## 🧩 The plugins", "## 🧩 📦 The plugins")
        code, out = check(root)
        self.assertEqual(code, 0, out)
        self.assertIn("WARN  README.md:11: heading icon 🐍 is not in the icon set", out)
        self.assertIn("WARN  README.en.md:11: 2 icons in one heading; at most one", out)
        code, out = check(root, "--strict")
        self.assertEqual(code, 1, out)

    def test_budget_icons_equal_standards_table(self):
        with open(os.path.join(TOOLS, "budget.json"), encoding="utf-8") as handle:
            icons = json.load(handle)["readme"]["icons"]
        text = read(os.path.join(ROOT, "docs", "maintainers", "STANDARDS.md"))
        part = text.split("### Icon set", 1)[1].split("\n#", 1)[0]
        table = [m.group(1).strip() for m in re.finditer(r"^\| [^|]+ \| ([^|]+) \| [^|]+ \|$", part, re.M)]
        table = [t for t in table if t not in ("Icon", "---")]
        self.assertEqual(len(icons), 23)
        self.assertEqual(table, icons)
        self.assertNotIn("💬", icons)


class Version(unittest.TestCase):
    def test_red_old_version_line_in_root_readme(self):
        root = good_repo(self)
        replace_in(os.path.join(root, "README.md"), "Phiên bản 2.3.0", "Phiên bản 2.2.1")
        code, out = check(root)
        self.assertEqual(code, 0, out)
        self.assertIn("WARN  README.md:5: 'Phiên bản 2.2.1' but metadata.version of marketplace.json is 2.3.0", out)
        set_level(root, version="error")
        code, out = check(root)
        self.assertEqual(code, 1, out)
        self.assertIn("ERROR README.md:5: 'Phiên bản 2.2.1'", out)

    def test_red_old_version_in_plugin_readme_and_zip_name(self):
        root = good_repo(self)
        replace_in(os.path.join(root, "plugins", "q-kb", "README.en.md"), "Version 2.3.0", "Version 2.2.1")
        replace_in(os.path.join(root, "plugins", "q-kb", "README.md"), "q-kb-v2.3.0.zip", "q-kb-v2.2.1.zip")
        code, out = check(root)
        self.assertIn("plugins/q-kb/README.en.md:5: 'Version 2.2.1' but the version of "
                      "plugins/q-kb/.claude-plugin/plugin.json is 2.3.0", out)
        self.assertIn("plugins/q-kb/README.md:21: q-kb-v2.2.1 names version 2.2.1; the plugin version is 2.3.0", out)
        self.assertNotIn("2.2.0", out)   # "Version 2.2.0 added" below the first ## heading is history

    def test_plugin_version_comes_from_plugin_json(self):
        root = good_repo(self)
        write(os.path.join(root, "plugins", "q-kb", ".claude-plugin", "plugin.json"),
              json.dumps({"name": "q-kb", "version": "2.4.0"}))
        code, out = check(root)
        self.assertIn("'Phiên bản 2.3.0' but the version of plugins/q-kb/.claude-plugin/plugin.json is 2.4.0", out)


class Levels(unittest.TestCase):
    def test_red_unknown_level_value_is_an_error(self):
        root = good_repo(self)
        set_level(root, size="fatal")
        code, out = check(root)
        self.assertEqual(code, 1, out)
        self.assertIn("budget.json readme.level: 'size': 'fatal'", out)

    def test_long_summary_is_a_warning_even_strict(self):
        root = good_repo(self)
        replace_in(os.path.join(root, "README.md"), "Bộ này gồm hai gói.", "từ " * 650)
        code, out = check(root, "--strict")
        self.assertEqual(code, 0, out)
        self.assertIn("WARN  README.md:7: summary section has 650 words > 600", out)


class RealRepository(unittest.TestCase):
    def test_repository_gives_warnings_only(self):
        code, out = run_tool("readme_check.py")
        self.assertEqual(code, 0, out)
        self.assertRegex(out, r"readme: OK \(0 error\(s\), \d+ warning\(s\)\)")


if __name__ == "__main__":
    unittest.main()
