#!/usr/bin/env python3
"""test_pdf_overflow.py - Q Kit 4.0.0 lesson L4 for the print and deck skills:
1. rule P08 of report_check.py (also run by deck_check.py and deck_pdf.py on a PDF): text that starts outside its
   page or outside the clip box in force is reported, measured on the PDF itself;
2. a missing parameter is named on stdout (and stderr), exit code 2, for the five scripts of print/ and deck/.

Usage: python -I -B tests/test_pdf_overflow.py
The PDFs are small hand-made files (invented text "SAMPLE"); one test prints a real PDF with the installed browser
and is skipped when there is none. Every temporary folder starts with qk-p08- and the last test checks none is left.
"""
import os
import re
import shutil
import subprocess
import sys
import tempfile
import unittest
import zlib

HERE = os.path.dirname(os.path.abspath(__file__))
PLUGIN = os.path.dirname(HERE)
PRINT = os.path.join(PLUGIN, "skills", "print", "scripts")
DECK = os.path.join(PLUGIN, "skills", "deck", "scripts")
sys.path.insert(0, PRINT)
import report_check  # noqa: E402

TMP_PREFIX = "qk-p08-"
A4 = (0, 0, 595, 842)


def make_pdf(pages, media_on_parent=False, compress=True, forms=None):
    """A minimal PDF: pages = [content bytes]; forms = {name: (content, matrix)} put on every page's resources."""
    objs = {1: b"<< /Type /Catalog /Pages 2 0 R /Lang (en) >>"}
    num = 3
    kids, extra = [], {}
    form_refs = b""
    for name, (content, matrix) in (forms or {}).items():
        body = zlib.compress(content) if compress else content
        filt = b"/Filter /FlateDecode " if compress else b""
        extra[num] = (b"<< /Type /XObject /Subtype /Form /BBox [0 0 1000 1000] /Matrix [%s] %s/Length %d >>\nstream\n"
                      % (" ".join(str(v) for v in matrix).encode(), filt, len(body)) + body + b"\nendstream")
        form_refs += b"/%s %d 0 R " % (name.encode(), num)
        num += 1
    for content in pages:
        page, cont = num, num + 1
        num += 2
        box = b"" if media_on_parent else b"/MediaBox [0 0 595 842] "
        res = b"/Resources << /XObject << %s>> >> " % form_refs if form_refs else b""
        objs[page] = b"<< /Type /Page /Parent 2 0 R %s%s/Contents %d 0 R >>" % (box, res, cont)
        body = zlib.compress(content) if compress else content
        filt = b"/Filter /FlateDecode " if compress else b""
        objs[cont] = b"<< %s/Length %d >>\nstream\n" % (filt, len(body)) + body + b"\nendstream"
        kids.append(b"%d 0 R" % page)
    parent_box = b"/MediaBox [0 0 595 842] " if media_on_parent else b""
    objs[2] = b"<< /Type /Pages %s/Kids [%s] /Count %d >>" % (parent_box, b" ".join(kids), len(kids))
    objs.update(extra)
    out = b"%PDF-1.7\n"
    for n in sorted(objs):
        out += b"%d 0 obj\n" % n + objs[n] + b"\nendobj\n"
    return out + b"trailer\n<< /Root 1 0 R >>\n%%EOF\n"


def text_at(x, y, matrix=None):
    head = b"%s Tm" % " ".join(str(v) for v in matrix).encode() if matrix else b"1 0 0 1 %d %d Tm" % (x, y)
    return b"BT /F1 12 Tf " + head + b" (SAMPLE) Tj ET\n"


def findings(data):
    return report_check.overflow_findings(report_check.pdf_objects(data))


class Tmp(unittest.TestCase):
    def setUp(self):
        self._tmp = tempfile.TemporaryDirectory(prefix=TMP_PREFIX)
        self.tmp = self._tmp.name

    def tearDown(self):
        self._tmp.cleanup()


class Overflow(Tmp):
    def test_text_inside_the_page_is_clean(self):
        self.assertEqual(findings(make_pdf([text_at(72, 700) + text_at(72, 40)])), [])

    def test_text_below_and_right_of_the_page(self):
        self.assertEqual(findings(make_pdf([text_at(72, 700), text_at(72, -30) + text_at(700, 400)])),
                         [(2, "page", 2)])

    def test_text_cut_off_by_a_clip_box(self):
        content = b"q 50 600 200 50 re W n " + text_at(60, 620) + text_at(60, 560) + b"Q\n" + text_at(60, 500)
        self.assertEqual(findings(make_pdf([content])), [(1, "clip", 1)], "only the run below the box, inside q/Q")

    def test_browser_style_flipped_matrix_and_scale(self):
        """The layout of a browser PDF: a cm that flips y and scales, then 1 0 0 -1 x y Tm per line."""
        inside = b"q .24 0 0 -.24 0 842 cm q 100 100 1000 300 re W* n q 3.125 0 0 3.125 100 100 cm "
        line = lambda y: b"BT /F1 16 Tf 1 0 0 -1 9 %d Tm <0036> Tj ET " % y  # noqa: E731
        ok = inside + line(50) + b"Q Q Q\n"
        cut = inside + line(50) + line(131) + b"Q Q Q\n"
        self.assertEqual(findings(make_pdf([ok])), [])
        self.assertEqual(findings(make_pdf([cut])), [(1, "clip", 1)])

    def test_inherited_mediabox_and_uncompressed_stream(self):
        self.assertEqual(findings(make_pdf([text_at(72, 900)], media_on_parent=True, compress=False)),
                         [(1, "page", 1)])

    def test_text_in_a_form_xobject_is_followed(self):
        form = text_at(10, 10) + text_at(10, 300)
        content = b"q 0 0 595 200 re W n q 1 0 0 1 50 50 cm /Fm1 Do Q Q\n"
        self.assertEqual(findings(make_pdf([content], forms={"Fm1": (form, [1, 0, 0, 1, 0, 0])})),
                         [(1, "clip", 1)])

    def test_tstar_and_quote_operators_move_down(self):
        content = b"BT /F1 12 Tf 14 TL 1 0 0 1 72 30 Tm (SAMPLE) Tj T* (SAMPLE) Tj (SAMPLE) ' ET\n"
        self.assertEqual(findings(make_pdf([content])), [], "30, 16, 2: all inside")
        content = b"BT /F1 12 Tf 20 TL 1 0 0 1 72 30 Tm (SAMPLE) Tj T* (SAMPLE) Tj (SAMPLE) ' ET\n"
        self.assertEqual(findings(make_pdf([content])), [(1, "page", 1)], "30 - 40 = -10: one run outside")

    def test_report_check_prints_p08_and_fails(self):
        path = os.path.join(self.tmp, "SAMPLE.pdf")
        with open(path, "wb") as h:
            h.write(make_pdf([b"q 50 600 200 50 re W n " + text_at(60, 560) + b"Q\n"]))
        proc = subprocess.run([sys.executable, "-I", "-B", os.path.join(PRINT, "report_check.py"), path],
                              capture_output=True, timeout=60)
        out = proc.stdout.decode("utf-8", "replace")
        self.assertEqual(proc.returncode, 1, out)
        self.assertRegex(out, r"FAIL P08 .*page 1: 1 text run\(s\) start outside their clip box")

    def test_deck_check_runs_p08_on_the_pdf(self):
        path = os.path.join(self.tmp, "SAMPLE.pdf")
        data = make_pdf([text_at(72, -20)]).replace(b"/MediaBox [0 0 595 842]", b"/MediaBox [0 0 960 540]")
        with open(path, "wb") as h:
            h.write(data)
        proc = subprocess.run([sys.executable, "-I", "-B", os.path.join(DECK, "deck_check.py"), path, "--slides",
                               "1"], capture_output=True, timeout=60)
        out = proc.stdout.decode("utf-8", "replace")
        self.assertEqual(proc.returncode, 1, out)
        self.assertIn("P08", out)

    def test_red_proof_without_the_measure_overflow_passes(self):
        """LESSON-9: a copy of report_check.py whose measure finds nothing lets the cut text through (exit 0); the
        tests above ask for the P08 line, so they catch it."""
        mutated_dir = os.path.join(self.tmp, "scripts")
        shutil.copytree(PRINT, mutated_dir, ignore=shutil.ignore_patterns("__pycache__"))
        path = os.path.join(mutated_dir, "report_check.py")
        with open(path, encoding="utf-8") as h:
            text = h.read()
        mutated = text.replace("    for page, kind, count in overflow_findings(objs):",
                               "    for page, kind, count in []:")
        self.assertNotEqual(mutated, text, "the mutation must apply")
        with open(path, "w", encoding="utf-8", newline="\n") as h:
            h.write(mutated)
        pdf = os.path.join(self.tmp, "SAMPLE.pdf")
        with open(pdf, "wb") as h:
            h.write(make_pdf([b"q 50 600 200 50 re W n " + text_at(60, 560) + b"Q\n"]))
        proc = subprocess.run([sys.executable, "-I", "-B", path, pdf], capture_output=True, timeout=60)
        out = proc.stdout.decode("utf-8", "replace")
        self.assertEqual(proc.returncode, 0, out)
        self.assertNotIn("P08", out)

    def test_real_browser_pdf(self):
        """A real PDF from html_to_pdf.py: a box with overflow hidden cuts a long text (P08), a short one is clean.
        Skipped when no browser prints here (exit 3)."""
        page = ('<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><title>SAMPLE</title><style>'
                '@page{size:A4;margin:10mm} body{font-family:Arial,sans-serif} .box{width:60mm;height:12mm;'
                'overflow:hidden;border:1px solid #000;font-size:12pt}</style></head><body><h1>SAMPLE</h1>'
                '<div class="box">%s</div><p>SAMPLE end</p></body></html>')
        result = {}
        for name, text in (("fit", "Short SAMPLE text."),
                           ("cut", " ".join("SAMPLE overflowing line %d." % i for i in range(12)))):
            html = os.path.join(self.tmp, name + ".html")
            with open(html, "w", encoding="utf-8") as h:
                h.write(page % text)
            proc = subprocess.run([sys.executable, "-I", "-B", os.path.join(PRINT, "html_to_pdf.py"), html],
                                  capture_output=True, timeout=300)
            if proc.returncode == 3:
                self.skipTest("no browser prints here")
            self.assertEqual(proc.returncode, 0, proc.stdout.decode("utf-8", "replace"))
            with open(os.path.join(self.tmp, name + ".pdf"), "rb") as h:
                result[name] = findings(h.read())
        self.assertEqual(result["fit"], [])
        self.assertTrue(result["cut"] and all(kind == "clip" for _p, kind, _n in result["cut"]), result)


SCRIPTS = (("print", "report_check.py", "FILE.html|FILE.pdf"), ("deck", "deck_check.py", "DECK.html|DECK.pdf"),
           ("print", "html_to_pdf.py", "REPORT.html"), ("deck", "deck_pdf.py", "DECK.html"),
           ("print", "svg_chart.py", "--data, --type, --x, --y, --title, --out"))


def run_script(path, *args):
    proc = subprocess.run([sys.executable, "-I", "-B", path] + list(args), capture_output=True, timeout=60)
    return proc.returncode, proc.stdout.decode("utf-8", "replace"), proc.stderr.decode("utf-8", "replace")


class MissingParameter(Tmp):
    def test_each_script_names_the_missing_parameter_on_stdout(self):
        for skill, name, missing in SCRIPTS:
            with self.subTest(script=name):
                code, out, err = run_script(os.path.join(PLUGIN, "skills", skill, "scripts", name))
                self.assertEqual(code, 2, out + err)
                self.assertIn("%s: missing parameter(s): %s" % (name, missing), out)
                self.assertIn("missing parameter(s)", err)
                self.assertIn("--help", out)

    def test_partly_given_names_only_the_rest(self):
        code, out, _err = run_script(os.path.join(PRINT, "svg_chart.py"), "--data", "SAMPLE.csv", "--type", "bar")
        self.assertEqual(code, 2)
        self.assertIn("missing parameter(s): --x, --y, --title, --out", out)

    def test_wrong_value_is_named_too(self):
        code, out, _err = run_script(os.path.join(PRINT, "report_check.py"), "SAMPLE.pdf", "--pages", "many")
        self.assertEqual(code, 2)
        self.assertIn("--pages", out)

    def test_red_proof_plain_argparse_says_nothing_on_stdout(self):
        """LESSON-9: with the plain argparse parser (3.1.0) stdout is empty, so the test above fails on it."""
        folder = os.path.join(self.tmp, "scripts")
        shutil.copytree(PRINT, folder, ignore=shutil.ignore_patterns("__pycache__"))
        path = os.path.join(folder, "report_check.py")
        with open(path, encoding="utf-8") as h:
            text = h.read()
        mutated = text.replace("    parser = ArgParser(", "    parser = argparse.ArgumentParser(")
        self.assertNotEqual(mutated, text, "the mutation must apply")
        with open(path, "w", encoding="utf-8", newline="\n") as h:
            h.write(mutated)
        code, out, _err = run_script(path)
        self.assertEqual(code, 2)
        self.assertNotIn("missing parameter(s)", out)


class ZCleanup(unittest.TestCase):
    def test_no_temp_folder_left(self):
        left = [n for n in os.listdir(tempfile.gettempdir()) if n.startswith(TMP_PREFIX)]
        self.assertEqual(left, [])


if __name__ == "__main__":
    unittest.main()
