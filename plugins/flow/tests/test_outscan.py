#!/usr/bin/env python3
"""test_outscan.py - tests of scripts/cardflow/outscan.py (flow.py outscan): credentials and private words in
deliverables, and the rule that a matched value or word is never printed.

Usage: python -I -B tests/test_outscan.py
The plugin folder is FLOW_PLUGIN_ROOT when set (red proof runs these tests on mutated copies), else the parent of
tests/. The fake secret and the fake private word are made at run time (a random token after "demo_"; the word
DemoSecretWord), so no source file matches the secret scan. Every test checks that neither of them is in any output.
"""
import contextlib
import io
import json
import os
import secrets
import subprocess
import sys
import unittest
import zipfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from cardtest import SCRIPTS, CardCase, P, set_cfg, tree_hash, wf  # noqa: E402
from cardflow import outscan  # noqa: E402

TOKEN = "demo_" + secrets.token_hex(12)                        # fake key value, never printed
WORD = "DemoSecretWord"                                        # fake private word, never printed
SECRET_LINE = "api" + "_key = \"" + TOKEN + "\""               # matches the "assignment" rule of the gate
WORDS_REL = ".workflow/local/outscan-words.txt"


class OutCase(CardCase):
    def setUp(self):
        self.w = self.tree("outscan", solo=True)
        self.put(WORDS_REL, "# private words of the demo project\n\n%s\n" % WORD)

    def put(self, rel, text="x", encoding="utf-8"):
        path = P(self.w, rel)
        wf(path, text, encoding)
        return path

    def go(self, *args):
        buf = io.StringIO()
        with contextlib.redirect_stdout(buf), contextlib.redirect_stderr(io.StringIO()):
            code = outscan.main(list(args), self.w)
        text = buf.getvalue()
        self.no_leak(text)
        return code, text

    def no_leak(self, text):
        self.assertNotIn(TOKEN, text, "the secret value was printed")
        self.assertNotIn(WORD.lower(), text.lower(), "the private word was printed")

    def hit_lines(self, text):
        return [l for l in text.splitlines() if "  SECRET-" in l or l.endswith("  WORD")]


class FindingTests(OutCase):
    def test_secret_reports_file_line_and_code_only(self):
        path = self.put("out/demo-a.txt", "first line\n" + SECRET_LINE + "\n")
        code, out = self.go(path)
        self.assertEqual(code, 1, out)
        self.assertEqual(self.hit_lines(out), [path + ":2  SECRET-assignment"])
        self.assertIn("outscan: FAIL - 1 hit(s) in 1 file(s) (SECRET-assignment 1)", out)

    def test_private_word_reports_file_line_and_code_only(self):
        path = self.put("out/demo-b.txt", "ok\nok\nthis has " + WORD + " inside\n")
        code, out = self.go(path)
        self.assertEqual(code, 1, out)
        self.assertEqual(self.hit_lines(out), [path + ":3  WORD"])

    def test_word_match_rules(self):
        path = self.put("out/demo-c.txt", "x%sx\n%s\n" % (WORD, WORD.upper()))   # embedded: no hit; other case: hit
        code, out = self.go(path)
        self.assertEqual(code, 1)
        self.assertEqual(self.hit_lines(out), [path + ":2  WORD"])

    def test_non_ascii_word_matches_as_substring(self):
        self.put(WORDS_REL, "tạm-demo\n")
        path = self.put("out/demo-d.txt", "xx TẠM-DEMOyy\n")
        code, out = self.go(path)
        self.assertEqual(code, 1, out)
        self.assertEqual(len(self.hit_lines(out)), 1)

    def test_clean_file_is_exit_0(self):
        code, out = self.go(self.put("out/demo-clean.txt", "nothing special here\n"))
        self.assertEqual(code, 0, out)
        self.assertIn("outscan: OK - 1 file(s) scanned, 0 hit", out)

    def test_folder_is_walked_and_ignored_folders_skipped(self):
        self.put("out/demo/a.txt", SECRET_LINE)
        self.put("out/demo/sub/b.txt", "has " + WORD)
        self.put("out/demo/.git/c.txt", SECRET_LINE)
        self.put("out/demo/node_modules/d.txt", SECRET_LINE)
        code, out = self.go(P(self.w, "out/demo"))
        self.assertEqual(code, 1, out)
        self.assertEqual(len(self.hit_lines(out)), 2, out)
        self.assertIn("2 file(s) scanned", out)

    def test_utf16_with_bom(self):
        path = P(self.w, "out/demo-u16.txt")
        os.makedirs(os.path.dirname(path))
        with open(path, "wb") as handle:
            handle.write(b"\xff\xfe" + ("line\n" + SECRET_LINE + "\n").encode("utf-16-le"))
        code, out = self.go(path)
        self.assertEqual(code, 1, out)
        self.assertIn(":2  SECRET-assignment", out)

    def test_relative_path_starts_at_cwd(self):
        self.put("out/demo-rel.txt", SECRET_LINE)
        old = os.getcwd()
        os.chdir(self.w)
        try:
            code, out = self.go("out/demo-rel.txt")
        finally:
            os.chdir(old)
        self.assertEqual(code, 1, out)
        self.assertIn("out/demo-rel.txt:1  SECRET-assignment", out)

    def test_docx_text_per_paragraph(self):
        path = P(self.w, "out/demo.docx")
        os.makedirs(os.path.dirname(path))
        body = ('<w:document><w:body><w:p><w:r><w:t>plain</w:t></w:r></w:p><w:p><w:r><w:t>api</w:t></w:r>'
                '<w:r><w:t>_key = "%s"</w:t></w:r></w:p><w:p><w:t>%s</w:t></w:p></w:body></w:document>' % (TOKEN, WORD))
        with zipfile.ZipFile(path, "w") as z:
            z.writestr("word/document.xml", body)
        code, out = self.go(path)
        self.assertEqual(code, 1, out)
        self.assertIn("demo.docx!word/document.xml:2  SECRET-assignment", out)
        self.assertIn("demo.docx!word/document.xml:3  WORD", out)


class WordFileTests(OutCase):
    def test_missing_word_file_is_skipped_and_said_so(self):
        os.remove(P(self.w, WORDS_REL))
        path = self.put("out/demo-e.txt", "has " + WORD + "\n" + SECRET_LINE + "\n")
        code, out = self.go(path)
        self.assertEqual(code, 1, out)
        self.assertIn("no word file", out)
        self.assertIn("private word scan was skipped", out)
        self.assertEqual(self.hit_lines(out), [path + ":2  SECRET-assignment"])

    def test_missing_word_file_and_clean_text_is_exit_0(self):
        os.remove(P(self.w, WORDS_REL))
        code, out = self.go(self.put("out/demo-f.txt", "clean\n"))
        self.assertEqual(code, 0, out)
        self.assertIn("no word file", out)

    def test_words_file_key_in_config(self):
        os.remove(P(self.w, WORDS_REL))
        self.put("private/demo-words.txt", "%s\n" % WORD)
        set_cfg(self.w, lambda c: c.update({"outscan": {"words_file": "private/demo-words.txt"}}))
        code, out = self.go(self.put("out/demo-g.txt", "has " + WORD))
        self.assertEqual(code, 1, out)
        self.assertIn("word file 'private/demo-words.txt': 1 word(s)", out)

    def test_absolute_words_file(self):
        outside = P(self.w, "demo-abs-words.txt")
        wf(outside, WORD + "\n")
        set_cfg(self.w, lambda c: c.update({"outscan": {"words_file": outside}}))
        code, out = self.go(self.put("out/demo-h.txt", "has " + WORD))
        self.assertEqual(code, 1, out)

    def test_word_file_with_only_comments(self):
        self.put(WORDS_REL, "# nothing\n\n")
        code, out = self.go(self.put("out/demo-i.txt", "has " + WORD))
        self.assertEqual(code, 0, out)
        self.assertIn("holds no word", out)


class SkippedFileTests(OutCase):
    def test_binary_file_is_skipped_with_note(self):
        path = P(self.w, "out/demo.dat")
        os.makedirs(os.path.dirname(path))
        with open(path, "wb") as handle:
            handle.write(b"\x00\x01\x02" + SECRET_LINE.encode("ascii"))
        code, out = self.go(path)
        self.assertEqual(code, 0, out)
        self.assertIn("NOT SCANNED: %s  binary file (NUL byte)" % path, out)
        self.assertIn("outscan: PARTIAL - 0 file(s) scanned, 0 hit, 1 file(s) NOT scanned", out)

    def test_pdf_is_not_readable_and_images_only_counted(self):
        self.put("out/demo.pdf", "%PDF-1.4 " + SECRET_LINE)
        self.put("out/demo.png", SECRET_LINE)
        code, out = self.go(P(self.w, "out"))
        self.assertEqual(code, 0, out)
        self.assertIn("NOT SCANNED: ", out)
        self.assertIn("pdf file (text not readable here)", out)
        self.assertIn("1 image / program file(s) without text", out)

    def test_large_file_is_skipped_with_note(self):
        set_cfg(self.w, lambda c: c.update({"outscan": {"max_kb": 1}}))
        code, out = self.go(self.put("out/demo-big.txt", SECRET_LINE + "\n" + "x" * 3000))
        self.assertEqual(code, 0, out)
        self.assertIn("larger than 1 KB (outscan.max_kb)", out)
        code, out = self.go(self.put("out/demo-small.txt", SECRET_LINE))
        self.assertEqual(code, 1, out)

    def test_bad_max_kb_is_exit_2(self):
        set_cfg(self.w, lambda c: c.update({"outscan": {"max_kb": "lots"}}))
        code, out = self.go(self.put("out/demo-j.txt", "x"))
        self.assertEqual(code, 2, out)
        self.assertIn("outscan.max_kb", out)


class CannotRunTests(OutCase):
    def test_missing_path_is_exit_2_with_fix(self):
        code, out = self.go(P(self.w, "out/demo-missing.txt"))
        self.assertEqual(code, 2, out)
        self.assertIn("CANNOT RUN", out)
        self.assertIn("Give an existing file or folder", out)

    def test_link_in_a_folder_is_exit_2(self):
        target = os.path.join(os.path.dirname(self.w), "demo-link-target")
        os.makedirs(target)
        self.put("out/demo-r.txt", "x")
        try:
            os.symlink(target, P(self.w, "out/demo-link"), target_is_directory=True)
        except (OSError, NotImplementedError):
            self.skipTest("cannot create a symbolic link here")
        code, out = self.go(P(self.w, "out"))
        self.assertEqual(code, 2, out)
        self.assertIn("junction / symlink", out)

    def test_no_path_is_exit_2(self):
        code, _out = self.go()
        self.assertEqual(code, 2)

    def test_not_a_project_is_exit_2(self):
        os.remove(P(self.w, ".workflow/workflow.config.json"))
        code, out = self.go(self.put("out/demo-k.txt", "x"))
        self.assertEqual(code, 2, out)

    def test_out_folder_is_exit_2(self):
        code, out = self.go(self.put("out/demo-l.txt", "x"), "--out", self.w)
        self.assertEqual(code, 2, out)

    def test_out_existing_file_is_refused_and_kept(self):
        keep = self.put("docs/demo-precious.txt", "demo text that must stay\n")
        code, out = self.go(self.put("out/demo-l2.txt", "x"), "--out", keep)
        self.assertEqual(code, 2, out)
        self.assertIn("already exists", out)
        with open(keep, encoding="utf-8") as handle:
            self.assertEqual(handle.read(), "demo text that must stay\n")

    def test_out_outside_the_project_is_refused_and_not_written(self):
        outside = os.path.join(os.path.dirname(self.w), "demo-outscan-outside.txt")
        code, out = self.go(self.put("out/demo-l3.txt", "x"), "--out", outside)
        self.assertEqual(code, 2, out)
        self.assertIn("inside the project", out)
        self.assertFalse(os.path.lexists(outside))

    def test_out_through_a_link_is_refused(self):
        target = os.path.join(os.path.dirname(self.w), "demo-out-link-target")
        os.makedirs(target)
        try:
            os.symlink(target, P(self.w, "docs/demo-out-link"), target_is_directory=True)
        except (OSError, NotImplementedError):
            self.skipTest("cannot create a symbolic link here")
        code, out = self.go(self.put("out/demo-l4.txt", "x"), "--out", P(self.w, "docs/demo-out-link/report.txt"))
        self.assertEqual(code, 2, out)
        self.assertIn("link", out)
        self.assertEqual(os.listdir(target), [])


class OutputTests(OutCase):
    def test_json_has_no_value_and_no_word(self):
        code, out = self.go(self.put("out/demo-m.txt", "has " + WORD + "\n" + SECRET_LINE + "\n"), "--json")
        self.assertEqual(code, 1)
        data = json.loads(out)
        self.assertEqual(data["result"], "hit")
        self.assertEqual([(h["line"], h["code"]) for h in data["hits"]], [(1, "WORD"), (2, "SECRET-assignment")])
        self.assertEqual(data["by_code"], {"WORD": 1, "SECRET-assignment": 1})
        self.assertEqual(data["scanned"], 1)

    def test_json_clean_and_partial(self):
        code, out = self.go(self.put("out/demo-n.txt", "clean"), "--json")
        self.assertEqual(code, 0)
        self.assertEqual(json.loads(out)["result"], "ok")
        code, out = self.go(self.put("out/demo-o.pdf", "x"), "--json")
        self.assertEqual(code, 0)
        data = json.loads(out)
        self.assertEqual(data["result"], "partial")
        self.assertEqual(len(data["skipped"]), 1)

    def test_summary_capped_at_40_lines_out_file_has_all_and_no_value(self):
        for i in range(80):
            self.put("out/many/f%02d.txt" % i, SECRET_LINE)
        report = os.path.join(self.w, "demo-outscan-report.txt")
        code, out = self.go(P(self.w, "out/many"), "--out", report)
        self.assertEqual(code, 1)
        self.assertLessEqual(len(out.splitlines()), 40, out)
        self.assertIn("more line(s); full report: " + report, out)
        with open(report, encoding="utf-8") as handle:
            full = handle.read()
        self.no_leak(full)
        self.assertEqual(full.count("  SECRET-assignment"), 80)

    def test_cap_without_out_says_how_to_get_the_rest(self):
        for i in range(80):
            self.put("out/many/f%02d.txt" % i, SECRET_LINE)
        code, out = self.go(P(self.w, "out/many"))
        self.assertLessEqual(len(out.splitlines()), 40, out)
        self.assertIn("rerun with --out <file>", out)

    def test_json_capped_under_30000_chars(self):
        for i in range(260):
            self.put("out/many/" + "long-folder-name-" * 4 + "/f%03d.txt" % i, SECRET_LINE)
        code, out = self.go(P(self.w, "out/many"), "--json")
        self.assertLessEqual(len(out), 30000)
        data = json.loads(out)
        self.assertEqual(data["hits_total"], 260)
        self.assertIn("--out", data["more"])

    def test_read_only(self):
        self.put("out/demo-p.txt", SECRET_LINE)
        before = tree_hash(self.w)
        self.go(P(self.w, "out"))
        self.assertEqual(tree_hash(self.w), before)

    def test_script_entry_with_root(self):
        path = self.put("out/demo-q.txt", SECRET_LINE + "\nhas " + WORD)
        script = os.path.join(SCRIPTS, "cardflow", "outscan.py")
        proc = subprocess.run([sys.executable, "-I", "-B", script, "--root", self.w, path], capture_output=True,
                              timeout=120)
        text = proc.stdout.decode("utf-8", "replace")
        self.assertEqual(proc.returncode, 1, text + proc.stderr.decode("utf-8", "replace"))
        self.no_leak(text)
        self.assertIn(":1  SECRET-assignment", text)
        self.assertIn(":2  WORD", text)


class LeakCheckTests(OutCase):
    """The leak assertion itself must be able to fail (it is the point of this command)."""

    def test_no_leak_helper_catches_value_and_word(self):
        with self.assertRaises(AssertionError):
            self.no_leak("line with " + TOKEN)
        with self.assertRaises(AssertionError):
            self.no_leak("something " + WORD.upper())


def main():
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    suite = unittest.defaultTestLoader.loadTestsFromModule(sys.modules[__name__])
    result = unittest.TextTestRunner(verbosity=1).run(suite)
    for test, reason in result.skipped:
        print("[SKIP] %s: %s" % (test.id(), reason))
    print("ran %d test(s), %d skipped" % (result.testsRun, len(result.skipped)))
    return 0 if result.wasSuccessful() else 1


if __name__ == "__main__":
    sys.exit(main())
