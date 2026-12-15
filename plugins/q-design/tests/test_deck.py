"""Tests of the deck skill: structure, template, deck_check.py rules, deck_pdf.py exit codes. Standard library only.

Run from the repository root:  python -B plugins/q-design/tests/test_deck.py
The print tests need Edge, Chrome or Chromium; without one they are skipped with the reason printed.
Set DECK_SKIP_BROWSER=1 (or REPORT_SKIP_BROWSER=1) to skip them on purpose. The exit-3 tests (no browser, a browser
that prints nothing) run on every machine.
"""
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
PLUGIN = os.path.dirname(HERE)
SKILL = os.path.join(PLUGIN, "skills", "deck")
SCRIPTS = os.path.join(SKILL, "scripts")
TEMPLATE = os.path.join(SKILL, "templates", "deck.html")
sys.path.insert(0, SCRIPTS)
import deck_check  # noqa: E402

ENV = dict(os.environ, PYTHONIOENCODING="utf-8", PYTHONUTF8="1")
SKIP_BROWSER = os.environ.get("DECK_SKIP_BROWSER") == "1" or os.environ.get("REPORT_SKIP_BROWSER") == "1"
FILL = {
    "Deck title: the one message of the talk": "Release 3.0 is ready for review",
    "Subtitle: who it is for and what they decide today": "For the release board",
    "Presenter · 2026-01-15": "Release team, 15/12",
    "Speaker notes for slide 1: what to say in the first 30 seconds.": "Open with the decision.",
    "Notes for slide 6: the question to ask the room.": "Ask for the vote.",
    "Notes for slide": "Talk track for slide",
    "First finding": "Tests pass", "Second finding": "Docs done", "Third finding": "Risk known",
    "One line of evidence with its source.": "Evidence from the gate log.",
    "What the number counts, period": "Tests passed, December",
    "Point one": "Fast", "Point two": "Cheap",
    "Step one": "Freeze", "Step two": "Gate", "Step three": "Review", "Step four": "Release",
    "Owner, date": "Lead, 15/12", "Source: file name, date": "Source: gate.json, 14/12",
    "Next step, owner and date": "Lead sends the gate result on 16/12",
}


def read(path):
    with open(path, encoding="utf-8") as handle:
        return handle.read()


def good_deck():
    text = read(TEMPLATE)
    for old, new in FILL.items():
        text = text.replace(old, new)
    return text


def run(script, *args, cwd=None):
    proc = subprocess.run([sys.executable, "-I", "-B", os.path.join(SCRIPTS, script)] + list(args),
                          stdout=subprocess.PIPE, stderr=subprocess.STDOUT, cwd=cwd, env=ENV, timeout=600)
    return proc.returncode, proc.stdout.decode("utf-8", "replace")


def rules(out, status=None):
    """{rule} of the finding lines in a deck_check / deck_pdf output."""
    return {m.group(2) for m in re.finditer(r"^(FAIL|CHECK) (\w+) ", out, re.M) if status in (None, m.group(1))}


def pdf_bytes(boxes, inherit=False):
    """A minimal PDF with one page per (width, height); inherit puts the box on the page tree only."""
    objs = ["<< /Type /Catalog /Pages 2 0 R >>"]
    kids = " ".join("%d 0 R" % (3 + i) for i in range(len(boxes)))
    tree = "<< /Type /Pages /Kids [%s] /Count %d%s >>" % (kids, len(boxes),
                                                          " /MediaBox [0 0 %g %g]" % boxes[0] if inherit else "")
    objs.append(tree)
    for w, h in boxes:
        objs.append("<< /Type /Page /Parent 2 0 R%s >>" % ("" if inherit else " /MediaBox [0 0 %g %g]" % (w, h)))
    body = "%PDF-1.7\n" + "".join("%d 0 obj\n%s\nendobj\n" % (i + 1, o) for i, o in enumerate(objs))
    return (body + "trailer << /Root 1 0 R >>\n%%EOF\n").encode("latin-1")


class Tmp(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.mkdtemp(prefix="deck-test-")

    def tearDown(self):
        shutil.rmtree(self.tmp, ignore_errors=True)

    def write(self, name, text):
        path = os.path.join(self.tmp, name)
        with open(path, "w", encoding="utf-8", newline="\n") as handle:
            handle.write(text)
        return path

    def check(self, text, *args):
        return run("deck_check.py", self.write("deck.html", text), *args)


class Structure(unittest.TestCase):
    def test_frontmatter(self):
        text = read(os.path.join(SKILL, "SKILL.md"))
        head = text.split("---")[1]
        self.assertRegex(head, r"(?m)^name: deck$")
        desc = re.search(r'(?m)^description: "(.*)"$', head).group(1)
        self.assertLessEqual(len(desc), 600)
        self.assertNotRegex(desc, r"[<>]")
        parts = desc.split(" | ")
        self.assertEqual(len(parts), 3)
        self.assertLessEqual(len(parts[0]), 220)
        self.assertLessEqual(len(parts[1]), 220)
        self.assertIn("Not for", parts[1])

    def test_body_and_reference_budgets(self):
        body = read(os.path.join(SKILL, "SKILL.md")).split("---", 2)[2]
        self.assertLessEqual(len(body.splitlines()), 150)
        self.assertLessEqual(len(body.encode("utf-8")), 6144)
        for name in os.listdir(os.path.join(SKILL, "references")):
            self.assertLessEqual(os.path.getsize(os.path.join(SKILL, "references", name)), 8192, name)

    def test_links_in_skill_resolve(self):
        body = read(os.path.join(SKILL, "SKILL.md"))
        links = re.findall(r"\]\(([^)#]+)\)", body)
        self.assertTrue(links)
        for link in links:
            self.assertTrue(os.path.isfile(os.path.join(SKILL, link)), link)

    def test_scripts_use_no_network_modules(self):
        for name in os.listdir(SCRIPTS):
            if name.endswith(".py"):
                self.assertNotRegex(read(os.path.join(SCRIPTS, name)),
                                    r"(?m)^\s*(import|from)\s+(urllib|http|socket|ssl|ftplib|requests)\b", name)

    def test_template_is_offline_16_9(self):
        text = read(TEMPLATE)
        self.assertNotRegex(text, r"""(src|href)\s*=\s*["']?(https?:)?//""")
        self.assertNotIn("<script", text)
        self.assertEqual(deck_check.page_size(text), (1280.0, 720.0))

    def test_trigger_cases(self):
        data = json.loads(read(os.path.join(PLUGIN, "evals", "deck.triggers.json")))
        self.assertEqual((data["plugin"], data["skill"]), ("q-design", "deck"))
        yes = [c for c in data["cases"] if c["should_trigger"]]
        no = [c for c in data["cases"] if not c["should_trigger"]]
        self.assertGreaterEqual(len(yes), 8)
        self.assertGreaterEqual(len(no), 8)
        self.assertTrue(all(c.get("near") for c in no))
        self.assertEqual(len({c["id"] for c in data["cases"]}), len(data["cases"]))


class HtmlRules(Tmp):
    def test_template_fails_only_on_its_sample_text(self):
        code, out = run("deck_check.py", TEMPLATE)
        self.assertEqual(code, 1, out)
        self.assertEqual(rules(out), {"D09"}, out)

    def test_filled_template_is_clean(self):
        code, out = self.check(good_deck(), "--require-notes", "--minutes", "10")
        self.assertEqual(code, 0, out)
        self.assertIn("deck_check: OK (0 FAIL, 0 CHECK) - 6 slide(s)", out)

    def test_d01_d02_d03(self):
        code, out = self.check("<!doctype html><html><head><style>@page{size:1280px 720px}</style></head><body></body></html>")
        self.assertEqual(code, 1)
        self.assertTrue({"D01", "D02", "D03"} <= rules(out, "FAIL"), out)

    def test_d04_network_and_script(self):
        for bad in ('<img src="https://example.org/a.png" alt="a">', "<script>alert(1)</script>"):
            code, out = self.check(good_deck().replace("<h2>Three findings", bad + "<h2>Three findings"))
            self.assertEqual(code, 1, bad)
            self.assertIn("D04", rules(out, "FAIL"), out)

    def test_d05_page_size(self):
        code, out = self.check(good_deck().replace("@page { size: 1280px 720px; margin: 0; }", "@page { size: 210mm 297mm; }"))
        self.assertIn("D05", rules(out, "FAIL"), out)
        code, out = self.check(good_deck().replace("@page { size: 1280px 720px; margin: 0; }", ""))
        self.assertIn("D05", rules(out, "FAIL"), out)
        code, out = self.check(good_deck().replace("size: 1280px 720px", "size: 13.333in 7.5in"))
        self.assertEqual(code, 0, out)

    def test_d06_title(self):
        code, out = self.check(good_deck().replace("<h2>Three findings point to one decision</h2>", ""))
        self.assertIn("D06", rules(out, "FAIL"), out)
        code, out = self.check(good_deck().replace("one decision</h2>", "one decision.</h2>"))
        self.assertEqual((code, rules(out, "CHECK")), (0, {"D06"}), out)

    def test_d07_text_only(self):
        text = good_deck().replace('<div class="step"><span class="mark">', '<div class="step"><span>')
        text = text.replace('class="body steps"', 'class="body"')
        code, out = self.check(text)
        self.assertEqual(rules(out), {"D07"}, out)

    def test_d08_words_bullets_cjk(self):
        many = "".join("<li>item %d</li>" % i for i in range(8))
        code, out = self.check(good_deck().replace("<li>Fast</li>", many, 1))
        self.assertIn("D08", rules(out, "CHECK"), out)
        words = " ".join("word%d" % i for i in range(120))
        code, out = self.check(good_deck().replace("Evidence from the gate log.", words, 1))
        self.assertIn("D08", rules(out, "CHECK"), out)
        code, out = self.check(good_deck().replace("Evidence from the gate log.", "試験" * 100, 1))
        self.assertIn("D08", rules(out, "CHECK"), out)

    def test_d09_placeholder(self):
        for bad in ("Lorem ipsum", "TODO later", "[insert chart]"):
            code, out = self.check(good_deck().replace("Tests pass", bad))
            self.assertEqual(code, 1, bad)
            self.assertIn("D09", rules(out, "FAIL"), out)

    def test_notes_are_not_slide_text(self):
        code, out = self.check(good_deck().replace("Open with the decision.", "TODO " + "word " * 200))
        self.assertEqual(code, 0, out)
        inside = '<aside class="notes">TODO %s</aside></section>' % ("word " * 200)
        code, out = self.check(good_deck().replace("</section>", inside, 1), "--require-notes")
        self.assertEqual(code, 0, out)

    def test_d10_small_text(self):
        code, out = self.check(good_deck().replace('<p class="source">', '<p class="source" style="font-size:12px">'))
        self.assertEqual(rules(out), {"D10"}, out)
        code, out = self.check(good_deck().replace("--size-caption: 15px;", "--size-caption: 15px; } .x { font-size: 9pt;"))
        self.assertIn("D10", rules(out, "CHECK"), out)

    def test_d11_alt_and_svg_title(self):
        code, out = self.check(good_deck().replace("<h2>Three findings", '<img src="a.png"><h2>Three findings'))
        self.assertIn("D11", rules(out, "FAIL"), out)
        code, out = self.check(good_deck().replace("<h2>Three findings", '<svg role="img"><rect/></svg><h2>Three findings'))
        self.assertEqual((code, rules(out)), (0, {"D11"}), out)
        code, out = self.check(good_deck().replace("<h2>Three findings", '<svg role="img"><title>T</title></svg><h2>Three findings'))
        self.assertEqual((code, rules(out)), (0, set()), out)

    def test_d12_same_layout(self):
        text = good_deck().replace('data-layout="stats"', 'data-layout="points"').replace('data-layout="compare"', 'data-layout="points"')
        code, out = self.check(text)
        self.assertEqual(rules(out), {"D12"}, out)

    def test_d13_notes(self):
        text = re.sub(r'<aside class="notes">[^<]*</aside>', "", good_deck(), count=2)
        code, out = self.check(text, "--require-notes")
        self.assertEqual(rules(out), {"D13"}, out)
        self.assertEqual(out.count("CHECK D13"), 2, out)
        code, out = self.check(text)
        self.assertEqual(rules(out), set(), out)

    def test_d14_talk_length(self):
        code, out = self.check(good_deck(), "--minutes", "60")
        self.assertEqual(rules(out), {"D14"}, out)
        code, out = self.check(good_deck(), "--minutes", "8")
        self.assertEqual(rules(out), set(), out)

    def test_d15_line_under_title(self):
        code, out = self.check(good_deck().replace(".slide p, .slide ul", ".slide h2 { border-bottom: 3px solid red; }\n.slide p, .slide ul"))
        self.assertEqual(rules(out), {"D15"}, out)


class PdfRules(Tmp):
    def pdf(self, boxes, inherit=False):
        path = os.path.join(self.tmp, "deck.pdf")
        with open(path, "wb") as handle:
            handle.write(pdf_bytes(boxes, inherit))
        return path

    def test_page_sizes_read_and_inherited(self):
        printer = deck_check.load_print_module("report_check")
        self.assertEqual(deck_check.pdf_pages(printer, pdf_bytes([(960, 540), (960, 540)])), [(960.0, 540.0)] * 2)
        self.assertEqual(deck_check.pdf_pages(printer, pdf_bytes([(960, 540)] * 3, inherit=True)), [(960.0, 540.0)] * 3)

    def test_d21_page_count(self):
        code, out = run("deck_check.py", self.pdf([(960, 540)] * 2), "--slides", "3")
        self.assertIn("D21", rules(out, "FAIL"), out)
        html = self.write("deck.html", good_deck())
        code, out = run("deck_check.py", html, self.pdf([(960, 540)] * 6))
        self.assertNotIn("D21", rules(out), out)
        self.assertNotIn("D22", rules(out), out)

    def test_d22_not_16_9(self):
        code, out = run("deck_check.py", self.pdf([(960, 540), (595, 842)]), "--slides", "2")
        self.assertEqual(code, 1, out)
        self.assertIn("D22", rules(out, "FAIL"), out)
        self.assertIn("page(s) 2 not 16:9", out)


class Contract(Tmp):
    def test_json_and_out(self):
        path = self.write("deck.html", read(TEMPLATE))
        report = os.path.join(self.tmp, "full.txt")
        code, out = run("deck_check.py", path, "--json", "--limit", "2")
        data = json.loads(out)
        self.assertEqual((code, data["result"], data["fail"], data["truncated"]), (1, "FAIL", 6, True))
        self.assertIn("next", data)
        code, out = run("deck_check.py", path, "--out", report, "--limit", "1")
        self.assertIn("full report: %s" % report, out)
        self.assertEqual(read(report).count("FAIL D09"), 6)

    def test_usage_errors(self):
        self.assertEqual(run("deck_check.py", os.path.join(self.tmp, "none.html"))[0], 2)
        a, b = self.write("a.html", good_deck()), self.write("b.html", good_deck())
        self.assertEqual(run("deck_check.py", a, b)[0], 2)
        self.assertEqual(run("deck_pdf.py", "https://example.org/deck.html")[0], 2)

    def test_print_skill_found_under_new_name_or_missing(self):
        for skill_names, expect in ((("deck", "print"), 0), (("deck",), 2)):
            root = os.path.join(self.tmp, "-".join(skill_names), "skills")
            shutil.copytree(SKILL, os.path.join(root, "deck"))
            if "print" in skill_names:
                shutil.copytree(os.path.join(PLUGIN, "skills", "print"), os.path.join(root, "print"))
            proc = subprocess.run([sys.executable, "-I", "-B", os.path.join(root, "deck", "scripts", "deck_check.py"),
                                   self.write("deck.html", good_deck())], stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                                  env=ENV, timeout=120)
            self.assertEqual(proc.returncode, expect, proc.stdout.decode("utf-8", "replace"))

    def test_d04_stops_before_any_browser(self):
        path = self.write("deck.html", good_deck().replace("</body>", "<script>x()</script></body>"))
        code, out = run("deck_pdf.py", path, "--browser", os.path.join(self.tmp, "missing.exe"))
        self.assertEqual(code, 4, out)
        self.assertFalse(os.path.exists(os.path.join(self.tmp, "deck.pdf")))

    def test_exit_3_no_browser(self):
        code, out = run("deck_pdf.py", self.write("deck.html", good_deck()), "--browser", os.path.join(self.tmp, "missing.exe"))
        self.assertEqual(code, 3, out)
        self.assertIn("Nothing was written", out)

    def test_exit_3_browser_prints_nothing(self):
        # the Python interpreter is a real program that prints no DOM and no PDF: it stands for a blocked browser
        code, out = run("deck_pdf.py", self.write("deck.html", good_deck()), "--browser", sys.executable, "--timeout", "60")
        self.assertEqual(code, 3, out)
        self.assertFalse(os.path.exists(os.path.join(self.tmp, "deck.pdf")))


@unittest.skipIf(SKIP_BROWSER, "DECK_SKIP_BROWSER=1 or REPORT_SKIP_BROWSER=1 set")
@unittest.skipUnless(deck_check.load_print_module("html_to_pdf").find_browser(), "no Edge, Chrome or Chromium on this machine")
class Print(Tmp):
    def test_good_deck_prints_one_page_per_slide(self):
        path = self.write("deck.html", good_deck())
        code, out = run("deck_pdf.py", path)
        self.assertEqual(code, 0, out)
        pdf = os.path.join(self.tmp, "deck.pdf")
        with open(pdf, "rb") as handle:
            pages = deck_check.pdf_pages(deck_check.load_print_module("report_check"), handle.read())
        self.assertEqual(len(pages), 6)
        self.assertTrue(all(abs(w / h - 16 / 9) < 0.01 for w, h in pages), pages)
        code, out = run("deck_pdf.py", path)
        self.assertEqual(code, 2, out)       # an existing PDF is kept without --force

    def test_overflow_is_found_and_pdf_kept(self):
        many = "".join("<li>Bullet %d with a long sentence that keeps going so that it wraps twice</li>" % i for i in range(14))
        path = self.write("deck.html", good_deck().replace("<ul><li>Fast</li><li>Cheap</li></ul>", "<ul>%s</ul>" % many, 1))
        code, out = run("deck_pdf.py", path)
        self.assertEqual(code, 1, out)
        self.assertRegex(out, r"FAIL D20 deck\.html slide 4: content does not fit the slide \(\d+ px too tall")
        self.assertTrue(os.path.isfile(os.path.join(self.tmp, "deck.pdf")))

    def test_tall_slide_gives_extra_pages(self):
        path = self.write("deck.html", good_deck().replace("height: 720px; overflow: hidden;", "height: 1000px; overflow: hidden;"))
        code, out = run("deck_pdf.py", path)
        self.assertEqual(code, 1, out)
        self.assertTrue({"D20", "D21"} <= rules(out, "FAIL"), out)

    def test_dry_run_writes_nothing(self):
        code, out = run("deck_pdf.py", self.write("deck.html", good_deck()), "--dry-run")
        self.assertEqual(code, 0, out)
        self.assertIn("DRY RUN OK", out)
        self.assertFalse(os.path.exists(os.path.join(self.tmp, "deck.pdf")))


if __name__ == "__main__":
    unittest.main(verbosity=1)
