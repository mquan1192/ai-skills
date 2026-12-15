"""Test skills/edit/scripts/pptx_check.py on small pptx files built here (temp folder only, no real file).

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
                      "skills", "edit", "scripts", "pptx_check.py")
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


# ---------------------------------------------------------------------------------------------------------------
# Text mode (--text): one deck on its own
# ---------------------------------------------------------------------------------------------------------------
def tshape(sid, paras, ph=None, sz=None, box=None, body_pr="", lst="", empty_ph=False):
    """paras: list of strings. ph: (type, idx) or None. sz: font size in pt written on every run."""
    nvpr = "<p:nvPr/>"
    if ph:
        nvpr = '<p:nvPr><p:ph%s%s/></p:nvPr>' % (' type="%s"' % ph[0] if ph[0] else "", ' idx="%s"' % ph[1] if ph[1] else "")
    xfrm = ""
    if box:
        xfrm = '<a:xfrm><a:off x="%d" y="%d"/><a:ext cx="%d" cy="%d"/></a:xfrm>' % tuple(int(v * 12700) for v in box)
    attr = ' sz="%d"' % round(sz * 100) if sz else ""
    runs = "".join('<a:p><a:r><a:rPr lang="en-US"%s/><a:t>%s</a:t></a:r></a:p>' % (attr, escape(t)) for t in paras)
    if empty_ph:
        runs = "<a:p/>"
    return ('<p:sp><p:nvSpPr><p:cNvPr id="%d" name="S%d"/><p:cNvSpPr/>%s</p:nvSpPr><p:spPr>%s</p:spPr>'
            '<p:txBody><a:bodyPr%s/>%s%s</p:txBody></p:sp>' % (sid, sid, nvpr, xfrm, body_pr, lst or "<a:lstStyle/>", runs))


def build_text(path, slides, size=(12192000, 6858000), master_body_sz=None, layout_body_sz=None, title="Test deck",
               notes=None, styles=True):
    """slides: list of lists of shape xml strings. Writes a master, a layout and the slides."""
    def lst(sz):
        return '<a:lstStyle><a:lvl1pPr><a:defRPr sz="%d"/></a:lvl1pPr></a:lstStyle>' % (sz * 100) if sz else "<a:lstStyle/>"
    ph_body = lambda l: ('<p:sp><p:nvSpPr><p:cNvPr id="2" name="B"/><p:cNvSpPr/><p:nvPr><p:ph type="body" idx="1"/></p:nvPr></p:nvSpPr>'
                         '<p:spPr/><p:txBody><a:bodyPr/>%s<a:p/></p:txBody></p:sp>' % l)
    tree = lambda body: ('<p:cSld><p:spTree><p:nvGrpSpPr><p:cNvPr id="1" name=""/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/>%s'
                         '</p:spTree></p:cSld>' % body)
    master = ('<?xml version="1.0"?><p:sldMaster %s>%s<p:txStyles><p:titleStyle><a:lvl1pPr><a:defRPr sz="4400"/></a:lvl1pPr></p:titleStyle>'
              '<p:bodyStyle><a:lvl1pPr><a:defRPr sz="%d"/></a:lvl1pPr></p:bodyStyle><p:otherStyle><a:lvl1pPr><a:defRPr sz="1800"/></a:lvl1pPr>'
              '</p:otherStyle></p:txStyles></p:sldMaster>' % (NS_DECL, tree(ph_body(lst(master_body_sz))), (master_body_sz or 20) * 100))
    if not styles:
        master = master[:master.index("<p:txStyles>")] + "</p:sldMaster>"
    layout = '<?xml version="1.0"?><p:sldLayout %s>%s</p:sldLayout>' % (NS_DECL, tree(ph_body(lst(layout_body_sz))))
    with zipfile.ZipFile(path, "w") as z:
        z.writestr("[Content_Types].xml", '<?xml version="1.0"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"/>')
        ids = "".join('<p:sldId id="%d" r:id="rId%d"/>' % (256 + n, n) for n in range(1, len(slides) + 1))
        z.writestr("ppt/presentation.xml", '<?xml version="1.0"?><p:presentation %s><p:sldIdLst>%s</p:sldIdLst><p:sldSz cx="%d" cy="%d"/>'
                   '</p:presentation>' % (NS_DECL, ids, size[0], size[1]))
        z.writestr("ppt/_rels/presentation.xml.rels",
                   rels_xml([("rId%d" % n, "slide", "slides/slide%d.xml" % n) for n in range(1, len(slides) + 1)]))
        z.writestr("ppt/slideMasters/slideMaster1.xml", master)
        z.writestr("ppt/slideLayouts/slideLayout1.xml", layout)
        z.writestr("ppt/slideLayouts/_rels/slideLayout1.xml.rels", rels_xml([("rId1", "slideMaster", "../slideMasters/slideMaster1.xml")]))
        for n, shapes in enumerate(slides, 1):
            z.writestr("ppt/slides/slide%d.xml" % n, '<?xml version="1.0"?><p:sld %s>%s</p:sld>' % (NS_DECL, tree("".join(shapes))))
            items = [("rId1", "slideLayout", "../slideLayouts/slideLayout1.xml")]
            if notes and notes.get(n):
                items.append(("rId2", "notesSlide", "../notesSlides/notesSlide%d.xml" % n))
                z.writestr("ppt/notesSlides/notesSlide%d.xml" % n, slide_xml([[[(t, None, None)]] for t in notes[n]], root="p:notes"))
            z.writestr("ppt/slides/_rels/slide%d.xml.rels" % n, rels_xml(items))
        z.writestr("docProps/core.xml", '<?xml version="1.0"?><cp:coreProperties xmlns:cp="http://schemas.openxmlformats.org/package/2006/metadata/core-properties" '
                   'xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:title>%s</dc:title></cp:coreProperties>' % escape(title))


LONG = "The quarterly review covers the schedule, the open defects and the plan for the next release in detail."  # 100+ chars


class TextMode(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.mkdtemp(prefix="pptx-text-")
        self.addCleanup(shutil.rmtree, self.tmp, True)

    def run_text(self, slides, *extra, **kw):
        path = os.path.join(self.tmp, "deck.pptx")
        build_text(path, slides, **kw)
        buf = io.StringIO()
        with contextlib.redirect_stdout(buf):
            code = pptx_check.main(["--text", path, "--json"] + list(extra))
        data = json.loads(buf.getvalue())
        return code, data, [(f["level"], f["code"]) for f in data["findings"]]

    def test_clean_deck_passes(self):
        slide = [tshape(2, ["Review"], ph=("title", None), sz=32, box=(50, 20, 800, 60)),
                 tshape(3, [LONG], ph=("body", "1"), sz=20, box=(50, 100, 860, 300))]
        code, data, found = self.run_text([slide])
        self.assertEqual((code, found), (0, []), data)
        self.assertEqual(data["overflow"], "estimated")
        self.assertEqual(data["frame"]["floor_pt"], 12.0)

    def test_small_body_text_is_an_error_under_the_floor_and_a_check_under_the_mode_minimum(self):
        code, _, found = self.run_text([[tshape(2, [LONG], sz=10, box=(50, 100, 860, 300))]])
        self.assertEqual(code, 1)
        self.assertIn(("ERROR", "SIZE"), found)
        code, _, found = self.run_text([[tshape(2, [LONG], sz=14, box=(50, 100, 860, 300))]])
        self.assertEqual((code, found), (0, [("CHECK", "SIZE")]))
        _, _, found = self.run_text([[tshape(2, [LONG], sz=14, box=(50, 100, 860, 300))]], "--mode", "read")
        self.assertEqual(found, [])
        _, _, found = self.run_text([[tshape(2, [LONG], sz=20, box=(50, 100, 860, 300))]], "--mode", "present")
        self.assertEqual(found, [("CHECK", "SIZE")])

    def test_short_label_is_not_judged_for_size(self):
        _, _, found = self.run_text([[tshape(2, ["Source: test report"], sz=9, box=(50, 500, 400, 20))]])
        self.assertEqual(found, [])

    def test_size_comes_from_layout_then_master_then_autofit(self):
        ph = dict(ph=("body", "1"), box=(50, 100, 860, 300))
        # no size on the run: the layout says 11 pt -> ERROR; the layout silent, the master says 20 pt -> clean
        _, _, found = self.run_text([[tshape(2, [LONG], **ph)]], layout_body_sz=11, master_body_sz=24)
        self.assertIn(("ERROR", "SIZE"), found)
        _, _, found = self.run_text([[tshape(2, [LONG], **ph)]], master_body_sz=24)
        self.assertEqual(found, [])
        # autofit scales 24 pt down to 10.8 pt
        shape = tshape(2, [LONG], body_pr="", **ph).replace("<a:bodyPr/>", '<a:bodyPr><a:normAutofit fontScale="45000"/></a:bodyPr>')
        _, _, found = self.run_text([[shape]], master_body_sz=24)
        self.assertIn(("ERROR", "SIZE"), found)

    def test_size_scales_with_slide_height(self):
        small = (9144000, 5143500)  # 10 x 5.625 in: 0.75 of the reference height
        _, data, found = self.run_text([[tshape(2, [LONG], sz=13, box=(40, 80, 600, 250))]], size=small)
        self.assertEqual(found, [])  # 13 pt >= 16.5 * 0.75 = 12.4
        self.assertEqual(data["frame"]["floor_pt"], 9.0)

    def test_paragraph_and_title_length(self):
        long_par = "word " * 30
        _, _, found = self.run_text([[tshape(2, [long_par], sz=20, box=(50, 100, 860, 300))]])
        self.assertIn(("CHECK", "LINELEN"), found)
        _, _, found = self.run_text([[tshape(2, ["A very long title that runs on and on and does not stop for any reader at all"],
                                              ph=("title", None), sz=32, box=(50, 20, 860, 100))]])
        self.assertIn(("CHECK", "LINELEN"), found)
        # Japanese characters count 2 units: 40 characters = 80 units > 70
        _, _, found = self.run_text([[tshape(2, ["テ" * 40], ph=("title", None), sz=32, box=(50, 20, 860, 100))]])
        self.assertIn(("CHECK", "LINELEN"), found)

    def test_dense_slide(self):
        paras = ["Point %d: " % i + "x" * 70 for i in range(9)]
        _, _, found = self.run_text([[tshape(2, paras, sz=20, box=(50, 20, 860, 500))]])
        self.assertIn(("CHECK", "DENSE"), found)

    def test_text_taller_than_its_box_is_estimated(self):
        _, _, found = self.run_text([[tshape(2, [LONG] * 6, sz=20, box=(50, 100, 400, 80))]])
        self.assertIn(("CHECK", "FIT"), found)
        grow = tshape(2, [LONG] * 6, sz=20, box=(50, 100, 400, 80)).replace("<a:bodyPr/>", "<a:bodyPr><a:spAutoFit/></a:bodyPr>")
        _, _, found = self.run_text([[grow]])
        self.assertNotIn(("CHECK", "FIT"), found)

    def test_table_is_not_estimated_for_fit(self):
        cells = "".join('<a:tc><a:txBody><a:bodyPr/><a:p><a:r><a:rPr sz="2000"/><a:t>%s</a:t></a:r></a:p></a:txBody></a:tc>' % LONG for _ in range(6))
        table = ('<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id="7" name="Table"/><p:cNvGraphicFramePr/><p:nvPr/></p:nvGraphicFramePr>'
                 '<p:xfrm><a:off x="635000" y="1270000"/><a:ext cx="5080000" cy="1016000"/></p:xfrm><a:graphic><a:graphicData>'
                 '<a:tbl><a:tr h="300000">%s</a:tr></a:tbl></a:graphicData></a:graphic></p:graphicFrame>' % cells)
        _, _, found = self.run_text([[table]])
        self.assertNotIn(("CHECK", "FIT"), found)

    def test_sample_text_left(self):
        for text in ("Click to add title", "Lorem ipsum dolor sit amet", "Your text here", "Nhấp để thêm tiêu đề",
                     "ここにテキストを入力", "クリックしてタイトルを入力"):
            code, _, found = self.run_text([[tshape(2, [text], sz=20, box=(50, 100, 860, 100))]])
            self.assertIn(("ERROR", "PLACEHOLDER"), found, text)
            self.assertEqual(code, 1)

    def test_unfinished_text_is_a_check(self):
        for text in ("Schedule: TBD", "Owner: XXX", "{{customer}}", "Title", "○○部"):
            code, _, found = self.run_text([[tshape(2, [text], sz=20, box=(50, 100, 860, 100))]])
            self.assertEqual(found, [("CHECK", "PLACEHOLDER")], text)
            self.assertEqual(code, 0)

    def test_sample_text_in_notes_and_default_title(self):
        _, _, found = self.run_text([[tshape(2, ["Result"], sz=20, box=(50, 100, 860, 100))]], notes={1: ["Lorem ipsum notes"]},
                                    title="PowerPoint Presentation")
        self.assertIn(("ERROR", "PLACEHOLDER"), found)
        self.assertIn(("CHECK", "METADATA"), found)

    def test_empty_placeholders(self):
        slide = [tshape(2, [], ph=("title", None), empty_ph=True), tshape(3, [], ph=("pic", "13"), empty_ph=True),
                 tshape(4, [], ph=("sldNum", "12"), empty_ph=True), tshape(5, ["Done"], sz=20, box=(50, 100, 300, 40))]
        _, _, found = self.run_text([slide])
        self.assertEqual(found.count(("CHECK", "EMPTY")), 2)

    def test_footer_text_is_not_judged(self):
        _, _, found = self.run_text([[tshape(2, ["Confidential " * 5], ph=("ftr", "11"), sz=8, box=(50, 500, 800, 30))]])
        self.assertEqual(found, [])

    def test_unresolvable_size_is_reported_not_guessed(self):
        path = os.path.join(self.tmp, "deck.pptx")
        build_text(path, [[tshape(2, [LONG], box=(50, 100, 860, 300))]], styles=False)  # no size anywhere
        buf = io.StringIO()
        with contextlib.redirect_stdout(buf):
            code = pptx_check.main(["--text", path])
        self.assertEqual(code, 0)
        self.assertIn("pptx_check: 0 error(s), 0 check(s)", buf.getvalue())
        self.assertIn("SIZE: 1 shape(s) with no resolvable font size were not judged", buf.getvalue())
        self.assertIn("FIT: estimate only", buf.getvalue())

    def test_usage_errors(self):
        path = os.path.join(self.tmp, "deck.pptx")
        build_text(path, [[tshape(2, ["x"], sz=20)]])
        for argv in (["--text", path, path], ["--text", path, "--from", "vi"], [path], []):
            with contextlib.redirect_stderr(io.StringIO()):
                with self.assertRaises(SystemExit) as ctx:
                    pptx_check.main(argv)
            self.assertEqual(ctx.exception.code, 2, argv)
        bad = os.path.join(self.tmp, "bad.pptx")
        with open(bad, "w") as handle:
            handle.write("not a zip")
        with contextlib.redirect_stdout(io.StringIO()):
            self.assertEqual(pptx_check.main(["--text", bad]), 2)


if __name__ == "__main__":
    unittest.main()
