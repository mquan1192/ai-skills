"""F (3.1.0 item 10): `verify` structure warnings — page not named in its folder README / INDEX, duplicate IDs,
undeclared ID prefix, frontmatter by page type. Warnings never change `ok` or the exit code."""
import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

from support import SKILL
from core import DEFAULTS, QError, Store, load_config
import engine
import kbchecks

PAGES = {
    "kb/README.md": "# KB\n\n- [guide](guide.md)\n- [notes](notes.md)\n",
    "kb/guide.md": "---\ntype: topic\nowner: Team\n---\n# Guide\n\n- **OP-001** · Status: open\n",
    "kb/notes.md": "# Notes\n\n- **OP-001** · Status: closed\n- **ZZ-7** undeclared prefix\n| TK-REQ-12 | row |\n",
    "kb/stray.md": "---\ntype: topic\nowner: Team\nupdated: 2026-12-15\n---\n# Stray page\n\n```\n- QQ-1 inside a fence\n```\n",
    "kb/sub/INDEX.md": "# Sub\n\n- a.md\n",
    "kb/sub/a.md": "# A\n",
    "kb/sub/b.md": "# B\n",
    "kb/plain/c.md": "# C, folder without README\n",
}


def populate(root, extra=None):
    for path, text in PAGES.items():
        dest = root / path
        dest.parent.mkdir(parents=True, exist_ok=True)
        dest.write_text(text, encoding="utf-8", newline="\n")
    cfg = dict(DEFAULTS, knowledge_paths=["kb"], source_paths=[], issue_id_patterns=[r"OP-\d+"],
               page_frontmatter={"topic": ["owner", "updated"]}, **(extra or {}))
    (root / ".qkb").mkdir(exist_ok=True)
    (root / ".qkb/config.json").write_text(json.dumps(cfg), encoding="utf-8")


class VerifyWarningTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.temp = tempfile.TemporaryDirectory(prefix="qkb-f-verify-")
        cls.root = Path(cls.temp.name)
        populate(cls.root)
        cls.store = Store(cls.root, load_config(cls.root), create=True)
        engine.update(cls.store)
        cls.result = engine.verify(cls.store)

    @classmethod
    def tearDownClass(cls):
        cls.store.db.close()
        cls.temp.cleanup()

    def of(self, check):
        return [w for w in self.result["warnings"] if w["check"] == check]

    def test_unlisted_pages(self):
        self.assertEqual(sorted(w["path"] for w in self.of("unlisted")), ["kb/stray.md", "kb/sub/b.md"])
        self.assertIn("INDEX.md", next(w for w in self.of("unlisted") if w["path"] == "kb/sub/b.md")["detail"])

    def test_duplicate_id(self):
        dups = self.of("duplicate_id")
        self.assertEqual([w["id"] for w in dups], ["OP-001"])
        self.assertIn("2 files", dups[0]["detail"])

    def test_undeclared_prefix(self):
        prefixes = sorted(w["prefix"] for w in self.of("undeclared_id_prefix"))
        self.assertEqual(prefixes, ["TK-REQ", "ZZ"])        # QQ-1 is inside a code fence; OP is declared

    def test_frontmatter_by_type(self):
        self.assertEqual([(w["path"], w["detail"]) for w in self.of("frontmatter")], [("kb/guide.md", "type topic lacks: updated")])

    def test_counts_and_ok_unchanged(self):
        self.assertEqual(self.result["warning_count"], len(self.result["warnings"]))
        self.assertEqual(self.result["warning_checks"],
                         {"unlisted": 2, "duplicate_id": 1, "undeclared_id_prefix": 2, "frontmatter": 1})
        self.assertTrue(self.result["ok"], "warnings must not make verify fail")
        self.assertEqual(engine.verify(self.store, top=1)["warning_count"], 6)
        self.assertEqual(len(engine.verify(self.store, top=1)["warnings"]), 1)

    def test_cli_exit_code_zero_with_warnings(self):
        proc = subprocess.run([sys.executable, "-s", str(SKILL / "scripts/qkb.py"), "--root", str(self.root), "verify",
                               "--format", "json"], text=True, encoding="utf-8", capture_output=True, timeout=90)
        self.assertEqual(proc.returncode, 0, proc.stdout + proc.stderr)
        self.assertEqual(json.loads(proc.stdout)["warning_count"], 6)

    def test_no_rules_no_frontmatter_warning(self):
        store = self.store
        saved = store.cfg["page_frontmatter"]
        try:
            store.cfg["page_frontmatter"] = {}
            self.assertEqual(kbchecks.frontmatter(store), [])
        finally:
            store.cfg["page_frontmatter"] = saved

    def test_bad_config_refused(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            (root / ".qkb").mkdir()
            (root / ".qkb/config.json").write_text(json.dumps({"page_frontmatter": {"topic": "owner"}}), encoding="utf-8")
            with self.assertRaises(QError):
                load_config(root)


if __name__ == "__main__":
    unittest.main()
