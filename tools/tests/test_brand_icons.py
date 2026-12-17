"""test_brand_icons.py - the Q Kit icon files in docs/img/brand/.

Each PNG exists, is a PNG (signature + IHDR), has its size and an alpha channel (transparent background); the SVG
files are what tools/brand/make_icon.py draws today (not stale). Standard library only.
Run: python -I -B -m unittest discover -s tools/tests -p "test_brand_icons.py"
"""
import os
import shutil
import struct
import unittest

from helpers import ROOT, run_tool, temp_dir

BRAND = os.path.join(ROOT, "docs", "img", "brand")
PNGS = {
    "favicon-16.png": 16,
    "favicon-32.png": 32,
    "favicon-48.png": 48,
    "apple-touch-icon.png": 180,
    "qkit-badge-512.png": 512,
}
SVGS = ["qkit-badge.svg", "qkit-badge-small.svg", "qkit-app.svg", "qkit-maskable.svg", "qkit-favicon.svg"]
SIGNATURE = b"\x89PNG\r\n\x1a\n"


def png_header(path):
    """(width, height, colour type) from the IHDR chunk."""
    with open(path, "rb") as handle:
        head = handle.read(29)
    if len(head) < 29 or head[:8] != SIGNATURE or head[12:16] != b"IHDR":
        return None
    width, height = struct.unpack(">II", head[16:24])
    return width, height, head[25]


class BrandIcons(unittest.TestCase):
    def test_png_files(self):
        for name, size in PNGS.items():
            with self.subTest(name=name):
                path = os.path.join(BRAND, name)
                self.assertTrue(os.path.isfile(path), "%s is missing" % name)
                header = png_header(path)
                self.assertIsNotNone(header, "%s is not a PNG" % name)
                self.assertEqual(header[:2], (size, size), "%s must be %d x %d" % (name, size, size))
                self.assertIn(header[2], (4, 6), "%s needs an alpha channel (transparent background)" % name)

    def test_preview_is_png(self):
        self.assertIsNotNone(png_header(os.path.join(BRAND, "qkit-icon-preview.png")))

    def test_svg_files_match_script(self):
        for name in SVGS:
            self.assertTrue(os.path.isfile(os.path.join(BRAND, name)), "%s is missing" % name)
        code, out = run_tool(os.path.join("brand", "make_icon.py"), "--check")
        self.assertEqual(code, 0, out)

    def test_check_reports_stale_svg(self):
        # red proof: a changed copy must fail --check
        out_dir = os.path.join(temp_dir(self), "brand")
        shutil.copytree(BRAND, out_dir)
        with open(os.path.join(out_dir, "qkit-app.svg"), "a", encoding="utf-8") as handle:
            handle.write("<!-- edited by hand -->\n")
        code, out = run_tool(os.path.join("brand", "make_icon.py"), "--check", "--out", out_dir)
        self.assertEqual(code, 1, out)
        self.assertIn("qkit-app.svg", out)


if __name__ == "__main__":
    unittest.main()
