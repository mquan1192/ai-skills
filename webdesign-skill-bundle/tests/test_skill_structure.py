"""Kiểm cấu trúc skill q-webdesign và hai script đi kèm. Chỉ đọc (script ghi kết quả vào thư mục tạm).
Chạy: python -B tests/test_skill_structure.py"""
import hashlib
import json
import re
import subprocess
import sys
import tempfile
import unicodedata
import unittest
from pathlib import Path

BUNDLE = Path(__file__).resolve().parent.parent
SKILL_DIR = BUNDLE / "skills/q-webdesign"
TEXT = (".md", ".json", ".css", ".js", ".html", ".tsx", ".py")


def read(p):
    return Path(p).read_text(encoding="utf-8")


def frontmatter(text):
    lines = text.replace("\r\n", "\n").split("\n")
    assert lines[0] == "---"
    end = lines.index("---", 1)
    fm = {}
    for line in lines[1:end]:
        m = re.match(r"^([a-z][a-z0-9-]*):\s?(.*)$", line)
        if m:
            fm[m.group(1)] = m.group(2).strip()
    return fm, len(lines) - end - 1


class SkillStructureTests(unittest.TestCase):
    def test_frontmatter(self):
        fm, body = frontmatter(read(SKILL_DIR / "SKILL.md"))
        self.assertEqual(fm["name"], "q-webdesign")
        desc = json.loads(fm["description"])            # quoted string, like the other bundles
        self.assertTrue(100 <= len(desc) <= 1024, len(desc))
        for need in ("dashboard", "landing", "Keywords:", "Not for:", "giao diện"):
            self.assertIn(need, desc)
        self.assertIn("argument-hint", fm)
        self.assertLessEqual(body, 500)

    def test_utf8_nfc(self):
        for p in SKILL_DIR.rglob("*"):
            if p.is_file() and p.suffix in TEXT:
                t = read(p)
                self.assertEqual(t, unicodedata.normalize("NFC", t), p)

    def test_relative_links_resolve(self):
        bad = []
        for p in SKILL_DIR.rglob("*.md"):
            for link in re.findall(r"\]\(([^)#\s]+)(?:#[^)]*)?\)", read(p)):
                if "://" in link or link.startswith("mailto:"):
                    continue
                if not (p.parent / link).exists():
                    bad.append("%s -> %s" % (p.relative_to(SKILL_DIR), link))
        self.assertEqual(bad, [])

    def test_script_commands_use_run_mark(self):
        # install.py swaps "`python scripts/" for the Python command of the machine
        for rel in ("SKILL.md", "references/contrast-gate.md", "references/quality-gates.md"):
            self.assertIn("`python scripts/", read(SKILL_DIR / rel), rel)
        for p in SKILL_DIR.rglob("*.md"):
            self.assertNotRegex(read(p), r"`(python3|py -3) scripts/", p)

    def test_json_files_parse(self):
        for p in SKILL_DIR.rglob("*.json"):
            json.loads(read(p))

    def test_no_private_markers(self):
        # Words that must never appear (public repo). Stored as SHA-256 prefixes so this file does not
        # publish them; every word token (letters / digits, lower case) of every text file is hashed and compared.
        banned = {"2146fcaf8e4ffe78", "337339aff7497946", "53648739d3fc7fd2", "9ee0d19106f9e903", "af77bbe77e0b32d3", "d24a24b667657894"}
        plain = ("ho_chi_minh", "@gmail")
        hits = []
        for p in BUNDLE.rglob("*"):
            if not (p.is_file() and p.suffix in TEXT + (".txt",)):
                continue
            low = read(p).lower()
            for tok in set(re.findall(r"[a-z0-9]+", low)):
                if hashlib.sha256(tok.encode()).hexdigest()[:16] in banned:
                    hits.append("%s: <banned word>" % p.relative_to(BUNDLE))
            hits += ["%s: %s" % (p.relative_to(BUNDLE), w) for w in plain if w in low and p.name != "test_skill_structure.py"]
        self.assertEqual(hits, [])


class ScriptTests(unittest.TestCase):
    def run_py(self, *args):
        return subprocess.run([sys.executable, "-I", "-B"] + list(args), capture_output=True, text=True,
                              encoding="utf-8", cwd=str(SKILL_DIR))

    def test_ui_lint_lists_rules(self):
        r = self.run_py("scripts/ui_lint.py", "--list-rules")
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertIn("QL01", r.stdout)
        self.assertIn("QL22", r.stdout)

    def test_ui_lint_clean_on_examples_and_tokens(self):
        r = self.run_py("scripts/ui_lint.py", "examples", "tokens")
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)

    def test_ui_lint_finds_transition_all(self):
        with tempfile.TemporaryDirectory() as d:
            f = Path(d) / "bad.css"
            f.write_text(".a { transition: all .2s; }\n", encoding="utf-8")
            r = self.run_py("scripts/ui_lint.py", str(f))
            self.assertEqual(r.returncode, 1, r.stdout + r.stderr)
            self.assertIn("QL01", r.stdout)

    def test_contrast_gate_passes_shipped_examples(self):
        with tempfile.TemporaryDirectory() as d:
            for name in ("landing-contrast-light", "landing-contrast-dark", "glass-contrast-light", "glass-contrast-dark"):
                out = Path(d) / (name + ".receipt.json")
                r = self.run_py("scripts/contrast_gate.py", "examples/%s.json" % name, "--output", str(out))
                self.assertEqual(r.returncode, 0, name + r.stdout + r.stderr)


if __name__ == "__main__":
    unittest.main()
