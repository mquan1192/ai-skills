"""Test skills/writing-style/scripts/pptx_check.py on small pptx files built here (temp folder only, no real file).

Run: python -I -B tests/test_pptx_check.py
"""
import contextlib
import importlib.util
import io
import json
import os
import shutil
import tempfile
import unittest
import zipfile
from xml.sax.saxutils import escape

SCRIPT = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))),
                      "skills", "writing-style", "scripts", "pptx_check.py")
_spec = importlib.util.spec_from_file_location("pptx_check", SCRIPT)
pptx_check = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(pptx_check)

NS_DECL = ('xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" '
           'xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" '
           'xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"')
REL_NS = "http://schemas.openxmlformats.org/package/2006/relationships"
DOC_REL = "http://schemas.openxmlformats.org/officeDocument/2006/relationships"


def run_xml(text, lang=None, ea=None):
    attrs = ' lang="%s"' % lang if lang else ""
    inner = '<a:ea typeface="%s"/>' % ea if ea else ""
    return '<a:r><a:rPr%s>%s</a:rPr><a:t>%s</a:t></a:r>' % (attrs, inner, escape(text))


def shape_xml(sid, paras):
    """paras: list of paragraphs; a paragraph is a list of (text, lang, ea) runs."""
    body = "".join("<a:p>%s</a:p>" % "".join(run_xml(*r) for r in par) for par in paras)
    return ('<p:sp><p:nvSpPr><p:cNvPr id="%d" name="Text %d"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr>'
            '<p:spPr/><p:txBody><a:bodyPr/>%s</p:txBody></p:sp>' % (sid, sid, body))


def slide_xml(shapes, hidden=False, root="p:sld"):
    show = ' show="0"' if hidden else ""
    body = "".join(shape_xml(i + 2, paras) for i, paras in enumerate(shapes))
    return ('<?xml version="1.0" encoding="UTF-8"?><%s %s%s><p:cSld><p:spTree>'
            '<p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>'
            '%s</p:spTree></p:cSld></%s>' % (root, NS_DECL, show, body, root))


def rels_xml(items):
    body = "".join('<Relationship Id="%s" Type="%s/%s" Target="%s"/>' % (i, DOC_REL, t, target)
                   for i, t, target in items)
    return '<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="%s">%s</Relationships>' % (REL_NS, body)


def build(path, slides, title="", author="", comments=False):
    """slides: list of dicts {"shapes": [...], "notes": [...] or None, "hidden": bool}."""
    with zipfile.ZipFile(path, "w") as z:
        z.writestr("[Content_Types].xml", '<?xml version="1.0"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"/>')
        ids = "".join('<p:sldId id="%d" r:id="rId%d"/>' % (256 + n, n) for n in range(1, len(slides) + 1))
        z.writestr("ppt/presentation.xml", '<?xml version="1.0"?><p:presentation %s><p:sldIdLst>%s</p:sldIdLst></p:presentation>' % (NS_DECL, ids))
        z.writestr("ppt/_rels/presentation.xml.rels",
                   rels_xml([("rId%d" % n, "slide", "slides/slide%d.xml" % n) for n in range(1, len(slides) + 1)]))
        for n, s in enumerate(slides, 1):
            z.writestr("ppt/slides/slide%d.xml" % n, slide_xml(s["shapes"], s.get("hidden", False)))
            if s.get("notes"):
                z.writestr("ppt/slides/_rels/slide%d.xml.rels" % n,
                           rels_xml([("rId1", "notesSlide", "../notesSlides/notesSlide%d.xml" % n)]))
                z.writestr("ppt/notesSlides/notesSlide%d.xml" % n, slide_xml(s["notes"], root="p:notes"))
        z.writestr("docProps/core.xml",
                   '<?xml version="1.0"?><cp:coreProperties xmlns:cp="http://schemas.openxmlformats.org/package/2006/metadata/core-properties" '
                   'xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:title>%s</dc:title><dc:creator>%s</dc:creator>'
                   '</cp:coreProperties>' % (escape(title), escape(author)))
        if comments:
            z.writestr("ppt/comments/comment1.xml", '<?xml version="1.0"?><p:cmLst %s/>' % NS_DECL)


JA = ("ja-JP", "Meiryo UI")


def vi_deck():
    return [{"shapes": [[[("Kết quả kiểm thử", "vi-VN", None)]],
                        [[("Tổng 1.314 ca, đạt 98,5 %", "vi-VN", None)], [("Phiên bản v1.2.0", "vi-VN", None)]]],
             "notes": [[[("Ghi chú cho người trình bày: 3 điểm", "vi-VN", None)]]]}]


def ja_deck(**change):
    title = [("テスト結果", ) + JA]
    body = [[("合計1,314件、合格98.5%", ) + JA], [("バージョンv1.2.0", ) + JA]]
    notes = [[[("発表者メモ:3点", ) + JA]]]
    shapes = [[change.get("title", title)], change.get("body", body)]
    return [{"shapes": shapes, "notes": change.get("notes", notes), "hidden": change.get("hidden", False)}]


class PptxCheck(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.mkdtemp(prefix="pptx-check-")
        self.addCleanup(shutil.rmtree, self.tmp, True)
        self.src = os.path.join(self.tmp, "VN_deck.pptx")
        build(self.src, vi_deck(), title="Báo cáo kiểm thử")

    def run_check(self, slides, *extra, **meta):
        tgt = os.path.join(self.tmp, "JP_deck.pptx")
        build(tgt, slides, **meta)
        buf = io.StringIO()
        with contextlib.redirect_stdout(buf):
            code = pptx_check.main([self.src, tgt, "--from", "vi", "--to", "ja", "--json"] + list(extra))
        data = json.loads(buf.getvalue())
        return code, data, [(f["level"], f["code"]) for f in data["findings"]]

    def test_clean_translation_passes(self):
        code, data, found = self.run_check(ja_deck(), title="テスト報告")
        self.assertEqual(code, 0, data)
        self.assertEqual(found, [])
        self.assertEqual(data["overflow"], "not checked")

    def test_leftover_source_text_fails(self):
        code, data, found = self.run_check(ja_deck(title=[("Kết quả テスト", ) + JA]), title="テスト報告")
        self.assertEqual(code, 1)
        self.assertIn(("ERROR", "LEFTOVER"), found)

    def test_leftover_in_notes_fails(self):
        code, _, found = self.run_check(ja_deck(notes=[[[("Ghi chú 3点", ) + JA]]]), title="テスト報告")
        self.assertEqual(code, 1)
        self.assertIn(("ERROR", "LEFTOVER"), found)

    def test_missing_notes_fails(self):
        code, _, found = self.run_check(ja_deck(notes=None), title="テスト報告")
        self.assertEqual(code, 1)
        self.assertIn(("ERROR", "NOTES"), found)

    def test_japanese_run_without_east_asian_font_or_lang_fails(self):
        code, _, found = self.run_check(ja_deck(title=[("テスト結果", None, None)]), title="テスト報告")
        self.assertEqual(code, 1)
        self.assertIn(("ERROR", "FONT"), found)
        self.assertIn(("ERROR", "LANG"), found)

    def test_required_typeface(self):
        code, _, found = self.run_check(ja_deck(), "--ea-font", "Yu Gothic", title="テスト報告")
        self.assertEqual(code, 1)
        self.assertIn(("ERROR", "FONT"), found)

    def test_changed_number_is_reported(self):
        body = [[("合計1,341件、合格98.5%", ) + JA], [("バージョンv1.2.0", ) + JA]]
        code, data, found = self.run_check(ja_deck(body=body), title="テスト報告")
        self.assertEqual(code, 0)
        self.assertIn(("CHECK", "NUMBERS"), found)
        self.assertIn("missing 1314, extra 1341", json.dumps(data))
        code, _, _ = self.run_check(ja_deck(body=body), "--strict", title="テスト報告")
        self.assertEqual(code, 1)

    def test_number_formats_per_language(self):
        self.assertEqual(pptx_check.numbers("1.314 ca, 98,5 %, 0,02", "vi"), pptx_check.numbers("1,314件、98.5%、0.02", "ja"))
        self.assertEqual(pptx_check.numbers("v1.2.0", "vi"), pptx_check.numbers("v1.2.0", "en"))
        self.assertEqual(pptx_check.numbers("１２３", "ja"), ["123"])

    def test_mixed_japanese_latin_spacing_is_reported(self):
        body = [[("合計 1,314件、合格98.5%", ) + JA], [("バージョンv1.2.0", ) + JA]]
        _, _, found = self.run_check(ja_deck(body=body), title="テスト報告")
        self.assertIn(("CHECK", "SPACE"), found)
        _, _, found = self.run_check(ja_deck(), "--jp-space", "space", title="テスト報告")
        self.assertIn(("CHECK", "SPACE"), found)

    def test_metadata_title_author_and_comments(self):
        _, data, found = self.run_check(ja_deck(), title="Báo cáo kiểm thử", author="Sample Author", comments=True)
        self.assertEqual(found.count(("CHECK", "METADATA")), 2)
        self.assertIn(("CHECK", "COMMENTS"), found)

    def test_slide_count_and_hidden_slide(self):
        code, _, found = self.run_check(ja_deck() + ja_deck(hidden=True), title="テスト報告")
        self.assertEqual(code, 1)
        self.assertIn(("ERROR", "SLIDES"), found)
        self.assertIn(("CHECK", "SLIDES"), found)

    def test_untranslated_english_paragraph(self):
        en = os.path.join(self.tmp, "EN_deck.pptx")
        build(en, [{"shapes": [[[("Results of the test run", "en-US", None)]]]}])
        tgt = os.path.join(self.tmp, "VN_out.pptx")
        build(tgt, [{"shapes": [[[("Results of the test run", "vi-VN", None)]]]}])
        with contextlib.redirect_stdout(io.StringIO()):
            self.assertEqual(pptx_check.main([en, tgt, "--from", "en", "--to", "vi"]), 1)

    def test_text_output_always_says_overflow_is_not_checked(self):
        tgt = os.path.join(self.tmp, "JP_deck.pptx")
        build(tgt, ja_deck(), title="テスト報告")
        buf = io.StringIO()
        with contextlib.redirect_stdout(buf):
            pptx_check.main([self.src, tgt, "--from", "vi", "--to", "ja"])
        self.assertIn("OVERFLOW: not checked", buf.getvalue())
        self.assertIn("pptx_check: 0 error(s), 0 check(s)", buf.getvalue())

    def test_not_a_pptx_is_a_usage_error(self):
        bad = os.path.join(self.tmp, "bad.pptx")
        with open(bad, "w") as handle:
            handle.write("not a zip")
        with contextlib.redirect_stdout(io.StringIO()):
            self.assertEqual(pptx_check.main([bad, bad, "--from", "vi", "--to", "ja"]), 2)


if __name__ == "__main__":
    unittest.main()
