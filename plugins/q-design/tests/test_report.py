"""Tests of the report skill: structure, tokens, report_check.py, svg_chart.py, html_to_pdf.py. Standard library only.

Run from the repository root:  python -B plugins/q-design/tests/test_report.py
The PDF export tests need Edge, Chrome or Chromium; without one they are skipped with the reason printed.
Set REPORT_SKIP_BROWSER=1 to skip them on purpose.
"""
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import unittest
import xml.dom.minidom
import zlib

HERE = os.path.dirname(os.path.abspath(__file__))
PLUGIN = os.path.dirname(HERE)
SKILL = os.path.join(PLUGIN, "skills", "print")
WEB = os.path.join(PLUGIN, "skills", "web")
SCRIPTS = os.path.join(SKILL, "scripts")
TEMPLATES = os.path.join(SKILL, "templates")
TOKENS = os.path.join(SKILL, "tokens", "report-tokens.json")
sys.path.insert(0, SCRIPTS)
import html_to_pdf  # noqa: E402
import report_check  # noqa: E402

ENV = dict(os.environ, PYTHONIOENCODING="utf-8", PYTHONUTF8="1")


def read(path):
    with open(path, encoding="utf-8") as handle:
        return handle.read()


def run(script, *args, cwd=None):
    proc = subprocess.run([sys.executable, "-I", "-B", os.path.join(SCRIPTS, script)] + list(args),
                          stdout=subprocess.PIPE, stderr=subprocess.STDOUT, cwd=cwd, env=ENV)
    return proc.returncode, proc.stdout.decode("utf-8", "replace")


GOOD = """<!doctype html><html lang="en"><head><meta charset="utf-8"><title>T</title>
<meta name="report-type" content="status"><meta name="report-date" content="2026-01-15">
<style>@page{size:A4} tr{break-inside:avoid} body{font-family:"Segoe UI",sans-serif}</style></head><body>
<h1>A</h1><h2>B</h2><h3>C</h3>
<table><caption>Table 1</caption><thead><tr><th>Name</th><th class="num">Value</th></tr></thead>
<tbody><tr><td>a</td><td class="num">1.5</td></tr><tr><td>b</td><td class="num">22</td></tr></tbody></table>
<figure><svg role="img"><title>Chart</title></svg><figcaption>Figure 1</figcaption></figure>
<img src="local.png" alt="x"><a href="https://example.org/">link</a>
<p data-part="summary">S</p><p data-part="progress">P</p><p data-part="risks">R</p><p data-part="next">N</p>
</body></html>"""


class Tmp(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.mkdtemp(prefix="report-test-")

    def tearDown(self):
        shutil.rmtree(self.tmp, ignore_errors=True)

    def write(self, name, text, encoding="utf-8"):
        path = os.path.join(self.tmp, name)
        with open(path, "w", encoding=encoding, newline="") as handle:
            handle.write(text)
        return path

    def check(self, path, *extra):
        return run("report_check.py", path, *extra)


class StructureTests(unittest.TestCase):
    def test_frontmatter(self):
        text = read(os.path.join(SKILL, "SKILL.md"))
        match = re.match(r'^---\nname: ([a-z0-9-]+)\ndescription: "(.*)"\nargument-hint: "(.*)"\nallowed-tools: (.*)\n---\n', text)
        self.assertIsNotNone(match, "frontmatter shape")
        self.assertEqual(match.group(4), "Bash(q design report-check *)", "only the read-only command")
        self.assertEqual(match.group(1), "print")
        parts = match.group(2).split(" | ")
        self.assertEqual(len(parts), 3, "Vietnamese | English | Japanese keywords")
        self.assertLessEqual(len(parts[0]), 230)
        self.assertLessEqual(len(parts[1]), 230)
        self.assertLessEqual(len(parts[2]), 60)
        self.assertLessEqual(len(match.group(2)), 500, "description target")

    def test_body_and_reference_budgets(self):
        body = read(os.path.join(SKILL, "SKILL.md"))
        self.assertLessEqual(len(body.splitlines()), 150)
        self.assertLessEqual(len(body.encode("utf-8")), 6144)
        refs = os.path.join(SKILL, "references")
        for name in os.listdir(refs):
            path = os.path.join(refs, name)
            self.assertTrue(os.path.isfile(path), "references stay one level deep: %s" % name)
            self.assertLessEqual(os.path.getsize(path), 8192, name)

    def test_common_paths_fit_24kb(self):
        paths = {
            "pdf": ["report-structure.md", "print-layout.md", "tables-numbers.md"],
            "chart": ["charts.md", "tables-numbers.md"],
            "check": ["quality-gates.md"],
        }
        for name, files in paths.items():
            size = os.path.getsize(os.path.join(SKILL, "SKILL.md")) + sum(
                os.path.getsize(os.path.join(SKILL, "references", f)) for f in files)
            self.assertLessEqual(size, 24576, name)

    def test_links_in_skill_resolve(self):
        body = read(os.path.join(SKILL, "SKILL.md"))
        links = re.findall(r"\]\(([^)#]+)\)", body)
        self.assertTrue(links)
        for link in links:
            self.assertTrue(os.path.isfile(os.path.join(SKILL, link)), link)

    def test_scripts_use_no_network_modules(self):
        for name in os.listdir(SCRIPTS):
            if name.endswith(".py"):
                text = read(os.path.join(SCRIPTS, name))
                self.assertNotRegex(text, r"^\s*(import|from)\s+(urllib|http|socket|ssl|ftplib|requests)\b",
                                    name)

    def test_templates_have_no_external_reference(self):
        for name in os.listdir(TEMPLATES):
            text = read(os.path.join(TEMPLATES, name))
            self.assertNotRegex(text, r"""(src|href)\s*=\s*["']?(https?:)?//""", name)
            self.assertNotIn("<script", text, name)


class TokenTests(unittest.TestCase):
    def setUp(self):
        self.tokens = json.loads(read(TOKENS))

    def test_colours_equal_web_light_palette(self):
        light = json.loads(read(os.path.join(WEB, "tokens", "light.json")))["tokens"]
        for role, web_role in self.tokens["fromWeb"].items():
            self.assertEqual(self.tokens["color"][role].lower(), light[web_role].lower(), role)

    def test_templates_use_token_values(self):
        for name in ("report.html", "one-page.html"):
            css = read(os.path.join(TEMPLATES, name))
            found = dict(re.findall(r"--(color|size|font)-([\w-]+):\s*([^;]+);", css) and
                         [("%s-%s" % (g, k), v.strip()) for g, k, v in re.findall(r"--(color|size|font)-([\w-]+):\s*([^;]+);", css)])
            self.assertTrue(found, name)
            for key, value in found.items():
                group, _, token = key.partition("-")
                self.assertEqual(value, self.tokens[group][token], "%s %s" % (name, key))
            page = self.tokens["page"]
            if name == "report.html":
                self.assertIn("margin: %s %s %s %s" % (page["margin-top"], page["margin-right"], page["margin-bottom"],
                                                      page["margin-left"]), css)

    def test_language_font_rules_leave_code_and_charts_alone(self):
        """:lang() without a tag matches every element: a font there overrides code and the font attribute of an inlined SVG."""
        for path in (os.path.join(TEMPLATES, "report.html"), os.path.join(TEMPLATES, "one-page.html"),
                     os.path.join(PLUGIN, "skills", "deck", "templates", "deck.html")):
            css = re.sub(r"/\*.*?\*/", "", read(path).split("<style>")[1].split("</style>")[0], flags=re.S)
            for selectors, body in re.findall(r"([^{}]+)\{([^{}]*)\}", css):
                if "font-family" in body:
                    for selector in selectors.split(","):
                        self.assertNotRegex(selector.strip(), r"^(\*|:lang\()", path)
            self.assertIn('[lang|="ja"], body:lang(ja) { font-family: var(--font-ja); }', css, path)
            self.assertRegex(css, r"pre, code, kbd, samp, pre\[lang\], code\[lang\] \{ font-family: [^;]*mono[^;]*, var\(--font-ja\);")
            self.assertRegex(css, r"figure svg, figure img \{[^}]*max-width: 100%", path)

    def test_print_contrast_with_the_web_gate(self):
        colour = self.tokens["color"]
        data = {"name": "report print tokens", "modes": {"print": colour}, "checks": []}
        text_pairs = [("text", "paper"), ("text-muted", "paper"), ("text", "table-head"), ("accent", "paper"),
                      ("positive", "paper"), ("warning", "paper"), ("danger", "paper")]
        for fg, bg in text_pairs:
            data["checks"].append({"id": fg + "-on-" + bg, "foreground": fg, "background": bg, "minimum": 4.5})
        for k in ("chart-1", "chart-2", "chart-3", "chart-4", "chart-other", "rule-strong"):
            data["checks"].append({"id": k + "-graphic", "foreground": k, "background": "paper", "minimum": 3.0})
        tmp = tempfile.mkdtemp(prefix="report-contrast-")
        try:
            path = os.path.join(tmp, "pairs.json")
            with open(path, "w", encoding="utf-8") as handle:
                json.dump(data, handle)
            proc = subprocess.run([sys.executable, "-I", "-B", os.path.join(WEB, "scripts", "contrast_gate.py"), path],
                                  stdout=subprocess.PIPE, stderr=subprocess.STDOUT, env=ENV)
            out = proc.stdout.decode("utf-8", "replace")
            self.assertEqual(proc.returncode, 0, out[-400:])
            self.assertEqual(json.loads(out)["status"], "PASS")
        finally:
            shutil.rmtree(tmp, ignore_errors=True)


class HtmlCheckTests(Tmp):
    def assertRule(self, html, level, rule, code=None):
        out = self.check(self.write("t.html", html))
        self.assertIn("%s %s " % (level, rule), out[1], out[1])
        if code is not None:
            self.assertEqual(out[0], code, out[1])
        return out

    def test_templates_are_clean(self):
        for name in ("report.html", "one-page.html"):
            code, out = self.check(os.path.join(TEMPLATES, name))
            self.assertEqual(code, 0, out)
            self.assertIn(": 0 FAIL, 0 CHECK", out)

    def test_good_minimal_is_clean(self):
        code, out = self.check(self.write("t.html", GOOD))
        self.assertEqual(code, 0, out)
        self.assertIn(": 0 FAIL, 0 CHECK", out)

    def test_h01_lang(self):
        self.assertRule(GOOD.replace('<html lang="en">', "<html>"), "FAIL", "H01", 1)

    def test_h02_title(self):
        self.assertRule(GOOD.replace("<title>T</title>", ""), "FAIL", "H02", 1)

    def test_h02_svg_title_is_not_the_document_title(self):
        self.assertRule(GOOD.replace("<title>T</title>", ""), "FAIL", "H02", 1)
        code, out = self.check(self.write("t.html", GOOD))
        self.assertNotIn("H02", out)

    def test_h03_skipped_level(self):
        self.assertRule(GOOD.replace("<h3>C</h3>", "<h4>C</h4>"), "FAIL", "H03", 1)
        self.assertRule(GOOD.replace("<h2>B</h2>", "<h1>B</h1><h2>B2</h2>"), "CHECK", "H03", 0)

    def test_h04_table_header(self):
        html = GOOD.replace("<thead><tr><th>Name</th><th class=\"num\">Value</th></tr></thead>", "")
        self.assertRule(html, "FAIL", "H04", 1)

    def test_h05_merged_cells(self):
        self.assertRule(GOOD.replace("<td>a</td>", '<td colspan="2">a</td>'), "FAIL", "H05", 1)
        self.assertRule(GOOD.replace("<th>Name</th>", '<th colspan="2">Name</th>'), "CHECK", "H05", 0)

    def test_h06_text_alternative(self):
        self.assertRule(GOOD.replace(' alt="x"', ""), "FAIL", "H06", 1)
        self.assertRule(GOOD.replace("<title>Chart</title>", ""), "FAIL", "H06", 1)
        code, out = self.check(self.write("t.html", GOOD.replace("<svg role=\"img\"><title>Chart</title>",
                                                                  '<svg role="img" aria-label="Chart">')))
        self.assertNotIn("H06", out)

    def test_h07_captions(self):
        self.assertRule(GOOD.replace("<figcaption>Figure 1</figcaption>", ""), "CHECK", "H07", 0)
        self.assertRule(GOOD.replace("<caption>Table 1</caption>", ""), "CHECK", "H07", 0)

    def test_h08_network(self):
        self.assertRule(GOOD.replace("</head>", '<link rel="stylesheet" href="https://cdn.example/x.css"></head>'),
                        "FAIL", "H08", 1)
        self.assertRule(GOOD.replace('src="local.png"', 'src="//cdn.example/a.png"'), "FAIL", "H08", 1)
        self.assertRule(GOOD.replace("@page{size:A4}", "@page{size:A4} @import 'https://fonts.example/f.css';"),
                        "FAIL", "H08", 1)
        self.assertRule(GOOD.replace("@page{size:A4}", "@page{size:A4} body{background:url(http://x.example/b.png)}"),
                        "FAIL", "H08", 1)
        code, out = self.check(self.write("t.html", GOOD))
        self.assertNotIn("H08", out, "a link the reader may click is not a loaded resource")

    def test_h08_meta_refresh(self):
        self.assertRule(GOOD.replace("</head>", '<meta http-equiv="Refresh" content="0; url=https://x.example/">'
                                                "</head>"), "FAIL", "H08", 1)

    def test_h08_every_srcset_item(self):
        self.assertRule(GOOD.replace('src="local.png"', 'src="local.png" srcset="local.png 1x, https://x.example/b.png 2x"'),
                        "FAIL", "H08", 1)
        local = GOOD.replace('src="local.png"', 'src="local.png" srcset="data:image/png;base64,AA,BB 1x, big.png 2x"')
        self.assertNotIn("H08", self.check(self.write("t.html", local))[1])

    def test_h08_unc_path(self):
        self.assertRule(GOOD.replace('src="local.png"', 'src="\\\\fileserver\\share\\a.png"'), "FAIL", "H08", 1)
        self.assertRule(GOOD.replace('src="local.png"', 'src="file://fileserver/share/a.png"'), "FAIL", "H08", 1)
        self.assertRule(GOOD.replace("@page{size:A4}", "@page{size:A4} body{background:url(\\\\fs\\s\\b.png)}"),
                        "FAIL", "H08", 1)

    def test_h08_svg_xlink_href(self):
        self.assertRule(GOOD.replace("<title>Chart</title>",
                                     '<title>Chart</title><image xlink:href="https://x.example/i.png"/>'), "FAIL", "H08", 1)

    def test_h08_css_image_set(self):
        self.assertRule(GOOD.replace("@page{size:A4}",
                                     '@page{size:A4} h1{background-image:image-set("https://x.example/a.png" 1x)}'),
                        "FAIL", "H08", 1)

    def test_h08_relative_references_pass(self):
        html = GOOD.replace('src="local.png"', 'src="file:///C:/r/a.png"').replace(
            "@page{size:A4}", '@page{size:A4} h1{background:url("img/a.png")} h2::before{content:"//"}')
        code, out = self.check(self.write("t.html", html))
        self.assertNotIn("H08", out)

    def test_is_network(self):
        for url in ("https://a.example/x", "HTTP://a", "//a.example/x", "\\\\host\\share\\x", "ftp://a/x",
                    "file://host/share/x", "file:////host/share", " \thttps://a", "ht\ntps://a", "ws://a"):
            self.assertTrue(report_check.is_network(url), url)
        for url in ("a.png", "img/a.png", "/abs/a.png", "file:///C:/a.png", "file://localhost/C:/a.png", "C:/a.png",
                    "data:image/png;base64,AA", "#id", "mailto:someone", "javascript:void(0)"):
            self.assertFalse(report_check.is_network(url), url)

    def test_h09_page_rules(self):
        self.assertRule(GOOD.replace("@page{size:A4}", ""), "FAIL", "H09", 1)
        self.assertRule(GOOD.replace("tr{break-inside:avoid}", ""), "CHECK", "H09", 0)
        self.assertRule(GOOD.replace("@page{size:A4}", "/* @page{size:A4} */"), "FAIL", "H09", 1)

    def test_h10_generic_font(self):
        self.assertRule(GOOD.replace('"Segoe UI",sans-serif', '"Segoe UI"'), "CHECK", "H10", 0)

    def test_h11_numeric_alignment(self):
        self.assertRule(GOOD.replace('<td class="num">1.5</td>', "<td>1.5</td>"), "CHECK", "H11", 0)
        html = GOOD.replace('<td class="num">1.5</td>', '<td style="text-align: right">1.5</td>')
        code, out = self.check(self.write("t.html", html))
        self.assertNotIn("H11", out)

    def test_h12_script_and_embedded_documents(self):
        for html in (GOOD.replace("</body>", "<script>1</script></body>"),
                     GOOD.replace("<body>", '<body onload="x()">'),
                     GOOD.replace('href="https://example.org/"', 'href="javascript:x()"'),
                     GOOD.replace("</body>", '<iframe src="other.html"></iframe></body>'),
                     GOOD.replace("</body>", '<object data="chart.svg"></object></body>'),
                     GOOD.replace("</body>", '<embed src="chart.svg"></body>')):
            self.assertRule(html, "FAIL", "H12", 1)

    def test_usage_errors(self):
        self.assertEqual(self.check(os.path.join(self.tmp, "missing.html"))[0], 2)
        self.assertEqual(self.check(self.write("t.docx", "x"))[0], 2)


def make_pdf(objects, header=b"%PDF-1.7\n"):
    out = [header]
    for num, body in objects:
        out.append(b"%d 0 obj\n" % num + body + b"\nendobj\n")
    out.append(b"trailer\n<< /Root 1 0 R >>\n%%EOF\n")
    return b"".join(out)


def flate(data):
    raw = zlib.compress(data)
    return b"<< /Length %d /Filter /FlateDecode >>\nstream\n" % len(raw) + raw + b"\nendstream"


def base_pdf(lang=True, font="embedded", content=b"BT /F1 10 Tf <00410042> Tj ET", title=True, tagged=True):
    catalog = b"<< /Type /Catalog /Pages 2 0 R" + (b" /Lang (en)" if lang else b"") + \
              (b" /StructTreeRoot 9 0 R" if tagged else b"") + b" >>"
    if font == "embedded":
        fonts = [(5, b"<< /Type /Font /Subtype /TrueType /BaseFont /AAAAAA+Sans /FontDescriptor 6 0 R >>"),
                 (6, b"<< /Type /FontDescriptor /FontName /AAAAAA+Sans /FontFile2 7 0 R >>"),
                 (7, flate(b"fontdata"))]
    elif font == "missing":
        fonts = [(5, b"<< /Type /Font /Subtype /TrueType /BaseFont /Sans /FontDescriptor 6 0 R >>"),
                 (6, b"<< /Type /FontDescriptor /FontName /Sans >>")]
    else:
        fonts = [(5, b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>")]
    objs = [(1, catalog), (2, b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>"),
            (3, b"<< /Type /Page /Parent 2 0 R /Resources << /Font << /F1 5 0 R >> >> /Contents 4 0 R >>"),
            (4, flate(content))] + fonts
    if title:
        objs.append((8, b"<< /Title (Report) /Producer (test) >>"))
    if tagged:
        objs.append((9, b"<< /Type /StructTreeRoot >>"))
    return make_pdf(objs)


class FrameAndClassTests(Tmp):
    """2.4.0 (#6, #11, #2): meta block and fixed parts (H13), status symbols (H14), closed class set (H15),
    inline styles (H16), tier-2 waivers (H17)."""

    def assertRule(self, html, level, rule, code=None):
        out = self.check(self.write("t.html", html))
        self.assertIn("%s %s " % (level, rule), out[1], out[1])
        if code is not None:
            self.assertEqual(out[0], code, out[1])
        return out

    def test_template_classes_equal_the_closed_set(self):
        used = set()
        for name in ("report.html", "one-page.html"):
            with open(os.path.join(TEMPLATES, name), encoding="utf-8") as handle:
                text = handle.read()
            for value in re.findall(r'class="([^"]*)"', text):
                used.update(value.split())
            style = text.split("<style>", 1)[1].split("</style>", 1)[0]
            used.update(re.findall(r"(?<![\w-])\.([a-z][a-z0-9-]*)(?=[^{}]*\{)", style))
        self.assertEqual(used, set(report_check.REPORT_CLASSES))

    def test_templates_declare_type_and_parts(self):
        for name, kind in (("report.html", "technical"), ("one-page.html", "one-page")):
            with open(os.path.join(TEMPLATES, name), encoding="utf-8") as handle:
                scan = report_check.scan_html(handle.read())
            self.assertEqual(scan.metas.get("report-type"), kind)
            found = [part for _, part in scan.parts]
            self.assertEqual([p for p in found if p in report_check.REPORT_PARTS[kind]],
                             list(report_check.REPORT_PARTS[kind]), name)

    def test_h13_meta_block(self):
        self.assertRule(GOOD.replace('<meta name="report-type" content="status">', ""), "CHECK", "H13", 0)
        self.assertRule(GOOD.replace('content="status"', 'content="weekly"'), "FAIL", "H13", 1)
        self.assertRule(GOOD.replace('content="2026-01-15"', 'content="15/01/2026"'), "FAIL", "H13", 1)
        self.assertRule(GOOD.replace('<meta name="report-date" content="2026-01-15">', ""), "FAIL", "H13", 1)

    def test_h13_parts_missing_or_out_of_order(self):
        self.assertRule(GOOD.replace('<p data-part="risks">R</p>', ""), "FAIL", "H13", 1)
        out = self.assertRule(GOOD.replace('<p data-part="progress">P</p><p data-part="risks">R</p>',
                                           '<p data-part="risks">R</p><p data-part="progress">P</p>'), "FAIL", "H13", 1)
        self.assertIn("out of order", out[1])
        code, out = self.check(self.write("t.html", GOOD.replace('<p data-part="risks">',
                                                                 '<p data-part="extra">X</p><p data-part="risks">')))
        self.assertEqual(code, 0, out)

    def test_h14_symbol_needs_a_word(self):
        self.assertRule(GOOD.replace("<td>a</td>", "<td>✓</td>"), "FAIL", "H14", 1)
        self.assertRule(GOOD.replace("<td>a</td>", '<td><span class="status">●</span></td>'), "FAIL", "H14", 1)
        self.assertRule(GOOD.replace("</body>", '<p><span class="status">⚠️</span></p></body>'), "FAIL", "H14", 1)
        for cell in ("<td>✓ Done</td>", '<td><span class="status">● On plan</span></td>', "<td>a</td>"):
            code, out = self.check(self.write("t.html", GOOD.replace("<td>a</td>", cell)))
            self.assertNotIn("H14", out)

    def test_h15_closed_class_set(self):
        out = self.assertRule(GOOD.replace("<td>a</td>", '<td class="hot big">a</td>'), "FAIL", "H15", 1)
        self.assertIn("'big'", out[1])
        self.assertIn("'hot'", out[1])
        html = GOOD.replace('<svg role="img">', '<svg role="img" class="chart"><g class="bar"></g>')
        self.assertEqual(self.check(self.write("t.html", html))[0], 0)

    def test_h16_inline_style_and_extra_style_block(self):
        self.assertRule(GOOD.replace("<td>a</td>", '<td style="color:red">a</td>'), "FAIL", "H16", 1)
        self.assertRule(GOOD.replace("</head>", "<style>p{color:red}</style></head>"), "FAIL", "H16", 1)
        html = GOOD.replace('<svg role="img">', '<svg role="img"><style>.a{fill:#000}</style><rect style="fill:#fff"/>')
        self.assertEqual(self.check(self.write("t.html", html))[0], 0)

    def test_tier2_waiver_with_reason(self):
        waive = '<meta name="report-check-waive" content="H15: company template keeps its own classes">'
        html = GOOD.replace("<td>a</td>", '<td class="hot">a</td>').replace("</head>", waive + "</head>")
        code, out = self.check(self.write("t.html", html))
        self.assertEqual(code, 0, out)
        self.assertIn("WAIVED H15 ", out)
        self.assertIn("1 WAIVED", out)

    def test_h17_waiver_misuse(self):
        for content in ("H15: ok", "H08: needed for the logo", "H99: something long enough"):
            waive = '<meta name="report-check-waive" content="%s">' % content
            html = GOOD.replace("<td>a</td>", '<td class="hot">a</td>').replace("</head>", waive + "</head>")
            out = self.assertRule(html, "FAIL", "H17", 1)
            self.assertIn("FAIL H15 ", out[1])

    def test_tier1_rules_are_never_waived(self):
        waive = '<meta name="report-check-waive" content="H12: the page needs a script">'
        html = GOOD.replace("</body>", "<script>1</script></body>").replace("</head>", waive + "</head>")
        out = self.assertRule(html, "FAIL", "H12", 1)
        self.assertIn("FAIL H17 ", out[1])


class PdfCheckTests(Tmp):
    def pdf(self, data):
        path = os.path.join(self.tmp, "t.pdf")
        with open(path, "wb") as handle:
            handle.write(data)
        return self.check(path)

    def test_clean_minimal_pdf(self):
        code, out = self.pdf(base_pdf())
        self.assertEqual(code, 0, out)
        self.assertIn(": 0 FAIL, 0 CHECK", out)
        self.assertIn("1 page(s)", out)

    def test_p01_not_a_pdf(self):
        code, out = self.pdf(b"<html></html>")
        self.assertEqual(code, 1)
        self.assertIn("FAIL P01", out)

    def test_p02_pages(self):
        code, out = self.pdf(base_pdf().replace(b"/Type /Page /Parent", b"/Type /Pagx /Parent"))
        self.assertIn("FAIL P02", out)
        path = os.path.join(self.tmp, "p.pdf")
        with open(path, "wb") as handle:
            handle.write(base_pdf())
        code, out = self.check(path, "--pages", "2")
        self.assertIn("CHECK P02", out)

    def test_p03_p04_p06_metadata(self):
        code, out = self.pdf(base_pdf(lang=False, title=False, tagged=False))
        self.assertEqual(code, 0, out)
        for rule in ("P03", "P04", "P06"):
            self.assertIn("CHECK " + rule, out)

    def test_p05_fonts(self):
        code, out = self.pdf(base_pdf(font="missing"))
        self.assertEqual(code, 1, out)
        self.assertIn("FAIL P05", out)
        code, out = self.pdf(base_pdf(font="standard"))
        self.assertIn("CHECK P05", out)
        self.assertNotIn("FAIL P05", out)

    def test_p07_missing_glyph(self):
        code, out = self.pdf(base_pdf(content=b"BT /F1 10 Tf [<00410000> -20 <0042>] TJ ET"))
        self.assertEqual(code, 1, out)
        self.assertIn("FAIL P07", out)
        self.assertIn("1 character", out)

    def test_object_stream_is_read(self):
        inner = b"<< /Type /Catalog /Pages 2 0 R /Lang (vi) /StructTreeRoot 9 0 R >>"
        head = b"1 0 "
        objstm = flate(head + inner).replace(b"<< /Length", b"<< /Type /ObjStm /N 1 /First %d /Length" % len(head))
        data = base_pdf().replace(b"1 0 obj\n<< /Type /Catalog /Pages 2 0 R /Lang (en) /StructTreeRoot 9 0 R >>\nendobj\n", b"")
        data = data.replace(b"trailer", b"10 0 obj\n" + objstm + b"\nendobj\ntrailer")
        code, out = self.pdf(data)
        self.assertNotIn("P03", out, out)


class ChartTests(Tmp):
    CSV = "Month,Design,Test\nJan,42,35\nFeb,38.5,52.5\nMar,40,61\n"

    def chart(self, *args, csv_text=None, name="c.svg", encoding="utf-8"):
        data = self.write("d.csv", csv_text if csv_text is not None else self.CSV, encoding=encoding)
        out = os.path.join(self.tmp, name)
        code, text = run("svg_chart.py", "--data", data, "--out", out, *args)
        return code, text, out

    def svg(self, path):
        doc = xml.dom.minidom.parse(path)
        return doc, read(path)

    def test_three_types_valid_svg(self):
        for kind in ("bar", "line", "stacked"):
            code, text, out = self.chart("--type", kind, "--x", "Month", "--y", "Design,Test", "--title", "Message",
                                         name=kind + ".svg")
            self.assertEqual(code, 0, text)
            doc, raw = self.svg(out)
            root = doc.documentElement
            self.assertEqual(root.getAttribute("role"), "img")
            self.assertEqual(doc.getElementsByTagName("title")[0].firstChild.data, "Message")
            self.assertIn("Test: Jan 35, Feb 52.5, Mar 61", doc.getElementsByTagName("desc")[0].firstChild.data)
            self.assertIn("Source: d.csv", raw)

    def test_axis_reaches_stacked_total(self):
        code, text, out = self.chart("--type", "stacked", "--x", "Month", "--y", "Design,Test", "--title", "M")
        self.assertEqual(code, 0, text)
        ticks = [float(t) for t in re.findall(r'text-anchor="end"[^>]*>([\d.]+)<', read(out))]
        self.assertGreaterEqual(max(ticks), 101)
        self.assertEqual(min(ticks), 0)

    def test_bar_starts_at_zero_and_labels(self):
        code, text, out = self.chart("--type", "bar", "--x", "Month", "--y", "Test", "--title", "M")
        raw = read(out)
        ticks = [float(t) for t in re.findall(r'text-anchor="end"[^>]*>([\d.]+)<', raw)]
        self.assertEqual(min(ticks), 0)
        for value in ("35", "52.5", "61"):
            self.assertRegex(raw, r'text-anchor="middle"[^>]*>%s<' % re.escape(value))

    def test_legend_only_with_several_bar_series(self):
        code, text, out = self.chart("--type", "bar", "--x", "Month", "--y", "Design,Test", "--title", "M")
        self.assertRegex(read(out), r">Design</text>")
        code, text, out = self.chart("--type", "bar", "--x", "Month", "--y", "Test", "--title", "M", name="one.svg")
        self.assertNotRegex(read(out), r">Test</text>")

    def test_line_series_differ_by_dash(self):
        code, text, out = self.chart("--type", "line", "--x", "Month", "--y", "Design,Test", "--title", "M")
        self.assertIn("stroke-dasharray", read(out))

    def test_source_and_unit(self):
        code, text, out = self.chart("--type", "bar", "--x", "Month", "--y", "Test", "--title", "M",
                                     "--source", "Table 1, report", "--unit", "hours")
        raw = read(out)
        self.assertIn("Table 1, report", raw)
        self.assertIn("Unit: hours", raw)

    def test_empty_cell_stops_with_line(self):
        code, text, out = self.chart("--type", "bar", "--x", "Month", "--y", "Test", "--title", "M",
                                     csv_text="Month,Test\nJan,1\n\nFeb,\n")
        self.assertEqual(code, 1)
        self.assertIn("line 4", text)
        self.assertFalse(os.path.exists(out))

    def test_allow_gaps_notes_them(self):
        code, text, out = self.chart("--type", "line", "--x", "Month", "--y", "Test", "--title", "M", "--allow-gaps",
                                     csv_text="Month,Test\nJan,1\nFeb,\nMar,3\n")
        self.assertEqual(code, 0, text)
        self.assertIn("empty cells not drawn (1)", read(out))

    def test_strict_numbers(self):
        for cell in ("1_000", "1 000", "0x10", "1e", "--1"):
            code, text, out = self.chart("--type", "bar", "--x", "Month", "--y", "Test", "--title", "M",
                                         csv_text="Month,Test\nJan,%s\n" % cell)
            self.assertEqual(code, 1, cell)
            self.assertIn("line 2", text)
            self.assertFalse(os.path.exists(out))

    def test_labels_show_the_cell_text(self):
        code, text, out = self.chart("--type", "bar", "--x", "Month", "--y", "Test", "--title", "M",
                                     csv_text="Month,Test\nJan,12345678901.5\nFeb,0.1234567891234\nMar,+7\n")
        self.assertEqual(code, 0, text)
        raw = read(out)
        self.assertIn("Jan 12345678901.5, Feb 0.1234567891234, Mar +7", raw)
        self.assertIn(">12345678901.5<", raw)
        self.assertNotIn("e+", raw)

    def test_duplicate_column_name_stops(self):
        code, text, out = self.chart("--type", "bar", "--x", "x", "--y", "y", "--title", "M", csv_text="x,y,y\na,1,2\n")
        self.assertEqual(code, 1, text)
        self.assertIn("appears 2 times", text)
        self.assertEqual(self.chart("--type", "bar", "--x", "Month", "--y", "Test,Test", "--title", "M")[0], 1)

    def test_all_cells_empty(self):
        code, text, out = self.chart("--type", "line", "--x", "Month", "--y", "Test", "--title", "M", "--allow-gaps",
                                     csv_text="Month,Test\nJan,\nFeb,\n")
        self.assertEqual(code, 1, text)
        self.assertIn("no values to draw", text)

    def test_numbers_are_not_guessed(self):
        code, text, out = self.chart("--type", "bar", "--x", "Month", "--y", "Test", "--title", "M",
                                     csv_text='Month,Test\nJan,"1,234"\n')
        self.assertEqual(code, 1)
        self.assertIn("not a number", text)
        code, text, out = self.chart("--type", "bar", "--x", "Month", "--y", "Test", "--title", "M",
                                     "--decimal-comma", csv_text='Month,Test\nJan,"12,5"\nFeb,3\n')
        self.assertEqual(code, 0, text)
        self.assertIn("Jan 12,5", read(out))

    def test_input_errors(self):
        self.assertEqual(self.chart("--type", "bar", "--x", "Month", "--y", "Nope", "--title", "M")[0], 1)
        many = "x," + ",".join("s%d" % i for i in range(7)) + "\na," + ",".join("1" for _ in range(7)) + "\n"
        self.assertEqual(self.chart("--type", "line", "--x", "x", "--y", ",".join("s%d" % i for i in range(7)),
                                    "--title", "M", csv_text=many)[0], 1)
        self.assertEqual(self.chart("--type", "bar", "--x", "Month", "--y", "Test", "--title", "M",
                                    csv_text="Month,Test\nJan,-1\n")[0], 1)

    def test_no_overwrite_and_svg_only(self):
        code, text, out = self.chart("--type", "bar", "--x", "Month", "--y", "Test", "--title", "M")
        self.assertEqual(code, 0)
        self.assertEqual(self.chart("--type", "bar", "--x", "Month", "--y", "Test", "--title", "M")[0], 2)
        self.assertEqual(self.chart("--type", "bar", "--x", "Month", "--y", "Test", "--title", "M", "--force")[0], 0)
        self.assertEqual(self.chart("--type", "bar", "--x", "Month", "--y", "Test", "--title", "M", name="c.png")[0], 2)

    def test_vietnamese_and_japanese_input(self):
        code, text, out = self.chart("--type", "bar", "--x", "Tháng", "--y", "Giờ", "--title", "Giờ tăng",
                                     "--lang", "vi", csv_text="Tháng,Giờ\nT1,3\nT2,4\n")
        self.assertEqual(code, 0, text)
        self.assertIn("Nguồn: d.csv", read(out))
        code, text, out = self.chart("--type", "bar", "--x", "月", "--y", "時間", "--title", "時間の推移", "--lang", "ja",
                                     csv_text="月,時間\n1月,3\n2月,4\n", encoding="cp932", name="ja.svg")
        self.assertEqual(code, 0, text)
        raw = read(out)
        self.assertIn("出典", raw)
        self.assertIn("Yu Gothic UI", raw)


_PRINTS = []


def browser_prints():
    """True when the found browser really writes a PDF here (some headless setups exit 0 and print nothing)."""
    if not _PRINTS:
        browser, ok = html_to_pdf.find_browser(), False
        if browser:
            folder = tempfile.mkdtemp(prefix="report-probe-")
            try:
                html = os.path.join(folder, "probe.html")
                with open(html, "w", encoding="utf-8") as handle:
                    handle.write("<!doctype html><html lang=en><title>p</title><p>probe</p></html>")
                pdf = html_to_pdf.pathlib.Path(os.path.join(folder, "probe.pdf"))
                ok = html_to_pdf.convert(browser, html_to_pdf.pathlib.Path(html), pdf, 60)[0] and pdf.is_file()
            except Exception:  # any failure of the probe means: no printing browser
                ok = False
            finally:
                shutil.rmtree(folder, ignore_errors=True)
        _PRINTS.append(ok)
    return _PRINTS[0]


class PdfExportTests(Tmp):
    def need_printing_browser(self):
        if not browser_prints():
            self.skipTest("the browser found prints no PDF on this machine (headless output empty)")

    def test_usage_errors(self):
        code, out = run("html_to_pdf.py", self.write("a.txt", "x"))
        self.assertEqual(code, 2)
        html = self.write("a.html", GOOD)
        self.write("a.pdf", "old")
        code, out = run("html_to_pdf.py", html)
        self.assertEqual(code, 2)
        self.assertIn("--force", out)
        self.assertEqual(read(os.path.join(self.tmp, "a.pdf")), "old")

    def test_no_browser_writes_nothing(self):
        html = self.write("a.html", GOOD)
        code, out = run("html_to_pdf.py", html, "--browser", os.path.join(self.tmp, "no-browser.exe"))
        self.assertEqual(code, 3, out)
        self.assertFalse(os.path.exists(os.path.join(self.tmp, "a.pdf")))

    def test_network_or_code_stops_before_the_browser(self):
        for name, html in (("net.html", GOOD.replace('src="local.png"', 'src="https://x.example/a.png"')),
                           ("unc.html", GOOD.replace('src="local.png"', 'src="\\\\fs\\s\\a.png"')),
                           ("code.html", GOOD.replace("</body>", "<script>1</script></body>"))):
            path = self.write(name, html)
            code, out = run("html_to_pdf.py", path, "--browser", os.path.join(self.tmp, "no-browser.exe"))
            self.assertEqual(code, 4, out)
            self.assertIn("Nothing was written", out)
            self.assertNotIn(name.replace(".html", ".pdf"), os.listdir(self.tmp))

    def test_browser_runs_with_network_blocked(self):
        cmd = html_to_pdf.browser_command("browser.exe", os.path.join(self.tmp, "a.html"), "a.pdf", self.tmp)
        self.assertIn("--host-resolver-rules=MAP * ~NOTFOUND", cmd)
        self.assertEqual(len([c for c in cmd if c.startswith("--proxy-server=")]), 1)
        self.assertIn("--proxy-bypass-list=<-loopback>", cmd)
        self.assertIn("--disable-background-networking", cmd)
        self.assertFalse([c for c in cmd if "remote-debugging" in c])

    def test_failed_print_keeps_the_old_pdf(self):
        html = self.write("a.html", GOOD)
        self.write("a.pdf", "old")
        code, out = run("html_to_pdf.py", html, "--force", "--browser", sys.executable)
        self.assertEqual(code, 1, out)
        self.assertEqual(read(os.path.join(self.tmp, "a.pdf")), "old")
        self.assertEqual(sorted(os.listdir(self.tmp)), ["a.html", "a.pdf"], "no temporary file left")

    def test_browser_in_current_folder_is_ignored(self):
        saved = (html_to_pdf.shutil.which, html_to_pdf.CANDIDATES, os.environ.pop("REPORT_BROWSER", None))
        try:
            html_to_pdf.CANDIDATES = {}
            html_to_pdf.shutil.which = lambda name: os.path.join(os.getcwd(), name + ".exe")
            self.assertIsNone(html_to_pdf.find_browser())
            html_to_pdf.shutil.which = lambda name: os.path.join(self.tmp, "bin", name + ".exe")
            self.assertTrue(html_to_pdf.find_browser())
        finally:
            html_to_pdf.shutil.which, html_to_pdf.CANDIDATES = saved[0], saved[1]
            if saved[2] is not None:
                os.environ["REPORT_BROWSER"] = saved[2]

    @unittest.skipIf(os.environ.get("REPORT_SKIP_BROWSER") == "1", "REPORT_SKIP_BROWSER=1 set")
    @unittest.skipUnless(html_to_pdf.find_browser(), "no Edge, Chrome or Chromium on this machine")
    def test_real_browser_makes_no_connection(self):
        """Bypasses the H08 check on purpose: the browser itself must not connect (its own network log)."""
        self.need_printing_browser()
        html = self.write("probe.html", GOOD.replace("</head>", '<link rel="stylesheet" href="http://127.0.0.1:9/c.css">'
                                                                "</head>")
                          .replace('src="local.png"', 'src="http://report-test.invalid/a.png"')
                          .replace("@page{size:A4}", "@page{size:A4} body{background:url(http://127.0.0.1:9/b.png)}"))
        pdf, log = os.path.join(self.tmp, "probe.pdf"), os.path.join(self.tmp, "net.json")
        ok, message = html_to_pdf.convert(html_to_pdf.find_browser(), html, html_to_pdf.pathlib.Path(pdf), 120, log)
        self.assertTrue(ok, message)
        data = json.loads(read(log))
        names = {v: k for k, v in data["constants"]["logEventTypes"].items()}
        events = [names.get(e["type"]) for e in data["events"]]
        self.assertGreater(events.count("URL_REQUEST_START_JOB"), 0, "the page did ask for its resources")
        self.assertEqual(events.count("TCP_CONNECT_ATTEMPT"), 0, "no TCP connection may be attempted")

    @unittest.skipIf(os.environ.get("REPORT_SKIP_BROWSER") == "1", "REPORT_SKIP_BROWSER=1 set")
    @unittest.skipUnless(html_to_pdf.find_browser(), "no Edge, Chrome or Chromium on this machine")
    def test_templates_print_and_pass_the_checker(self):
        self.need_printing_browser()
        for name, pages in (("report.html", 0), ("one-page.html", 1)):
            pdf = os.path.join(self.tmp, name.replace(".html", ".pdf"))
            code, out = run("html_to_pdf.py", os.path.join(TEMPLATES, name), "--out", pdf)
            self.assertEqual(code, 0, out)
            args = [pdf] + (["--pages", str(pages)] if pages else [])
            code, out = self.check(*args)
            self.assertEqual(code, 0, out)
            self.assertIn(": 0 FAIL, 0 CHECK", out)


class TriggerSetTests(unittest.TestCase):
    """Shape of the activation eval set (tests/report_triggers.json); the live run is manual."""

    def test_trigger_set(self):
        data = json.loads(read(os.path.join(HERE, "report_triggers.json")))
        cases = data["cases"]
        for lang in ("vi", "en", "ja"):
            own = [c for c in cases if c["lang"] == lang and c["expect"] == "report"]
            other = [c for c in cases if c["lang"] == lang and c["expect"] != "report"]
            self.assertGreaterEqual(len(own), 4, lang)
            self.assertGreaterEqual(len(other), 3, lang)
        self.assertTrue({"web", "writing-style", "none"} <= {c["expect"] for c in cases})
        self.assertEqual(len({c["prompt"] for c in cases}), len(cases), "no duplicate prompt")


if __name__ == "__main__":
    unittest.main(verbosity=2)
